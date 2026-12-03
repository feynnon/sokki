# Windows support for law firms and psychotherapists (2026-12-03)

**Task (Robin, 3 Dec 2026):** "Für Monetarisierung für Anwälte und Therapeuten: Da brauchen wir wahrscheinlich Windows-Support, oder? Wäre das machbar?" Two questions: (1) do the target groups need Windows, (2) what would a port cost, proven with a real Windows build. Research only; no port started, release pipeline untouched.

## 1. Do we need Windows?

**Psychotherapists: yes, for reach.**
- DPtV survey "Offen für Digitalisierung" (Sep 2024, 2,770 respondents): 86 % run their practice software (PVS) on Windows, **11 % on a Mac**. Corrects the 2,766 in `monetisation-2026-11.md`. [1]
- KBV installation statistics, psychotherapists, 31 Dec 2025 (~35,270 installs) [2] with each vendor's system requirements:

  | PVS | Installs | OS |
  |---|---|---|
  | Elefant | 10,645 | Windows only [3] |
  | psyprax | 10,119 | Windows only, Mac/Parallels "nicht supportet" [4] |
  | Epikur | 5,673 | **macOS native**, Windows, Linux [5] |
  | Smarty | 4,537 | Windows 11 Pro; Mac only via Parallels [6] |
  | PsychoDat | 1,676 | Windows (secondary sources) |
  | tomedo | 565 | Mac native (secondary) |
  | RED medical | 548 | browser (secondary) |

  So ~18–19 % of installs run software that could run on a Mac; 11 % actually do.
