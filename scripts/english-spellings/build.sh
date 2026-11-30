#!/bin/bash
# Rebuilds src-tauri/data/english_spellings.tsv: American -> British word pairs
# Sokki uses to write English one way (Settings `english_spelling`).
# Source: hyperreality/American-British-English-Translator (MIT), data/american_spellings.json.
# Kept: pairs the Mac's spell checker knows on exactly one side (American in "en"
# only, British in "en_GB" only) and German ("de") knows in neither form, so no
# German word is ever rewritten. macOS only (needs swiftc).
set -euo pipefail
cd "$(dirname "$0")/../.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
src=https://raw.githubusercontent.com/hyperreality/American-British-English-Translator/master
curl -fsSL "$src/data/american_spellings.json" -o "$tmp/pairs.json"
curl -fsSL "$src/LICENSE" -o "$tmp/LICENSE"
swiftc -O scripts/english-spellings/filter.swift -o "$tmp/filter"
out=src-tauri/data/english_spellings.tsv
{
  echo "# American -> British spellings, one pair per line (scripts/english-spellings/build.sh)."
  echo "# From American-British-English-Translator, data/american_spellings.json"
  echo "# (https://github.com/hyperreality/American-British-English-Translator), MIT licence:"
  sed 's/^/# /' "$tmp/LICENSE"
  python3 -I -c "
import json, sys
for a, b in json.load(open(sys.argv[1])).items():
    if a.isalpha() and b.isalpha() and a.lower() == a:
        print(a + '\t' + b)" "$tmp/pairs.json" | "$tmp/filter"
} > "$out"
echo "wrote $out ($(grep -vc '^#' "$out") pairs)"
