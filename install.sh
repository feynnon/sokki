#!/bin/bash
# Installs (or updates) Sokki from the latest GitHub release:
#
#   curl -fsSL https://raw.githubusercontent.com/feynnon/sokki/main/install.sh | bash
#
# Downloads the app, puts it in /Applications and opens it. Your settings and
# meetings are kept on update. Also adds the `sokki` command to ~/.local/bin
# (transcribe a file, ask the local model). Nothing else on your Mac is changed.
set -euo pipefail

REPO="feynnon/sokki"
APP="/Applications/Sokki.app"

say() { printf '\033[1m%s\033[0m\n' "$*"; }
fail() { printf '\033[31m%s\033[0m\n' "$*" >&2; exit 1; }

[[ "$(uname -s)" == "Darwin" ]] || fail "This installer is for macOS. Windows: https://sokki.org/download/windows"
# Apple silicon or Intel: each has its own zip. An Intel Mac writes notes and
# cleans dictations only through your Claude Code or Codex (no built-in model).
# Under Rosetta `uname -m` says x86_64 on Apple silicon too; ask the hardware.
if [[ "$(sysctl -n hw.optional.arm64 2>/dev/null)" == 1 ]]; then
  ARCH=arm64
elif [[ "$(uname -m)" == "x86_64" ]]; then
  ARCH=x86_64
else
  fail "Sokki needs a Mac with Apple silicon or Intel."
fi
major="$(sw_vers -productVersion | cut -d. -f1)"
if (( major < 14 )); then
  say "Note: recording calls (system audio) needs macOS 14.2 or later. Dictation works on older versions."
fi

say "Looking up the latest release…"
url="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
  | grep -o "\"browser_download_url\": *\"[^\"]*-$ARCH\\.zip\"" | head -1 | cut -d'"' -f4)"
[[ -n "$url" ]] || fail "No $ARCH release found at https://github.com/$REPO/releases"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
say "Downloading $(basename "$url")…"
curl -fL --progress-bar "$url" -o "$tmp/Sokki.zip"

OLD_APP="/Applications/Verbatim.app"  # the app's earlier name
if pgrep -f "$APP/Contents/MacOS" >/dev/null || pgrep -f "$OLD_APP/Contents/MacOS" >/dev/null; then
  APP_ID="$(defaults read "$APP/Contents/Info.plist" CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
  INDEX="$HOME/Library/Application Support/$APP_ID/meetings/index.json"
  if [[ -f "$INDEX" ]] && grep -Eq '"kind" *: *"(recording|processing)"' "$INDEX"; then
    fail "A meeting is being recorded or processed. Run this again when it's done."
  fi
  say "Closing the running Sokki…"
  osascript -e 'quit app "Sokki"' >/dev/null 2>&1 || true
  osascript -e 'quit app "Verbatim"' >/dev/null 2>&1 || true
  for _ in $(seq 1 20); do
    pgrep -f "$APP/Contents/MacOS" >/dev/null || pgrep -f "$OLD_APP/Contents/MacOS" >/dev/null || break
    sleep 0.5
  done
fi

say "Installing to /Applications…"
ditto -x -k "$tmp/Sokki.zip" "$tmp/unzipped"
bundle="$(find "$tmp/unzipped" -maxdepth 1 -name '*.app' | head -1)"
[[ -n "$bundle" ]] || fail "The download contains no app."
rm -rf "$APP" "$OLD_APP"
mv "$bundle" "$APP"

open "$APP"
say "Sokki is installed and open."

# The `sokki` command (CLI.md): transcribe a file, ask the local model, search
# what Sokki recorded. A link to the binary inside the app, so every update
# brings it along. A `sokki` that is not ours (or a link to a source checkout)
# is left alone; the old script copy ("Sokki from the command line") is
# replaced.
BIN="$HOME/.local/bin"
CLI="$BIN/sokki"
APP_CLI="$APP/Contents/Resources/resources/bin/sokki"
if [[ -x "$APP_CLI" ]]; then
  if [[ -L "$CLI" && "$(readlink "$CLI")" != "$APP_CLI" ]] \
     || { [[ -e "$CLI" && ! -L "$CLI" ]] && ! grep -q "Sokki from the command line" "$CLI" 2>/dev/null; }; then
    :
  elif mkdir -p "$BIN"; then
    rm -f "$CLI"
    ln -s "$APP_CLI" "$CLI"
    echo "In the terminal: sokki transcribe FILE, sokki ask \"…\", sokki search … (sokki help)"
    case ":$PATH:" in *":$BIN:"*) ;; *) echo "Add $BIN to your PATH to use it." ;; esac
  fi
fi
echo "Summaries on your Mac: Sokki offers its built-in model under Models → Language model."
