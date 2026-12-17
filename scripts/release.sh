#!/bin/bash
# Builds a Sokki release with everything the in-app updater needs.
#
#   scripts/release.sh <notes.md>            build into src-tauri/target/release-files/<version>/
#   scripts/release.sh <notes.md> --publish  … and create the GitHub release
#
# The version is the one in src-tauri/brands/sokki/tauri.conf.json; bump it
# first. Build from the commit you want to ship (public main).
#
# Files, all uploaded to the release:
#   Sokki-<v>-<arch>.zip         install.sh downloads this (arch: arm64 for
#                                Apple silicon, x86_64 for Intel Macs)
#   Sokki-<arch>.zip             the same zip under a fixed name, for the
#                                Download buttons
#                                (releases/latest/download/Sokki-arm64.zip)
#   Sokki-<v>-<arch>.app.tar.gz  the app, for the updater
#   latest.json                  the update feed: version, notes, and per
#                                platform (darwin-aarch64, darwin-x86_64) the
#                                tar.gz URL and its signature
#
# The updater only installs packages signed with the key whose public half is
# in brands/sokki/tauri.conf.json. Its private half is ~/.config/sokki/updater.key
# (or $SOKKI_UPDATER_KEY). Without it no release can update the installed apps,
# so keep a backup.
#
# The app is signed with Robin's "Developer ID Application" certificate and
# notarised by Apple, so a zip downloaded in a browser opens with the normal
# "downloaded from the internet" prompt. Notarisation logs in with the App Store
# Connect API key named in ~/.config/sokki/notary.env (NOTARY_KEY_ID, the .p8
# file NOTARY_KEY, and NOTARY_ISSUER for a team key; leave it out for an
# individual key), or else with the keychain profile "sokki-notary"
# ($SOKKI_NOTARY_PROFILE) made by `xcrun notarytool store-credentials`.
# Every Mach-O in the bundle needs that signature, the hardened runtime and a
# secure timestamp; the Swift code is a static lib inside the main binary, and
# the two helper binaries, resources/llm/llama-server and resources/bin/sokki
# (the command line), are signed below before Tauri seals the bundle.
set -euo pipefail

NOTES="${1:?usage: scripts/release.sh <notes.md> [--publish]}"
PUBLISH="${2:-}"
REPO="$(cd "$(dirname "$0")/.." && pwd)"
CONF="$REPO/src-tauri/brands/sokki/tauri.conf.json"
VERSION="$(jq -r .version "$CONF")"
TAG="v$VERSION"
GH_REPO="feynnon/sokki"
KEY="${SOKKI_UPDATER_KEY:-$HOME/.config/sokki/updater.key}"
OUT="$REPO/src-tauri/target/release-files/$VERSION"
BUNDLE_DIR="$REPO/src-tauri/target/release/bundle/macos"
# Notarising and stapling work on the bundle after the build slot is freed,
# so a release never builds in a shared folder (scripts/target-dir.sh).
export CARGO_TARGET_DIR="$REPO/src-tauri/target"

[[ -f "$NOTES" ]] || { echo "no notes file: $NOTES" >&2; exit 1; }
[[ -f "$KEY" ]] || { echo "no updater key at $KEY" >&2; exit 1; }
if gh release view "$TAG" -R "$GH_REPO" >/dev/null 2>&1; then
  echo "$TAG is already released; bump the version in $CONF" >&2; exit 1
fi
[[ -z "$(git -C "$REPO" status --porcelain --untracked-files=no)" ]] \
  || echo "WARNING: uncommitted changes go into this build."
echo "Building Sokki $VERSION from $(git -C "$REPO" rev-parse --short HEAD)."

export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
export CMAKE_POLICY_VERSION_MINIMUM=3.5
export SOKKI_COUNTER_URL="${SOKKI_COUNTER_URL:-$(tr -d '[:space:]' < "$REPO/counter/url.txt")}"
export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY")"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
# macOS keeps granted permissions across updates only while the certificate
# stays the same. Builds up to 0.2.x used the self-made "Sokki Dev"; the first
# Developer ID build asks every user once more for its permissions.
IDENTITY="${SOKKI_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning 2>/dev/null \
  | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -1)}"
