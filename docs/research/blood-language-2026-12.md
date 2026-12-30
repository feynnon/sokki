# Blood programming language: fit for Sokki (2026-12-23)

**Task:** Robin asked how mature the new language Blood is (shown in a viral
launch video on X, 22.12.2026) and whether it could be interesting for Sokki.

**Result: not for Sokki now.** Watch it; check again from 1.0.

## Maturity (as of 23.12.2026)

- Repo `anomalyco/blood` (the opencode company), created 12.12.2026, MIT.
  Version v0.0.20; 20 releases in 11 days. ~7,000 stars, ~1,300 open issues.
- Own warning in the README: "early pre-alpha … no backward compatibility
  before 1.0. The ownership checker has known gaps. Cryptography and TLS are
  unaudited. Do not use them in production."
- The compiler is self-hosted; the README says the repo has 3.6 million lines
  after 11 days, about 1,200 commits from ~10 people. That scale points to code
  written mostly by agents; little of it has been used in production.
- Platforms: macOS arm64 and Linux tested in CI. Windows "experimental
  throughout 0.x". Android only cross-compiles (no staticlib); iOS staticlib only.

## What would matter for Sokki

| Sokki needs | Blood today |
|---|---|
| whisper.cpp / llama.cpp / ONNX (C/C++) | C FFI exists (`std/ffi`); no bindings for these, so we would write them ourselves |
| Desktop UI (today Tauri + React) | Own GPU `ui` package, young; no equivalent of Tauri's webview, tray and updater |
| Windows (shipping) | experimental |
| Android (planned) | cross-compile only |
| Audio capture (CoreAudio, call audio) | `pkg/audio` is DSP and WAV files only (has Silero VAD hysteresis); no capture |

Rust already gives Sokki memory safety without a GC, a large ecosystem
(whisper-rs, cpal, tauri) and stable compilers. Moving would mean rewriting a
working app in a language that will still break compatibility.

## Ideas worth taking (no language switch needed)

- **Functions declare their services** (`needs { Fs, Clock }`) and tests
  swap them (`provide { MemFs }`). Sokki gets the same with traits and the fake
  app; worth keeping in mind for testing engine code without real audio.
- **Deterministic task scheduler in tests** (`Tasks.Deterministic`): races and
  timeouts tested without real sleeps. Comparable to `tokio::time::pause`.

## Sources

- https://github.com/anomalyco/blood (README, `docs/targets.md`,
  `.github/SECURITY.md`, `pkg/audio/README.md`, GitHub API stars/releases/contributors)
- https://blood-lang.org
- https://x.com/kitlangton/status/2135472599459320165 (launch video),
  https://x.com/fatih/status/2135579441271132426
