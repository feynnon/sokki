# Telling the others in a call: what users expect (3 Dec 2026)

Task (card `chat-notice-design`, from the launch watch): Sokki can post one
line in the meeting chat when it starts recording (`meeting/chat_notice.rs`;
then `meetings.chat_notice_enabled`, default off; since 7 Dec
`meetings.chat_notice`, default `never`); anyone typing "stop" ends and
deletes the recording. Do Hacker News readers and users of bot-free
recorders want this? What do comparable tools do? Brief legal frame. Robin
(3 Dec): "eher nervig … wenn's ne kurze Nachricht ist, schon ok … off, by
default." Report for Robin: https://claude.ai/artifact/1kFgDWBRduUkAVhtURp3yc

## Result

- **HN:** in launch threads of bot-free recorders, about 3–5 % of comments
  are about the other people in the call (Yogurt Show HN 50454625, 119
  comments: ~5; Hyprnote Launch HN, 180: 2). Rough split over the threads
  read: 3 want a default notice or reminder, ~7 worry about consent or law,
  3 are annoyed, but by bots, not by a chat line, 0 say they don't care.
  Otter threads are almost entirely about consent.
- **Tools** (vendor help pages):

  | Tool | How the others learn | Default |
  |---|---|---|
  | Fireflies desktop (no bot) | chat line, audio announcement ~10 s in, camera watermark | on |
  | Granola | chat line, watermark; admins can enforce | off |
  | Jamie | chat line, retries 10 min | off |
  | Wispr Flow Notetaker | editable chat line (≤ 450 chars); asks the user to post by hand if it fails | off |
  | Krisp | chat message (Teams, Zoom, Meet) + audio prompt (1 Dec 2025) | not documented |
  | Fathom, tl;dv, Otter | visible bot, chat line, some pre-meeting mail | bot always visible |
  | Yogurt | reminder to the user only | on |
  | Superwhisper, Char/Hyprnote, Bluedot | nothing found | – |

  No other tool lets the others stop and delete the recording ("stopp").
- **Lawsuits:** *Chamberlain v. Granola* (N.D. Cal. 3:26-cv-07926, filed
  30 Jul 2026) is the first against a bot-free recorder. It attacks the
  opt-in design ("permits customers to enable 'one or both' features") and
  contrasts it with Fireflies, which notifies by default. Also running:
  *In re Otter.ai Privacy Litigation* (5:25-cv-06911, motion to dismiss
  granted in part), *Parrinello v. Fireflies* (3:26-cv-02479). Allegations
  only; no ruling on whether a chat line is enough.
- **Law:** about 11–15 US all-party states (California Penal Code § 632;
  Washington RCW 9.73.030 accepts an announcement "in any reasonably
  effective manner"). Germany § 201 StGB: GDD Kurzpapier 4 (2026) says
  carrying on after a notice counts as implied consent under criminal law;
  GDPR Art. 13 information and an explicit consent (if consent is the basis)
  need more than a chat line, for every tool.

## Conclusion

Default stays off (Robin). The research is a strong reason to make sure
every user sees the choice: the Granola suit targets exactly "off, findable
in settings". Recommended design: ask once, on the first recorded call
(canvas board A). Shorter line proposed: "Ich nehme lokal mit Sokki auf.
Nicht okay? Schreib „stopp“." (58 instead of 101 characters; "aufnehmen"
instead of "mitschreiben", because Sokki records audio).

## Decision (Robin, 3 Dec 2026: "passt, so wie vorgeschlagen")

- **Built: A.** Default off. On the first recorded call in an app Sokki
  can write in (Zoom, Teams, Meet), a row top right asks "Im Chat Bescheid
  sagen?" with the line itself under it, "Nein" / "Ja, immer", a gear to
  Settings; 20 s bar, no answer is no; never asked again
  (`meetings.chat_notice_asked`). Settings › Meetings shows the line.