[[ -n "$IDENTITY" ]] || { echo "no \"Developer ID Application\" certificate in the keychain" >&2; exit 1; }
NOTARY_ENV="${SOKKI_NOTARY_ENV:-$HOME/.config/sokki/notary.env}"
if [[ -f "$NOTARY_ENV" ]]; then
  source "$NOTARY_ENV"
  NOTARY_AUTH=(--key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID")
  [[ -n "${NOTARY_ISSUER:-}" ]] && NOTARY_AUTH+=(--issuer "$NOTARY_ISSUER")
else
  NOTARY_AUTH=(--keychain-profile "${SOKKI_NOTARY_PROFILE:-sokki-notary}")
fi
xcrun notarytool history "${NOTARY_AUTH[@]}" >/dev/null \
  || { echo "notarytool cannot log in (${NOTARY_AUTH[*]})" >&2; exit 1; }
export APPLE_SIGNING_IDENTITY="$IDENTITY"
echo "Signing with \"$IDENTITY\"."
sign() { codesign --force --options runtime --timestamp --sign "$IDENTITY" "$@"; }

# The tag also starts the Linux release, which builds with --locked.
"$REPO/scripts/check-cargo-locks.sh"

# Intel Macs get their own build (no built-in language model: summaries and
# cleanup only through the person's Claude Code or Codex;
# docs/research/intel-mac-2026-12.md), cross-compiled here.
rustup target list --installed 2>/dev/null | grep -qx x86_64-apple-darwin \
  || rustup target add x86_64-apple-darwin

source "$REPO/scripts/build-lock.sh"
rm -rf "$OUT" && mkdir -p "$OUT"

# Builds, signs, notarises and packs one architecture.
#   build_arch <arch: arm64|x86_64> [cargo target]
# Without a target it builds for this Mac (arm64), in the usual folders, so
# the arm64 build reuses what earlier releases compiled.
# Leaves $OUT/Sokki-<v>-<arch>.zip, Sokki-<arch>.zip, the updater's
# Sokki-<v>-<arch>.app.tar.gz and its signature in SIG_<arch>.
build_arch() {
  local arch="$1" target="${2:-}"
  local bundle_dir="$BUNDLE_DIR" target_args=()
  if [[ -n "$target" ]]; then
    bundle_dir="$REPO/src-tauri/target/$target/release/bundle/macos"
    target_args=(--target "$target")
  fi
  BUILD_SLOT_PRIORITY=release build_lock_acquire  # a release goes first in the queue
  # The built-in language model (arm64 only; the Intel build removes it).
  TARGET="$target" "$REPO/scripts/build-llama-server.sh"
  local llama="$REPO/src-tauri/resources/llm/llama-server"
  [[ -f "$llama" ]] && sign "$llama"  # Tauri signs only the main binary
  # The `sokki` command line, linked by install.sh.
  TARGET="$target" "$REPO/scripts/build-sokki-cli.sh"
  sign "$REPO/src-tauri/resources/bin/sokki"
  [[ -d "$REPO/node_modules" ]] || (cd "$REPO" && bun install --frozen-lockfile)
  (cd "$REPO" && bun run tauri build --bundles app ${target_args[@]+"${target_args[@]}"} \
    --config "src-tauri/brands/sokki/tauri.conf.json")
  build_lock_release

  local app="$bundle_dir/Sokki.app"
  local zip="Sokki-$VERSION-$arch.zip" tgz="Sokki-$VERSION-$arch.app.tar.gz"
  file -b "$app/Contents/MacOS/sokki" | grep -q "$([[ $arch == arm64 ]] && echo arm64 || echo x86_64)" \
    || { echo "$app is not a $arch build" >&2; exit 1; }

  # Check every signature before Apple does: notarisation takes minutes.
  codesign --verify --deep --strict "$app"
  while IFS= read -r -d '' f; do
    file -b "$f" | grep -q Mach-O || continue
    info="$(codesign -dvv "$f" 2>&1)"
    grep -qF "Authority=$IDENTITY" <<<"$info" && grep -q "flags=.*runtime" <<<"$info" \
      && grep -q "^Timestamp=" <<<"$info" \
      || { echo "not Developer ID + hardened runtime + timestamp: ${f#$app/}" >&2; exit 1; }
  done < <(find "$app/Contents" -type f -print0)

  echo "Notarising the $arch build (usually a few minutes)…"
  ditto -c -k --keepParent "$app" "$OUT/notarize.zip"
  xcrun notarytool submit "$OUT/notarize.zip" "${NOTARY_AUTH[@]}" \
    --wait --output-format json > "$OUT/notary.json"
  rm "$OUT/notarize.zip"
  if [[ "$(jq -r .status "$OUT/notary.json")" != Accepted ]]; then
    xcrun notarytool log "$(jq -r .id "$OUT/notary.json")" "${NOTARY_AUTH[@]}" "$OUT/notary-log.json" || true
    echo "Apple did not accept the $arch build: $OUT/notary.json, $OUT/notary-log.json" >&2; exit 1
  fi
  rm "$OUT/notary.json"
  xcrun stapler staple "$app"
  xcrun stapler validate "$app"
  # Read spctl's whole answer first: under pipefail, `spctl | grep -q` fails
  # when grep stops early and spctl dies of SIGPIPE (0.2.164 failed so).
  local gk; gk=$(spctl --assess --type execute -vv "$app" 2>&1 || true)
  [[ "$gk" == *"source=Notarized Developer ID"* ]] \
    || { echo "Gatekeeper does not see a notarised app" >&2; echo "$gk" >&2; exit 1; }

  # Tauri packed the updater archive before stapling; pack and sign it again.
  ditto -c -k --keepParent "$app" "$OUT/$zip"
  cp "$OUT/$zip" "$OUT/Sokki-$arch.zip"  # fixed name for the Download buttons
  COPYFILE_DISABLE=1 tar -czf "$OUT/$tgz" -C "$bundle_dir" Sokki.app
  (cd "$REPO" && bun run tauri signer sign "$OUT/$tgz" >/dev/null)
  printf -v "SIG_$arch" '%s' "$(cat "$OUT/$tgz.sig")"
  rm "$OUT/$tgz.sig"
}

build_arch x86_64 x86_64-apple-darwin
# arm64 last, so the bundle's resources end as Apple silicon has them.
build_arch arm64
ZIP="Sokki-$VERSION-arm64.zip"
URL="https://github.com/$GH_REPO/releases/download/$TAG"
jq -n \
  --arg version "$VERSION" \
  --arg notes "$(cat "$NOTES")" \
  --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg sig "$SIG_arm64" --arg url "$URL/Sokki-$VERSION-arm64.app.tar.gz" \
  --arg sig_x86 "$SIG_x86_64" --arg url_x86 "$URL/Sokki-$VERSION-x86_64.app.tar.gz" \
  '{version: $version, notes: $notes, pub_date: $date,
    platforms: {"darwin-aarch64": {signature: $sig, url: $url},
                "darwin-x86_64": {signature: $sig_x86, url: $url_x86}}}' > "$OUT/latest.json"
