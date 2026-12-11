# Windows support: office PCs without a GPU, speed and testing (2026-12-10)

**Task (Robin, 10 Dec 2026):** how fast would Parakeet (transcription) and Gemma 4 E4B (dictation cleanup, summaries) run on a typical Windows office PC without a graphics card, example Fujitsu ESPRIMO P558/E94+ (part no. S26361-K1444-V720), and on 12th-gen i5 office laptops (16 GB)? How hard is Windows 10 / 11, and how would we build and test it without a Windows PC? Research and measurements only; nothing built. Builds on `windows-2026-12.md` (3 Dec: market, per-feature effort table, probe build) and `intel-mac-2026-12.md` (CPU-only estimates).

## Short version

- **ESPRIMO P558/E94+:** Intel H310 board, 8th/9th-gen Core i5 (6 cores / 6 threads, ~3 GHz, turbo 4.1–4.4 GHz, AVX2), Intel UHD 630, DDR4-2666, 2 DIMM slots, max 32 GB, 280 W PSU, one PCIe 3.0 x16 slot (full height) [1]. Retail listings give S26361-K1444-V720 as i5-8500 / 16 GB / 256 GB SSD / Windows 10 Pro [2]; others list 9th-gen CPUs for the same family [3]. Either way: 6 cores, no GPU worth using.
- **Parakeet: fine.** Estimate 8–12× real time on the 6 cores: a dictation is ready ~2 s after the stop, an hour of meeting transcribes in ~5–8 min.
- **Gemma 4 E4B: summaries yes, live dictation cleanup no.** Estimate 90–120 tokens/s reading and 6–10 tokens/s writing (4–6 if the PC has only one RAM module). A one-hour summary takes ~3–6 min in the background; a dictation cleanup would add ~10–15 s, too slow to keep on by default.
- **RAM:** 16 GB is enough for Parakeet (1.8 GB measured on CPU) + Gemma (4.7 GB) + Windows + Office, but tight. 8 GB machines: dictation only.
- **Speaker detection on CPU is the open risk** (not measured on x86; Rosetta numbers in `intel-mac-2026-12.md` are no proxy).
- **Testing without a Windows PC:** builds and smoke tests on GitHub's Windows runners (already proven, `windows-2026-12.md`), function tests in a Windows 11 ARM VM on the Mac, speed only on real x86 hardware: a used ESPRIMO P558 costs about €130–330 refurbished [9].

## 1. Measured (10 Dec 2026)

| What | Hardware | Result | How |
|---|---|---|---|
| Parakeet Ultra Q8_0, CPU only | M1 Pro, CPU backend (~7.5 of 10 cores busy) | **27.9× real time** (best of 3; 9.6 s for 268 s of audio), peak RSS 1.78 GB | `Sokki --transcribe-file meet.wav --device-index 1 --repeat 3`, installed 0.2.141, made-up German meeting read by macOS `say` |
| Same, Metal | M1 Pro GPU | 49.1× real time, RSS 0.31 GB | `--device-index 0` |
| Gemma 4 E4B Q4_K_M, CPU only | M1 Pro, 6 threads | reading (pp512) **105 t/s**, writing (tg128) **23 t/s** | `llama-bench` b12572 built with `GGML_METAL=OFF`; 4 threads: 71 / 22; 8 threads: 109 / 20 |
| Same, Windows x64, CPU only | GitHub `windows-latest` (private repo): AMD EPYC 7763, 1 core / 2 threads, 8 GB | 2 threads: reading **22.7 t/s**, writing **5.6 t/s**; 1 thread: 21.5 / 4.1 | llama.cpp release `llama-b12572-bin-win-cpu-x64.zip`, same GGUF as Sokki ships; run https://github.com/feynnon/sokki-windows-probe/actions/runs/48493657466 |
| Gemma 4 E4B, Metal, in Sokki (earlier) | M1 Pro GPU | ~590 / ~33 t/s, 4.7 GB peak | `meeting-summaries-2026-11.md` |
| Phone CPU, for scale (earlier) | Pixel 7 | Nemotron 0.6B 2.4× real time; Parakeet re-read 30 s audio in 7.3 s | `android-phone-transcript-2026-11.md`, `phone-dictation-latency-2026-11.md` |

The M1 Pro CPU numbers are an upper bound: its memory bandwidth (~200 GB/s) is several times that of DDR4-2666 (dual channel 42.7 GB/s theoretical, single 21.3), and writing tokens is bandwidth-bound.

## 2. Estimated for the target PCs

