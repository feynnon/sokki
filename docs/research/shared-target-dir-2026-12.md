# One shared build folder for queued builds (2026-12-01)

**Task** (Robin, 2026-11-30; the idea comes from a video in which 16 agents
in worktrees share one build folder so nothing compiles twice): does one
shared `CARGO_TARGET_DIR` for the heavy builds that run through `build-slot`
save disk and time without breaking anything? Today every worktree keeps its
own 3–14 GB `src-tauri/target`.

**Result:** yes. A worktree's first build takes 66 s instead of 187 s
(−121 s) and adds 1.4 GB instead of 4.0 GB (−2.6 GB). Peak memory stays at
4.3 GB. Going back to a worktree that was already built takes 14 s (one
crate). Built as an opt-in, `SOKKI_SHARED_TARGET=1` (see "What was built");
nobody's default changes.

## Setup

- Mac: 10 cores, 32 GB. cargo 1.100.0, sccache (15 GB cap, warm from the
  day's builds), the `fastrelease` profile (no LTO, `incremental = true`).
- Two scratch worktrees from `meetings` 523cfa8a. B differs from A in one
  file (`src-tauri/src/utils.rs`, one added line).
- Each run is a whole test-app build, `bun run tauri build --bundles app
  -- --profile fastrelease`, frontend prebuilt, through
  `build-slot submit --priority low`, one after another. Script and raw
  results: `$SOKKI_EVALS/runs/shared-target/` (`measure.sh`,
  `results.jsonl`, one log per run).
- Measured: wall time of the build; "Compiling" lines; sccache hits and
  misses (zeroed before each run); `du` of the target folder after the run;
  the largest sum of the RSS of rustc/cc/clang/ld/cargo, sampled once a second.

## Numbers

| Run | Target folder | Time | Crates compiled | sccache hits / misses | Folder after | Peak RSS |
|---|---|---|---|---|---|---|
| sep-A | A's own, empty | 191 s | 719 | 255 / 853 | 4.0 GB | 4.3 GB |
| sep-B | B's own, empty | 187 s | 719 | 255 / 853 | 4.0 GB | 4.4 GB |
| shared-A | shared, empty | 179 s | 719 | 255 / 853 | 4.0 GB | 4.3 GB |
| shared-B | shared, after A | 66 s | 18 | 0 / 0 | 5.4 GB | 4.0 GB |
| shared-A-again | shared, after B | 14 s | 1 | 0 / 0 | 5.4 GB | 1.4 GB |

Two worktrees: 378 s and 8.0 GB with separate folders, 245 s and 5.4 GB
with the shared one.

What stays per worktree in the shared folder (1.4 GB): cargo puts the
checkout's path into the hash of every path crate (`sokki-engine`,
`meeting-core`, … and the app), so each worktree gets its own copy of the
18 Sokki crates and their incremental data. The 700 third-party crates are
built and stored once. Switching back and forth between worktrees costs
nothing extra, because the copies don't overwrite each other.

**Estimate for today's Mac** (not measured): seven worktrees hold
31 GB of `src-tauri/target` (1.8–6.1 GB each; hm-publish's 31 GB of release
builds not counted). Shared, that is about 4 + 6 × 1.4 ≈ 12–15 GB, so
**about 15–19 GB less**, and every new worktree's first build about 2 min
faster.

