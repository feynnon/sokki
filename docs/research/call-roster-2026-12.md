# Who was in the call: Meet names via Accessibility, the Meet API, Zoom tiles (Dec 2026)

Numbers only; Robin's meetings, names and addresses stay out of the repo. Test calls used made-up guests ("Lena Testgast", "Jonas Probe") on the backstage stage Chrome, never Robin's windows.

## 1. Task

16 Dec 2026: in a Meet call Sokki named the external guest's voice after a known person who was neither in the call nor invited (cosine 0.604) and mailed them the notes (`notes-mail-recipients-2026-12.md`). Robin: "for a google meet, we CAN see all the people in the call … double check the detected speakers against that." Build a per-meeting list of who was in the call, fix why Meet names stopped arriving (P28), and make a voice match to someone not on a complete list impossible.

## 2. Why Meet names stopped (P28), measured 16 Dec 2026

Setup: Chrome 159.0.8154.60, macOS 26.7.3, a separate Chrome on the backstage stage (own profile), a Meet call with the host and two anonymous guests. Robin's log 8–16 Dec: 9 Meet calls, each "0 span(s) of 0 name(s)"; 0 times "turning on captions". Chrome on the Mac was 157 until at least 18 Nov (157.0.8103.80 folder), 159 since 15 Dec; Meet names last worked on 2 Dec (logs before 8 Dec are rotated away, so 158's date is unknown).

| Step | Result |
|---|---|
| `AXManualAccessibility` = true | -25205 (Chrome doesn't know it; Electron's) |
| `AXEnhancedUserInterface` = true | -25208, reads back true; chrome://accessibility: native, web, screen reader all off after 17 s; window tree 63 elements, no `AXWebArea` |
| false, 3 s, true again | same, all off for 12 s |
| read `AXRole` of the application element | at once native + web on; the tab shown at that moment: `AXWebArea` with 211 elements (leave button, captions toggle, tile names, People button) |
| a tab in the background at that moment | stayed without a web tree (native/web false for that page); a tab loaded afterwards had one |
| press on web content in that mode | the elements offer only `AXShowMenu`, `AXScrollToVisible`; `AXPress` answers 0, no click event reaches the page (link, button) |
| Robin's log 16 Dec | the Meet window (leave button) was found 12 s after the start, then never a caption region: Meet's captions button no longer exists under its old name |

Meet's toolbar now has a toggle "Untertitel und Übersetzung" / "Captions and translation" (`aria-haspopup=dialog`); the dialog holds "Untertitel aktivieren" / "Turn on captions" and, once on, "Turn off live captions". The caption region is still labelled "Captions".

Chromium's code (main, `chrome_browser_application_mac.mm`): `accessibilitySetValue:forAttribute:` reacts to `AXEnhancedUserInterface` with a 2-second debounce, and `accessibilityRole` turns on `kNativeAPIs` (Sonoma refinements) "as Apple recommends for Voice Control". The setter apparently isn't reached any more on this Chrome/macOS (AppKit answers -25208 itself); third-party reports from Nov 2026 still saw it work on Chrome 156/157.

**Fix:** `wake_web_accessibility` reads the app's role first; `AXEnhancedUserInterface` once per process as a fallback for older browsers (setting it again restarts Chrome's 2 s wait). The captions flow opens the new menu, presses "turn on captions" and closes the dialog; when the browser offers no press it says so in the log and leaves captions alone (P29).

## 3. Roster from the call window (meet_ax, zoom_ax)

Measured in the test call (3 people): the People panel, when open, is an `AXList` "Teilnehmer"/"Participants" with one group per person (name, "(Ich)", "Organisator"/"Besucher"); people waiting to be let in sit in another region ("Teilnahmeanfrage läuft"). The tiles in `AXLandmarkMain` hold one text each, the name. `SpeakerWatch::roster` reads both every 5 s (the main area without the caption region and side panels), drops "(…)" notes, "Ich"/"You", texts with digits; result in the test: all 3 names, and the meeting code from the address bar. Not complete: tiles off screen (large calls, screen sharing) and people who leave between reads are missed. Zoom: the first part of each tile's accessibility text ("Name, Computer audio unmuted"); not checked in a live Zoom call.

## 4. Google Meet REST API (desk research, 16 Dec 2026)

