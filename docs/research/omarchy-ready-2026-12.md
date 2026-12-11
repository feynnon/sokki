# Sokki on Omarchy: what's missing for real users (2026-12-11)

**Task (Robin, 11 Dec 2026, via the release manager):** "Start mal einen Agent
um Sokki für Omarchy Linux fertig zu machen, bitte!" Ready means a user
installs it the Omarchy way, sets it up, dictates, records a meeting, gets
notes, and gets updates, all tested end to end. This note is the gap list the
work starts from; the work itself is logged at the end.

## Where Omarchy is today

- Current stable: **Omarchy 4.6.1** (10 Dec 2026); 4.5.0 on 5 Nov, 4.6.0 on
  5 Dec [1]. Releases every 4–12 weeks, each with hundreds of merged PRs.
- Updates run through `omarchy update` (menu Update > Omarchy). It also
  updates every foreign package from the AUR (`omarchy-update-aur-pkgs`:
  `yay -Sua`) [2]. A pacman guard blocks only direct `pacman -Syu`;
  `pacman -S <pkg>` and `pacman -U` (makepkg) still work [3].
- Dictation: `omarchy dictation start|stop|toggle` calls
  `omarchy-dictation-<backend>`; the backend name sits in
  `~/.config/omarchy/defaults/dictation` [4]. Superwhisper is the default
  since 4.5 (cloud first), Voxtype and, since 4.6, Hex are the local
  alternatives [5][6]. Alt + Space toggles, holding Right Alt is push to talk.
- 4.6 runs local models itself (`omarchy models`, podman containers, made
  for coding agents) [6]. Sokki uses Ollama instead.

## What works (checked 11 Dec 2026)

| Piece | State | Source |
|---|---|---|
| Linux host `crates/sokki`: service, CLI, call detection, recording, speakers, notes, summaries (Ollama), dictation | built, Arch container e2e (`packaging/docker/e2e.sh`), VM tests 19 Nov | ARCHITECTURE.md, MEETINGS.md |
| Release tarballs x86_64 + aarch64, `PKGBUILD`, `sokki-bin.install` on every GitHub release | yes, `linux-release.yml` green for 0.2.147–0.2.152 | `gh run list -R feynnon/sokki` |
| Shell plugin `sokki.meetings` | passes Omarchy 4.6.1's `omarchy-plugin-validate` | run 11 Dec |
| Dictation adapter `omarchy-dictation-sokki` | same contract as 4.6.1's Hex adapter | compared 11 Dec |
| Installer `packaging/omarchy/install.sh` | reachable at `raw.githubusercontent.com/feynnon/sokki/main/packaging/omarchy/install.sh` | HTTP 200 |

## Gaps, ranked

1. **The install link is dead.** `install.sh`, the README and the package
   say `curl -fsSL https://sokki.org/omarchy | bash`; sokki.org/omarchy is a
   404. Nobody can install from what we tell them.
2. **No updates.** `sokki-bin` is in no repository and not in the AUR (AUR
   RPC: 0 results). install.sh therefore builds it from the GitHub release
   with makepkg, and nothing ever updates it: `omarchy update` skips foreign
   packages that aren't in the AUR. The Mac and Windows update themselves.
3. **After an update the old service keeps running** until the user runs
   `systemctl --user restart sokki` (the package only prints that).
4. **Never tested on current Omarchy.** The VM runs a 4.x edge build from
   19 Nov; 4.5 and 4.6 changed notifications, the menu, dictation (Hex,
   Superwhisper default), keys (Super + M, Right Alt) and the shell's Qt.
   x86_64 has never run on a real Omarchy desktop (the VM is aarch64).
5. **Install race after each release.** install.sh takes
   `releases/latest/download/PKGBUILD`; the Linux files land ~8 min after the
   release is created, so an install in that window fails (Windows had the
   same, fixed with sokki.org/download/windows).