| | ESPRIMO P558, i5-8500/9500, 16 GB, UHD 630 | Office laptop, i5-1235U (2P+8E, 15 W), 16 GB, Iris Xe |
|---|---|---|
| Parakeet, real time factor | **8–12×** | 5–9× (throttles under sustained load) |
| Dictation, wait after stop (last ≤ 20 s chunk) | ~2 s | ~2–4 s |
| 1 h meeting, transcript | ~5–8 min | ~7–12 min |
| Gemma E4B reading | 90–120 t/s | 60–100 t/s |
| Gemma E4B writing | 6–10 t/s (4–6 with one RAM module) | 6–10 t/s |
| 1 h meeting summary (~12–15k tokens in, 300–550 out) | ~3–6 min, background | ~4–8 min |
| Dictation cleanup (~100 tokens out) | ~10–15 s: off by default | same |
| iGPU (Vulkan) | UHD 630, 24 EUs: shares the same RAM bandwidth, no gain expected for writing; not worth the driver risk (Handy #2334, #2356, #2358) | Iris Xe 80 EUs [5]: maybe faster reading; needs a measurement |

How the estimate was made:
- Reading scales with cores: ~20 t/s per Zen 3 core on the runner, Coffee Lake at ~3.8 GHz all-core is similar per core, × 6 cores ≈ 90–120 (M1 Pro CPU with 6 threads: 105).
- Writing is limited by RAM bandwidth, not cores: 6 Coffee Lake cores could compute ~15–20 t/s, dual-channel DDR4-2666 delivers ~30 GB/s in practice, which caps Gemma E4B at roughly 6–10 t/s. Fujitsu: "Für eine ausreichende Dual-Channel-Leistung müssen 2 Speichermodule bestellt werden" [1]; a 1 × 16 GB build halves it. Check in Task Manager › Performance › Memory › "Slots used".
- Parakeet: Handy reports 5.3× real time on a 4-core i7-8550U laptop [4]; the 6-core 65 W desktop part has roughly twice the sustained multi-core throughput. The M1 Pro CPU run (28×) is consistent with that ratio.
- External figures in `intel-mac-2026-12.md` (8-core i9: Gemma ~8–10 t/s, Parakeet ~8–10×) point the same way.

**What would change the picture:** a low-profile 75 W graphics card in the P558's PCIe x16 slot (280 W PSU [1]) would move Gemma to the GPU; not measured. A central LLM server reachable from the office PCs works without code changes: Sokki already talks to any OpenAI-compatible server (`sokki config`, CONFIG.md).

## 3. Windows 10 vs Windows 11

- Tauri 2 / WebView2 run on both; Handy ships one installer for both.
- Windows 10 ended mainstream support on 14 Oct 2025; organisations can buy Extended Security Updates for up to three years ($61 / $122 / $244 per device and year) [6]. Office fleets are migrating now, so Windows 11 is the target, Windows 10 22H2 best effort.
- The only feature difference that matters: per-process audio loopback needs Windows 10 build 20348+ / Windows 11 (see `windows-2026-12.md` [20]); whole-system loopback works on both.

## 4. How to build and test without a Windows PC

| Need | Route | Notes |
|---|---|---|
| Compile, installer, unit tests | GitHub Actions `windows-latest` | Proven 3 Dec (probe repo, 50 min per full build). Private repos get 2 vCPU / 7 GB; public 4 vCPU / 16 GB [7] |
| UI end-to-end tests | WebdriverIO / `tauri-driver` with Edge WebDriver | Official Tauri WebDriver supports Windows and Linux (not macOS) [8], so Windows gets real app E2E tests in CI that the Mac lacks |
| Click-through, shortcuts, paste, mic | Windows 11 ARM in UTM (or Parallels) on the Mac | Run the native arm64 build (Handy ships one), or the x64 build under Prism, which emulates AVX2 since 24H2 [10]. Windows 10 on ARM can't run x64 apps well: Windows 10 only on x86 |
| Speed, RAM, Vulkan quirks | Real x86 hardware | A used ESPRIMO P558 (i5-9400/16 GB/512 GB seen at €129, P558/E85+ i5/16 GB at €333 refurbished) [9] matches the target exactly. Runner numbers (section 1) are for scaling only |

## 5. Effort

Unchanged from `windows-2026-12.md`: level 0 "dictation for Windows" ~1–2 weeks of agent work plus signing; level 1 with in-person meetings (mic only) and Gemma summaries on CPU ~4–6 weeks; full parity (call audio, calendar, autocorrect, screen) ~3–4 months. For managed office PCs add: MSI package for software distribution, models installable from a local file (no download from huggingface.co behind a firewall), updater and analytics switchable off by policy, and a German data-protection fact sheet (everything stays on the PC). About one more week.

## 6. The app on real Windows (10 Dec 2026, second session)

Task: build Sokki for Windows, test it from the Mac, report how well it
works. Set: `windows-probe` (two made-up dictations, `docs/evals.md`).
Machine: GitHub's `windows-latest` runner (Windows Server 2025, build 26100,
2 vCPU AMD EPYC, no GPU), installed app, test mode with the WAV as the
microphone (`scripts/windows/e2e.ps1`).

