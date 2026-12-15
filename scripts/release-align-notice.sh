#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Hinweis „Align Controller nur über den NETGEAR Align AppHub“ oben in die
# Release-Notes setzen (Text: packaging/align-notice.md).
#
#   scripts/release-align-notice.sh v1.61.0 [v1.60.0 ...]   einzelne Releases
#   scripts/release-align-notice.sh --all                   alle Releases
#
# Idempotent: ein vorhandener Hinweis (zwischen den Markern) wird ersetzt, sonst
# vorangestellt. Mit DRY_RUN=1 wird nur angezeigt. Nutzt nur die REST-API
# (gh api); GH_REPO = owner/repo (Standard: Traxpoint/av-pilot).
# ---------------------------------------------------------------------------
set -euo pipefail

REPO="${GH_REPO:-Traxpoint/av-pilot}"
DRY_RUN="${DRY_RUN:-0}"
HERE="$(cd "$(dirname "$0")/.." && pwd)"
NOTICE="$HERE/packaging/align-notice.md"
BEGIN='<!-- align-notice -->'
END='<!-- /align-notice -->'

[ $# -ge 1 ] || { echo "Aufruf: $0 --all | <tag> ..." >&2; exit 2; }
if [ "$1" = "--all" ]; then
  mapfile -t TAGS < <(for p in 1 2 3 4 5 6 7 8 9 10; do
    gh api "repos/$REPO/releases?per_page=100&page=$p" --jq '.[] | select(.draft|not) | .tag_name'
  done)
else
  TAGS=("$@")
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for tag in "${TAGS[@]}"; do
  [ -n "$tag" ] || continue
  rel=$(gh api "repos/$REPO/releases/tags/$tag")
  id=$(jq -r .id <<<"$rel")
  jq -r '.body // ""' <<<"$rel" > "$tmp/body.md"
  # vorhandenen Hinweis entfernen
  awk -v b="$BEGIN" -v e="$END" '
    { sub(/\r$/, "") }
    $0 == b { skip = 1; next }
    skip && $0 == e { skip = 0; drop_blank = 1; next }
    skip { next }
    drop_blank && /^[[:space:]]*$/ { drop_blank = 0; next }
    { drop_blank = 0; print }
  ' "$tmp/body.md" > "$tmp/rest.md"
  { echo "$BEGIN"; cat "$NOTICE"; echo "$END"; echo; cat "$tmp/rest.md"; } > "$tmp/new.md"
  if cmp -s "$tmp/body.md" "$tmp/new.md"; then
    echo "==> $tag: unverändert"
    continue
  fi
  echo "==> $tag: Hinweis gesetzt"
  if [ "$DRY_RUN" = 1 ]; then
    head -12 "$tmp/new.md"
  else
    jq -n --rawfile b "$tmp/new.md" '{body: $b}' \
      | gh api -X PATCH "repos/$REPO/releases/$id" --input - --jq .tag_name >/dev/null
  fi
done
