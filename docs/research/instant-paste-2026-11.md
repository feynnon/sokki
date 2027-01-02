# Instant paste: the dictation in the field at once, its end cleaned in place

26 Nov 2026, on Robin's Mac (M1 Pro, 32 GB). Numbers only; the dictations are private and not in this repo. Per-dictation numbers: `data/instant_paste.json`.

**Task.** Robin, 26 Nov 2026: "Text erscheint SOFORT am Ende des Transkripts in der Box drin. Und wird dann nochmal nach 2,4 s edited (man könnte schon abschicken – für Orte wo die letzte Formatierung egal ist)." He also chose the dimmed look for raw words in the live panel and, for the wait before the edit, the small pill (version 2 of four on the design canvas, page "Offen").

## Short version

- **The text is in the field a median 0.40 s after the stop instead of 2.41 s.** The edit follows a median 2.28 s after the stop, about when the single paste used to come.
- The first paste is the paragraphs cleaned while speaking, then the rest as transcribed. In half of the dictations (median 53 %) the first paste already starts with more than half of the final text's words unchanged. In 6 of 34 there was nothing to edit.
- The edit replaces only the end that changed, and only while the field still ends with exactly the first paste at the cursor, no key was pressed since and the same app is in front. Otherwise the field is left alone; the history has the cleaned text.
- Where Sokki can't read and select the field through Accessibility, it pastes once, cleaned, as before.

## How it works

- `sokki_engine::cleanup::Draft`: at the stop, after the final transcript, the cleanup hands over `fixed` (paragraphs cleaned live, which the last steps never change) and `rest` (the open paragraph and the words not cleaned yet) before it runs the last steps.
- `src-tauri/src/instant_paste.rs`: decides at the stop whether the field is editable (Accessibility trusted, a readable text field with a settable selection, Cmd+V paste, no auto-submit, no transcription hook), pastes the draft on its own thread, then shrinks the panel to its pill.
- `sokki_autocorrect::tail::replace_tail`: finds the first paste at the end of the text before the cursor (each run of whitespace counts as one, because rich editors show a blank line as one or two line breaks and a trailing space as a no-break space), selects from the first word that changed to the cursor, and pastes the cleaned end over it. Then it checks the field holds what was meant.
- Undo in the app: the first Cmd+Z brings the first paste back, the second removes it.
- Chrome shows page fields to Accessibility only in its screen-reader mode, about 2 s after it is asked; Sokki asks when a dictation with the cleanup starts (KNOWN_ISSUES M1).

## Replay of Robin's 34 Mac dictations

Same method as `live-pieces-and-summary-preload-2026-11.md`: each dictation played in real time as the microphone of a test app with Robin's settings, cleanup on, 30-word live pieces. Test mode pastes nothing, so these times leave out the paste itself (Sokki's clipboard paste takes about 0.1–0.3 s).

| | Instant paste | One paste (before, same build otherwise) |
|---|---|---|
| Text in the field after the stop, median / p90 / max | 0.40 / 0.83 / 3.30 s | 2.41 s median, 5.49 s max |
| Edit after the stop, median / p90 / max | 2.28 / 3.46 / 5.23 s | – |
| Nothing to edit (first paste already final) | 6 of 34 | – |
| Failed | 0 | 0 |

By length (median, first paste / edit): up to 30 words 0.21 / 1.82 s; 30–60 words 0.32 / 2.44 s; 60–140 words 0.68 / 2.39 s; the two longest (177 and 480 words) 2.78 / 4.74 s. The first paste waits for the second transcription of the whole recording, which takes up to 3.1 s for 175 s of audio (`live-vs-final-2026-11.md`).

## Not measured yet

- **Real text fields.** Pasting needs the target window in front, so the lab test (`scripts/autocorrect-lab.sh paste-edit`, `crates/sokki-autocorrect/examples/paste_edit.rs`) runs at night when nobody uses the Mac: TextEdit, a Chrome textarea and a Chrome rich editor, three runs each, with Cmd+Z twice after each edit. Results: to be added (night of 26–27 Nov).
- **Slack, Claude, Notes.** Not in the lab (real accounts and notes). Each instant paste logs its outcome (`Instant paste: …`), so a few days of Robin's use will show how often the edit is skipped there.
- **Unit tests** (`tail.rs`): the edit replaces only the changed words, leaves the field when the person typed on, moved the cursor, selected text or sent the message, and copes with one line break shown for a blank line, emoji and umlauts.