**sccache helps less than thought:** each cold build had only 255 hits
against 853 misses, also the second identical one 13 minutes after the
first. Its 15 GB cache barely saves a cold target folder. Cause not
checked; likely candidates are keys that contain per-folder paths (build
scripts' `OUT_DIR`, the C/C++ objects of whisper/ggml/sherpa) and that cache
evicting older entries. A shared folder sidesteps both.

## Risks checked

| Risk | Finding | Handled |
|---|---|---|
| Two writers in one folder | build-slot runs one heavy job at a time. Cargo also locks the folder, so a second writer would wait, not corrupt. | Only queued scripts set it. |
| Light jobs (`cargo check`, `clippy`) outside the queue | If they used the shared folder they would wait on cargo's lock while a queued build runs. | They don't set `CARGO_TARGET_DIR`; they keep `src-tauri/target`. |
| Hard-coded `src-tauri/target/<profile>/…` | `test-dictation.sh`, `build-and-install.sh`, `release.sh`. Night scripts, `canvas-shots.sh`, `morning-check.sh` and the CLI scripts don't read the app's target (the CLI scripts set their own `CARGO_TARGET_DIR`). | Both build scripts read `TARGET_DIR` from `scripts/target-dir.sh`. |
| Tauri bundle path | Tauri follows `CARGO_TARGET_DIR` (bundle in `$CARGO_TARGET_DIR/<profile>/bundle/macos/`, checked in the logs). So all worktrees write the same bundle path, and the next queued build overwrites it. `test-dictation.sh` copied the app *after* freeing the slot. | The copy now happens before the slot is freed; `build-and-install.sh` copies the bundle into the checkout before freeing it. |
| Release | `release.sh` notarises and staples the bundle after it frees the slot, so a shared folder could change under it. | `release.sh` always builds in its own `src-tauri/target`. |
| Rebuilds when branches alternate | Not a problem: per-path hashes keep each worktree's crates apart (14 s back to A). | — |
| `sokki-reclaim-targets` | Covers only folders inside worktrees; it neither sees nor frees the shared folder. The shared folder grows by ~1.4 GB per worktree ever built and never shrinks on its own. | Proposal below. |
| Memory | Peak 4.4 GB, under the 6.4 GB limit. | — |

## What was built (opt-in)

- `scripts/target-dir.sh`: with `SOKKI_SHARED_TARGET=1` it exports
  `CARGO_TARGET_DIR=${SOKKI_SHARED_TARGET_DIR:-~/.cache/sokki-target}`;
  otherwise nothing changes.
- `scripts/test-dictation.sh --build` and `scripts/build-and-install.sh`
  honour it and copy what they need before freeing the slot.
- `scripts/release.sh` pins its own `src-tauri/target`.
- End-to-end test (2026-12-01): `SOKKI_SHARED_TARGET=1
  scripts/test-dictation.sh --build` from a third worktree, with its own test
  app (`TEST_ID`/`TEST_NAME`), into the warm shared folder: 18 crates, cargo
  done in 67 s, bundle in the shared folder, app copied before the slot was
  freed, no `src-tauri/target` created in the worktree. A headless test
  dictation with that app pasted the text 288 ms after the stop, with no
  errors, and no language-model server was left running. Without the variable
  `TARGET_DIR` stays `<checkout>/src-tauri/target` and `CARGO_TARGET_DIR`
  stays unset.

## Turned on (2026-12-01)

Robin: "Tu es!" Done in `~/.local/bin` (outside the repo):
- `build-slot` sets `SOKKI_SHARED_TARGET=1` (and `SOKKI_SHARED_TARGET_DIR`) for jobs whose
  cwd is a Sokki checkout. It also sets `CARGO_TARGET_DIR` for raw cargo runs of `src-tauri`,
  not of `crates/*`: `scripts/sokki`, `autocorrect-lab.sh` and `test-empty-meetings.sh` look for
  their binaries in `crates/*/target`. Skipped: `--priority release`, Android/Gradle,
  hm-publish, hm-playstore, anything outside Sokki. A job opts out with `SOKKI_SHARED_TARGET=0`.
- `sokki-reclaim-targets` deletes `~/.cache/sokki-target` whole above 20 GB or after 2 idle
  days, when no job holds the slot and no file in it is open.
- Check: `cargo test --lib --no-run` of src-tauri through the queue, hm-nightly first (cold,
  107 s, 4.9 GB), then the main checkout: 30 s, 18 crates compiled, folder 6.0 GB. A reclaim dry
  run with the folder aged to 3 days: "would clear … idle 3.3 days"; fresh: kept.

## Proposals (made on 2026-12-01, see above, except 3)

1. **Turn it on for every queued build:** `build-slot` exports
   `SOKKI_SHARED_TARGET=1` and `CARGO_TARGET_DIR=~/.cache/sokki-target` to
   the jobs it runs (`submit`/`run`; `acquire` can't set a caller's env, so
   the scripts keep honouring the variable). Then `cargo test` of src-tauri
   through the queue shares it too.
2. **Clean the shared folder:** `sokki-reclaim-targets` deletes
   `~/.cache/sokki-target` whole when no job holds the slot and it is over
   20 GB or untouched for 2 days. That costs one cold build (~3 min).
3. Not in `~/.cargo/config.toml` (`[build] target-dir`): then light
   `cargo check` runs outside the queue would block on the lock.

## Sources

- Cargo book, "Build cache" and `CARGO_TARGET_DIR`:
  https://doc.rust-lang.org/cargo/reference/build-cache.html
- Cargo book, environment variables:
  https://doc.rust-lang.org/cargo/reference/environment-variables.html
- Raw data: `$SOKKI_EVALS/runs/shared-target/results.jsonl` and logs.