| Step | Result |
|---|---|
| Build, NSIS installer, silent install | works |
| Setup on English Windows, every button clicked through UI Automation | done in ~39 s; recommends Parakeet Unified English 0.6B, on disk 10 s after launch |
| Setup on German Windows (`de-DE, en-US`) | recommends Parakeet Ultra (German + English) |
| First dictation in setup | right text; setup shows "took 8.5 s on this computer. Try a faster model" |
| Live text | first words after 0.4 s; at 15 s of speech the preview takes 5.2 s |
| Dictation into Notepad, real Ctrl+V | works, German umlauts included, after W11's fix |
| Stop → text | 3.0–9.0 s on the runner (varies run to run) |
| Same files, same model on the Mac (M1, Metal) | word-for-word the same text; RTF 21–30× vs 2.6–2.8× on the runner |

Problems found: `KNOWN_ISSUES.md` W1–W11. W11 (the old clipboard pasted,
restored 60 ms after Ctrl+V) is fixed: Windows waits 500 ms, as Linux.
W8 (Sokki takes the keyboard focus at start) is open.

Code signing for a public download (researched 10 Dec): Azure Artifact
Signing is open to individual developers only in the US and Canada
(organisations in the EU can use it); Certum's Open Source certificate
lists about €69; the SignPath Foundation signs open-source projects for free
if the build runs automatically from the public repo. Unsigned, Windows
shows SmartScreen's "protected your PC" on first start.

## 7. Fixes checked on the runner (10 Dec 2026, third session)

Task (Robin): fix every problem the second session found, and work out
which computers get Parakeet and which get Cohere Transcribe 2 (on the Mac
too). The model rule and its numbers: `machine-model-choice-2026-12.md`.

Runs 48570433412 and 48577629479 (same runner type, same set) after the
fixes; the second passed every check of `e2e.ps1`:

| Check | Result |
|---|---|
| W8, focus at start | Notepad stayed in front while Sokki started; the dictation landed without clicking back (English and German) |
| W1, tray errors | none in the log (the icon is on by default on Windows) |
| W2, console output | `sokki --list-models` typed into a cmd window prints its list there |
| W3/W9, sidebar | "Notes Ctrl+Shift+N" whole; no Workflows; Search without Verlauf |
| Machine check | runner reported as 2 threads, 8.0 GiB, no GPU → class light → Parakeet Unified English (English Windows) and Parakeet Ultra (German) |
| Setup → model on disk | 12–14 s after launch |
| Stop → text in Notepad | 2.9 s (7 s English clip) and 5.6 s (17 s German clip) on an EPYC 9V45 runner; 8.7 s and 8.3 s on an EPYC 7763 runner: GitHub hands out different CPUs, so runner speed is no benchmark |

The M1 Pro (32 GB) reports itself as Apple Silicon with 32 GiB, class
strong → Cohere Transcribe 2 (Sokki Test, `scripts/test-dictation.sh`).

## Sources

1. Fujitsu data sheet ESPRIMO P558 (German), via Bechtle: https://media.bechtle.com/asrc/180712/1c4b3d4ee288fc9434f5175bf56070570/c3/-/6c2c6b9673b741adbd35fed7dd1d08e9/fujitsu-esprimo-p558-i5-pc-datenblatt-1
2. Icecat, CUZ:S26361-K1444-V720: https://icecat.biz/en/p/fujitsu/cuz-s26361-k1444-v720/esprimo-pcs-workstations-p558-74994359.html
3. Fujitsu product page P558 (i5-9500 listed): https://www.fujitsu.com/my/products/computing/pc/ap/desktops/esprimo-p558 ; retailer listing E94+ with i7-9700: https://en.ram-koenig.de/fujitsu-esprimo-p558-e94-plus-n-i7-9700-512gb-ssd-32ddr4
4. https://github.com/cjpais/Handy/issues/1884
5. https://www.intel.com/content/www/us/en/products/sku/226261/intel-core-i51235u-processor-12m-cache-up-to-4-40-ghz/specifications.html ; https://www.techpowerup.com/cpu-specs/core-i5-1235u.c2591
6. https://learn.microsoft.com/windows/whats-new/extended-security-updates ; https://www.computerworld.com/article/2081793/heres-how-much-microsoft-will-charge-for-win10-security-updates-once-support-ends.html
7. https://docs.github.com/en/actions/reference/runners/github-hosted-runners
8. https://v2.tauri.app/develop/tests/webdriver/
9. eBay listings https://www.ebay.de/itm/317082152413 , https://www.ebay.de/itm/376486388250 ; https://www.backmarket.de/de-de/p/fujitsu-esprimo-p558e85-core-i5-28-ghz-ssd-512-gb-ram-16-gb/3b3f0742-006c-4407-9cab-706963c79ede (prices 10 Dec 2026)
10. https://techcommunity.microsoft.com/blog/windowsosplatform/windows-on-arm-runs-more-apps-and-games-with-new-prism-update/4475631
11. Microsoft, code signing options: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options
12. Microsoft Q&A, Artifact Signing for a sole proprietor in Germany: https://learn.microsoft.com/en-us/answers/questions/6074190/artifact-signing-for-a-sole-proprietor-in-germany
13. Certum Open Source Code Signing: https://shop.certum.eu/open-source-code-signing-code.html
14. SignPath Foundation terms: https://signpath.org/terms
