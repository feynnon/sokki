#!/bin/bash
# Xcode's build phase for the Rust parts: one static library per target.
#   build-rust.sh app        mobile/src-tauri (Tauri, the page, the Mac link)
#   build-rust.sh keyboard   mobile/ios/keyboard-core
# Copies it to $BUILT_PRODUCTS_DIR, where the linker looks (project.yml).
set -euo pipefail
WHAT="$1"
IOS="$(cd "$(dirname "$0")/.." && pwd)"
MOBILE="$(dirname "$IOS")"

case "${PLATFORM_NAME:?run by Xcode}" in
  iphoneos) TARGET=aarch64-apple-ios ;;
  iphonesimulator) TARGET=aarch64-apple-ios-sim ;;
  *) echo "error: no Rust target for $PLATFORM_NAME" >&2; exit 1 ;;
esac
PROFILE=dev; DIR=debug
if [[ "$CONFIGURATION" == Release ]]; then PROFILE=release; DIR=release; fi

# Xcode's variables (SDKROOT above all) break the parts of the build that run
# on the Mac, so Cargo gets a clean environment.
clean() {
  env -i HOME="$HOME" USER="${USER:-}" TMPDIR="${TMPDIR:-/tmp}" \
    PATH="$HOME/.cargo/bin:$HOME/.bun/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    DEVELOPER_DIR="${DEVELOPER_DIR:-$(xcode-select -p)}" \
    IPHONEOS_DEPLOYMENT_TARGET="$IPHONEOS_DEPLOYMENT_TARGET" "$@"
}

if [[ "$WHAT" == app ]]; then
  (cd "$MOBILE" && { [[ -d node_modules ]] || clean bun install --frozen-lockfile; } &&
    clean bun scripts/licenses.ts "$TARGET" && clean bun run build)
  CRATE="$MOBILE/src-tauri"; LIB=libmobile_lib.a
  # custom-protocol: the page from the app, not from a dev server.
  FEATURES=(--features tauri/custom-protocol)
else
  CRATE="$IOS/keyboard-core"; LIB=libsokki_keyboard.a
  FEATURES=()
fi
cd "$CRATE"
clean cargo rustc --lib --crate-type staticlib --locked --target "$TARGET" --profile "$PROFILE" ${FEATURES[@]+"${FEATURES[@]}"}
mkdir -p "$BUILT_PRODUCTS_DIR"
cp "$CRATE/target/$TARGET/$DIR/$LIB" "$BUILT_PRODUCTS_DIR/$LIB"

if [[ "$WHAT" == keyboard ]]; then
  # The typo fixer's words, from where the Android keyboard and the Mac have them.
  TO="$TARGET_BUILD_DIR/$UNLOCALIZED_RESOURCES_FOLDER_PATH/typos"
  mkdir -p "$TO"
  cp "$MOBILE"/keyboard/src/main/assets/sokki/{words,bigrams}.bin "$MOBILE"/../crates/sokki-typos/data/*.txt "$TO/"
fi
