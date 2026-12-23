# Sokki on Windows: build and test without a Windows PC

Status (11 Dec 2026): branch `claude-r/windows-port`. Stage 1 (dictation)
and stage 2 (meetings, Robin 10 Dec: "Meetings sollen auch rein in die
Windows app") are built; the whole runner test passed on 11 Dec (run
48746525855: setup, dictation, autocorrect in Notepad, Edge and Chrome,
meetings M1–M8, the Windows unit tests). Not checked on a runner: that a
call's sound lands in the note (KNOWN_ISSUES W21).
What is too slow on a machine gets switched off (see "Machine check").
Background, speed numbers and effort: `docs/research/windows-2026-12.md`,
`docs/research/windows-support-2026-12.md`, `docs/research/windows-meetings-2026-12.md`.

## What the Windows build has

| | Windows today |
|---|---|
| Dictation (shortcut, pill, paste) | inherited from Handy |
| Speech models (Parakeet, Whisper, Cohere Transcribe 2, …) | transcribe.cpp, CPU and Vulkan |
| File transcription (`--transcribe-file`) | yes |
| Meetings: recording | yes: the microphone, and what the PC plays through WASAPI loopback of the default output (`sokki_recorder::loopback`, `meeting/system_tap.rs`) |
| Call detection | yes: the microphone's consent store in the registry, the list behind the taskbar's microphone icon (`crates/meeting-detect/src/windows.rs`); Teams, Zoom, Webex, browsers … |
| Meeting processing (speakers, transcript, note, people, coach) | yes, the same engine as on the Mac |
| Summaries | the built-in model (llama.cpp's own Windows CPU build of `llama-server`, Gemma 4 E4B) or Claude Code (Sokki finds the native installer's `claude.exe`, winget and npm, installs it with Anthropic's PowerShell installer and signs in through its own login); or Codex (Sokki installs it with OpenAI's PowerShell installer, `codex.exe` in `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`, and signs in through `codex login`; ChatGPT Free is enough); GitHub Copilot CLI, OpenCode and Antigravity when installed (Sokki doesn't install them on Windows: OpenCode and Antigravity have no documented Windows install command, Copilot's `winget install GitHub.Copilot` asks to accept the source agreement); Copilot signs in through Sokki's Einrichten (`copilot login`) |
| Calendar, mailing the notes | classic Outlook on the PC (calendar, accounts, sending; one switch in settings or setup, `meeting-mail/src/outlook.rs`), and Google Calendar and Gmail when the build has Sokki's Google sign-in (the OAuth client is read at build time). Not the new Outlook: it has no object model, only Microsoft Graph (docs/research/windows-outlook-2026-12.md) |
| Notifications | Windows toasts, under the app id `org.sokki.app` that the installer gives its Start-menu shortcut |
| Keeping the PC awake while recording | power requests (`powercfg /requests` lists Sokki) |
| Recording shown | the recording pill, and the tray icon's tooltip "Sokki 🔴 m:ss" (Windows shows no text next to tray icons) |
| Sign-in secrets (Google) | Windows Credential Manager (`secrets.rs`), on the Mac the Keychain |
| Search, notes space | yes, with meetings |
| Workflows, the `sokki` command, MCP for AI apps | yes (10 Dec): the app ships `resources\bin\sokki.exe` and puts that folder on the user's `PATH` (`cli_path.rs`); the command reaches the app over an AF_UNIX socket in `%APPDATA%\org.sokki.app` (`uds_windows`); hooks run in Git for Windows' `sh.exe` (`cmd.exe /C` without Git); `sokki mcp connect` writes Claude Desktop's file and its MSIX copy. While a meeting records, a running hook is paused: every thread of its process tree is suspended (Windows has no SIGSTOP) |
| Speakers' names from the call app's window, the chat notice | no: read and written through macOS Accessibility (`meeting-chat`); their settings rows are hidden on Windows |
| Screen recording ("Meeting with screen") | yes (10 Dec): the main screen through GDI a few times a second, with the pointer, encoded once by Media Foundation's H.264 encoder; after the stop the render copies the picture and mixes the meeting's tracks into AAC, as on the Mac (`video/windows.rs`). Into the Videos folder's `Sokki`. Always the main screen: Windows has no system picker like macOS 14's, where the Mac asks for a window, app or display. When the meeting's audio is deleted, the video loses its sound, and a deleted meeting's videos go to the Recycle Bin, as on the Mac. No permission to ask for. Windows N editions and Windows Server lack Media Foundation: there the meeting records without the screen and says why |
| Autocorrect | yes (10 Dec): the same engine reads the focused field through UI Automation (`sokki-autocorrect/src/windows.rs`) and types the fix with `SendInput`; Sokki's own keys carry a marker the keyboard hook doesn't count. While a word is swapped, the hook holds the keys typed meanwhile and sends them on after it, as on the Mac (`sokki-keys/src/hold.rs`). Not in Word, Outlook, PowerPoint, Excel or OneNote (they fix typos themselves), terminals, code editors or password managers |
| "Keep what I write" (Developer mode) | yes (10 Dec), through UI Automation (`sokki-journal/src/windows.rs`); off by default on Windows, on by default on the Mac |
| Spelling check when fixing a word | yes: Windows' own spell checker (`ISpellChecker`, the system languages), where the Mac uses NSSpellChecker |
| Setup | "what for": dictation, meetings, autocorrect and workflows; texts say "PC" where the Mac's say "Mac" (`src/i18n/windows.ts`) |

