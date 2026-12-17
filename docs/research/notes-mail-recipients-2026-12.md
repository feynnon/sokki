# Who gets the notes mail: never a voice guess alone (Dec 2026)

Numbers only; the meetings, names and addresses are private and stay out of the repo.

## 1. The case (16 Dec 2026)

**Task given:** in a Google Meet call (the user and one external guest, calendar event with two guests) Sokki named the guest's voice after a known person who was neither in the call nor invited, and mailed that person the transcript and summary automatically. Robin: "We need better safety around accidentally sending out an email … we CAN see all the people in the call … and we know who was invited … double check the detected speakers against that." Propose rules for who gets the notes mail, what online calls can tell Sokki about who was there, what is safe without a calendar, and replay the user's past mails.

**Chain of causes (log of 16 Dec 2026, meeting folder deleted on request since):**

1. Call app names: Chrome took neither accessibility switch (`AXManualAccessibility` -25205, `AXEnhancedUserInterface` -25208), so Sokki saw no Meet window content: 0 caption spans, 0 names.
2. The guest's voice scored 0.604 to a known person (threshold 0.6), who wasn't on the guest list (`docs/research/speaker-voice-match-2026-12.md`).
3. The guest's own name went to a 9-second fragment ("the last unnamed speaker is the last invitee").
4. Recipients are every named speaker with an address (`src-tauri/src/meeting/mail.rs::speaker_addresses`, `meeting_mail::recipients::with_speakers`), however the name came about. The known person had an address on their profile and "Receives meeting summaries by email" on (the default).
5. The waiting line said "Notes go to <two names> at <time>" with nothing marking one name as a guess.
6. 15 minutes after the note, the mail went through Gmail to 2 addresses, transcript attached.

0.2.162 (P25) would have left this voice unnamed (0.70 for someone not invited). The recipient rule itself is unchanged: a match ≥ 0.70 to someone not invited still names the speaker and still mails them (11 such matches on the user's meetings, §2 of the voice-match note).

## 2. Meet names from the call app don't arrive

`call_speakers.json` exists for 2 of 22 recorded Meet/Chrome calls (27 Nov: 277 spans, 3 names; 2 Dec: 6 spans, 2 names). Every Meet call logged since 7 Dec reads "0 span(s) of 0 name(s)", and the log shows Chrome refusing both accessibility switches on 8, 10, 14, 15 and 16 Dec. Cause not yet known (see §5 sources); until it is fixed, Sokki has no in-call list of who was there for Meet.

## 3. Replay of every notes mail on the user's Mac (16 Dec 2026)

**Data:** `index.json` `mailed` (29 mails, 21 automatic, 41 recipients), each meeting's `invitees.json` / `event.json` (guest list), `slack.json` (huddle members), `call_speakers.json`, `speakers.json`, `voice-profiles.json`. Read only. A recipient counts as "on the list" when their address is on the guest list or in the huddle; "user-confirmed" when the speaker's voice is the very sample in that person's profile (old meetings have no `named_by`); everything else is "name only" (voice match, guest-list guess, or typed by the user without keeping the voice: old data can't tell these apart, so "held" below is an upper bound). The deleted 16 Dec meeting is added from the log (1 automatic mail, 2 recipients: the invited guest and the guess).

