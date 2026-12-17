# Posting into a call's chat: what broke in Meet, and every route (Dec 2026)

Numbers only; Robin's meetings stay out. Test calls ran on the backstage stage Chrome (own profile, fake camera and microphone, sound muted), with made-up lines, never in Robin's windows or calls.

## 1. Task

17 Dec 2026, Robin: "Posting to chat in google meets just now didn't work - please let an agent check that, and for all meeting tools and platforms, in background." Find the cause in the log, fix it with a test that fails before and passes after, map every place Sokki posts into a call, and make a failed post visible.

## 2. Cause (Robin's log, 17 Dec 2026, Sokki 0.2.164, Chrome 159)

Chat notice posts in Robin's log: posted in Google Meet on 14 and 15 Dec; on 17 Dec "not posted: the message was not sent". The steps that morning:

| Step | What Sokki did |
|---|---|
| 1 | woke Chrome's web accessibility, opened Meet's captions menu, turned captions on (new in 0.2.164, P28) |
| 2 | looked for the chat field: two inputs, a combo box "In der Videokonferenz gesprochene Sprache" = "Deutsch" (the captions language) and a text area "Verlauf ist aktiviert"; neither name had a chat word |
| 3 | pressed "Mit allen chatten" to open the chat; it was already open, so the press closed it |
| 4 | the only input left was the captions combo box; Sokki took it as the chat field |
| 5 | the box held "Deutsch"; ⌘A and Delete did not empty it; "the field would not empty; not sending" |

Three faults:

1. **The field's name.** With a Workspace account, Meet's chat is a Google Chat conversation ("continuous meeting chat", Workspace Updates, Nov 2025); its field is named after the history switch, "Verlauf ist aktiviert", not "Nachricht senden" (a personal account's Meet, measured on the stage: "Nachricht senden"). Sokki's list of chat words had neither "verlauf" nor "history".
2. **A combo box as a chat field.** Since 0.2.164 Sokki turns Meet's captions on for speaker names, and Meet then shows the captions language box. A lone input counted as the chat field even when it was a combo box. On the stage, the old code failed all three cases below because of it, also with a personal account's chat closed.
3. **Closing an open chat.** Meet's chat button is a toggle (`aria-expanded`, read as `AXExpanded`); Sokki pressed it (and Meet's shortcut ⌃⌘C toggles too) whenever it didn't know the field.

Found on the stage, a fourth: when the keys never reached the field (the browser lost the front while Sokki typed), Sokki still pressed Return, saw an empty field, and logged "posted". A post could fail without anyone knowing.

## 3. Fix (branch claude-r/call-chat-post)

