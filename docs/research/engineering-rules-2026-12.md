# Engineering rules as code (2026-12-04)

**Task.** Research how teams turn corrections to coding agents into
deterministic checks (the "agent software factory" post), audit every
Sokki prose rule and the corrections repeated in the last 7 days, and propose
which rules become checks. Proposal page for Robin:
https://claude.ai/artifact/WQu75pZgVv2aC7mvpW6EKB. Nothing built yet; Robin
decides.

## Sources

- Lauren Tan (SpaceXSI, Grok Bot), "All Code Is Slop (Except Mine)", AI
  Engineer Code Summit, Nov 2026:
  https://ai.engineer/talks/O_zcc6Xl12g-all-code-is-slop-except-mine (chapter
  summaries checked, not the full video). Write-up:
  https://www.teamday.ai/ai/lauren-tan-spacexsi-grok-bot-11000-agent-prs-lint-rules
  - Confirmed there: corrections become lint/type/architecture checks; an
    "inverse trust pyramid" with static analysis at the base; the codebase as
    a garden (agents copy workarounds as the house pattern); bans instead of
    nuance (useEffect only inside framework APIs of "Dune", their in-house
    Electron framework; main/renderer imports blocked); ~99 % of comments
    banned; review the proof (video, screenshots, CDP, a feature map, custom
    CLIs in skills, TLA+, Lean, Bombadil); most tokens go to verification
    (one colleague: 70 %).
  - Her own numbers, not independently measured: ~3,000 PRs/month herself,
    11,000 for the team, reverts settled at ~0.5 %.
  - Not found: the phrase "golden age of testing".
- Bombadil (Antithesis, property-based UI testing, TypeScript specs in
  temporal logic): https://github.com/antithesishq/bombadil,
  https://wickstrom.tech/2026-01-28-there-and-back-again-from-quickstrom-to-bombadil.html
- Factory, "Using Linters to Direct Agents" (2025-09-05):
  https://www.factory.ai/using-linters-to-direct-agents
- OpenAI, "Harness engineering" (2026-02-11):
  https://openai.com/index/harness-engineering/
- Birgitta Böckeler, martinfowler.com, harness engineering:
  https://martinfowler.com/articles/exploring-gen-ai/harness-engineering-memo.html
  (caveat: such checks secure internal quality, not whether the software does
  the right thing).
- Tool syntax: clippy `disallowed-methods` with `reason` (shown as a note in
  the warning; verified locally),
  https://doc.rust-lang.org/clippy/lint_configuration.html; ESLint
  `no-restricted-syntax`/`no-restricted-imports` with `message`; Claude Code
  hooks (PreToolUse deny, Stop `decision: "block"`):
  https://code.claude.com/docs/en/hooks

## Audit numbers (meetings at d3957d28, 2026-12-04)

| What | Count |
|---|---|
| Prose rule lines (3× CLAUDE.md, AGENTS.md, brief, docs/design) | ~1,280 + 72 memories |
| Deterministic checks today | ESLint i18n, check-design (contrast is the only error), check-cargo-locks (1 of 20 locks), check:translations, build-slot meeting guard |
| Commits 2026-11-27..12-04 | 720 (284 merges), 3 reverts/restores |
| Commits with the work address as author, same window | 76 (64 on 27.11., 12 on 29.–30.11., 0 since) |
| Website fix commits, same window | 13 (5× "matches 0.2.X") |
| Stale Cargo.lock (`cargo metadata --locked --offline`) | 2: meeting-e2e, sokki-vault (sokki-autocorrect unknown offline) |
| Name-scan false positives in tracked files | 2 patterns match inside ordinary words in the typo word lists (25 hits): the scan needs word boundaries |
| Hack-justifying comments (workaround / for now / temporary / hack) | 44 |
| TODO/FIXME/HACK/XXX | 21 |
| `setTimeout(…, ≥10)` in src/ (non-test) | 16 |
| `allow(dead_code)` | 41 |
| unwrap/expect before `#[cfg(test)]` (rough) | ~540 |
| `as any` / `: any` in src/ | 268 |
| `useEffect(` in src/ | 240 |
| Duplicate helpers (duration format 8, now_ms-style 7, data_dir 7) | rough grep |
| ARCHITECTURE drift found | sokki-engine depends on ureq but isn't in the list of network places |

Corrections Robin repeated (T3 database, 583 of his messages, 27.11.–4.12.):
archive yourself ~30× in ~27 threads; TLDR unclear ~8×; designs as full-app
artifacts ~15×; reports as HTML 4×; disk/RAM 6×; front window taken 4×;
research not memory 3×; copy too fluffy ~10×; recommendation missing 5×.

## Result

15 proposals on the page, ranked by benefit/effort. Recommended now (launch
freeze, none touches the app): Stop hook for the handover, PreToolUse Mac
guard, repo git hooks (name scan with word boundaries, noreply author),
RM merge gate (all locks, website approval trailer), website facts vs.
settings defaults; plus the Regel-Check prompt asking "as code?" first.
From 11.12.: clippy/fmt in the morning check, clippy.toml for the store API,
cargo-deny for network/platform boundaries, a ratcheting "garden" counter,
feature-map test, a Bombadil trial.

Not adopted: banning ~99 % of comments. Sokki's comments mostly carry the
why, and "as few rules as possible" requires a note on switched-off code;
only hack-justifying comments without a KNOWN_ISSUES id get counted.

## Built (2026-12-04, Robin picked 1, 3, 4, 5 and 15; 2 is open)

