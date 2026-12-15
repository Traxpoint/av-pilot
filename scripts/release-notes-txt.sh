#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Wandelt Release-Notes (Markdown) in Klartext um, z. B. für das Feld
# „Release notes“ im NETGEAR-Align-AppHub-Portal (Klartext, UTF-8, ≤ 64 KB).
#
#   scripts/release-notes-txt.sh notes.md > notes.txt
#   gh release view v1.61.0 --json body --jq .body | scripts/release-notes-txt.sh
#
# Entfernt HTML-Kommentare, Code-Zäune, Bilder, Überschriften-Rauten und
# Hervorhebungen; Links werden zu „Text (URL)“. Längere Texte werden an einer
# Zeilengrenze auf 64 KB gekürzt.
# ---------------------------------------------------------------------------
set -euo pipefail

MAX=65536

sed -E \
  -e 's/\r$//' \
  -e '/<!-- align-notice -->/,/<!-- \/align-notice -->/d' \
  -e '/^[[:space:]]*<!--.*-->[[:space:]]*$/d' \
  -e '/^[[:space:]]*```/d' \
  -e '/^>[[:space:]]*\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\][[:space:]]*$/d' \
  -e 's/^>[[:space:]]?//' \
  -e 's/!\[[^]]*\]\([^)]*\)//g' \
  -e 's/\[([^]]+)\]\(([^)]+)\)/\1 (\2)/g' \
  -e 's/^#{1,6}[[:space:]]+//' \
  -e 's/\*\*([^*]+)\*\*/\1/g' \
  -e 's/__([^_]+)__/\1/g' \
  -e 's/`([^`]+)`/\1/g' \
  -e 's/^([[:space:]]*)[*+][[:space:]]+/\1- /' \
  "${1:--}" \
| cat -s \
| LC_ALL=C awk -v max="$MAX" '
    { n += length($0) + 1 }
    n > max - 64 { print "[…] (gekürzt / truncated)"; exit }
    { print }
  '
