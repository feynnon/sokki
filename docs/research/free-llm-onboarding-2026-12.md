# Free meeting notes without a local model (16 Dec 2026)

**Task (Robin, 16 Dec 2026):** "Wenn Copilot auch ein Free tier hat, dann können wir das ja
auch für Leute anbieten die gar kein LLM derzeit haben, und eventuell. auch kein lokales
wollen? … wir könnten sie auf ne Seite (auf unserer website) schicken wo sie instruktionen
dazu finden … Müsste dann für Alls OS passen, natürlich! (Seite automatisch angepasst an
distro). … Designs pls!" Later the same day (via the release manager): "Kostenlos, ohne
Download" shown prominently ("gerne", decided); for people with no account "dann vielleicht
doch ein Artikel mit instructions"; Windows "bei Windows geht das nicht?" and covered by the
per-OS page ("kk, super").

**Status 17 Dec 2026: built, ChatGPT first.** Robin chose ChatGPT Free (via Codex) as the
free default and Copilot only when it is already installed, after ChatGPT Free was tested
with Codex (see "17.12.2026" below). The four designs (GitHub first) were dropped. The short
version below is the 16 Dec state and kept for its sources.

## Short version (16 Dec, superseded on the default)

- **Copilot Free is the safer free path.** It ran end to end through Sokki on a Free account
  (16 Dec 2026, `copilot-provider-2026-12.md`: 23.6 s, ~0.1 % of the month per summary).
  ChatGPT Free with the Codex CLI is unclear in OpenAI's own docs (below); test it with a
  fresh free account before Sokki offers it as free.
- **Windows needs no winget.** Copilot CLI ships `copilot-win32-x64.zip`/`-arm64.zip` and
  `.msi` per release with `SHA256SUMS.txt`, and GitHub's docs name "Download the executable
  for your platform, unpack it, and run" as an install route. Codex now has an official
  PowerShell installer. So Sokki can install both on Windows with one click, like Claude Code,
  and never has to accept winget's agreements for the person. `cli_install.rs` still says
  "Codex's docs give no Windows command"; that is out of date.
- **The account is always made on the vendor's page.** GitHub's terms: "a human must create
  your Account". Sokki opens the exact page and continues by itself once the CLI reports a
  sign-in.
