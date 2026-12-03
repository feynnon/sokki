# Research: asking again for "Help improve Sokki"

**Date:** 3 Dec 2026. Card `optin-nudge`. Built on branch
`claude-r/optin-nudge` the same day (Robin: build now; when it ships is the
release manager's and CEO's call).

**Task (Robin, 3 Dec, via the CEO thread):** people who have "Help improve
Sokki" off are asked now and then to turn it on. "No" is as easy as "Yes".
Whoever turns it on or buys the supporter licence is never asked again. No
"data or pay": the licence only ends the reminder, it is never the
alternative to consent. Off stays the default. Check legally how often and
when Sokki may ask, design four versions, and say how to measure the opt-in
rate without tracking the people who said no.

## Result in short

- Asking again after a "No" is allowed, but rarely. No German authority or
  court names an interval. The numbers that exist: CNIL 6 months (good
  practice), the Commission's Digital Omnibus proposal 6 months, the
  Council's text 4 months (not law yet).
- The EDPB names asking again and again a dark pattern ("Continuous
  prompting"); it can make consent not freely given (Art. 7(3)/(4) GDPR).
- Comparable careful products ask **once** (KDE Plasma after 5 starts,
  Ubuntu at install, JetBrains once; JetBrains apologised publicly when a
  bug showed the dialog on every start in 2021).
- A ping on "prompt shown" or "No" would itself need consent under § 25
  TDDDG (no ID doesn't help: DSK Rz. 26). Measure only on the opt-in side.

## Rules for the build (recommended)

1. **First ask** not in the first week after install (CEO brief: launch users
   aren't pushed in their first week), not before the 5th app start, at least
   30 s after launch, and only right after a finished meeting or dictation.
   (KDE: 5 starts, 30 s; Recital 32 and EDPB 05/2020 para 82: "not
   unnecessarily disruptive".)
2. **Never** while recording, dictating or processing, not at start (setup
   asks once, Robin's decision below), not together with another card, message or notice (same rules as
   the star card, `src/components/StarCard.tsx`).
3. **Yes and No are equal**: same size, same colour, one click each, nothing
   pre-selected, the "What's shared" sheet one click away. (Art. 7(3) GDPR;
   DSK OH Digitale Dienste Rz. 58–59 "gleichwertig"; Planet49.) No answer,
   X or "No" all count as no.
4. **At most 2 asks in total**: the first, and after a "No" at the earliest
   6 months later a second. After that only the switch under Your data.
   (CNIL 6 months; Omnibus proposal 6 months; KDE asks once; EDPB
   "Continuous prompting".) Robin's "now and then" is met by the second ask;
   more than two would be hard to defend.
5. **Never asked**: who has it on; who holds a supporter licence; who turned
   it off themselves after having had it on (inferred from Art. 7(3): a
   withdrawal must not be pushed back). The licence is never offered in the
   ask, and the ask never mentions money (EDPB Opinion 08/2024 on pay or
   consent).
6. **A new question** only if what is shared changes in substance (new
   purpose or new fields); that resets the count.
7. **"Yes" changes only the one switch** "Help improve Sokki", set by the
   user's click, logged like every consent change (rule from the session
   fixing the share switch that turned itself off, card
   `share-switch-reset`: consents are changed only by the user, one at a
   time). Today `voice_data::set_choices` writes all three switches at once;
   the ask must use a single-switch setter. "No" writes nothing to the
   consent config, only the local ask state (`asked_at`, `asks`).

## The four versions (canvas page "Offen")

| | Where | For | Against |
|---|---|---|---|
| **A · Card after a finished note (recommended)** | Bottom right, where "Enjoying Sokki?" sits, after a finished meeting or dictation | Same place and rules as the star card (no new pattern); a calm moment right after Sokki delivered; reaches everyone | It still pops up |
| B · Only in Your data | The "Sharing" row on the start page turns into the question | Never pops up | Only seen by people who open Your data; few answers expected |
| C · In the finished note | A row above the summary of the new note | Belongs to what Sokki just delivered | Pushes the content down where one reads; no note header for dictations |
| D · Only after an error | Under an error or warning notice: "Report errors like this from now on?" | The benefit is obvious then | Reaches only people with errors, skews the usage data, asks in an annoyed moment; could be added to A as an earlier trigger |

Card text (A, D): "Sokki mit besser machen? Einmal am Tag gehen Fehler und
Nutzung an Sokki, unter einer zufälligen ID. Nie deine Aufnahmen und nie,
was du sagst." Link "Was geteilt wird" opens the existing sheet. Under it:
"Ein Nein gilt. Sokki fragt höchstens noch einmal, frühestens in 6 Monaten."
Buttons "Nein" / "Ja, teilen". The English text gets written with the build
and shown to Robin word for word before shipping (consent model rule).

## Robin's decisions (3 Dec 2026)

- **Version A** (card after a finished note), shorter: title "Sokki besser
  machen?", the line "Ein Nein gilt …" removed. B (only in Your data), C (a
  row in the note) and D (only after an error) were dropped: B reaches few
  people, C pushes the note down and has no place in dictations, D only
  reaches people with errors. Their boards were deleted from the canvas.
- **Also built:** (1) ask once in setup; it counts as the first of the two
  asks. (2) "Send this error to Sokki?" on an error notice, and after a
  crash at the next start: sends that one report (consent for this case,
  as Audacity 3). (3) Two switches instead of "Help improve Sokki": "Send
  error reports" and "Share usage". (5) "N Macs help already" in the card,
  and a changelog line for fixes found through reports. Not wanted: (4) a
  plain-text preview of the daily report.
- **Final (Robin, 3 Dec 2026, "perfect, let's go"):** version A4: A3's
  look (bigger title, wider blue button) but "Nein" a real, readable button
  of the same height; text "Teile Metadaten über deine Nutzung und Fehler,
  unter einer zufälligen ID. Nie deine Aufnahmen."; buttons "Nein" / "Ja,
  teilen"; no "N Macs help" line. Setup: in the footer of "Wofür nutzt du
  Sokki?" (setup 1). Error: in the notice (error 1). Dropped: A2 (Robin
  liked A3's look better), A3 as drawn (greyed-out "Nein": not an equal
  choice), setup 2–4 (own step, "All set" only, two ticks), error 2–4 (own
  card, footer link only, "Always send").

## How strongly may "Ja" stand out?

Robin wanted "Ja!" bigger and coloured and "Nein" greyer. Research, 3 Dec:

- **Fine:** a different colour alone. DSK OH Digitale Dienste v1.2
  Rz. 130: "Allein eine unterschiedliche Farbwahl muss nicht zwangsläufig
  dazu führen, dass die Freiwilligkeit abzulehnen ist"; Rz. 127: no general
  standard on colour, size or contrast, nudging "nicht generell
  unzulässig". CNIL FAQ Q39: design is up to the publisher as long as it
  doesn't mislead or make refusing harder. EDPB Cookie Banner Taskforce
  para 17: case by case.
- **Forbidden:** a "Nein" that can't be read or doesn't look like a button.
  Taskforce para 18 (contrast so low the text is unreadable: "manifestly
  misleading"); DSK Rz. 131 (practically unreadable through contrast or
  font size: not equal, not freely given); LG Rostock 15.09.2020, 3 O 762/19
  (reject button "gar nicht als anklickbare Schaltfläche zu erkennen" next
  to a green accept button).
- **The safe harbour:** DSK Rz. 135, both options "in Größe, Farbe, Kontrast
  und Schriftbild vergleichbar". Several mild nudges add up (Rz. 128).
  EDPB 03/2022 counts wording that makes users feel good or guilty as
  emotional steering, so no "!".
- **First built (A2), replaced by A4:** "Ja" the blue primary button, "Nein" a button of the
  same size with a border and readable text, no "!". **A3** (Robin's wish
  1:1: bigger "Ja!", grey smaller "Nein") is drawn with its risk: consent
  given that way could be invalid, and the reports unusable.
- Not verified: court rulings on colour alone (none found), the Danish,
  Irish, Dutch and Bavarian texts, BVwG W171 2303402-1/7E in the original.
- Sources: https://datenschutzkonferenz-online.de/media/oh/OH_Digitale_Dienste.pdf ·
  https://www.edpb.europa.eu/system/files/2023-01/edpb_20230118_report_cookie_banner_taskforce_en.pdf ·
  https://www.edpb.europa.eu/system/files/2023-02/edpb_03-2022_guidelines_on_deceptive_design_patterns_in_social_media_platform_interfaces_v2_en_0.pdf ·
  https://cnil.fr/fr/cookies-et-autres-traceurs/regles/cookies/FAQ ·
  https://www.ra-plutte.de/lg-rostock-unzulaessige-gestaltung-von-cookie-bannern/ ·
  https://www.dr-datenschutz.de/oebvwg-optionen-im-cookie-banner-muessen-gleichwertig-sein/

## What was built

- `src-tauri/src/optin.rs`: when to ask (unit tests for every rule); ask
  state in `optin.json`, apart from the consents. "Yes" goes through
  `voice_data::set_choice`, one switch at a time, logged.
- `voice_data.rs`: `errors` next to `improve`; a config from before reads
  `errors = improve` (test `help_improve_becomes_two_switches`). The daily
  report carries only the parts the user agreed to, plus `consent` and, the
  first time, `optin: {source, ask}`.
- `send_one_report`: one error or crash under a fresh random id, to the
  counter's `/usage`, `kind: "error_report"`; the counter relays it to
  PostHog as `app_error_report` (counter test).
- The card never asks the counter anything: "N Macs" comes from the last
  `/total` read of the 6-hourly message check, since every `/total` read is
  counted and a read per card would count the asks.
- Frontend: `OptinCard`, `CrashCard`, the row in setup's footer
  (`Purpose.tsx`), "Diesen Fehler an Sokki senden?" in `NoticePanel`, two
  switches in Settings. Tests: `tests/optin.spec.ts`, `tests/setup.spec.ts`.
- **End to end** (3 Dec, PASS): `scripts/night/test-optin.sh` in the test
  app "Sokki Test Optin", off-screen, through Accessibility: a config from
  before the split shows both switches on; with both off the card shows,
  "Ja" turns both on (logged, `optin.json` says ask 1); turning one off in
  Settings changes only that one and sets `turned_off`. Nothing reaches the
  counter (`SOKKI_TEST_NO_COUNTER`). The first Accessibility press on a
  switch right after Settings opens is sometimes lost; the script presses
  again (mouse clicks in Playwright are not affected).
- **Changelog:** a release-notes bullet for a fix that came from error
  reports ends with "Found thanks to your error reports." Plain text, so it
  reads the same in the app's What's New and on sokki.org/changelog.

## Measuring

- **Opt-ins per ask:** the first daily report after "Yes" carries
  `optin_source` (`ask` / `settings` / `setup`), `ask_number` (1 or 2) and
  `ask_version` (A–D). That report is covered by the consent.
- **No ping for "shown" or "No".** A "No" never leaves the Mac; the ask
  count stays in a local file.
- **Rate:** opt-ins via ask n in a week, divided by the apps that were due
  for ask n. The second number is an estimate: daily running apps on a
  version with the ask (the update-feed count, 40d51378) minus those already
  reporting. A cohort estimate, not an exact rate; good enough to compare
  versions or the second ask against the first.
- **Uninstalls:** Sokki can't see them. Proxy: the daily running apps per
  version in the update feed. A drop after the release with the ask beyond
  the usual curve is the warning sign.
- **Annoyed "No":** only from what people write (GitHub issues, feedback
  mails, launch comments). Search them for the ask for 4 weeks after the
  release. One clear complaint about being nagged is a reason to drop the
  second ask.

## Side finding: the update-feed count needs a written reason

DSK OH Digitale Dienste Rz. 22 names automatic update functions as a case
where § 25(1) TDDDG can require consent. The count through the update check
(0.2.113, no consent) needs a written § 25(2) Nr. 2 argument: the user wants
updates, the request has no ID, nothing is stored on the Mac, it only counts.
DSK Rz. 88 accepts a simple counter "durch das keine weiteren Nutzerdaten
erfasst werden"; Rz. 90 says even that is "nicht per se" part of the basic
service. Not decided here; flagged to the CEO.

## How others do it

| App | Default | Asks? | Again? |
|---|---|---|---|
| KDE Plasma (KUserFeedback) | off | once, after 5 starts, 30 s after launch | no (library default −1: never) |
| KUserFeedback library | – | after N starts or minutes of use | only if nothing was enabled, at a set interval |
| JetBrains IDEs | off (release) | once | no; a 2021 bug repeated it, JetBrains apologised |
| Ubuntu Insights | off (18.04 was pre-ticked) | at install | only on a new system |
| Firefox, Thunderbird, VS Code, Homebrew | on (opt-out) | a notice, no question | – |
| Audacity 3 | error reports opt-in | each time a report would be sent | – |
| Obsidian | no telemetry | – | – |
| Apple Mac Analytics | asked in setup | once | settings only |
| Raycast | not verified | – | – |

## Sources

- GDPR Art. 7: https://gdpr-info.eu/art-7-gdpr/ · Recital 32: https://gdpr-info.eu/recitals/no-32/
- EDPB Guidelines 05/2020 on consent (paras 80, 82, 87–88, 111): https://www.edpb.europa.eu/system/files/documents/files/file1/edpb_guidelines_202005_consent_en.pdf
- EDPB Guidelines 03/2022 on deceptive design patterns v2.0 ("Continuous prompting"): https://www.edpb.europa.eu/system/files/2023-02/edpb_03-2022_guidelines_on_deceptive_design_patterns_in_social_media_platform_interfaces_v2_en_0.pdf
- EDPB Cookie Banner Taskforce report (no re-ask interval): https://www.edpb.europa.eu/system/files/2023-01/edpb_20230118_report_cookie_banner_taskforce_en.pdf
- EDPB Guidelines 2/2023 on Art. 5(3) ePrivacy, para 33: https://edpb.europa.eu/system/files/2024-10/edpb_guidelines_202302_technical_scope_art_53_eprivacydirective_v2_en_0.pdf
- EDPB Opinion 08/2024 (pay or consent): https://www.edpb.europa.eu/node/7488_en
- DSK OH Digitale Dienste v1.2 (Rz. 7, 22, 26, 58–59, 78, 88, 90): https://datenschutzkonferenz-online.de/media/oh/OH_Digitale_Dienste.pdf
- § 25 TDDDG: https://www.gesetze-im-internet.de/ttdsg/__25.html
- CJEU Planet49 (C-673/17): https://curia.europa.eu/jcms/upload/docs/application/pdf/2019-10/cp190125en.pdf
- CNIL, re-asking after a refusal: https://cnil.fr/fr/cnil-direct/question/cookies-si-jai-refuse-ses-cookies-un-site-web-peut-il-me-redemander-de-les
- Digital Omnibus (secondary): https://www.heuking.de/de/news-events/newsletter-fachbeitraege/artikel/cookie-einwilligung-nach-dem-digital-omnibus-geplante-aenderungen-und-technische-umsetzung.html · https://cookie-script.com/privacy-laws/eu-digital-omnibus-cookie-reform
- KDE telemetry policy: https://community.kde.org/Policies/Telemetry_Policy · KUserFeedback provider: https://invent.kde.org/libraries/kuserfeedback/-/raw/master/src/provider/core/provider.h
- JetBrains: https://www.jetbrains.com/help/idea/settings-usage-statistics.html · https://blog.jetbrains.com/idea/2021/03/incident-the-data-sharing-dialog-repeatedly-appearing/
- Ubuntu Insights: https://discourse.ubuntu.com/t/ubuntu-insights-how-telemetry-is-changing-on-ubuntu-desktop/73442
- Firefox: https://support.mozilla.org/kb/technical-and-interaction-data · VS Code: https://code.visualstudio.com/docs/configure/telemetry · Homebrew: https://docs.brew.sh/Analytics · Audacity: https://www.audacityteam.org/desktop-privacy-notice/ · Obsidian: https://obsidian.md/privacy · Apple: https://support.apple.com/guide/mac-help/mh27990

Not verified: the 2021/2022 DSK versions (only v1.2 read), Beck/Taeger
commentary, Raycast's setting, the official Omnibus text.
