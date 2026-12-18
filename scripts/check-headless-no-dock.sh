#!/usr/bin/env bash
# check-headless-no-dock.sh: `sokki transcribe` must never put a Sokki icon in
# the Dock or the app switcher (bug of 18.12.2026: every run registered the
# headless `--transcribe-file` process as a Foreground app, so parallel
# transcriptions made Dock icons come and go).
#
# Runs one `sokki transcribe` of a spoken test sentence through the CLI path
# (SOKKI_APP_BIN, never the binary from a shell) and samples `lsappinfo`
# while it runs. Fails if the headless process or its worker ever shows up
# as a Foreground app.
#
#   scripts/check-headless-no-dock.sh "<test app>.app"     # e.g. your own TESTAPP copy
#
# Loads a speech model: run it through build-slot.
set -euo pipefail
[[ "$(uname)" == Darwin ]] || { echo "macOS only"; exit 0; }
APP="${1:?usage: $0 /path/to/Sokki Test.app}"
APP_BIN="$APP/Contents/MacOS/sokki"
# The CLI only starts the app binary; a test app has none, so use the installed one.
CLI="${SOKKI_CLI:-$APP/Contents/Resources/resources/bin/sokki}"
[[ -x "$CLI" ]] || CLI=/Applications/Sokki.app/Contents/Resources/resources/bin/sokki
[[ -x "$APP_BIN" && -x "$CLI" ]] || { echo "no app binary or CLI in $APP" >&2; exit 2; }

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
say -o "$TMP/test.aiff" "This is a short made up test sentence. The train is on time."

# A test copy (org.sokki.test*) runs only in test mode.
TEST_ENV=()
if [[ "$(defaults read "$APP/Contents/Info" CFBundleIdentifier 2>/dev/null)" == org.sokki.test* ]]; then
  TEST_ENV=(SOKKI_TEST_MIC="$TMP/test.aiff")
fi
env ${TEST_ENV[@]+"${TEST_ENV[@]}"} SOKKI_APP_BIN="$APP_BIN" "$CLI" transcribe "$TMP/test.aiff" >"$TMP/out" 2>&1 &
cli=$!
: >"$TMP/seen"
while kill -0 "$cli" 2>/dev/null; do
  list="$(lsappinfo list)"
  for p in $(pgrep -f -- "--transcribe-(file|worker)" || true); do
    cmd="$(ps -o command= -p "$p" 2>/dev/null || true)"
    [[ "$cmd" == "$APP_BIN"* ]] || continue
    mode="$(grep -o -- '--transcribe-[a-z]*' <<<"$cmd" | head -1)"
    type="$(grep -E "pid = $p type=" <<<"$list" | grep -o 'type="[A-Za-z]*"' || echo not-registered)"
    echo "$mode $type" >>"$TMP/seen"
  done
  sleep 0.05
done
rc=0
wait "$cli" || rc=$?
echo "sokki transcribe exit $rc: $(head -c 200 "$TMP/out")"
echo "lsappinfo samples (count, process, type):"
sort "$TMP/seen" | uniq -c
[[ $rc -eq 0 ]] || { echo "FAIL: the transcription failed" >&2; exit 1; }
[[ -s "$TMP/seen" ]] || { echo "FAIL: never saw the headless process" >&2; exit 1; }
if grep -q 'type="Foreground"' "$TMP/seen"; then
  echo "FAIL: a headless Sokki process registered as a Foreground app (Dock icon)" >&2
  exit 1
fi
echo "OK: no headless process became a Foreground app"