| Automatic mails (n = 22) | Mails | Recipients |
|---|---|---|
| All | 22 | 33 |
| With a guest list or Slack huddle | 16 | 27 |
| … recipient on the list | | 25 |
| … recipient not on the list (16 Dec guess; one person whose stored address differs from the invite's) | 2 | 2 |
| Without any list (4 in-person, 2 Slack calls before Slack was connected) | 6 | 6 |
| First-time recipients / first-time external | | 3 / 1 (the external one was invited) |

Voice similarity of the 6 no-list recipients to their own profile: 0.66, 0.76, 0.81, 0.81, 0.83, 0.89.

**What each rule would have done with the 22 automatic mails:**

| Rule | Unchanged | Held for a click (whole mail / one recipient) |
|---|---|---|
| Today | 22 | 0 |
| **A: list, call roster or user-confirmed; everyone else waits for one click** | 14 | 6 / 2 |
| B: list or call roster only, never by name | 14 | 6 / 2 (and no way to add someone who wasn't invited) |
| C: A, and hold every first-time external recipient | 13 | 7 / 2 |
| D: A, but a name counts when there is no list at all | 20 | 0 / 2 |
| E: A, but a voice ≥ 0.80 counts when there is no list | 18 | 2 / 2 |

Rule A and D both stop the 16 Dec mail. D keeps in-person mails automatic but sends whatever a voice guessed there.

## 4. Decision (Robin, 16 Dec 2026: rule A "ja!", design A "hört sich gut an")

Rule A with design A, built on branch `claude-r/notes-mail-safety` (report: Claude artifact linked from the board card): the mail goes by itself only to people on the guest list, in the huddle or call roster, or whose name the user gave or accepted (`named_by: user|me`, "Stimmt" in the speaker card, branch `claude-r/speaker-card-b`); everyone else stays out, shown in a second line with one "send to them too" click. Online, a participant list from the call counts like the guest list: the Slack huddle today; Meet and Zoom through `call_participants.json` (format `{source, complete, people:[{name,email}]}`, read and unit-tested here; written by `meeting/call_roster.rs` since call-roster, docs/research/call-roster-2026-12.md), and when there is one, a voice that matches someone not on it names nobody.

## 5. What online calls can tell about who was there (desk research, 16 Dec 2026)

**Task given:** which participant lists can a local recorder (no bot, no extension) read for Meet, Zoom, Teams and Slack, and how do other note takers pick mail recipients. Desk research only, nothing tested live.

- **Google Meet REST API:** `conferenceRecords.participants` lists everyone who joined (signed-in user id and display name, anonymous name, phone), with join and leave times. Scope `meetings.space.readonly` (sensitive: Google app verification). Since Feb 2025 every participant may query a conference's records; a record can be found by the calendar event's meeting code (`filter=space.meeting_code=…`). Needs a Workspace account; whether it works for meetings of another organisation or personal Gmail accounts is unverified.
- **Meet via Accessibility:** Chrome ignores `AXManualAccessibility` (Electron only; -25205). A third-party report (Nov 2026) says Chrome answers `AXEnhancedUserInterface` with -25208 but turns web accessibility on about 2 s later; Sokki logs the code and doesn't wait. Unverified on the user's Mac; check in a real call (P28).
- **Zoom:** tile and Participants-panel names are readable through Accessibility (layout undocumented; tiles missing while screen sharing). The past-participants API needs Pro, is reportedly host-only and leaves outside addresses empty.
- **Teams:** Graph attendance reports are organizer-only, work accounts only; the Mac app exposes its accessibility tree only while VoiceOver runs (developer reports).
- **Others:** Fathom, Fireflies, Otter, tl;dv, Gemini "Take notes for me" and Zoom AI Companion mail the calendar invite, also people who didn't attend; their safety is a default (Zoom: only the host; Gemini: only invitees in the organisation; Read.ai: internal and external by domain). None found that checks the invite against who was in the call or asks before mailing outside.

Sources: https://developers.google.com/workspace/meet/api/guides/participants · https://developers.google.com/workspace/meet/api/guides/conferences · https://developers.google.com/workspace/meet/release-notes · https://developers.google.com/workspace/meet/api/guides/authenticate-authorize · https://developers.google.com/workspace/calendar/api/v3/reference/events · https://chromium.org/developers/design-documents/accessibility · https://github.com/SSFSKIM/cua/issues/292 · https://developers.zoom.us/docs/api/meetings/ · https://learn.microsoft.com/en-us/graph/api/meetingattendancereport-list · https://techcommunity.microsoft.com/discussions/teamsdeveloper/enable-accessibility-tree-on-macos-in-the-new-teams-work-or-school/4033014 · https://support.google.com/meet/answer/14754931 · https://help.fathom.video/en/articles/7574785 · https://guide.fireflies.ai/articles/5256165363-how-to-configure-your-meeting-recap-email-settings · https://support.read.ai/hc/en-us/articles/24623561779347 · https://it.stonybrook.edu/help/kb/sharing-zoom-ai-companion-meeting-summaries

## Sources (sections 1–4)

- `sokki.log` 16 Dec 2026 14:59–15:55 UTC, logs 7–16 Dec 2026, `meetings/index.json`, meeting folders, `voice-profiles.json`, read only.
- `src-tauri/src/meeting/mail.rs` (`plan`, `speaker_addresses`, `send_inner`), `crates/meeting-mail/src/recipients.rs` (`recipients`, `with_speakers`, `address_for`), `src-tauri/src/meeting/call_speakers.rs`, `crates/meeting-chat/src/mac.rs` (`SpeakerWatch`, `meeting_windows`).
- `docs/research/speaker-voice-match-2026-12.md`, `docs/research/speaker-names-call-apps-2026-11.md`, `docs/research/notes-mail-delay-2026-12.md`.

## Dropped designs (16 Dec 2026)

B (the whole mail waits for a click when one name is a guess): the sure recipients wait without reason when the click is forgotten. C (recipients as tick boxes with their source): most precise, but the fullest line for a rare case. D (a warning card above the summary): hard to miss, but much room for a rare case. A keeps the sure mail on time and shows the guess with its reason and one click.
