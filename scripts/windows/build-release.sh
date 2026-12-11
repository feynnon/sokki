#!/usr/bin/env bash
# The Windows installer of a Sokki release, built and tested on a GitHub
# Windows runner (scripts/windows/windows-app.yml, private repo
# feynnon/sokki-windows-probe), then signed for the updater here on the Mac:
# the updater key never leaves this machine.
#
#   scripts/windows/build-release.sh 0.2.150 [OUT_DIR]
#
# Run it on the release commit. Waits for the run (~1 h cold, the end-to-end
# test included), then leaves in OUT_DIR (default
# src-tauri/target/release-files/<version>):
#   Sokki-<version>-x64-setup.exe   the installer, for the GitHub release
#   Sokki-x64-setup.exe             the same, fixed name for Download buttons
#   windows-x86_64.json             its entry for latest.json's "platforms"
# and, if OUT_DIR holds a latest.json from scripts/release.sh, adds the entry
# to it. Not signed for Windows itself (Authenticode): SmartScreen warns until
# Sokki has a code-signing certificate (docs/research/windows-support-2026-12.md §6).
set -euo pipefail
VERSION="${1:?usage: scripts/windows/build-release.sh VERSION [OUT_DIR]}"
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="${2:-$REPO/src-tauri/target/release-files/$VERSION}"
PROBE="feynnon/sokki-windows-probe"
GH_REPO="feynnon/sokki"
KEY="${SOKKI_UPDATER_KEY:-$HOME/.config/sokki/updater.key}"
[[ -f "$KEY" ]] || { echo "no updater key at $KEY" >&2; exit 1; }
mkdir -p "$OUT"

commit_file=$(mktemp)
trap 'rm -f "$commit_file"' EXIT
PROBE_COMMIT_FILE="$commit_file" "$REPO/scripts/windows/push-probe.sh" --release "$VERSION"
commit=$(cat "$commit_file")

run=""
for _ in $(seq 1 30); do
  run=$(gh run list -R "$PROBE" --commit "$commit" -L 1 --json databaseId --jq '.[0].databaseId // empty')
  [[ -n "$run" ]] && break
  sleep 10
done
[[ -n "$run" ]] || { echo "no run started for $commit" >&2; exit 1; }
echo "run https://github.com/$PROBE/actions/runs/$run"
while [[ "$(gh run view "$run" -R "$PROBE" --json status --jq .status)" != "completed" ]]; do
  sleep 60
done
# GitHub's API answers 504 now and then: ask again.
conclusion=""
for _ in 1 2 3 4 5; do
  conclusion=$(gh run view "$run" -R "$PROBE" --json conclusion --jq .conclusion 2>/dev/null || true)
  [[ -n "$conclusion" ]] && break
  sleep 15
done
if [[ "$conclusion" != "success" ]]; then
  echo "the Windows run failed ($conclusion): gh run view $run -R $PROBE --log-failed" >&2
  exit 1
fi

dl=$(mktemp -d)
gh run download "$run" -R "$PROBE" -n installer -D "$dl"
exe=$(find "$dl" -name '*-setup.exe' | head -1)
[[ -n "$exe" ]] || { echo "no installer in the run's artifacts" >&2; exit 1; }
case "$(basename "$exe")" in
  *"_${VERSION}_"*) ;;
  *) echo "the installer is $(basename "$exe"), not version $VERSION" >&2; exit 1 ;;
esac
name="Sokki-$VERSION-x64-setup.exe"
cp "$exe" "$OUT/$name"
cp "$exe" "$OUT/Sokki-x64-setup.exe"
rm -rf "$dl"

export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY")"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
(cd "$REPO" && bun run tauri signer sign "$OUT/$name" >/dev/null)
sig=$(cat "$OUT/$name.sig")
rm "$OUT/$name.sig"
url="https://github.com/$GH_REPO/releases/download/v$VERSION/$name"
jq -n --arg sig "$sig" --arg url "$url" \
  '{"windows-x86_64": {signature: $sig, url: $url}}' > "$OUT/windows-x86_64.json"
if [[ -f "$OUT/latest.json" ]]; then
  jq --slurpfile w "$OUT/windows-x86_64.json" '.platforms += $w[0]' "$OUT/latest.json" > "$OUT/latest.json.new"
  mv "$OUT/latest.json.new" "$OUT/latest.json"
  echo "added windows-x86_64 to $OUT/latest.json"
fi
echo "Windows files in $OUT:"
ls -lh "$OUT"/Sokki-*setup.exe "$OUT/windows-x86_64.json"