- **Text:** "Ich nehme lokal mit Sokki auf. Nicht okay? Schreib „stopp“."
  (EN: "I'm recording locally with Sokki. Not okay? Type “stop”.").
  Replaces the 24 Nov text with "nichts geht in eine Cloud" and sokki.org.
- Robin asked whether Sokki reads the "stopp" itself: yes, through
  Accessibility while the chat panel stays open (tested in Zoom and Meet
  on 24 Nov); it stops, deletes, answers in the chat and shows a banner.
- **Dropped:** B (a "Chat" switch on every call row: a decision on every
  call and a wider row), C (settings only: nobody finds it, which is what
  the Granola suit attacks), D (a button in the recording pill: the pill
  changes shape during the recording).

## After the build: Robin's rounds (3–6 Dec 2026)

The built question (above) went back out of `meetings` before a release.

- **3 Dec, "Clutter!"** on the built row (two lines, "Nein", "Ja, immer",
  gear). Four slimmer placements: 1 the "Call in Zoom" row turns into the
  question after "Aufnehmen" (recommended), 2 a checkbox in the call row,
  3 a line over the first note afterwards, 4 a macOS notification.
- **3 Dec, wording:** "Im Chat Bescheid sagen?" isn't understood by someone
  who doesn't expect a chat line. Robin's idea: show the posted sentence
  itself ("Im Zoom-Chat posten: '…'? [Posten]"). Recommended: "Im
  Zoom-Chat posten?" over the line in quotes, button "Posten"; "Zoom"
  becomes "Teams" or "Meet".
- **6 Dec, Robin:** the row is right. But the default is a **reminder on
  every recorded call**, not a one-time question, and Settings offers two
  more choices: always post automatically, or never remind again. The gear
  in the row leads there. Four versions on the canvas, page "Offen"
  (boards `Chat-Hinweis-Erinnerung-1…4`): 1 one segmented control
  "Fragen · Immer · Nie" (recommended: all three visible, no contradictory
  combination, same control as "Modus: Auto · Halten · Tippen"), 2 two
  switches "Immer posten" / "Vorher fragen", 3 a dropdown "Jedes Mal
  fragen ⌄", 4 like 1, plus "Immer?" in the row right after "Posten".
- **Dropped with that:** placements 2–4 of 3 Dec (the call row's checkbox
  crowds the fullest row and asks before you know you'll record; the note
  line comes after the first call went out without a notice; macOS
  notifications show their button only on hover and are often muted), and
  the "ask once, then never" model (Robin wants the reminder by default).

- **6 Dec, Robin picked 3 for Settings:** a dropdown "Jedes Mal fragen
  (default) · Immer posten · Nie" in Settings › Meetings. Dropped: 1 the
  segmented control, 2 two switches (two controls for one choice, and both
  off needs explaining), 4 "Immer?" after "Posten" (one more moment top
  right in every call).
- **6 Dec, the row is "zu crowded" in the screen** (question + quoted
  line, 13 words, three text lines). Four shorter rows on "Offen"
  (`Chat-Zeile-1…4`): 1 only the sentence, shortened to "Ich nehme lokal
  mit Sokki auf. „stopp“ löscht." with "Sokki · Zoom-Chat" as the small
  label and "Posten" (recommended: still shows exactly what's posted, one
  line); 2 only the question "Im Zoom-Chat sagen, dass du aufnimmst?", the
  sentence on hover; 3 "Du nimmst auf" + button "Im Zoom-Chat sagen";
  4 a mini row "Im Zoom-Chat sagen? [Posten]", gear on hover (departs from
  the row norm).