echo "Release files in $OUT:"
ls -lh "$OUT"

if [[ "$PUBLISH" == "--publish" ]]; then
  gh release create "$TAG" -R "$GH_REPO" --title "Sokki $VERSION" --notes-file "$NOTES" \
    "$OUT"/Sokki-*.zip "$OUT"/Sokki-*.app.tar.gz "$OUT/latest.json"
  echo "Published https://github.com/$GH_REPO/releases/tag/$TAG"

  # The Homebrew tap (`brew install feynnon/sokki/sokki`): point its cask at
  # this release. Skipped without the tap's clone ($SOKKI_TAP) or a gh login.
  TAP="${SOKKI_TAP:-$HOME/PycharmProjects/homebrew-sokki}"
  CASK="$TAP/Casks/sokki.rb"
  if [[ -f "$CASK" ]] && gh auth status >/dev/null 2>&1; then
    # The whole cask, written fresh: one zip and sha256 per architecture.
    SHA="$(shasum -a 256 "$OUT/$ZIP" | cut -d' ' -f1)"
    SHA_X86="$(shasum -a 256 "$OUT/Sokki-$VERSION-x86_64.zip" | cut -d' ' -f1)"
    write_cask() {
      cat <<CASK
cask "sokki" do
  arch arm: "arm64", intel: "x86_64"

  version "$VERSION"
  sha256 arm:   "$SHA",
         intel: "$SHA_X86"

  url "https://github.com/feynnon/sokki/releases/download/v#{version}/Sokki-#{version}-#{arch}.zip"
  name "Sokki"
  desc "Local dictation and meeting notes"
  homepage "https://sokki.org/"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: :sonoma

  app "Sokki.app"

  zap trash: [
    "~/Library/Application Support/org.sokki.app",
    "~/Library/Caches/org.sokki.app",
    "~/Library/Logs/org.sokki.app",
    "~/Library/Preferences/org.sokki.app.plist",
    "~/Library/Saved Application State/org.sokki.app.savedState",
    "~/Library/WebKit/org.sokki.app",
  ]
end
CASK
    }
    git -C "$TAP" pull -q --ff-only \
      && write_cask > "$CASK" \
      && git -C "$TAP" -c user.name="Robin Dehde" \
           -c user.email=18052826+feynnon@users.noreply.github.com \
           commit -q -m "Sokki $VERSION" Casks/sokki.rb \
      && git -C "$TAP" push -q \
      && echo "Homebrew cask now at $VERSION." \
      || echo "WARNING: the Homebrew cask is not updated; bump $CASK by hand."
  fi
fi