- The TI does not force Windows: card terminals talk to the Konnektor over LAN [7]; the gematik Authenticator exists for macOS [8]. The PVS decides the OS (psyprax's KIM module is Windows-only [4]).
- **Mac-only reach:** 11 % × 41,937 psychotherapists in care ≈ **4,600 practices** (lower bound), ~7,500–8,000 if every Mac-capable PVS user counted. Windows multiplies the pool by ~8. A therapist with a private Mac next to a Windows PVS can still use Sokki for dictated notes, but must move the text over by hand (breaks "Sokki does the step itself"). No survey of dual-device use found.

**Lawyers: yes, even more so; no German Mac figure exists.**
- RA-MICRO classic (Windows 10/11 Pro + SQL Server) [9], DATEV Anwalt classic (Windows; Apple hardware only "mit Windows") [10], AnNoText (Windows Server) [11]: Windows only.
- Mac-capable: Advolux (native Mac/Windows/Linux) [12], j-lawyer (Mac downloads) [13], RA-MICRO Essentials (browser, macOS supported, Chrome) [14], Kleos browser version (Mac or Windows, per Wolters Kluwer press release 2023) [15]. beA Client Security has a macOS installer [16], so beA is no blocker.
- Mac share: only proxies. ABA 2015: 8.1 % of US lawyers, 15.5 % of solos (secondary source, ABA page 403) [17]; StatCounter Germany desktop web traffic 2026 YTD ~20 % Mac (OS X + macOS summed), Nov 2026 17.4 %, Windows 73.9 % [18]. No Soldan/BRAK/Legal-Tech survey with OS found. Working guess stays 5–15 %.
- The legal dictation market leaders are Windows-first (Dragon Legal, Windows only; see `monetisation-2026-11.md`).

**What "Mac only" means for the psychotherapist inbound plan:** the plan still works as a test (≈4,600 Mac practices, Epikur users the natural first group), but it addresses ~11 % of the segment. Any paid scale needs Windows.

## 2. Is it feasible?

Sokki is a Handy fork, and Handy ships signed Windows builds (NSIS + MSI, x64 and arm64, Vulkan on x64, Azure Trusted Signing, winget) [19]. Dictation, shortcuts, paste and overlay already have Windows code paths (133 `cfg(windows)` sites, almost all inherited: `overlay.rs`, `utils.rs`, `paste_tx`, `sokki-cpal`, `sokki-keys/platform/windows`). What Sokki added is gated "macOS / not macOS", with stubs elsewhere. Nothing in CI builds `src-tauri`, and nothing builds Windows (`linux-release.yml` builds only `crates/sokki`).

Effort: S ≤ 1 week, M 1–3 weeks, L > 3 weeks of agent work, each plus testing on a real Windows PC.

| Feature | Mac today | Windows counterpart | Effort |
|---|---|---|---|
| Build, CI, NSIS installer | local `release.sh`, Mac only | Handy's `build.yml` recipe; Vulkan SDK + SPIRV-Headers | S |
| Dictation (shortcut, paste, pill) | CGEventTap, AX, NSPanel | inherited from Handy (rdev/enigo/SendInput, Win32 topmost); no paste into admin apps [19] | S |
| Speech models | transcribe.cpp + Metal | transcribe.cpp Vulkan + CPU (already in `Cargo.toml` for Windows) | S to port, M to tune |
| Language model (Gemma, cleanup, summaries) | `llama-server` built by `scripts/build-llama-server.sh` (Darwin-arm64 only, Metal) | llama.cpp Vulkan/CPU build | M |
| Call audio (other side) | Core Audio process tap (Swift) | WASAPI loopback, whole system; per-process loopback (Win10 20348+) records silence for new Teams [20], so whole-system first | M |
| Meeting detection, auto-start | Core Audio mic clients | `IAudioSessionManager2` sessions per PID, or ConsentStore registry [21] | M |
| Calendar | EventKit (Swift) | Microsoft Graph `calendarView` (`Calendars.ReadBasic`, work + personal) [22]; Google Calendar code is neutral; new Outlook has no COM [23] | M |
| Secrets | Keychain (`security-framework`) | `keyring` crate, Credential Manager; ~2.5 KB per secret [24] | S |
| Notes by mail | Apple Mail (AppleScript), Gmail | Gmail (needs secrets port) or Graph `sendMail` [25] | S–M |
| Autocorrect, typing journal | AX + CGEventTap | `WH_KEYBOARD_LL` (1 s timeout) + UI Automation `GetCaretRange` [26][27] | L |
| Chat notice in the call | AX | UI Automation per app | L |
| Screen recording | ScreenCaptureKit | Windows.Graphics.Capture | M–L |
| Local API / `sokki` CLI | Unix socket | AF_UNIX exists on Windows 10, or named pipes | S–M |
| Updater | `latest.json` darwin-aarch64 only | add `windows-x86_64` entries (NSIS + `.sig`) [28] | S |
| Signing | Apple Developer ID | Azure Artifact Signing $9.99/month, **EU organisations only, individuals only in US/CA** [29][30]; else OV certificate ~$220–250/year on hardware token [31]. SmartScreen warns until reputation builds; EV no longer skips that [32] | M (paperwork) |

**Speed on office laptops without a GPU** (no own measurement yet):
- Parakeet on CPU: Handy claims ~5× real time on a mid-range i5; one user reports ~2× on a laptop [19].
- llama.cpp 7B Q4 on Iris Xe (Vulkan): 6–8 tokens/s generation, prompt 42–106 t/s [33]. 4B Q4 on desktop CPU ~15–23 t/s [34]. Estimate for Gemma 4B on a laptop: 8–15 t/s, so a one-hour summary takes minutes, dictation cleanup adds noticeable delay.
- Known Vulkan problems on iGPUs and hybrid laptops in Handy (#2334, #2356, #2358, #1775) [19]. Must be measured with `llama-bench` and a transcription run on a real Windows laptop before any promise.

## 3. Proof: Windows build on GitHub Actions

Throwaway private repo `feynnon/sokki-windows-probe` (tree snapshot of `meetings` 9ef52a993, no history), `windows-latest`, unsigned, no updater artifacts. Workflow in that repo's `.github/workflows/windows-probe.yml`.

**Run 1** (https://github.com/feynnon/sokki-windows-probe/actions/runs/47114495219, 32 min): frontend builds; `diarize`, `meeting-chat`, `meeting-core`, `meeting-detect`, `meeting-e2e`, `meeting-mail` check clean. The app stops on four errors:
1. `transcribe-cpp-sys 0.4.2`: ggml-vulkan needs SPIRV-Headers, which the Vulkan SDK action does not provide (CI setup, not code).
2. `crates/sokki-api/src/lib.rs:71`: `libc::getuid()` does not exist on Windows.
3. `crates/sokki-engine/src/hooks/spawn.rs:313`: stdin `ChildStdin` → `File` conversion is Unix-only.
4. `crates/sokki-keys/src/hold.rs:84`: type of `since` is only inferred on macOS.

**Run 2** (three one-line fixes, SPIRV-Headers from vcpkg): (https://github.com/feynnon/sokki-windows-probe/actions/runs/47120452478, 50 min):
- **All 20 library crates compile on Windows**, including `transcribe-cpp-sys` with Vulkan (13 runtime DLLs staged), `sokki-engine`, `diarize`, `sokki-recorder`, `sokki-keys`, `sokki-autocorrect` and `sokki-journal` (stubbed).
- **The app (`src-tauri`) fails with 67 errors in 9 files**, all the same kind: Mac-only modules used without a gate. `lib.rs` 42 (command registration of mail, Gmail, Google Calendar, auto-meeting, video, autocorrect), `test_mic.rs` 8, `instant_paste.rs` 5, `meeting/mod.rs` 3, `meeting/calendar.rs` 3, `meeting/slack.rs` 2, `meeting/mic.rs` 2, `phone_link.rs` 1, `dictionary.rs` 1. Mechanical work, about 1–2 days. After that the link step is expected to miss the Swift `sokki_tap_*` symbols (`meeting/system_tap.rs` declares them ungated), so the installer was not reached.
- `crates/sokki` (CLI, Linux host) fails with 6 errors: Unix sockets, `libc::getppid`, a struct missing `people`/`tags` (also a Linux bug, `linux-release.yml` would catch it at the next tag).
- The four fixes from run 1 are real Windows bugs and can be applied to `meetings` as they are (patch in the probe repo, commit "probe 2").

## Recommendation

Robin decides; port no earlier than 11 Dec 2026 (feature freeze 4–10 Dec).

| Level | Contents | Effort (agent work) | Reach |
|---|---|---|---|
| 0 "Diktat für Windows" | compile fixes, Windows CI build, NSIS installer, updater feed entry, signing, Parakeet on CPU/Vulkan, inherited shortcut/paste/pill; no meetings | ~1–2 weeks + signing setup | covers the recommended therapist use (session notes dictated afterwards, no patient recording) |
| 1 Practice MVP | Level 0 + in-person meetings (mic only), file transcription, summaries with Gemma via llama.cpp CPU/Vulkan, secrets via `keyring`, Gmail | ~4–6 weeks | therapists and lawyers with in-person sessions and client meetings |
| 2 Full parity | + call audio (WASAPI loopback), meeting detection, Outlook/Graph calendar and mail, autocorrect and journal (UI Automation), chat notice, screen recording | ~3–4 months | video calls, everything the Mac has |

Recommendation: Level 0 first, from 11 Dec, then Level 1 when the interest form shows Windows demand (ask "Mac oder Windows?" on the practice pages). Prerequisites only Robin can settle: the signing route (Azure Artifact Signing needs a registered organisation; otherwise an OV certificate), and a real Windows laptop (or a Windows 11 ARM VM for function tests; speed needs x86 hardware) for `llama-bench` and transcription timing.

## Sources

1. https://dptv.de/fileadmin/Redaktion/Bilder_und_Dokumente/Wissensdatenbank_oeffentlich/Umfragen/DPtV_Umfrage_TI-PVS_2024.pdf
2. https://update.kbv.de/ita-update/Service-Informationen/Installationsstatistiken/Arztgruppe_Psychotherapeuten.pdf
3. https://www.elefant-praxissoftware.de/faq
4. https://www.psyprax.de/ressourcen/systemvoraussetzungen/
5. https://www.epikur.de/service/systemanforderungen/
6. https://smarty-online.de/wp-content/uploads/Preisliste_Psychotherapie_online.pdf
7. https://fachportal.gematik.de/fileadmin/user_upload/fachportal/files/Zulassungen/Produktivbetrieb/gemZul_Prod_eHealth-KT_V1.6.0.pdf
8. https://apps.apple.com/de/app/gematik-authenticator/id6479511784
9. https://helpdesk.ra-micro.de/help/de-de/639-systemvoraussetzungen/385-ra-micro-systemvoraussetzungen
10. https://www.datev.de/web/de/berufsgruppenuebergreifend/service-und-support/rund-um-unsere-programme/technische-informationen/systemplattform/systemvoraussetzungen-fuer-datev-software
11. https://assets.contenthub.wolterskluwer.com/api/public/content/52e5fd0d3d034589b3caba81e6b6f147
12. https://www.advolux.de/
13. https://www.j-lawyer.org/
14. https://helpdesk.ra-micro.de/help/de-de/639-systemvoraussetzungen/386-ra-micro-essentials-systemvoraussetzungen
15. https://www.wolterskluwer.com/de-de/news/neue-browserbasierte-version-kleos
16. https://handbuch.bea-brak.de/einrichtung-von-bea/bea-client-security/herunterladen-und-installieren
17. https://www.okbar.org/cm_articles/from-courtrooms-to-coffee-shops-the-rise-of-the-mac-loving-lawyer/
18. https://gs.statcounter.com/os-market-share/desktop/germany
19. https://github.com/cjpais/Handy (README "Administrator Apps", releases v0.10.2, `.github/workflows/build.yml`, issues #1341 #1775 #2141 #2334 #2356 #2358 #2535)
20. https://github.com/microsoft/Windows-classic-samples/issues/414 ; https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/
21. https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nn-audiopolicy-iaudiosessionmanager2
22. https://learn.microsoft.com/en-us/graph/api/user-list-calendarview
23. https://learn.microsoft.com/en-us/office/dev/add-ins/outlook/one-outlook
24. https://docs.rs/crate/keyring/3.6.3/source/README.md
25. https://learn.microsoft.com/en-us/graph/api/user-sendmail
26. https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc
27. https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationtextpattern2-getcaretrange
28. https://v2.tauri.app/plugin/updater/
29. https://azure.microsoft.com/en-us/pricing/details/artifact-signing/
30. https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
31. https://www.ssl.com/guide/esigner-pricing-for-code-signing/
32. https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation
33. https://github.com/ggml-org/llama.cpp/discussions/10879
34. https://bestllmfor.com/guide/llm-local-cpu-sans-gpu/
