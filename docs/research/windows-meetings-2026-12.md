# Meetings on Windows (10 Dec 2026)

**Task (Robin, 10 Dec 2026):** "Meetings sollen auch rein in die Windows
app! Bau bis zur Feature parity und teste alles durch." Also asked in the
report: "Können wir in Windows auch Claude Code nutzen um summaries zu
machen?" Builds on `windows-2026-12.md`, `windows-support-2026-12.md`
(speed on office PCs) and `docs/windows.md` (what the build has, how it is
tested).

## What was built

- One cfg for everything meeting-related, `meetings` (macOS and Windows,
  `src-tauri/build.rs`); what only a Mac has stays `target_os = "macos"`.
- Windows versions of what the Mac does through Apple APIs:
  | Mac | Windows |
  |---|---|
  | Core Audio process tap | WASAPI loopback of the default output (`sokki_recorder::loopback`, earlier commit) |
  | Core Audio mic clients (call detection) | the microphone's consent store in HKCU (`meeting-detect/src/windows.rs`, earlier commit) |
  | UNUserNotificationCenter | WinRT toasts under the installer's app id `org.sokki.app` (`meeting/notify_windows.rs`) |
  | Keychain | Credential Manager (`secrets.rs`) |
  | IOPMAssertion | power requests, display and system (`meeting/keep_awake.rs`) |
  | memory pressure, phys_footprint | `GlobalMemoryStatusEx`, private bytes (`meeting/memguard.rs`) |
  | QoS classes, `taskpolicy` | thread background mode, process priority class (`meeting/priority.rs`) |
  | Trash | Recycle Bin (`SHFileOperationW`, `meeting/store.rs`) |
  | NSLocale clock format | `Control Panel\International` (`commands/meeting.rs`) |
  | NSSpellChecker | `ISpellCheckerFactory` (`meeting/fix_word.rs`) |
  | `llama-server` (Metal, built on the Mac) | llama.cpp's own Windows CPU build b12572, SHA-256 checked, bundled by the workflow |
  | `open` | the shell (`tauri_plugin_opener`) |
- Claude Code on Windows (`meeting-core/src/cli_llm.rs`,
  `sokki-engine/src/cli_install.rs`): found as `claude.exe` (Anthropic's
  native installer, `%USERPROFILE%\.local\bin`), through winget, npm
  (`%APPDATA%\npm\claude.cmd`), scoop, bun, volta, pnpm; installed with
  `irm https://claude.ai/install.ps1 | iex` [1]; signed in with its own
  `claude auth login` in a console window [2]; the system prompt goes in a
  file (`--system-prompt-file`), because a command line holds 32K
  characters and only 8K through `claude.cmd`; children run without a
  console window and end with Sokki (a job object for `llama-server`,
  `taskkill /T` for a CLI). Codex and OpenCode are found when installed;
  their docs give no native Windows install command, so Sokki doesn't
  install them there.
- Frontend: meetings, Coach and the meeting settings show on Windows;
  setup offers dictation, meetings and workflows; "Mac" in texts reads "PC"
  on Windows (`src/i18n/windows.ts`). Rows for what Windows lacks (the Mac
  calendar, screen videos, the call-chat notice, names from the call) are
  hidden there.
- The `sokki` command, MCP and workflows (KNOWN_ISSUES W9): the app's
  local API listens on an AF_UNIX socket, which Windows has since 10
  1803 [6] (`uds_windows`, the same crate zbus uses); `crates/sokki` builds
  for Windows as the app's command line (`cfg(app_host)`); the app ships
  `resources\bin\sokki.exe` and adds that folder to `HKCU\Environment\Path`
  (`cli_path.rs`). Hooks run in Git for Windows' `sh.exe` (Claude Code on
  Windows needs Git for Windows too [1]), else `cmd.exe /C`. `sokki mcp
  connect claude-desktop` writes `%APPDATA%\Claude\claude_desktop_config.json`
  and, for the MSIX app (Store, WinGet, claude.ai's installer), its own copy
  under `%LOCALAPPDATA%\Packages\Claude_*\LocalCache\Roaming\Claude`, which
  is the one that app reads [7][8].
- Hooks pause while a meeting records, as on the Mac: Windows has no
  SIGSTOP and `NtSuspendProcess` is undocumented, so Sokki suspends every
  thread of the hook's process tree (`SuspendThread`, as Sysinternals'
  PsSuspend does [9]); a child counts only if it started after its parent,
  so a reused process id is never paused.