- `meeting_chat::pick_chat_field`: a named field first (now also "verlauf ist" / "history is"; other languages' names for the switch are added once seen), else the window's only input, or the only text area beside pickers, else a combo box named like a chat field. A combo box never makes a lone field ambiguous and is never taken unnamed.
- `open_chat`: a chat button with `AXExpanded` true means the panel is open; Sokki waits up to 3 s for its field, then leaves it (no press, no shortcut) and answers "no chat field", which it retries. A press that opened the panel late also skips the shortcut.
- `send`: when the field shows nothing or only the start of the line after typing, Sokki takes back what arrived (only if something did) and answers `PostError::NotTyped` (retried; a field whose text can't be read is sent as before), instead of sending a fragment or counting an empty field as sent; a line the app rewrote (an emoji, a quote) is sent. Robin's two posts that went through (14 and 15 Dec) showed the whole line, so this check costs nothing there. A panel that just opened gets 0.5 s before typing.
- `chat_notice.rs`: a post that fails for good raises the notice `ChatNoticeNotPosted` (source `chat`; one button to Accessibility when that is missing) besides the banner, only while the call is still recorded; the next post that goes through, or the next call Sokki posts into, clears it; the person can also dismiss it.

## 4. Tests

- Unit: `crates/meeting-chat` `chat_field_choice` (Robin's two inputs, English, personal account, Zoom and Teams names, only the captions box left). Fails to compile before (no `pick_chat_field`); the old rule gave no field for Robin's pair and the captions box once the chat closed.
- Stage: `scripts/stage/test-chat-post.sh [closed|workspace|unnamed]`. A Meet call of its own on the stage Chrome, captions on, each case posts a made-up line through the real code path (`cargo run --example chat`, `MEETING_CHAT_PID` = the stage Chrome), then checks that the page shows the line and the chat is still open. `CHAT_BIN=<old build>` runs an older build.

| Case (17 Dec 2026) | Before (meetings e8d7cd13b) | After |
|---|---|---|
| closed: chat closed, captions on | FAIL: took the captions box, "draft in field" | PASS ×8 |
| workspace: chat open, field "Verlauf ist aktiviert" | FAIL: closed the chat, "the message was not sent" (Robin's log) | PASS ×8 |
| unnamed: chat open, field without a name | FAIL: closed the chat, "not sent" | PASS ×7 |
| before the 0.5 s wait: chat closed | n/a | 1 of 2 runs "posted" with nothing sent; now `NotTyped` instead |

Times: a post with the chat open 2.3–3.7 s; with the chat closed 5.4–6.9 s, because Chrome 159 ignores the button press (P29) and the 3 s wait for it runs out before the shortcut opens the chat.

## 5. Every route, 17 Dec 2026

Sokki posts into a call's chat only through macOS Accessibility (`crates/meeting-chat`): it finds the call window (a "leave" button), finds the chat field, opens the chat if needed, brings the app forward for a moment, types into the app's process only, presses Return, gives the front back. No API, no clipboard. On Windows and Linux `post` answers `Unsupported`, and Settings shows the chat notice only on a Mac (`WorkflowsPage.tsx`).

| Platform | Route | Status | Tested |
|---|---|---|---|
| Google Meet in Chrome, Mac (personal account) | Accessibility, typed | works (fixed) | 17 Dec 2026, stage, Chrome 159, 3 cases |
| Google Meet in Chrome, Mac (Workspace, continuous chat) | Accessibility, typed | works (fixed) | 17 Dec 2026, stage, field name as in Robin's log; a real Workspace call not on the stage (its profile has a personal account) |
| Google Meet in Edge, Arc, Brave, Mac | same as Chrome (Chromium) | expected to work | not tested: none of the three is installed on this Mac |
| Google Meet in Safari or Firefox | none | not supported: no target for them (`Target::for_app`) | 17 Dec 2026, code |
| Zoom app, Mac | Accessibility; Return; field "Type message here…"; chat opened with its button or ⇧⌘H | worked 24 Nov 2026 (0.8 s, stop → deleted); field choice unit-tested 17 Dec | not live today: Zoom has one instance per Mac, and a test meeting would use Robin's account, camera and microphone during his call. Needs a test Zoom account and a quiet Mac (night run) |
| Microsoft Teams app (new and classic), Mac | Accessibility; field "Type a message"; no shortcut | never tested | Teams isn't installed on this Mac; needs Teams and a test account |
| Slack huddle | no chat notice ("slack has no chat Sokki can write in", Robin's log 9 and 16 Dec) | not supported; possible next step: post the line into the huddle's thread through Slack's API, as the notes are | the huddle notes go into the huddle's thread after the call (`meeting::slack`): posted 9 and 16 Dec in Robin's log |
| Webex, FaceTime, others | none | not supported | code |
| Windows, Linux (any app) | none | not supported, not offered in Settings | code |

## Sources

- Robin's `sokki.log`, 14–17 Dec 2026 (step names and counts only).
- https://support.google.com/meet/answer/9308979 · https://workspaceupdates.googleblog.com/2025/11/continue-conversations-google-chat-google-meet.html · https://workspaceupdates.googleblog.com/2026/03/control-continuous-meeting-chat-for-your-organization.html
- AX dumps and DOM reads of the stage Chrome (Chrome 159, macOS 26.7), 17 Dec 2026; `docs/research/call-roster-2026-12.md` for Chrome 159's accessibility modes.