- `GET /v2/spaces/{meetingCode}` → `activeConference.conferenceRecord` while the call runs; `GET /v2/conferenceRecords?filter=space.meeting_code = "…"` ("only returns conferences where you're the meeting organizer"); `GET /v2/{record}/participants?pageSize=250` (`signedinUser {user, displayName}`, `anonymousUser`, `phoneUser` with a partly hidden number; `earliestStartTime`, `latestEndTime` null while in the call).
- Scope `meetings.space.readonly` (sensitive: app verification, no security assessment); the only narrower scope covers spaces the app created.
- Since 7 Feb 2025 "all meeting participants can now query … the conference records … and the participant records". Records exist from the conference's start and are deleted 30 days after it ends; no stated delay after the call.
- Unknown until tested with a real account: personal Gmail accounts (the quickstart says "A Google Workspace account"), a guest in another organisation's meeting, `list` as non-organizer.
- Addresses: `users/{id}` works with the People API, but an address comes back only with more sensitive scopes and not for everyone ("profile information might not be available for all participants"). Sokki takes the address only from the guest list, where exactly one guest has that exact name.
- Calendar `conferenceData.conferenceId` of a Meet event is the meeting code; Sokki reads it from the event's Meet link.
- Quota: 600 reads per minute per user; one call costs 2–3 reads.

**Built:** `meeting_mail::meet` (URLs, parsing, record choice), `call_roster.rs` asks once when processing starts, before voices are named; any connected Google Calendar account (the event's own first). Asked for only from test users when they connect Google Calendar until Google reviews the scope (`MEET_VERIFIED`).

## 5. The rule

`voices::match_voice_in_call`: with a complete list (`complete: true`), the closest known voice of a speaker on the call's sound names the speaker only if that person is on it (by their address, else by name, short forms included: "Lena V." and "Lena" count for "Lena Vogt"; microphone speakers are exempt, since people in the room aren't on a call app's list); otherwise "Speaker N", whatever the similarity. On the list in full (name or address) but not invited: the normal 0.6 threshold (being in the call outweighs the invitation). On the list only by a short form ("Alex" for a known "Alex Berg"): not ruled out, but someone not invited still needs 0.70 (a stranger named Alex at 0.62 stays unnamed, the P25 case). Google's list counts as complete only if every page was read (at most 20 × 250). All records that overlap the recording are read (a call everyone left and joined again is a second record). Without a complete list: as before (0.70 for someone not invited). Names from the call app and the "last invitee" naming also need the list when it is complete. Proposals follow the same list. Each voice decision logs: similarity, runner-up, guest list, call list, needed, named or not (no names).

## 6. End-to-end test, 16 Dec 2026 (test app, made-up voices and names)

`scripts/test-meeting.sh` with `MEET_API=` (a made-up Meet answer) and `KEEP_MEETINGS=1`, one call voice (macOS `say`), first named by hand and kept as a known voice:

| Run | Call list | Voice similarity | Result |
| --- | --- | --- | --- |
| 1 | none | n/a | named by hand, voice kept |
| 2 | complete, without that person | 0.999 | left unnamed (needed: inf); before the fix still offered as a proposal |
| 2b | same, after the proposal fix | 0.997 | left unnamed, no proposal ("1 proposed name(s) not on the call's list") |
| 3 | none (control) | 0.998 | named (needed 0.60) |
| 4 | complete, with that person | 0.998 | named |

`call_participants.json` was written as `meet_api`, `complete: true`, 2 people, 0 with an address, before naming; the lookup itself took 0 ms (file instead of Google).

## Sources

- https://developers.google.com/workspace/meet/api/guides/participants · https://developers.google.com/workspace/meet/api/guides/conferences · https://developers.google.com/workspace/meet/api/reference/rest/v2/conferenceRecords · https://developers.google.com/workspace/meet/api/reference/rest/v2/conferenceRecords.participants/list · https://developers.google.com/workspace/meet/api/reference/rest/v2/spaces/get · https://developers.google.com/workspace/meet/api/guides/authenticate-authorize · https://developers.google.com/workspace/meet/release-notes · https://developers.google.com/workspace/meet/api/guides/limits · https://developers.google.com/workspace/meet/api/guides/quickstart/python · https://developers.google.com/people/api/rest/v1/people/get · https://developers.google.com/workspace/calendar/api/v3/reference/events
- https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/chrome_browser_application_mac.mm · https://chromium.googlesource.com/chromium/src/+/34d5b59a67da7b0ea1a3eb90835467eb63e7262e · https://github.com/SSFSKIM/cua/issues/292 · https://github.com/trycua/cua/pull/7410 · https://github.com/xa11y/xa11y/issues/511
- Robin's `sokki.log` 8–16 Dec 2026 (counts only), `chrome://accessibility` and AX dumps of the stage Chrome, 16 Dec 2026.