- **Copilot Free may need one click to turn on.** GitHub: most people can start without setup,
  but for "Other IDEs" Free must be activated at github.com/settings/copilot ("Start using
  Copilot Free"). Sokki already links there when a login has no plan.

## Copilot Free (16 Dec 2026)

- Sign-up: https://github.com/signup, verified email (Google or Apple sign-in offered), age 13+,
  one free account per person.
  https://docs.github.com/en/get-started/start-your-journey/creating-an-account-on-github,
  https://docs.github.com/en/site-policy/github-terms/github-terms-of-service
- Turning Free on: https://docs.github.com/en/copilot/how-tos/manage-your-account/get-started-with-a-copilot-plan
  (settings page https://github.com/settings/copilot). Not for managed accounts or people who
  get Copilot through an organisation.
- "All plans include Copilot CLI and the Copilot app": https://docs.github.com/en/copilot/get-started/plans
- Billing in AI credits since 1 Jun 2026; Free has an unpublished credit allowance, Auto only,
  2,000 completions a month, reset on the 1st (UTC).
  https://github.blog/changelog/2026-06-01-updates-to-github-copilot-billing-and-plans/,
  https://docs.github.com/en/copilot/concepts/billing/usage-based-billing-for-individuals.
  Our own quota read on 16 Dec 2026 listed 200 chat and 2,000 completion requests.
- Login: browser flow by default, device code as fallback; whether the OAuth page lets someone
  sign up inline is not documented.
  https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/authenticate-copilot-cli
- Not available in embargoed regions:
  https://docs.github.com/en/site-policy/other-site-policies/github-and-trade-controls

## ChatGPT Free and the Codex CLI (conflicting sources)

- Help center: "Codex is included across ChatGPT plans, including Free and Go. Usage limits vary
  by plan." It lists Codex CLI among the clients to sign in to.
  https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan
- Pricing page: the Free and Go cards list only "GPT-6 Luna at Standard speed in the desktop
  app, subject to rollout"; only Plus names "in the CLI"; the feature table has no Free column.
  https://learn.chatgpt.com/docs/pricing.md
- No published numbers for Free's limits; a phone check may come up for Codex.
  https://help.openai.com/en/articles/8983027
- Before building: sign up a fresh free ChatGPT account, run `codex login` and one summary.
  Needs Robin (account creation, maybe a phone number).

## Install without a terminal, per OS

| | macOS / Linux | Windows |
|---|---|---|
| Copilot CLI | `curl -fsSL https://gh.io/copilot-install \| bash` (today) | release zip `copilot-win32-x64.zip` / `-arm64.zip`, check `SHA256SUMS.txt`, unpack to `%USERPROFILE%\.local\bin`; or `winget install GitHub.Copilot`; or npm (Node 22+) |
| Codex | `curl -fsSL https://chatgpt.com/codex/install.sh \| sh` (today) | `powershell -ExecutionPolicy ByPass -c "irm https://chatgpt.com/codex/install.ps1 \| iex"` |

Sources: https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/install-copilot-cli
("Download the executable for your platform, unpack it, and run"; Windows needs PowerShell,
5.1 is enough), `gh api repos/github/copilot-cli/releases/latest` (v1.0.128, 16 Dec 2026:
`copilot-win32-x64.zip`, `copilot-win32-arm64.zip`, `copilot-x64.msi`, `copilot-arm64.msi`,
`SHA256SUMS.txt`), https://learn.chatgpt.com/docs/codex/cli.md.

### winget and its agreements

- `--accept-source-agreements` "accept[s] the source license agreement, and avoid[s] the
  prompt"; `--accept-package-agreements` "can be beneficial when scripting".
  https://learn.microsoft.com/en-us/windows/package-manager/winget/source,
  https://learn.microsoft.com/en-us/windows/package-manager/winget/install
- The msstore source needs its Terms of Transaction and sends the region; `--source winget`
  avoids it. https://github.com/microsoft/winget-cli/issues/5243
- Package managers such as UniGetUI and winutil pass both flags in their own code. No
  Microsoft statement says an app may accept them for the person after an in-app click.
- Since the zip route needs no agreement, the designs drop winget; it stays only as the
  by-hand line in the article for people who want it.

## Competitors

- VoiceInk (since v1.73, 10 Apr 2026) can use a CLI the person already has ("Use an AI
  command-line tool you already have"), but neither installs it nor signs in. Beingpax/VoiceInk
  releases.
- OpenWhispr, MacWhisper, Spokenly, Char (ex-Hyprnote): own API key, own cloud or local models;
  MacWhisper says a ChatGPT Plus subscription doesn't count.
  https://openwhispr.com/use-cases/chatgpt,
  https://macwhisper.helpscoutdocs.com/article/7-how-to-use-chatgpt-in-macwhisper,
  https://spokenly.app/llms-full.txt
- Not found in Granola, Wispr Flow, Superwhisper, Meetily, Krisp. No competitor sets up a free
  subscription path for the person.
- Pages that pick the OS: https://rustup.rs/ ("You appear to be running Windows 64-bit"),
  https://ollama.com/download (redirects to /windows, /mac, /linux). A browser names Windows,
  macOS or Linux, but rarely the distribution: Sokki passes it in the link
  (`sokki.org/free?os=linux&distro=arch`), as version C shows.

## The four versions (canvas)

All four: "Kostenlos, ohne Download" as a card on top of Meeting-Notizen in "Deine Modelle",
Copilot Auto first, GPT-6 Luna second; preselected only with no signed-in plan and no Gemma
(8-GB and Intel Mac, PC without a graphics card, Linux), shown to everyone.

- **A · Beides (recommended):** Sokki installs the CLI at once, opens GitHub's sign-up page and
  ticks off the steps itself; a link to sokki.org/free beside it for anyone who wants pictures.
- **B · Only in Sokki:** the card asks "Hast du ein Konto bei GitHub oder ChatGPT?"; "Nein"
  opens GitHub's sign-up and explains the steps in Sokki. No page on sokki.org.
- **C · Only the article:** "Anleitung öffnen" opens sokki.org/free for the detected OS and
  distribution, with the by-hand command; Sokki waits for the sign-in.
- **D · At download:** sokki.org/get offers the GitHub account while Sokki downloads; in Sokki
  only the sign-in is left. The page can't know whether the computer runs Gemma or already has
  a plan, so everyone reads it.

Open until Robin picks. A, C and D need website text, which goes to Robin as a passage for his
OK before it ships.

## Canvas boards from the real app (16 Dec 2026, evening)

Robin's rule the same day: "IMMER die richtige App hernehmen als Ausgang … Nicht solche
komischen Zwischendinger". The boards were redrawn from captures: `tests/design-free-llm.spec.ts`
opens the real setup in the fake app (8-GB Mac, Windows PC without a graphics card, no plan) and
the real sokki.org pages (`SITE_URL`, served from `website/`), then edits only the new part into
the DOM with the app's own classes. Setup's body has 476 px (the 720×600 panel), so the other
models fold into one line under the free card. Run:
`PW_PORT=1437 SHOT_DIR=<dir> bunx playwright test tests/design-free-llm.spec.ts`.

## 17.12.2026: ChatGPT Free works with the Codex CLI; ChatGPT becomes the free default

**Test (17.12.).** A Codex CLI 0.172.0 signed in with a ChatGPT account on the Free plan
(plan type read from the sign-in claims, `chatgpt_plan_type: free`) summarized a made-up
four-line meeting, called exactly as Sokki calls Codex (`exec --ephemeral
--ignore-user-config --ignore-rules --skip-git-repo-check --sandbox read-only -c
web_search="disabled"`, no `--model`): exit 0 in 6 s, default model `gpt-6-luna`, three
bullets plus tasks. This settles the conflict above in favour of the help center. OpenAI still
publishes no numbers for Free's limits.

- Pitfall: a model Codex doesn't offer to ChatGPT accounts fails with "The '<model>' model is
  not supported when using Codex with a ChatGPT account." (seen with a user-config model).
  Sokki ignores the user config, so it is not affected.

**Signing up is shorter with OpenAI than with GitHub.**
- `codex login` opens OpenAI's sign-in page and gets the token back over a localhost callback.
  That page also creates new accounts (Google, Apple, Microsoft or email), and nothing has to
  be typed into the CLI. https://developers.openai.com/codex/auth
- Copilot CLI uses GitHub's device flow: the person copies a one-time code to
  github.com/login/device.
  https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/authenticate-copilot-cli
- A GitHub signup also asks for a username and an email code, and Copilot Free may still need
  turning on at github.com/settings/copilot (above).

**Robin's decision (17.12.).** "Wenn nichts da ist: dann einfach openAI als default". Copilot is
offered only when it is already installed. The versions A–D (GitHub first: question, article,
download box) were removed from the canvas for that reason. With OpenAI's sign-in page doubling
as its sign-up page, the sokki.org/free article isn't needed. The new board is
"Kostenlos-ChatGPT-Standard", frames e1–e4 from `tests/design-free-llm.spec.ts` ("E · ChatGPT
by default").

## 17.12.2026: built (branch claude-r/free-llm-onboarding)

Robin OK'd the board ("dann ist das der Free default!"). What was built:
- **Setup › Deine Modelle** (`src/components/onboarding/screens/Models.tsx`): without Gemma
  (8-GB Mac, Intel Mac) and without a signed-in Claude Code, the card "Kostenlos, ohne
  Download" leads. It holds GPT-6 Luna (ChatGPT Free via Codex), picked, or Copilot Auto first
  when Copilot CLI is already installed. "Kostenlos einrichten" / "Bei GitHub anmelden" runs
  `set_up_llm_cli` in place and the card ticks off install, sign-in and "writes your notes".
  The other models fold into one line. Copilot CLI that isn't installed is not offered there.
- **Windows:** `cli_install.rs` installs Codex with `irm https://chatgpt.com/codex/install.ps1 |
  iex` (SHA-256 checked by the script, no prompts with `CODEX_NON_INTERACTIVE=1`), and
  `cli_llm::extra_dirs` looks in `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`, the script's
  default. Copilot's Windows install (zip plus SHA256SUMS) was dropped: Copilot is only offered
  when it is already installed.
- Not built: a PC without a graphics card still gets Gemma by default (the card follows
  `small || noGemma`); Settings › Modelle is unchanged. The sokki.org/free article and the
  /get box are not needed.
- Tests: `tests/setup.spec.ts` (free card picks ChatGPT and sets it up in place; Copilot
  installed comes first; the folded line opens the rest), `cli_install` unit tests.
- The design capture `tests/design-free-llm.spec.ts` was removed once built (its site frames
  needed a local web server); the board on "Sokki heute" comes from `tests/setup.spec.ts`.