## The field loses the focus during the dictation (29 Dec 2026)

**Task:** Robin, 29 Dec 2026: dictation felt very slow, and the text didn't go into the app. Find the cause in the logs and fix it.

**Found** (Sokki 0.2.177, Sokki's log, numbers only): a 124 s dictation into T3 Code (Electron). Transcript 0.27 s, cleanup at the stop 2.53 s. At the stop the app's focus was no longer on its message field (`Instant paste: not here (no text field in front)`). Sokki still sent Cmd+V. No app read the clipboard, and after 7.9 s Sokki raised "the text is on the clipboard". Robin pasted it himself 16 s after the stop. The paste code was unchanged since 0.2.175, and only 1 such case is in the logs since 22 Dec. A parallel Gemma eval (llama-server, 5.4 GB) slowed one live cleanup step to 23 tokens/s (usually 48–61) and the live preview to a median of 0.36 s (0.17 s in an earlier dictation). That slowed things down but didn't cause the failure.

**Fix:** at every dictation's start Sokki keeps the app's focused text field or web editor (`mac::FocusAtStart`, on a thread of its own; not in terminals or code editors, not Sokki itself, not a password or protected field). With autocorrect or the cleanup on, it first asks Chrome and Electron to show their fields, because they show none until asked. It tries again for up to 2.5 s, as long as the user stays in that app. The stop takes this dictation's field (`PasteField::at_stop`), so a dictation started while this one is still transcribed keeps its own. Right before a paste (the instant paste's check and draft, and again before the one paste), with a paste method that sends keys, `PasteField::refocus` looks at the app. If the same app is in front and its focus is on no text field or editor in the same window and page, the field gets the focus back (`AXFocused`). The whole look takes at most 150 ms, each Accessibility call included; after that it leaves the focus alone. It stays as it is when the user is in another app, window, tab, field or editor, when the page can't be told, under secure input, or when the app doesn't answer (an error code is told apart from "nothing focused"). A start thread that answers late is dropped by generation (`ForThisDictation`).

Four rounds of second review (30 Dec 2026) are behind these rules. The "another field/window/tab stays" rules are guards, not heuristics: without them Sokki would move the user's focus against their own choice. The first version kept nothing on the first dictation into a freshly started Chrome: the lab, without the ask and the retry, reported "start: no text field focused (None)".

**Measured** (`scripts/test-refocus.sh`, made-up chat page in a Chrome freshly started on the backstage hidden display, app not in front, no wake beforehand; 2 runs in a row):

| Case | Before the fix (`REFOCUS=off`) | With the fix |
|---|---|---|
| First dictation, focus moved to a button | stays on the button: fail | field found after 205–221 ms; focus back on the textarea in 13–16 ms |
| Focus off, text selected (AXWebArea) | stays off: fail | back in 16–18 ms |
| Another text field chosen | stays there | stays there |
| Focus never moved | stays | stays |
| Focus in another page (a frame, like another tab) | – | stays there (OtherPlace) |
| The page busy for 1.5 s | – | left as it is (Kept) |

