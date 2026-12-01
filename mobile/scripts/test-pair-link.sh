#!/usr/bin/env bash
# A pairing link never re-pairs the phone by itself (security review
# 26.11.2026). Headless: two stand-in Macs (crates/sokki-link example
# meeting_mac), the emulator without a window, the app driven over CDP.
#
#   build-slot submit --name "link: pair test" -- mobile/scripts/test-pair-link.sh [out-dir]
#
# 1. The phone pairs with Mac A.
# 2. A link to Mac B opens Sokki on the scan page; the link's code is never
#    used: the phone stays paired with A, also 10 s later, B never contacted.
# 3. Scanning B's code (fed in as the camera would) asks "Replace A?";
#    "Keep" keeps A. 4. Scanning again, "Replace": now B.
# SKIP_BUILD=1 reuses the installed APK.
set -euo pipefail
cd "$(dirname "$0")/.."
MOBILE=$PWD
OUT=${1:-${SOKKI_EVALS:-$HOME/sokki-evals}/runs/link-security}
mkdir -p "$OUT"
source scripts/android-env.sh
PKG=org.sokki.app
ACTIVITY=$PKG/dev.verbatim.mobile.MainActivity
PIDS=()
cleanup() { for p in "${PIDS[@]:-}"; do [ -n "$p" ] && kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT

# Stand-in Macs.
(cd ../crates/sokki-link && cargo build -q --example meeting_mac)
MAC_BIN=../crates/sokki-link/target/debug/examples/meeting_mac
"$MAC_BIN" > "$OUT/mac-a.log" 2>&1 & PIDS+=($!)
"$MAC_BIN" > "$OUT/mac-b.log" 2>&1 & PIDS+=($!)
for f in mac-a mac-b; do
  for _ in $(seq 60); do grep -q '^pair:' "$OUT/$f.log" && break; sleep 1; done
done
link_of() { sed -n 's/^pair: sokki:\/\/pair#//p' "$OUT/$1.log" | head -1; }
TA=$(link_of mac-a); TB=$(link_of mac-b)
MAC_A=$(echo "$TA" | cut -d: -f2); MAC_B=$(echo "$TB" | cut -d: -f2)
[ -n "$MAC_A" ] && [ -n "$MAC_B" ] || { echo "FAIL: stand-in Macs gave no ticket"; exit 1; }

# The app.
if [ "${SKIP_BUILD:-}" != 1 ]; then
  bun install >/dev/null
  bun run tauri android build --debug --target aarch64 --apk
fi
if ! adb devices | grep -q 'emulator-.*device$'; then
  emulator -avd verbatim_pixel7 -no-window -no-audio -no-boot-anim > "$OUT/emulator.log" 2>&1 & PIDS+=($!)
  adb wait-for-device
  until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do sleep 2; done
fi
if [ "${SKIP_BUILD:-}" != 1 ]; then
  adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk >/dev/null
fi
adb shell pm clear "$PKG" >/dev/null
adb shell am start -n "$ACTIVITY" >/dev/null
sleep 8

js() { bun scripts/cdp.ts eval "$1"; }
paired_mac() { js "window.__TAURI_INTERNALS__.invoke('link_pairing').then(p => p ? p.mac : null)" | tr -d '"'; }
screen() { js "document.querySelector('main')?.dataset.testid ?? null" | tr -d '"'; }
open_link() { adb shell am start -a android.intent.action.VIEW -d "'https://sokki.org/p#$1'" -n "$ACTIVITY" >/dev/null; sleep 6; }
scan() { js "window.__sokkiScanned('https://sokki.org/p#$1'), true" >/dev/null; sleep 2; }
fail() { echo "FAIL: $*"; exit 1; }

# 1. Paired with A.
js "window.__verbatim.pair('$TA').then(p => p.mac)" >/dev/null
[ "$(paired_mac)" = "$MAC_A" ] || fail "could not pair with Mac A"

# 2. A link to B only opens the scan page.
open_link "$TB"
S=$(screen); echo "after link: $S"
[ "$S" = pair-from-link ] || fail "the link didn't open the scan page ($S)"
adb exec-out screencap -p > "$OUT/link.png"
sleep 10
[ "$(paired_mac)" = "$MAC_A" ] || fail "the link re-paired the phone"
grep -q '^paired' "$OUT/mac-b.log" && fail "Mac B was contacted because of a link"

# 3. Scanning B asks before replacing A; "Keep" keeps A.
scan "$TB"
S=$(screen); echo "after scan: $S"
[ "$S" = pair-replace ] || fail "scanning another Mac didn't ask before replacing ($S)"
adb exec-out screencap -p > "$OUT/replace.png"
js "document.querySelector('[data-testid=pair-replace-keep]').click(), true" >/dev/null
sleep 2
[ "$(paired_mac)" = "$MAC_A" ] || fail "Keep changed the pairing"
grep -q '^paired' "$OUT/mac-b.log" && fail "Mac B was contacted before Replace"

# 4. Replace: B.
scan "$TB"
js "document.querySelector('[data-testid=pair-replace-yes]').click(), true" >/dev/null
for _ in $(seq 40); do [ "$(paired_mac)" = "$MAC_B" ] && break; sleep 1; done
[ "$(paired_mac)" = "$MAC_B" ] || fail "Replace didn't pair with Mac B"
adb exec-out screencap -p > "$OUT/connected.png"
echo "PASS: a link never pairs; a scan asks before replacing; Keep keeps, Replace replaces ($OUT)"