- Autocorrect (Robin's third priority): the Mac's engine
  (`crates/sokki-autocorrect`) behind a Windows field: UI Automation's
  text pattern for the text and the selection (UTF-16 offsets, checked
  against the text, since an app's "character" may be two units) [10],
  `SendInput` with Unicode keys for the fix, only while the field's app is
  in front. Sokki's keys carry `dwExtraInfo` 100 (enigo's marker, also on a
  pasted dictation) and the keyboard hook doesn't count them, as the Mac's
  doesn't count keys its process posted. Left alone: Word, Outlook,
  PowerPoint, Excel, OneNote (Office's own AutoCorrect, as Apple's apps on
  the Mac), terminals, code editors, password managers. Words the spell
  checker doesn't know go to the word judge only after Windows' own
  checker says so.
- "Keep what I write" (Developer mode) reads through UI Automation too;
  off by default on Windows (on by default on the Mac): a typing log on an
  office PC concerns the company that owns it, so Robin decides.
- Classic Outlook stands in for the Mac's calendar and Apple Mail
  (calendar, who-was-there, notes by mail, "stop" replies): see
  `windows-outlook-2026-12.md`.
- "Meeting with screen" (`src-tauri/src/video/windows.rs`, the same five
  calls as the Mac's Swift bridge): GDI's `StretchBlt` of the main screen,
  scaled to at most 1080 lines, 2 frames a second, with the pointer; an
  unchanged screen adds no frame, the last one lasts until it changes.
  Media Foundation's H.264 encoder (constant quality 50, a key frame
  every 10 s) writes it during the recording. The render copies those
  samples (no second encode) and mixes the meeting's tracks, lined up by
  first frame and first sample as on the Mac, into one AAC track (48 kHz,
  96 kbit/s, the encoder's lowest; the Mac writes 16 kHz at 32 kbit/s).
  GDI rather than Windows.Graphics.Capture: it needs no Direct3D device
  and works on every Windows 10/11 and on the runner. Windows asks no
  permission for the screen.
- Dropped, with reasons: reopening the Claude app after connecting it
  (Claude Desktop and Claude Code are both `claude.exe`, so it needs the
  process's path, and the MSIX app restarts through `shell:AppsFolder`;
  not testable on the runner without installing Claude Desktop).

## How it was tested

- On the Mac: the Windows target type-checks (`cargo check --target
  x86_64-pc-windows-gnu`, mingw), the Mac app and the changed crates' tests
  pass, `tests/windows.spec.ts` (fake app as Windows: nav, meetings page,
  setup cards, no "Mac").
- On a GitHub `windows-latest` runner (Windows Server, 2 vCPU AMD EPYC,
  no GPU, private repo): `scripts/windows/e2e-meetings.ps1` after the
  dictation test, with made-up audio only (eval set `windows-probe`'s
  `en.wav`, and a sentence from Windows' speech synthesis as the call).

## Results

RESULTS

## Sources

1. Claude Code setup, Windows: https://code.claude.com/docs/en/setup (read 10 Dec 2026)
2. Claude Code authentication: https://code.claude.com/docs/en/authentication (read 10 Dec 2026)
3. Windows consent store for the microphone: `crates/meeting-detect/src/windows.rs` (format as Windows 10/11 write it)
4. VB-CABLE on CI through LABSN/sound-ci-helpers: https://github.com/LABSN/sound-ci-helpers (read 10 Dec 2026)
5. llama.cpp release b12572: https://github.com/ggml-org/llama.cpp/releases/tag/b12572
6. AF_UNIX comes to Windows: https://devblogs.microsoft.com/commandline/af_unix-comes-to-windows/ (Windows 10 build 17063 / 1803)
7. Claude Desktop MSIX reads its own config copy: https://github.com/anthropics/claude-code/issues/26073 (read 10 Dec 2026)
8. Where Claude Desktop keeps its config on Windows: https://exchangepedia.com/2026/04/claudetools-claude-desktop-powershell-module.html (read 10 Dec 2026)
9. PsSuspend (Sysinternals): https://learn.microsoft.com/en-us/sysinternals/downloads/pssuspend; SuspendThread: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-suspendthread
10. UI Automation text pattern overview: https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-ui-automation-textpattern-overview; moving a range by character: https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationtextrange-moveendpointbyunit (read 10 Dec 2026)