Unit tests: `answered` (a timeout isn't "nothing focused"), `ForThisDictation` (a late field never lands in the wrong dictation).

**Night run:** `scripts/night/test-refocus-paste.sh`: the whole dictation with a real Cmd+V into a page in Chrome for Testing, with stop-to-text time. Results:

- night run 31 Dec 2026, 02:57 (test app from `meetings` ccc8b7dfb, Chrome for Testing on the real screen): **FAIL**
  ```
  RESULT button in_field=false got={"id":null,"at":null,"len":0} refocus=[]
  RESULT stayed in_field=true ms=248 refocus=[]
  RESULT other in_field=true ms=212 refocus=[]
  ```
  No case logged a `Paste field:` line (that build logged only a refocus, and `Kept` logs nothing). It first looked as if no field was kept in any case; the cause paragraph below shows the field was kept in "stayed" and "other" and that "button" had no field at the start. The paste itself went out (Chrome read the clipboard 124 ms after the Cmd+V), onto the button. Why no field was kept doesn't show in the log; the start only logged the ask (`AXManualAccessibility: false`, since Chrome for Testing's bundle id `com.google.chrome.for.testing` isn't in `CHROMIUM`). Ruled out: secure input, paste method (CtrlV sends keys), `logged_only` (real paste on), Accessibility (granted).
  Found on the way (`refocus trace`, Chrome for Testing freshly started on the backstage display, composer autofocused): on one start the first try kept nothing while the role read right after was already `AXTextArea`. `wait_for` took any role other than a page or group as "a button has the focus" and gave up. Fixed in 33924e6ca (`settled_elsewhere`: a text role means try again; unit test red before, green after). The lab's `wait_for` (`refocus`, `BUNDLE=com.google.chrome.for.testing`) found the field 4 of 4 times (196–206 ms), and the old one did too (191–196 ms), so this race wasn't shown to cause all three night failures. The same commit logs `Paste field: none kept at the start (focused <role>)`. A second night run with that build was skipped (`screen locked` from 03:07 to 05:30) and is still to be done.
  **Cause of all three (found 31 Dec 2026, from the night logs):** the script, not Sokki. It moved the focus a fixed `hold / 2` = 2 s after `open`, but the test app starts the dictation 3–4 s after launch (button: launch 01:57:07, start 01:57:10; stayed: 01:57:24 → 01:57:28; other: 01:57:35 → 01:57:38). So in "button" the button already had the focus at the start: no text field, nothing to keep, and the paste rightly went to the button. In "other" the search field was kept and still had the focus (`Kept`, which logs nothing), in "stayed" the composer. The script now waits for Sokki's `Paste field: kept/none kept` line before moving the focus, holds 5 s longer than the speech, and fails unless the field was kept and "button" logs `back on the` and "other" `another field`.
- run by day, 31 Dec 2026 08:09 (asked for by Robin, `FORCE=1`, test app from 812f04ebe), while T3 Code was in use: every case logged `Paste field: kept the AXTextArea at the start` (the start now works). "other" **PASS**: 280 ms from the stop, `another field (AXTextField) has the focus; it stays`. "button" and "stayed" don't count, because T3 Code came in front: in "button" at the start (`asked com.t3tools.t3code`, so Sokki kept T3's field), in "stayed" at the stop (`another app in front than at the start; not refocused`). Both pastes went to T3. The lab on Chrome for Testing (same page, focus moved to the button by script) gave `Restored("AXButton") in 12 ms`, the focus back on the composer. The whole flow still needs a night run with nobody at the Mac.

Night of 30–31 Dec 2026 (task: night test of card `dictation-slow-paste` from `meetings` ccc8b7dfb, plus two read-only measurements; nothing typed):

- **Depth in real T3 Code** (Electron; `refocus depth <pid>`, lab build of ccc8b7dfb, 3 walks each, 00:57):

  | Focus on | Role | Parents up to AXWebArea | Walk |
  |---|---|---|---|
  | message field | AXTextArea | 20 | 0–1 ms |
  | after Tab | AXPopUpButton | 18 | 0–1 ms |
  | after a second Tab | AXPopUpButton | 19 | 0–1 ms |
  | after Shift+Tab twice | AXTextArea | 20 | 0–1 ms |

  The walk to the page takes about 1 ms. That is far inside `RESTORE_BUDGET` (150 ms), and no single call comes near its 25 ms.
- **Electron/Chrome placeholders on a first ask** (`refocus trace`). No Electron app without Robin's data is installed (no VS Code), so it ran on a freshly started stage Chrome (backstage, own profile, made-up page, composer focused). 3 fresh starts:

  | Start | Try 1 | Try 2 |
  |---|---|---|
  | 1 | 63 ms: nothing focused | 218 ms: AXTextArea, field found |
  | 2 | 83 ms: nothing focused | 239 ms: AXTextArea, field found |
  | 3 | 70 ms: nothing focused | 226 ms: AXTextArea, field found |

  Before the field shows, only "nothing focused" appears, never a non-text role. `wait_for` stops early only on a non-text role (a button). On these starts that never happened. Since 33924e6ca `wait_for` also tries again on a text role, and it stops at once on a password or protected field, which stays refused. Not measured: a real Electron app on its first ask.

## Designs not picked (removed from the canvas, 29 Nov 2026)

Robin picked 2 (a small pill until the end is cleaned), 26 Nov 2026. Not picked: 1 (nothing on screen), 3 (the panel stays open), 4 (a hint afterwards).

## Sources

- Replay logs: private, `reports/Sokki eval data/live-vs-final/logs8` (instant paste) and `logs5` (one paste, 30-word pieces).
- Robin's choices: design canvas, page "Offen" (Live-Panel-2-Gedimmt, Sofort-2-Pille), 26 Nov 2026.
