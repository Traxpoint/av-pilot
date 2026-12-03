#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Prüfsummen (SHA-256) für veröffentlichte GitHub-Releases.
#
#   scripts/release-checksums.sh v1.28.0 [v1.27.9 ...]   einzelne Releases
#   scripts/release-checksums.sh --all                   alle Releases
#
# Lädt die ZIP-Assets jedes Releases herunter und
#   - ohne vorhandene SHA256SUMS: berechnet sie und lädt sie als Asset hoch,
#   - mit vorhandener SHA256SUMS: prüft sie gegen die Assets (Fehler bei
#     Abweichung; eine vorhandene Datei wird nie überschrieben).
# Danach wird der Prüfsummen-Abschnitt in den Release-Notes ergänzt, falls er
# noch fehlt. Mit DRY_RUN=1 wird nichts veröffentlicht.
# Benötigt: gh (angemeldet, Schreibrecht), sha256sum.
# ---------------------------------------------------------------------------
set -euo pipefail

MARKER='<!-- sha256sums -->'
DRY_RUN="${DRY_RUN:-0}"
FENCE='```'

[ $# -ge 1 ] || { echo "Aufruf: $0 --all | <tag> ..." >&2; exit 2; }
if [ "$1" = "--all" ]; then
  mapfile -t TAGS < <(gh release list --exclude-drafts --limit 1000 --json tagName --jq '.[].tagName')
else
  TAGS=("$@")
fi
[ "${#TAGS[@]}" -gt 0 ] || { echo "Keine Releases gefunden" >&2; exit 1; }

# Läuft per `|| ...` ohne set -e, daher jeder Schritt mit explizitem return.
process() {
  local tag="$1" dir="$2" assets body
  echo "==> ${tag}"
  assets=$(gh release view "$tag" --json assets --jq '.assets[].name') || return 1
  if ! grep -q '\.zip$' <<<"$assets"; then
    echo "    keine ZIP-Assets, übersprungen"
    return 0
  fi
  gh release download "$tag" --dir "$dir" --pattern '*.zip' || return 1

  if grep -qx 'SHA256SUMS' <<<"$assets"; then
    gh release download "$tag" --dir "$dir" --pattern SHA256SUMS || return 1
    # Jedes ZIP muss gelistet sein, und jede Summe muss stimmen.
    (cd "$dir" && sha256sum --strict -c SHA256SUMS) || return 1
    local f
    for f in "$dir"/*.zip; do
      grep -qF "  $(basename "$f")" "$dir/SHA256SUMS" \
        || { echo "    $(basename "$f") fehlt in SHA256SUMS" >&2; return 1; }
    done
  else
    (cd "$dir" && sha256sum -- *.zip > SHA256SUMS) || return 1
    cat "$dir/SHA256SUMS"
    if [ "$DRY_RUN" != 1 ]; then
      gh release upload "$tag" "$dir/SHA256SUMS" || return 1
    fi
  fi

  body=$(gh release view "$tag" --json body --jq .body) || return 1
  if ! grep -qF "$MARKER" <<<"$body"; then
    {
      printf '%s\n\n---\n\n%s\n' "$body" "$MARKER"
      printf '### SHA-256 checksums / Prüfsummen\n\n%stext\n' "$FENCE"
      cat "$dir/SHA256SUMS"
      printf '%s\n\nVerify / Prüfen: `sha256sum -c SHA256SUMS`\n' "$FENCE"
    } > "$dir/notes.md" || return 1
    if [ "$DRY_RUN" != 1 ]; then
      gh release edit "$tag" --notes-file "$dir/notes.md" >/dev/null || return 1
    fi
  fi
}

failed=0
for tag in "${TAGS[@]}"; do
  tmp=$(mktemp -d)
  process "$tag" "$tmp" || { echo "FEHLER: ${tag}" >&2; failed=1; }
  rm -rf "$tmp"
done
exit "$failed"