| # | Check | Where | Tested |
|---|---|---|---|
| 1 | Stop hook: no "archivieren?"/"Soll ich …?" at the end, TLDR + Next on handovers > 600 chars, status word in Sokki, "Empfehlung" with options; blocks once per turn, skipped while background work runs | `~/.claude/hooks/handover-check.py`, registered in `~/.claude/settings.json` (outside the repo) | 13 cases in `~/.claude/hooks/handover-check-test.sh`; a headless `claude -p` run was blocked once and rewrote its answer |
| 3 | Git hooks: noreply author + committer, private-name scan of added lines (whole words; names in `~/.config/sokki/private-names.txt`, not in the repo; skips the impressum and the word lists) | `.githooks/`, `core.hooksPath=.githooks` (repo config, all worktrees) | temp repo: name, home path, wrong author and a merge blocked, impressum passes; 0.03 s per commit; last 720 commits of `meetings` scan clean (10 s) |
| 4 | Merge gate: names, authors, every Cargo.lock (`check-cargo-locks.sh --all`), translations, ESLint (if node_modules), `Website-OK:` for website/ changes, website facts | `scripts/merge-gate.sh [base]` | passes on this branch in 6 s; a website change without OK fails, with `WEBSITE_OK=…` passes |
| 5 | 13 website sentences tied to the settings defaults they describe (from CONFIG.md); the site's version is reported only | `scripts/check-website-facts.ts` | all 13 match today; flipping a default in CONFIG.md and a phrase on the site gives 3 errors that name the fix |
| 15 | The weekly "Sokki Regel-Check" proposes a check first for every repeated correction, then which prose it makes deletable | scheduled task prompt (T3) | — |

Limits: check 5 trusts CONFIG.md, which is regenerated by hand
(`gen_config_docs.py` needs the built app). `website/llms-full.txt` line
"Optional cleanup of the dictated text" may read as off, while
`dictation_cleanup_enabled` defaults to true; not turned into a claim, left
to the website drift task.

## Mac guard (proposal 2, observe mode since 2026-12-04)

Correction to the audit above: a PreToolUse hook already existed since
2026-11-19, `~/.local/bin/claude-mac-guard-hook` (enforced: the macOS
permission-reset tool and `*.app/Contents/MacOS` binaries). The new
`~/.claude/hooks/mac-guard.py` adds the rest and, at Robin's request that
development must not be held back, only logs (`~/.claude/hooks/mac-guard.log`;
`mac-guard.mode` = observe | enforce). Only the first word of each simple
command counts, heredoc bodies are skipped, so grep/echo/commit messages
don't trip it. `SOKKI_GUARD_OK=<reason>` passes on purpose.

Replay over the agents' Bash commands of the 7 days before (369 sessions,
36,589 commands), after removing false alarms (the `sokki` CLI binary, kills
aimed at one test app, heredoc text):

| Rule | Would have hit | Typical |
|---|---|---|
| heavy build outside build-slot | 107 | `bun run tauri build …` (24), Android `tauri android build`, `cargo test` in src-tauri |
| window to the front | 50 | `open -a Sokki` (15), competitor apps, Chrome |
| kill by shared name | 5 | `pkill -x cargo`, `pkill -x rustc`, `llama-server` of the real app |
| delete caches or Robin's data | 3 | an old Playwright browser, sccache cleanup |
| Sokki app binary from a shell | 0 | (only `--print-default-settings`, allowed) |

Tests: 41 cases in `~/.claude/hooks/mac-guard-test.sh`. A scheduled task on
2026-12-11 evaluates the real week's log and asks Robin which rules block.

## Mac guard week (2026-12-04 to 2026-12-11)

Task: sort every logged hit of the observation week into real and false
alarm, fix the false alarms, and let Robin decide per rule whether it blocks.
Source: `~/.claude/hooks/mac-guard.log` (17 lines; the log keeps only the
first 300 characters, so the full commands were taken from the session
transcripts in `~/.claude/projects/`).

| Rule | Hits | Real | False alarm | Fixed |
|---|---|---|---|---|
| heavy build outside build-slot | 10 | 4 | 6 | 6 |
| kill by shared name | 4 | 0 | 4 | 4 |
| window to the front | 2 | 2 | 0 | – |
| delete caches or Robin's data | 1 | 0 | 1 | 1 |
| Sokki app binary from a shell | 0 | 0 | 0 | – |
| **All** | **17** | **6** | **11** | **11** |

- Real: 4 × `cargo clippy` / `cargo test` of the whole app in `src-tauri`
  outside the queue; 2 × `open -a` of a video and a PDF that Robin was meant
  to look at (wanted, but would have needed `SOKKI_GUARD_OK=front`).
- False alarms and fixes: `cargo clippy/test -p <small crate>` run from
  `src-tauri` (now only the app package, no `-p` or `--workspace` counts as
  heavy); `pkill -f "$A/…"` where `A` was a test app set earlier in the same
  command (variables set in the command are now expanded); `pkill -f "bun
  $S/serve.ts"` in a session's scratchpad (`/tmp` paths count as own); an old
  Playwright revision no checkout pins any more (`ms-playwright/<name>-<rev>`
  passes unless a `browsers.json` pins `<rev>`).
- After the fixes, replaying the 17 commands leaves exactly the 6 real hits.
  Tests: 54 cases in `~/.claude/hooks/mac-guard-test.sh`, all green.
- Cost of blocking this week: 6 commands would have had to take the allowed
  path (4 builds through `build-slot submit`, 2 windows with
  `SOKKI_GUARD_OK=front`).
- Compared with the replay of the week before (165 would-be hits over all
  sessions), the week logged 17: the rules in the briefs already changed
  most habits while the guard only observed.