6. **`sokki version` says 0.3.0** (the crate's version), not the release
   (0.2.152). Support and bug reports get the wrong number.
7. **No tester hand-over**: nothing tells a tester what to install, what to
   try and how to send a report.
8. **The website doesn't mention Linux.** Needs Robin's OK; built as a
   hidden preview (sokki.org/linux-preview/) the way Windows did.
9. **Rough edges from the 19–20 Nov VM runs** (board card "linux"): an
   empty note is saved when someone says yes and nobody speaks; the "Record?"
   notification stays after it was answered with a key; every `sokki`
   command prints an onnxruntime CPU warning in the VM; "Me will …" in
   summaries reads wrong.
10. **Mac features not on Linux yet** (each in KNOWN_ISSUES.md): calendar
   (H15), meeting.deleted / own notes / dictation history ids (H2, H3), the
   coach's pages (CO2), the summary pass for placeholder merges (P24), lid
   close ends a recording (X9). Also Mac-only: dictation cleanup (Müsli),
   autocorrect, History window, mail/Slack sending. None blocks "install,
   dictate, record, notes, update".

## Plan

- 1, 5: install.sh picks the newest release that has the Linux files;
  testers use the raw GitHub link until sokki.org/omarchy is published.
- 2, 3: (a) publish `sokki-bin` to the AUR from the release, so
  `omarchy update` updates Sokki like every other AUR package (needs an AUR
  account, Robin's); (b) until then, and for installs outside the AUR, the
  service checks the GitHub release once a day and offers the update in a
  notification; (c) the service restarts itself onto a new binary when idle.
- 4: full run on Omarchy 4.6.1 in the VM (install from the release, setup,
  dictation, a call, the note, an update), x86_64 in the Arch container.
- 6: the release build stamps the tag's version into the binary.
- 9: fix each in the VM run.
- 7, 8: tester note; `scripts/linux/site.py preview|check|publish`.

## Results (11 Dec 2026, evening)

Built and tested on branch `claude-r/omarchy-ready`; the open points are
`KNOWN_ISSUES.md` OM1-OM12.

| Gap | State | Tested how |
|---|---|---|
| 1 install link | sokki.org/omarchy route in the Worker (live with its next deploy) | Worker tests (46 pass) |
| 2 updates | daily check + notification + `sokki update` (makepkg from the release); AUR job in `linux-release.yml`, off until the secret `AUR_SSH_KEY` exists | container: `update-test.sh` all pass; VM: notification, click, floating terminal, download, sha256, package built, stops at the password prompt (no sudo in the guest) |
| 3 old service after an update | restarts onto the new binary once idle (exit 75) | container: step 5 |
| 5 install race | install.sh takes the newest release with Linux files | container: step 1 (0.2.152) |
| 6 version | `SOKKI_VERSION` from the tag | container: `sokki version` = 0.0.1 for the test build |
| 9 empty recording | no note, folder removed, "No speech, nothing saved" | VM: 13 s of silence |
| 9 question card stays | the service's card and the plugin's card both go when answered | VM: Super+Ctrl+M, Enter; the plugin card stayed before the fix |
| 7 tester note | `docs/omarchy.md` | – |
| 8 website | hidden preview `website/linux-preview` on its own branch, `scripts/linux/site.py` | headless shots, Linux and Mac |
| 4 Omarchy 4.6 | not yet: the VM runs 4.0 and needs its sudo password to update | – |

VM run (aarch64, 4 GB, summaries off because the 9B model needs 12 GB):

- A fake Meet call: detected as "Google Meet", asked, recorded, note in
  12.5 s (echo cancellation 0.5 s, speakers 9.6 s, transcription 2.3 s),
  three speakers (two from saved voices, "Me").
- Dictation with Alt+Space into a terminal: 7.9 s of audio, typed as said.
- Found: "Omarchy" still heard as "Omati" once despite the glossary (OM10); dictation punctuation without
  cleanup (OM11); on 4.0 a changed plugin needs a shell restart, 4.6.1
  reloads it (OM12); a recording where only the mic speaks names nobody
  "Me" (by design: `pick_user` needs speech from the other side).

## Sources

1. Omarchy releases: https://github.com/basecamp/omarchy/releases
2. `bin/omarchy-update-aur-pkgs`, Omarchy v4.6.1: https://github.com/basecamp/omarchy/blob/v4.6.1/bin/omarchy-update-aur-pkgs
3. `bin/omarchy-update-pacman-guard`, v4.6.1: https://github.com/basecamp/omarchy/blob/v4.6.1/bin/omarchy-update-pacman-guard
4. `bin/omarchy-dictation`, `bin/omarchy-dictation-use`, v4.6.1: https://github.com/basecamp/omarchy/tree/v4.6.1/bin
5. Omarchy 4.5 notes: https://omarchy.org/news/2026/11/omarchy-4-5/
6. Omarchy 4.6 notes: https://omarchy.org/news/2026/12/omarchy-4-6/
7. AUR RPC, `sokki-bin`: https://aur.archlinux.org/rpc/v5/info?arg[]=sokki-bin
