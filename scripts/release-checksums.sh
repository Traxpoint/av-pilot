#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Prüfsummen (SHA-256) für veröffentlichte GitHub-Releases.
#
#   scripts/release-checksums.sh v1.28.0 [v1.27.9 ...]   einzelne Releases
#   scripts/release-checksums.sh --all                   alle Releases
#   scripts/release-checksums.sh --update v1.60.0        nach dem Anhängen weiterer Pakete
#
# Lädt die Paket-Assets jedes Releases herunter (.zip, .tar.gz, .deb, .rpm) und
#   - ohne vorhandene SHA256SUMS: berechnet sie und lädt sie als Asset hoch,
#   - mit vorhandener SHA256SUMS: prüft sie gegen die Assets (Fehler bei
#     Abweichung; eine vorhandene Datei wird nie überschrieben).
# --update (Workflow packages.yml): prüft die vorhandenen Einträge wie oben und
# ersetzt SHA256SUMS dann durch eine Fassung über alle Pakete (bestehende Summen
# ändern sich dabei nie), ebenso den Prüfsummen-Abschnitt der Notes – nur diesen: Abschnitte
# dahinter (z. B. „Container-Image“) bleiben, eine angehängte release-notes.txt wird erneuert.
# Danach wird der Prüfsummen-Abschnitt in den Release-Notes ergänzt, falls er
# noch fehlt. Mit DRY_RUN=1 wird nichts veröffentlicht.
# Benötigt: gh (angemeldet, Schreibrecht), sha256sum.
# ---------------------------------------------------------------------------
set -euo pipefail

MARKER='<!-- sha256sums -->'
DRY_RUN="${DRY_RUN:-0}"
FENCE='```'

PKG_RE='\.(zip|tar\.gz|deb|rpm)$'
UPDATE=0
[ $# -ge 1 ] || { echo "Aufruf: $0 --all | --update <tag> | <tag> ..." >&2; exit 2; }
if [ "$1" = "--update" ]; then
  UPDATE=1
  shift
  [ $# -ge 1 ] || { echo "Aufruf: $0 --update <tag>" >&2; exit 2; }
fi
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
  if ! grep -Eq "$PKG_RE" <<<"$assets"; then
    echo "    keine Paket-Assets, übersprungen"
    return 0
  fi
  gh release download "$tag" --dir "$dir" --pattern '*.zip' --pattern '*.tar.gz' \
    --pattern '*.deb' --pattern '*.rpm' || return 1
  local pkgs
  pkgs=$(cd "$dir" && ls -1 | grep -E "$PKG_RE" | sort) || return 1

  if grep -qx 'SHA256SUMS' <<<"$assets"; then
    gh release download "$tag" --dir "$dir" --pattern SHA256SUMS || return 1
    # Jede gelistete Summe muss stimmen …
    (cd "$dir" && sha256sum --strict -c SHA256SUMS) || return 1
    if [ "$UPDATE" = 1 ]; then
      # … und wird um die neuen Pakete ergänzt (gleiche Datei, alle Pakete sortiert)
      (cd "$dir" && sha256sum -- $pkgs > SHA256SUMS.neu && mv SHA256SUMS.neu SHA256SUMS) || return 1
      cat "$dir/SHA256SUMS"
      if [ "$DRY_RUN" != 1 ]; then
        gh release upload "$tag" "$dir/SHA256SUMS" --clobber || return 1
      fi
    else
      # … und jedes Paket muss gelistet sein.
      local f
      for f in $pkgs; do
        grep -qF "  $f" "$dir/SHA256SUMS" \
          || { echo "    $f fehlt in SHA256SUMS" >&2; return 1; }
      done
    fi
  else
    (cd "$dir" && sha256sum -- $pkgs > SHA256SUMS) || return 1
    cat "$dir/SHA256SUMS"
    if [ "$DRY_RUN" != 1 ]; then
      gh release upload "$tag" "$dir/SHA256SUMS" || return 1
    fi
  fi

  body=$(gh release view "$tag" --json body --jq .body) || return 1
  body=$(tr -d '\r' <<<"$body")
  local after=""
  if [ "$UPDATE" = 1 ] && grep -qF "$MARKER" <<<"$body"; then
    # Nur den alten Prüfsummen-Abschnitt (Trennlinie davor, Marke bis Zeile „Verify / Prüfen“)
    # entfernen. Was danach steht (z. B. „Container-Image“ aus container.yml, das je nach
    # Reihenfolge der Workflows schon da ist), bleibt erhalten.
    after=$(split_notes after "$body")
    body=$(split_notes before "$body")
  fi
  if ! grep -qF "$MARKER" <<<"$body"; then
    {
      printf '%s\n\n---\n\n%s\n' "$body" "$MARKER"
      printf '### SHA-256 checksums / Prüfsummen\n\n%stext\n' "$FENCE"
      cat "$dir/SHA256SUMS"
      printf '%s\n\nVerify / Prüfen: `sha256sum -c SHA256SUMS`\n' "$FENCE"
      [ -z "$after" ] || printf '\n%s\n' "$after"
    } > "$dir/notes.md" || return 1
    if [ "$DRY_RUN" != 1 ]; then
      gh release edit "$tag" --notes-file "$dir/notes.md" >/dev/null || return 1
    else
      cat "$dir/notes.md"
    fi
    # Klartext-Notes (container.yml) an den neuen Stand anpassen, falls schon angehängt
    local txt
    txt=$(grep -E '^av-pilot-.*-release-notes\.txt$' <<<"$assets" | head -n1 || true)
    if [ -n "$txt" ]; then
      "$(dirname "$0")/release-notes-txt.sh" "$dir/notes.md" > "$dir/$txt" || return 1
      if [ "$DRY_RUN" != 1 ]; then
        gh release upload "$tag" "$dir/$txt" --clobber || return 1
      fi
    fi
  fi
}

# split_notes before|after <body>: Text vor bzw. nach dem Prüfsummen-Abschnitt.
# „before“ ohne Leerzeilen und Trennlinie am Ende, „after“ ohne Leerzeilen am Anfang.
split_notes() {
  awk -v m="$MARKER" -v want="$1" '
    state == 0 && index($0, m) { state = 1; next }
    state == 1 { if ($0 ~ /^Verify \/ Prüfen:/) state = 2; next }
    state == 0 { a[n++] = $0; next }
    state == 2 { if (!started && $0 ~ /^[[:space:]]*$/) next; started = 1; b[k++] = $0 }
    END {
      if (want == "before") {
        while (n > 0 && (a[n-1] ~ /^[[:space:]]*$/ || a[n-1] == "---")) n--
        for (i = 0; i < n; i++) print a[i]
      } else {
        while (k > 0 && b[k-1] ~ /^[[:space:]]*$/) k--
        for (i = 0; i < k; i++) print b[i]
      }
    }' <<<"$2"
}

failed=0
for tag in "${TAGS[@]}"; do
  tmp=$(mktemp -d)
  process "$tag" "$tmp" || { echo "FEHLER: ${tag}" >&2; failed=1; }
  rm -rf "$tmp"
done
exit "$failed"