`cfg(meetings)` (set in `src-tauri/build.rs` for macOS and Windows) gates
everything meeting-related in the app; what only a Mac has stays
`target_os = "macos"`. Swift bridges (calendar, system-audio tap) have Rust
versions or stubs elsewhere (`meeting/calendar.rs`, `meeting/system_tap.rs`).

## How to test

1. **On the Mac, headless (every change):** `tests/windows.spec.ts` opens
   the frontend with the fake app as Windows (`open(page, { os: "windows" })`
   in `tests/fake-app.ts`) and screenshots it to `test-results/windows/`.
   Catches UI that assumes macOS (Mac key glyphs, "Mac" in texts, features
   that don't exist there).
2. **Real Windows, in the cloud (each milestone):** a GitHub Actions
   `windows-latest` runner builds the app and the NSIS installer, makes a
   made-up recording with Windows' own speech synthesis, transcribes it with
   `sokki.exe --transcribe-file` (Parakeet Ultra) and checks the words,
   starts the app and photographs the screen, and installs the installer
   silently. Then `scripts/windows/e2e.ps1` uses it as a person would:
   setup in English and German Windows, a dictation pasted into Notepad
   and read back, `--list-models` in a console window, and checks focus,
   tray errors and the machine class. `scripts/windows/e2e-meetings.ps1`
   then tests meetings: a test meeting summarised by Claude Code (a
   stand-in, `scripts/fake-llm-cli`, where npm puts `claude.cmd`) and by the
   built-in model, `--start-meeting`/`--stop-meeting` with the call played
   through a virtual sound card (VB-CABLE, so loopback records real
   sound), call detection from a made-up Zoom entry in the consent store,
   keep-awake, a toast in the Action Center, the Credential Manager, the
   `sokki` command, MCP and a workflow in Git Bash (M6), and the
   meetings page. Workflow: `scripts/windows/windows-app.yml`, run by `scripts/windows/push-probe.sh` (ask the release manager first: Actions minutes) in the private
   repo `feynnon/sokki-windows-probe`: it pushes a history-free tree
   snapshot of the branch (other workflows removed) on its `windows-port`
   branch. Results (transcript, screenshot, log, installer) are the run's
   artifacts: `gh run download <id> -R feynnon/sokki-windows-probe`.
   - Cost: private-repo Windows minutes count double against the free
     quota, then $0.010 per minute (docs.github.com, actions runner
     pricing). A cold build takes ~50 min, a cached one less.
3. **Clicking through by hand:** a Windows 11 ARM VM (UTM) needs 64 GB of
   disk (100 GB free recommended); the Mac had 31 GB free on 10 Dec, so not
   now. A rented cloud Windows VM with Remote Desktop is the alternative,
   only when someone must click.
4. **Speed:** only on real x86 hardware (a used ESPRIMO P558, see the
   research note). The runner's numbers are for scaling only.

## Releasing the Windows installer

Since 0.2.153 the release installer is built in the public repo
feynnon/sokki: `.github/workflows/windows-release.yml` runs when the release
tag `v<version>` appears (finish-release.sh creates it with the GitHub
release) or when started by hand (`gh workflow run windows-release.yml -R
feynnon/sokki -f tag=v<version>`). Standard `windows-latest` runner, free in a
public repo; no push or pull-request trigger, so a fork's pull request never
sees the repository secrets `SOKKI_GOOGLE_CLIENT_ID/SECRET` (Sokki's Google
sign-in, KNOWN_ISSUES W13). It builds the installer with the release profile
and Sokki's brand config, installs it silently, transcribes a made-up
recording (Windows speech synthesis) and leaves the installer as the run's
artifact `installer`.

`scripts/windows/build-release.sh <version> [OUT]` (started by the release
chain when the release begins) waits for that tag's run, downloads the
installer, signs it for the updater on the Mac (`~/.config/sokki/updater.key`,
never on GitHub) and writes `windows-x86_64.json`; the chain then adds it to
the release and its `latest.json`. `--run <id>` takes a run started by hand.
Because the tag comes after the Mac build, the Windows installer reaches the
release about an hour after the Mac files; until then
`releases/latest/download/Sokki-x64-setup.exe` answers 404. The website's
Windows buttons go to `sokki.org/download/windows` instead
(`website-counter`): it links the newest release that has the installer.

The release run has no end-to-end test: that needs the made-up dictations of
the eval set `windows-probe`, which never go into the repo. Before a release
that changes Windows behaviour, run the whole test in the private probe repo
(`scripts/windows/push-probe.sh`, or `build-release.sh <version> --probe` to
also take its installer). It costs Actions minutes: ask the release manager
first.

Checked 10 Dec 2026 with a test version 0.2.999 in the probe repo (run
48585748143, 47 min): `Sokki_0.2.999_x64-setup.exe`, end-to-end PASSED, the
signature verifies against the updater key in `brands/sokki/tauri.conf.json`.
The installer has no Authenticode signature yet, so SmartScreen warns on
first start.

## Updates

Sokki on Windows updates itself like the Mac app (`src-tauri/src/auto_update.rs`,
CONFIG.md `update_checks_enabled`): it reads `windows-x86_64` from the feed,
downloads `Sokki-<version>-x64-setup.exe` in the background and checks its
signature. When nothing records or is processed and the window has been left
alone for 10 minutes, tauri-plugin-updater starts that installer with
`/S /R /UPDATE` (`plugins.updater.windows.installMode` "quiet" in
`brands/sokki/tauri.conf.json`: no window, and a per-user install needs no
admin) and Sokki quits; the installer replaces the files and starts Sokki
again (`.onInstSuccess` in `src-tauri/nsis/installer.nsi`). Sources:
tauri-plugin-updater 2.10.1 `src/updater.rs` (`install_inner` for Windows:
`ShellExecuteW`, then `std::process::exit(0)`) and `src/config.rs`
(`nsis_args`: quiet is `/S /R`, passive `/P /R`);
https://v2.tauri.app/plugin/updater/#installmode-on-windows ("quiet" works for per-user installs, Sokki's NSIS default `currentUser`). A portable copy
is updated by hand: the installer would install it into the normal folder.
So is a copy whose folder the person can't write to (installed for all
users in Program Files): the quiet installer can't ask for an admin.
Until 22 Dec 2026 (0.2.172 and older) Windows never updated itself
(feynnon/sokki#2): those copies need one update by hand.

Security: Sokki installs only a file whose minisign signature matches the
public key built into the app; the feed only says which signed file to
fetch, and its bytes are checked again (SHA-256) when read back from disk
before installing. No path, argument or command comes from the feed, and
release builds have no run-time override of the feed. Sokki starts the
installer only once its watchdog runs (below); if PowerShell can't start, the
update waits and Sokki keeps running. If the quiet installer
fails, a hidden PowerShell watchdog (a fixed script; Sokki's path and
arguments reach it as environment variables) starts Sokki again once the
installer has ended (it waits up to 3 minutes for it to start and 45 for
it to finish; a still-running installer is never killed and restarts Sokki
itself; after a working install it gives the installer's own restart 5
minutes, so Sokki isn't started twice; Sokki's workers, also `sokki.exe`,
don't count as Sokki running). A finished installer leaves `update-installed`
next to `sokki.exe` (so its own restart brings the window back as it was),
but only running the new version counts as success: Sokki back as the old
version (started by the watchdog, the installer or by hand) knows the
update failed, decided once no installer of Sokki runs any more and at
least 4 minutes after the quit: its window
stays behind (a start by hand shows it as usual), it shows
"Update didn't install", and it leaves that version alone for a day, across
restarts (`update-failed.json` in the app's data folder). An update
nobody asked for waits up to an hour while the `sokki` command or a task
hand-off runs (the installer ends every running `sokki.exe`), and for a
file transcription to finish; "Update now" doesn't wait. The plugin's
copies of earlier installers in `%TEMP%` older than an hour are removed at start. While any
of Sokki's installers runs, Sokki fetches and installs nothing and doesn't
offer "Update now", so two installers never run at once.

`scripts/windows/e2e-update.ps1` tests it on the runner (test builds only):
the build trusts a throwaway update key and plain http and asks a feed on
127.0.0.1. The feed first offers an installer changed by one byte with the
real installer's signature (Sokki must refuse it and keep running), then the
same installer as 99.0.0, and the test checks that Sokki downloads it,
quits, the files are replaced and Sokki comes back by itself. That build is
the old version again, so Sokki must also call the update failed and hold it.

## Machine check

Built (10 Dec 2026) for the speech model: `machine_profile`
(`src-tauri/src/machine_profile.rs`) reports chip, memory, threads and graphics
cards; `src/lib/models/machine.ts` classes the computer strong, standard or
light, and setup recommends Cohere Transcribe 2 on strong computers and
Parakeet elsewhere, with the other one as the second card. The rule and its
numbers: `docs/research/machine-model-choice-2026-12.md`.

Still planned: decide per machine, not per OS, what else runs locally: measure once at setup
(a few seconds of the speech model on a short clip, the computer's memory
and GPU), keep measuring in real use (llama-server's tokens/s, transcription
time per minute of audio), and switch off or suggest another route for what
would be too slow. Thresholds come from our measurements
(`docs/research/windows-support-2026-12.md`,
`docs/research/dictation-cancel-and-speed-2026-12.md`), not guesses.
