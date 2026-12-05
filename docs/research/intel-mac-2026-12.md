# Intel Macs (2026-12-04)

## Decision and what was built (same day)

**Robin, 4 Dec 2026, after the estimate below:** "Zusammenfassung und Diktat umschreiben dann für Intel Leute nur über die Claude code subs oder Codex sub oder was geht – und nicht erst ab 11.12., sondern sofort enablen … Aber Gemma, oder free LLMs macht für die keinen Sinn dann, zu schlecht oder slow." Then docs and website.

What the Intel build is now (tier (b) without the beta label):
- **Shipping:** `scripts/release.sh` builds, signs and notarises two apps on the M1 Pro (cross-compiled, x86_64 first, arm64 last): `Sokki-<v>-x86_64.zip` / `Sokki-x86_64.zip` next to the arm64 files, and `latest.json` gets `darwin-x86_64`. `install.sh` picks the zip by hardware (`hw.optional.arm64`, so Rosetta shells still get arm64). The Homebrew cask is rewritten each release with `arch arm: "arm64", intel: "x86_64"` and one sha256 each; `depends_on arch: :arm64` is gone. `build-llama-server.sh` removes any llama-server from an Intel bundle; `build-sokki-cli.sh` and `test-dictation.sh` take `TARGET`.
- **No built-in model on Intel:** `llm::builtin_server_available()` is false on x86_64 even if a stray server sits in the bundle, so the cleanup model, Gemma and EmbeddingGemma report "unavailable". `meetings.summary_enabled` starts off on Intel (`settings::INTEL_MAC`) until a CLI is picked.
- **UI:** setup's notes step shows no Gemma tile on Intel; Claude Code / Codex is "Recommended", and picking Claude Code also turns on dictation cleanup with Claude (the consent line names transcripts and dictations). Modelle › Sprachmodell hides "On this Mac" (Gemma, Ollama) on Intel; CLI texts say the summary waits instead of "the built-in model takes over". Settings › "Mit Claude aufräumen" says a failed Claude pastes the dictation as it is. Codex cleans no dictations (cleanup is Claude Code only).
- **Not changed:** Ollama, OpenAI-compatible servers and API keys still work through `sokki config` on Intel; they are only not offered in the UI.

Tests (4 Dec):
- `cargo clippy --target x86_64-apple-darwin` clean; `cargo fmt --check` clean for the changed files.
- Playwright: `tests/setup.spec.ts`, `tests/cli-llm.spec.ts`, `tests/dictation-cleanup-claude.spec.ts` (32 tests, Intel cases included) green.
- Intel test app (fastrelease, x86_64, under Rosetta on the M1 Pro, test mode):
  - Dictation of 35 words: transcribed in 13.7 s (Rosetta), cleanup with Claude Code (Sonnet) 1.46 s.
  - Made-up meeting: processed in 9.9 s, summary by Claude Code in 3.4 s.
  - Speaker detection: 46 s and 268 s for 30 s of audio. Rosetta's AVX2 translation, not a real Intel number, but the main risk (KNOWN_ISSUES X26).

Still to do: measure on a GitHub `macos-15-intel` runner and from the first Intel user's log (X26).


**Task (Robin, 4 Dec 2026):** a would-be user on a MacBook Pro 16" 2019 (Core i9-9880H 8 cores, Radeon Pro 5500M 8 GB, 16 GB RAM, macOS 26 Tahoe) can't use Sokki, which ships for Apple silicon only. "Wie schwer wäre das, Intel Macs auch zu supporten?" First pass: research and estimate only (launch freeze 4–10 Dec); the build came the same day, above.

## Short version

