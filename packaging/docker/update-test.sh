#!/bin/bash
# Install and update as a user would, in the Arch container (no desktop, no
# Omarchy): what install.sh and `sokki update` do with pacman.
#
#   1. install.sh's path: the newest release's PKGBUILD, built and installed
#      with makepkg by a normal user (sudo for pacman).
#   2. This branch's binary, packaged as an old version (0.0.1), replaces it
#      and runs as the service, with a fast clock.
#   3. The service finds the newer release and offers it ("is out").
#   4. `sokki update` installs the newest release again.
#   5. The running service sees its binary replaced and restarts (exit 75,
#      which systemd's Restart=on-failure turns into a start of the new one).
#
#   docker run --rm -v <repo>:/src -v sokki-ci-cargo:/cargo -v sokki-ci-target:/target \
#     -w /src sokki-build:arch bash packaging/docker/update-test.sh <sokki built with SOKKI_VERSION=0.0.1>
set -euo pipefail

NEW=${1:?the sokki binary from this branch, built with SOKKI_VERSION=0.0.1}
SRC=$(cd "$(dirname "$0")/../.." && pwd)
ARCH=$(uname -m)
fails=0
step() { printf '\n== %s\n' "$*"; }
ok() { echo "  ok    $*"; }
bad() { echo "  FAIL  $*"; fails=$((fails + 1)); }