- **7 Dec, Robin picked row 3** with "mitteilen" instead of "sagen": "Du
  nimmst auf" + one button "Im Zoom-Chat mitteilen" (built, `prompt.rs`
  `Kind::ChatNotice`). Dropped: 1 the sentence as the row (the shortened
  chat line was needed only to fit it), 2 the question alone (the line only
  on hover), 4 the mini row (departs from the norm: no "Sokki", gear only
  on hover). Also on 7 Dec: **the posted line is the user's to change**
  (`meetings.chat_notice_text`, a text field under the choice in Settings;
  empty = Sokki's), and **Sokki's line speaks to nobody as "du" or
  "Sie"**, so it suits calls of both kinds. Built: "Ich nehme lokal mit
  Sokki auf. Wer das nicht möchte, schreibt „stopp“." (was "Nicht okay?
  Schreib „stopp“."); English "I'm recording locally with Sokki. If
  that's not okay, type “stop”." Alternatives offered to Robin: "Nicht
  okay? Einfach „stopp“ schreiben.", "„stopp“ im Chat beendet die Aufnahme
  und löscht sie.", "Dieses Gespräch wird lokal mit Sokki aufgenommen. Bei
  Einwänden: „stopp“ in den Chat." A user's line that is itself just
  "stop" would end its own recording, so Sokki posts its own line then.
  Whoever had the old switch on keeps posting unasked (`always`, settings
  migration).
- **7 Dec, evening, after the build was merged (not yet released):** Robin
  turned the default back to off: "ich glaub ich will doch als default,
  dass die Meldung aus ist. Wir wollen den User nicht direkt nerven!"
  `meetings.chat_notice` defaults to `never`: no row, nothing posted until
  the user picks "Jedes Mal fragen" or "Immer posten" in Settings ›
  Meetings or on the Workflows page. Row, choice and line stay as built.
  sokki.org says "off by default" again (llms-full.txt).

### Which apps (6 Dec, from the code)

Sokki can post in Zoom and Teams (apps) and Google Meet in Chrome, Arc,
Edge and Brave (`crates/meeting-chat`, `Target::for_app`). It detects calls
in more apps (Slack, Webex, FaceTime, Discord, Safari, Firefox …,
`crates/meeting-detect/src/apps.rs`) but has no chat target there, so no
reminder shows. Slack huddles have their own message thread during the
call (Slack Help, "Use huddles in Slack",
https://slack.com/help/articles/4402059015315), so Slack could get the
same path later; not built or tested.

## Not verified

Product Hunt comments; Krisp's default; Otter's and Fathom's chat defaults;
whether Superwhisper, Char/Hyprnote or Bluedot notify; Meet's banner wording.

## Sources

- HN: https://news.ycombinator.com/item?id=50454625, 50457825, 50462406,
  50465134, 44725708, 44725798, 44952437, 44454688, 49247591, 47750792,
  34222230
- https://guide.fireflies.ai/articles/3917896272-how-consent-notifications-work-on-the-fireflies-desktop-app
- https://docs.granola.ai/help-center/managing-your-account/automatic-consent-messaging
- https://docs.meetjamie.ai/getting-started/meeting-chat-compliance-notice
- https://docs.wisprflow.ai/articles/3808660402-the-meeting-recording-consent-notice-how-it-s-posted-and-how-admins-control-it
- https://krisp.launchnotes.io/announcements/ann_CUiEGnbhwQ5YU
- https://help.fathom.video/en/articles/12625089
- https://intercom.help/tldv/en/articles/12109041-consent-collection
- https://learn.microsoft.com/microsoftteams/recording-transcription-custom-message
- https://workspaceupdates.googleblog.com/2026/04/require-explicit-consent-for-take-notes-with-Gemini-recordings-and-transcripts-in-Google-Meet.html
- https://justia.com/50-state-surveys/recording-phone-calls-and-conversations
- https://app.leg.wa.gov/RCW/default.aspx?cite=9.73.030
- https://www.gdd.de/wp-content/uploads/2026/01/GDD-Kurzpapier-4-Gespraechstranskription.pdf
- https://storage.courtlistener.com/recap/gov.uscourts.cand.475308/gov.uscourts.cand.475308.1.0.pdf
- https://btlaw.com/en/insights/alerts/2026/what-the-granola-class-action-means-for-companies-building-and-deploying-conversation-capture-tools
- https://storage.courtlistener.com/recap/gov.uscourts.cand.454675/gov.uscourts.cand.454675.68.0.pdf

## Tests (3 Dec 2026)

- `tests/chat-notice.spec.ts` (headless, fake app): the question row in
  German and English fits its 568 × 104 window with title and line whole;
  "Ja, immer", "Nein", the gear and the X send yes, no, settings, no; the
  bar drains; Settings › Meetings shows the line and its switch also saves
  `chat_notice_asked`.
- Rust: the settings line equals the posted line (de, en), the line has at
  most 60 characters, and it is not itself a "stop".
- Test app in test mode, a pretend Teams call (`CHAT_ASK=yes|no|none
  scripts/test-meeting.sh`, made-up speech): yes → saved on + asked, Sokki
  then tried to post (the test app has no Accessibility, so nothing was
  posted and the failure banner was logged); no and no answer → saved off +
  asked. The question came 1–2 s after the recording started.

## Tests (7 Dec 2026, the build of Robin's picks)

- `tests/chat-notice.spec.ts` (headless, fake app, 9 tests): the row in
  German and English fits its 488 × 84 window with nothing cut; "Teams"
  and "Meet" in the button; "Im Zoom-Chat mitteilen", the gear and the X
  send post, settings, no; the bar drains. Settings: "Jedes Mal fragen" by
  default with Sokki's line in the field; a choice saves `chat_notice`; an
  own line saves on one line, "Sokkis Satz wiederherstellen" and an emptied
  field save "". The gear event lands at the choice and marks it; the
  Workflows page has the same list. Whole suite: 411 passed.
- Rust (7 tests): the German line has no "du"/"Sie" forms, the own line
  (one line, at most 300 characters, a bare "stop" falls back to Sokki's),
  the migration (switch on → `always`, off → `ask`, a choice is kept), the
  meeting key doesn't answer the chat row, a withdrawn row ends as "gone".
- Test app in test mode, a pretend Teams call, made-up speech (`say`),
  `CHAT_ASK=post|no|settings|window scripts/test-meeting.sh`: post → Sokki
  tried to post (the test app has no Accessibility, so the failure banner
  was logged), no and settings → nothing posted, window (row up, nobody
  answers, recording ends after 12 s) → "Meeting prompt withdrawn", "gone".
  The row came 1 s after the recording started. Posting into a real Zoom,
  Teams or Meet chat needs a call with Accessibility; that part
  (`crates/meeting-chat`) was worked out in real Zoom and Meet calls on
  24 Nov (commits f8b5252c8–f14e0f2ca) and is unchanged here.

## 2026-12-08: the button's words

Task (Robin, 8 Dec 2026): "'tell th meet chat' is very awkward. just 'post
it to the chat' in english, and let's look at german variations of that as
well … The user knows in what kind of meeting he is." The button lost the
app name in every locale. EN "Post it to the chat"; DE recommended "In den
Chat posten" (same verb as "Immer posten" and "In den Slack-Huddle
posten"), next to "Im Chat posten", "In den Chat schreiben", "Im Chat
Bescheid geben" (report: https://claude.ai/artifact/PZ7sh98sBmJs6sNTZriNrv).
How the call apps word it in German: Google Meet's help says
"Chatnachrichten … senden" (support.google.com/meet/answer/12389066?hl=de),
Zoom says "Meeting-Chat" (zoom.com/de/blog/zoom-team-chat-vs-in-meeting-chat/),
Teams "Senden" in the meeting chat (support.microsoft.com, "Chat in
Microsoft Teams meetings"); none has a fixed German button with "posten".
The settings title and the workflow step moved to "posten" too.

Robin's pick, 8 Dec 2026: "Im Chat Bescheid geben finde ich gut" (option 4,
not the recommended "In den Chat posten"). The settings title ("Im
Call-Chat Bescheid geben, dass du aufnimmst") and the workflow step ("Im
Meeting-Chat Bescheid geben") follow it. Dropped: "In den Chat posten",
"Im Chat posten", "In den Chat schreiben".
