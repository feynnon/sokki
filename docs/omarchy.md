# Sokki on Omarchy (Linux)

Status (12 Dec 2026): branch `claude-r/omarchy-ready`. The gap list and
what was done about it: `docs/research/omarchy-ready-2026-12.md`. Packaging
details: `packaging/omarchy/README.md`; the host: `crates/sokki`
(ARCHITECTURE.md).

## What a user gets

| | Omarchy today |
|---|---|
| Install | `curl -fsSL https://sokki.org/omarchy \| bash` (until published: the same file from `raw.githubusercontent.com/feynnon/sokki/main/packaging/omarchy/install.sh`). Installs `sokki-bin` (repository, else AUR, else the newest GitHub release's PKGBUILD with makepkg), sets it up for the user, asks whether Sokki should be the dictation engine, installs Ollama for summaries, downloads the models |
| Meetings | asks when a call app takes the microphone (bar panel, or a notification), records the mic and everything the computer plays, writes the note to `~/Documents/Sokki` with speakers, summary, decisions and tasks; nothing said: no note |
| Dictation | Omarchy's Alt + Space (toggle) and holding Right Alt, when Sokki is the dictation engine; types with `wtype` |
| Bar | the shell plugin `sokki.meetings`: record prompt, a red dot with the time, progress, recent notes, naming speakers |
| Omarchy menu | Trigger > Capture: Record Meeting, Stop, Meeting Notes; Setup > Defaults > Dictation > Sokki; Setup > Config > Sokki (opens `sokki.toml`, then reloads); Install / Remove > AI > Desktop > Sokki, like Omarchy's own desktop apps |
| Launcher | "Sokki" with its icon: opens the meetings panel |
| Notifications | sent as "Sokki" with its icon, so Do Not Disturb holds them back and the history keeps them (unnamed, Omarchy files a card as its own confirmation, which breaks through and is dropped when silenced) |
| Settings | `~/.config/sokki/sokki.toml` (Setup > Config > Sokki opens it and reloads) |
| Updates | `omarchy update` updates Sokki as well (Omarchy's post-update hook runs `sokki update --with-omarchy`). The service also checks GitHub once a day and offers a new release in a notification; "Update" runs `sokki update` in Omarchy's floating terminal. The service restarts onto the new binary once idle. From a package repository (Omarchy's, once Sokki is in it) pacman alone updates it; from the AUR, `omarchy update`'s AUR step |
| Not on Omarchy | autocorrect, dictation cleanup (Müsli), the calendar (H15), the coach's pages (CO2), own notes and dictation history (H2, H3), mail and Slack sending, a settings window |

## Release

Every tag builds `crates/sokki` for x86_64 and aarch64 on Arch
(`.github/workflows/linux-release.yml`, the public repo, free runners) and
attaches the tarballs, `PKGBUILD` and `sokki-bin.install`. The binary
carries the tag's version (`SOKKI_VERSION`). The Linux files reach a release
about 8 minutes after it is made; installer and update take the newest
release that has them.

## How to test

1. **Arch container, no desktop (every change):** `packaging/docker`:
   `cargo test` of `crates/sokki`, `e2e.sh` (a fake Zoom call, the note), and
   the package itself: install from the release's PKGBUILD as a normal user
   with makepkg, `sokki update` from an older version
   (`packaging/docker/update-test.sh`).
2. **Omarchy VM (each milestone):** `packaging/omarchy/vm-test` (README):
   the shell plugin, a call in Chromium, dictation, the note, the update
   notification, `omarchy update`. aarch64 only; start it only for a test
   and stop it after. On Omarchy 4.6 the VM shows no picture (KNOWN_ISSUES
   OM7): check through D-Bus and the shell's state files (the README says
   how).

## For testers

What to send someone who tries it:

> **Sokki for Omarchy (beta).** Local meeting notes and dictation for
> Omarchy 4 (x86_64 or ARM).
>
> 1. In a terminal: `curl -fsSL https://sokki.org/omarchy | bash`
>    It asks for your password (the package) and whether Sokki should take
>    Alt + Space for dictation. The models download once (~1.5 GB; the
>    summary model through Ollama another ~6 GB).
> 2. Join a call in the browser (Meet, Zoom, Teams, Jitsi): Sokki asks
>    whether to record (the bar, or a notification). After the call the
>    note lands in `~/Documents/Sokki` and a notification opens it.
> 3. Dictate: Alt + Space, talk, Alt + Space; or hold Right Alt.
> 4. `Super + Ctrl + M` shows recent notes; `sokki doctor` checks the setup.
> 5. Updates come with `omarchy update`, or from the notification that
>    says a new version is out.
>
> What breaks, and what you'd want: hello@sokki.org, with the output of
> `sokki doctor` and `journalctl --user -u sokki -n 200`.