step "A user with sudo (the container only)"
# Docker blocks Landlock, so pacman's download sandbox can't start; the
# Dockerfile passes --disable-sandbox, makepkg's pacman calls need the config.
grep -q '^DisableSandbox' /etc/pacman.conf || sed -i 's/^\[options\]$/[options]\nDisableSandbox/' /etc/pacman.conf
pacman -Sy --noconfirm --needed sudo jq >/dev/null
id tester &>/dev/null || useradd -m tester
echo 'tester ALL=(ALL) NOPASSWD: ALL' >/etc/sudoers.d/tester
export XDG_RUNTIME_DIR=/tmp/xdg-tester
mkdir -p "$XDG_RUNTIME_DIR" && chown tester "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
as() { sudo -u tester -H env XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" PATH=/usr/bin:/bin "$@"; }
pacman -R --noconfirm sokki-bin &>/dev/null || true

step "1. install.sh: the newest release with Linux files, built with makepkg"
as bash -c "cd ~ && SOKKI_INSTALL_FUNCTIONS_ONLY=1 && source '$SRC/packaging/omarchy/install.sh' && build_from_release" 2>&1 | tail -4
latest=$(curl -fsSL "https://api.github.com/repos/feynnon/sokki/releases?per_page=10" |
  jq -r --arg arch "$ARCH" '[.[] | select(.draft == false and .prerelease == false) | (.tag_name | ltrimstr("v")) as $v
    | select([.assets[].name] | index("PKGBUILD") and index("sokki-\($v)-linux-\($arch).tar.gz")) | $v] | first')
installed=$(pacman -Q sokki-bin 2>/dev/null | awk '{print $2}')
if [[ $installed == "$latest-"* ]]; then ok "sokki-bin $installed (newest with Linux files: $latest)"; else bad "installed '$installed', expected $latest"; fi
[[ -x /usr/bin/sokki && -f /usr/lib/systemd/user/sokki.service && -f /usr/share/sokki/omarchy-plugin/manifest.json ]] &&
  ok "binary, user unit and shell plugin in place" || bad "package files missing"

step "2. This branch as sokki-bin 0.0.1"
build=$(mktemp -d)
dir="$build/sokki-0.0.1-linux-$ARCH"
mkdir -p "$dir/omarchy"
install -m755 "$NEW" "$dir/sokki"
cp "$SRC/LICENSE" "$dir/"
cp -R "$SRC/packaging/omarchy/bin" "$SRC/packaging/omarchy/plugin" "$SRC/packaging/omarchy/systemd" "$SRC/packaging/omarchy/share" "$dir/omarchy/"
cp "$SRC/website/favicon.svg" "$dir/omarchy/share/sokki.svg"
tar -C "$build" -czf "$build/sokki-0.0.1-linux-$ARCH.tar.gz" "sokki-0.0.1-linux-$ARCH"
sed -e 's/^pkgver=.*/pkgver=0.0.1/' \
    -e "s|^source_$ARCH=.*|source_$ARCH=(\"sokki-0.0.1-linux-$ARCH.tar.gz\")|" \
    -e "s/^sha256sums_$ARCH=.*/sha256sums_$ARCH=('SKIP')/" \
    "$SRC/packaging/omarchy/sokki-bin/PKGBUILD" >"$build/PKGBUILD"
cp "$SRC/packaging/omarchy/sokki-bin/sokki-bin.install" "$build/"
chown -R tester "$build"
as bash -c "cd '$build' && makepkg -fi --noconfirm" 2>&1 | tail -2
v=$(as sokki version)
[[ $v == "sokki 0.0.1" ]] && ok "$v installed" || bad "sokki version says '$v'"
for f in /usr/share/applications/sokki.desktop /usr/share/icons/hicolor/scalable/apps/sokki.svg /usr/bin/omarchy-remove-ai-sokki; do
  [[ -f $f ]] && ok "packaged: $f" || bad "not packaged: $f"
done
if pacman -S --noconfirm --needed desktop-file-utils >/dev/null 2>&1; then
  out=$(desktop-file-validate /usr/share/applications/sokki.desktop 2>&1) && ok "desktop entry valid" || bad "desktop entry: $out"
fi

step "3. The service offers the newer release"
as bash -c "mkdir -p ~/.config/sokki && printf '[meetings]\ndetect_calls = false\nsummary = false\n' > ~/.config/sokki/sokki.toml"
as bash -c 'rm -f ~/.local/share/sokki/update-offered'
# The speech models only need the right size for the service to be idle:
# sparse files, nothing downloaded.
as /usr/bin/sokki models list | while read -r path size; do
  as bash -c "f=~/.local/share/sokki/models/$path; mkdir -p \"\$(dirname \"\$f\")\"; truncate -s $size \"\$f\""
done
as env SOKKI_CLOCK_SECS=2 SOKKI_UPDATE_FIRST_SECS=1 RUST_LOG=info /usr/bin/sokki daemon >/tmp/daemon.log 2>&1 &
DAEMON=$!
for _ in $(seq 60); do grep -q "is out" /tmp/daemon.log && break; sleep 1; done
grep -q "Sokki $latest is out (this is 0.0.1)" /tmp/daemon.log && ok "$(grep -m1 'is out' /tmp/daemon.log | sed 's/^.*\] //')" ||
  { bad "no update offered"; tail -20 /tmp/daemon.log; }
[[ $(as bash -c 'cat ~/.local/share/sokki/update-offered') == "$latest" ]] &&
  ok "offered once, remembered ($latest)" || bad "update-offered not written"

step "4. sokki update"
as /usr/bin/sokki update 2>&1 | tail -3
installed=$(pacman -Q sokki-bin | awk '{print $2}')
[[ $installed == "$latest-"* ]] && ok "sokki-bin $installed again" || bad "after update: $installed"

step "4b. omarchy update's hook: Sokki is current, nothing to do"
out=$(as /usr/bin/sokki update --with-omarchy 2>&1)
grep -q "Sokki is up to date" <<<"$out" && ok "$(tail -1 <<<"$out")" || bad "hook said: $out"

step "5. The running service restarts onto the new binary"
code=0
for _ in $(seq 30); do kill -0 "$DAEMON" 2>/dev/null || break; sleep 1; done
if kill -0 "$DAEMON" 2>/dev/null; then
  bad "the service still runs the old binary"; kill "$DAEMON"; tail -20 /tmp/daemon.log
else
  wait "$DAEMON" || code=$?
  [[ $code == 75 ]] && ok "exited $code: $(grep -m1 'restarting' /tmp/daemon.log | sed 's/^.*\] //')" ||
    { bad "exit code $code"; tail -20 /tmp/daemon.log; }
fi

step "6. omarchy update's hook asks for no second password"
# Like omarchy update: sudo with a password, given once at the start, then
# the hook in the same terminal with nobody at the keyboard. makepkg -si
# (sudo -k) asked again here and the update failed (VM, 12 Dec 2026).
pacman -U --noconfirm "$build"/sokki-bin-0.0.1-*.pkg.tar.* >/dev/null 2>&1
echo 'tester ALL=(ALL) ALL' >/etc/sudoers.d/tester
echo 'tester:made-up-test-password' | chpasswd
out=$(as script -qefc "printf '%s\n' made-up-test-password | sudo -S -p '' true && /usr/bin/sokki update --with-omarchy </dev/null" /dev/null 2>&1)
installed=$(pacman -Q sokki-bin | awk '{print $2}')
if [[ $installed == "$latest-"* ]] && ! grep -q "could not update" <<<"$out"; then
  ok "0.0.1 -> $installed with the password given once"
else
  bad "after the hook: $installed"; tail -5 <<<"$out"
fi
# All dependencies are there, so no `makepkg -d` and no warning in the update.
grep -q "Skipping dependency checks" <<<"$out" && bad "makepkg warned: Skipping dependency checks" ||
  ok "no makepkg warning in the update's output"
echo 'tester ALL=(ALL) NOPASSWD: ALL' >/etc/sudoers.d/tester

printf '\n%s\n' "$( ((fails)) && echo "$fails FAILED" || echo "all passed")"
exit $((fails > 0))
