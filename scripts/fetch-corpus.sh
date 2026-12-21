#!/bin/sh
# Downloads the EPUB test corpus (DoD L1) into corpus/, which git ignores.
# Public-domain books from Project Gutenberg and Standard Ebooks: novels, non-fiction,
# footnotes, images, tables, and very long books. Re-running skips files already there.
set -eu
cd "$(dirname "$0")/.."
mkdir -p corpus
is_zip() { [ "$(head -c 2 "$1")" = "PK" ]; }
while read -r name url; do
  case "$name" in ''|'#'*) continue ;; esac
  out="corpus/$name.epub"
  [ -s "$out" ] && is_zip "$out" && continue
  if curl -fsSL -A "folio-corpus/0.1" -o "$out.part" "$url"; then
    # Standard Ebooks answers with a page that meta-refreshes to a tokened download link.
    if ! is_zip "$out.part"; then
      next=$(sed -n 's/.*http-equiv="refresh" content="0; url=\([^"]*\)".*/\1/p' "$out.part" | head -n 1)
      origin=$(printf '%s' "$url" | sed 's#^\(https://[^/]*\).*#\1#')
      case "$next" in /*) next="$origin$next" ;; esac
      [ -n "$next" ] && curl -fsSL -A "folio-corpus/0.1" -o "$out.part" "$next"
    fi
    if is_zip "$out.part"; then mv "$out.part" "$out"; else rm -f "$out.part"; echo "failed: $name" >&2; fi
  else
    rm -f "$out.part"; echo "failed: $name" >&2
  fi
  sleep 1
done < scripts/corpus.txt
ls corpus | wc -l