- **It builds.** `cargo check` and a full `cargo build --profile fastrelease --target x86_64-apple-darwin` of `src-tauri` succeed on `meetings` 3e46b90ed, cross-compiled on the M1 Pro (check 7:23 min, build 4:47 min, 0 errors). The binary is Mach-O x86_64, 104 MB unstripped and 76 MB stripped (arm64 ships at 64 MB). llama.cpp's `llama-server` b12572 also builds for x86_64 (CPU, AVX2, 17 MB, 1:43 min) and runs under Rosetta.
- **Why it already works:** upstream Handy ships Intel builds, and Sokki inherited the gates. On Intel, `transcribe-cpp` runs CPU-only (Metal off; ggml-metal hangs at shader compile on AMD GPUs, Handy #2340). Apple Intelligence is gated to arm64. `DEFAULT_PROVIDER` falls back from the built-in model to "local" (Ollama).
- **What is missing is shipping, not code:** `release.sh`, `install.sh`, `latest.json` and the Homebrew cask know only arm64. `build-llama-server.sh` skips anything that isn't Darwin-arm64.
- **Speed (estimate, no Intel Mac measured):**
  - Parakeet on 8 CPU cores: ~8–10× real time. A dictation would be done ~1–2.5 s after the stop (M1 Pro: 0.3–0.9 s). A 1-hour meeting transcribes in ~6–8 min.
  - Gemma 4 E4B on the CPU: ~8–10 tokens/s, prompt ~50–60 t/s. That is fine for background summaries (~5–10 min for an hour's meeting) but too slow for live dictation cleanup.
- **Market:** Intel is ~14–17 % of Macs (Steam Dec 2025 14.4 %; Homebrew install events, last 30 days to 4 Dec 2026, 17 %) and shrinking. Tahoe is the last macOS for Intel; Homebrew and GitHub's Intel runners end around autumn 2027.
- **Recommendation:** tier (b), dictation plus meetings with Claude Code / Codex summaries, as an "Intel (beta)" download. About 4–5 days of agent work, after the freeze. Robin decides.

## 1. Build, dependency by dependency

| Piece | Intel status | Evidence |
|---|---|---|
| transcribe-cpp / ggml (Parakeet, Whisper, Silero VAD, Sortformer) | CPU-only build, portable x86 floor (AVX2). Metal disabled on purpose | `src-tauri/Cargo.toml` target table `cfg(all(target_os="macos", target_arch="x86_64"))`; libggml-*.a built as x86_64 |
| sherpa-onnx (speaker embeddings, voice profiles) + ONNX Runtime | prebuilt `sherpa-onnx-v2.0.1-osx-x64-static-lib` downloaded by its build script; libonnxruntime.a x86_64 | build dir; sherpa-onnx v2.0.3 release still ships osx-x64 [7] |
| Swift bridges: system audio tap (Core Audio process tap, 14.2+), calendar, screen capture (ScreenCaptureKit) | build.rs compiles them for `x86_64-apple-macosx`; APIs are not arch-specific | `libsystem_audio_tap.a` x86_64 |
| Apple Intelligence | arm64 only (Apple's requirement too); gated in `actions.rs`, `settings.rs`, `commands/mod.rs` | code |
| llama-server (Gemma: dictation cleanup, summaries, embeddings for search) | not shipped: `build-llama-server.sh` exits on non-arm64. A CPU build works (above). Metal on AMD GPUs is broken in llama.cpp (garbage output or `kIOAccelCommandBufferCallbackErrorTimeout` on a 5500M, issue closed unfixed) [3] | build log |
| Autocorrect, sokki-keys, journal | pure Rust + AX/CGEventTap; no arch code | `crates/sokki-autocorrect/Cargo.toml` |
| libopus, rusqlite, symphonia | built from source for x86_64 | build dir |
| MLX | not used by Sokki; it appears only in research notes about Ollama's runner | grep |

Not yet proven: speed on a real Intel Mac. The Intel test app (`Sokki Test Intel`, started with `open`) ran under Rosetta on the M1 Pro; see "Built" below.

## 2. Speed on the asking user's Mac (estimates with sources)

- **Parakeet TDT 0.6B v3 GGUF, CPU (Handy):** 5.3× real time on a 4-core i7-8550U [1]. Scaling to 8 cores at ~3 GHz gives ~8–10×.
  - Dictation: Sokki decodes 15–20 s chunks while you speak (`dictation-2s-2026-12.md`), so at the stop only the last ≤ 20 s chunk is left: ~1–2.5 s on Intel vs 0.3–0.9 s on the M1 Pro.
  - A 1-hour meeting: ~6–8 min for speech, plus Sortformer and embeddings on the CPU (not measured).
- **Whisper large-v3-turbo on CPU:** an 8-core i7-11800H needs ~28 s of encoder time per 30 s window [2], so roughly real time. Unusable for meetings; Intel should default to Parakeet.
- **LLM:**
  - llama.cpp on the CPU of an i9-9980HK MBP 16" 2019: Llama 3.2 3B Q4_K_M gives 87 t/s prompt and 13.4 t/s generation [4].
  - Gemma 4 E4B estimate: ~8–10 t/s generation, ~50–60 t/s prompt. An hour's transcript (~10–15k tokens) takes ~3–5 min to read plus ~2–3 min to write. Fine in the background.
  - Dictation cleanup (2.5–2.8 s last step on M1 with Metal) would take several times longer: switch it off by default, or use Claude Code.
  - Vulkan (MoltenVK) on the 5500M: 46–54 t/s generation, but it needs `-fa 0` and `-c 4096` and fell to 0.6 t/s at default context [4]. Not production-ready.
  - Ollama: x86 Macs are CPU-only [5].
- **Thermals:** the i9 MBP 16" holds about 3.0–3.15 GHz all-core for hours with loud fans [6]; reports of throttling to ~35 W with an external display [6].
- **RAM 16 GB:** Gemma 4.5–5 GB + Parakeet ~1 GB + app fits, tight next to a browser and a call app.
- **How to measure without an Intel Mac:**
  - Rosetta is no speed proxy (it translates AVX2, at a different cost).
  - GitHub Actions `macos-15-intel` / `macos-26-intel` runners (x64, free for public repos, until autumn 2027 [8]) can build, run Sokki Test headless (`SOKKI_TEST_MIC`) on a made-up recording, and give rough CPU timings (fewer cores than the i9).
  - The asking user as beta tester gives real numbers from the Sokki log.

## 3. Shipping

- **Separate x86_64 download, not universal.**
  - Handy ships separate `x64.dmg` / `aarch64.dmg` with both keys in `latest.json` [9]; Wispr Flow also ships separate builds [10].
  - Universal would roughly double the binary (64 → ~140 MB executable) for every Apple-silicon user, and llama-server would need a fat build too.
  - Tauri's updater keys are `darwin-aarch64` and `darwin-x86_64` [11]; existing installs keep reading `darwin-aarch64`.
- **Changes:**
  - `release.sh`: a second `tauri build --target x86_64-apple-darwin` on the same M1 (cross-compile works, no Intel runner needed), its own sign, notarize and staple, `Sokki-<v>-x86_64.zip` + `.app.tar.gz`, and a `darwin-x86_64` entry in `latest.json`.
  - `install.sh`: pick the zip by `uname -m`.
  - The cask in the tap: `on_arm`/`on_intel` URLs. Homebrew itself drops Intel in Sept 2027 (Tier 3 now, no new Intel bottles) [12].
  - `build-llama-server.sh`: an x86_64 CPU build (tier c only).
- **Cost:**
  - Each release gets a second build (~5 min fastrelease; release profile with LTO longer) and a second notarization (minutes).
  - The x86_64 zip is about the same size as arm64 (+12 MB stripped binary).
  - No CI cost if built locally; an Intel smoke test on GitHub is free for the public repo.

## 4. Market and Apple's timeline

- **Apple:**
  - macOS 26 Tahoe is the last macOS for Intel. Only four Intel models run it, the MBP 16" 2019 among them [13]. MacRumors says about three more years of security updates [14].
  - Rosetta 2 stays complete through macOS 27, then shrinks [14].
  - Sokki needs 14.2+, so Intel Macs from 2018 on with Sonoma or later qualify.
- **Share:**
  - Steam Hardware Survey Dec 2025: 14.36 % of Macs on Intel [15].
  - Homebrew analytics: 17 % of macOS install events in the last 30 days (26 % over 365 days; events, developer-skewed) [16].
- **Competitors:**
  - Superwhisper is universal, but "on an Intel Mac, the Parakeet and Cohere local models aren't available" [17].
  - VoiceInk recommends cloud models on Intel [18].
  - Wispr Flow supports Intel with separate downloads [10].
  - Handy ships Intel CPU-only [9].
  - Sokki on Intel with local Parakeet would be ahead of Superwhisper and VoiceInk there.

## 5. Tiers and effort (agent days, after 10 Dec)

| Tier | Contents | Effort | Notes |
|---|---|---|---|
| (a) Dictation only | x86_64 release + feed + install.sh + cask; Intel defaults: Parakeet, cleanup off (or Claude Code); meetings hidden; GitHub Intel smoke test | ~2–3 days | Most of it is release plumbing |
| (b) + meetings, summaries via Claude Code / Codex | (a) + meetings enabled (call audio, speakers on CPU), summary provider defaults to the CLI when signed in, otherwise "no summary" with a clear notice; measure one made-up hour on the Intel runner | ~4–5 days | Recommended. No local LLM, so no 5 GB download and no slow summaries |
| (c) Everything | (b) + x86_64 llama-server in the bundle, Gemma summaries and search embeddings on the CPU, cleanup per default off or via Claude | ~7–9 days | Summaries take 5–10 min per meeting hour; Vulkan later at most |

**Risks:**
- There is no Intel Mac to test on: speed, heat, fan noise and AMD-GPU quirks are known only from sources and a weaker cloud runner.
- Every future change must not break x86_64 (a second build in the merge gate or nightly check).
- A slow Intel experience reflects on Sokki; label it beta.
- The segment shrinks and loses Apple, Homebrew and GitHub support around 2027–2028, so set an end date.
- The "Apple silicon" claim on sokki.org, the README and the facts page would change, which needs Robin's OK (not touched here).

## Sources

1. https://github.com/cjpais/Handy/issues/1884
2. https://github.com/ggml-org/whisper.cpp/issues/89
3. https://github.com/ggml-org/llama.cpp/issues/19563
4. https://gist.github.com/khalidhalba-jhu/d066c664e2b3386856d38464cf636692
5. https://docs.ollama.com/macos
6. https://www.notebookcheck.net/Apple-MacBook-Pro-16-2019-Laptop-Review-A-convincing-Core-i9-9880H-and-Radeon-Pro-5500M-powered-multimedia-laptop.445902.0.html ; https://luminous-landscape.com/an-imac-pro-in-a-backpack-two-weeks-with-the-16-macbook-pro/ ; https://forums.macrumors.com/threads/performance-degrading-on-sustained-workload-w-external-monitor-mbp-16.2216009/page-2?post=28117470
7. https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.3
8. https://blog.github.com/changelog/2025-09-19-github-actions-macos-13-runner-image-is-closing-down/ ; https://docs.github.com/en/billing/reference/actions-runner-pricing
9. https://github.com/cjpais/Handy/releases (v0.10.2, x64.dmg / aarch64.dmg, latest.json) ; https://github.com/cjpais/Handy/issues/2340
10. https://docs.wisprflow.ai/articles/7682075140-how-to-install-wispr-flow-on-mac
11. https://v2.tauri.app/plugin/updater/
12. https://docs.brew.sh/Support-Tiers ; https://docs.brew.sh/Acceptable-Casks
13. https://www.macrumors.com/2025/06/09/intel-macs-no-more-updates/
14. https://www.macrumors.com/2025/06/10/apple-to-phase-out-rosetta-2/
15. https://www.idropnews.com/?p=258210
16. https://formulae.brew.sh/api/analytics/homebrew-prefixes/30d.json
17. https://superwhisper.com/voice-to-text-mac
18. https://tryvoiceink.com/docs/installation
