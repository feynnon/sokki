# Try Sokki first, permissions after (card `try-first-permissions`)

25 Dec 2026. **Task (Robin, via the release manager):** "makes sense - but
is it possible for us?" The idea comes from walidboulanouar/freefall (MIT),
whose first page runs without a model, a key or a permission. Let people see
Sokki work before macOS asks for anything, because the permission prompts
are where people drop out. It has three parts:

- (a) a built-in clip transcribed live, before any permission
- (b) a dictation box inside Sokki that needs only the microphone, with
  Accessibility asked after it
- (c) one consent screen with every service that may get data, each switched on separately

This is research only. Nothing is built.

**Result: yes for (a) and (b) on the Mac. On Windows (b) changes nothing,
because Windows asks for none of these permissions.** No permission is
needed to download the model or to transcribe a clip. A model has to be on
disk first, though: 10–200 s depending on its size. Recommended (canvas A):
put "Try it" right after Models, before the permission screen. It plays the
clip, then a click-to-dictate box that needs only the microphone, then
Accessibility. Setup already waits on the download today (195 s measured),
so it costs no extra download and no extra screen.

## 1. Speech model before any permission: sizes and time to first words

Downloading and transcribing a shipped file need no TCC permission. Only
capture devices prompt ([Apple: requesting authorization to capture
media](https://developer.apple.com/documentation/avfoundation/requesting-authorization-to-capture-and-save-media)).
Only local-network access prompts, not internet downloads ([TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)).

Sokki already runs a clip without permissions: the sample meeting
(`src-tauri/src/meeting/sample.rs`) plays `call.flac` in place of the
system audio, with a silent stand-in microphone ("no permission is
needed"). But its live transcript works in 8–25 s pieces. The first line
showed **25.4 s and 25.7 s after the start** (test-app logs, 9 and 14 Dec).
That is too slow for a first screen. The dictation path streams: in the
fresh run below, the first live words showed 3 s after a WAV started playing
into the dictation (`SOKKI_TEST_MIC`). With Parakeet (14 Dec) it took 1 s.
So (a) should feed the clip into the dictation's chunked transcriber
(`managers/transcription/chunked.rs`, `emit_stream_text`), not into a
meeting.

**Fresh test app, its own ID and folders** (`org.sokki.test.first`, built
from meetings 376778727). `NO_MEETING=1 scripts/test-first-run.sh`, Robin's
Mac (Apple silicon, 16 GB+, so the "strong" class), home line, permissions
simulated (`SOKKI_TEST_FIRST_RUN`):

| Step                                                                                 | Time after launch                                      |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------ |
| Setup clicked through (6 screens)                                                    | 15.1 s                                                 |
| Speech model Cohere Transcribe 2 (2.35 GB) on disk, beside the search model (334 MB) | 200.4 s                                                |
| First dictation starts (WAV into the mic)                                            | 202.4 s                                                |
| First live words                                                                     | ~205 s (3 s after the start, including the model load) |
| Final transcript                                                                     | 244 ms after the stop                                  |

So a new user on a 16 GB Mac waits **~195 s on "Try it" today**.

Downloads alone (curl, one stream, 25 Dec, the same line, 13.3–13.7 MB/s):

| Model (catalog, Q8_0)                                         | Size    | Languages | Download                            |
| ------------------------------------------------------------- | ------- | --------- | ----------------------------------- |
| parakeet-tdt_ctc-110m                                         | 135 MB  | en        | 10.1 s                              |
| whisper-small                                                 | 270 MB  | 99        | 19.7 s                              |
| cohere-transcribe-2.0-nano                                    | 528 MB  | 14        | 39.4 s                              |
| parakeet-unified-en-0.6b (default on standard/light, English) | 731 MB  | en        | 55.1 s                              |
| cohere-transcribe-2.0 (default on strong)                     | 2.35 GB | 14        | ~175 s, inferred from the run above |

The earlier run with Parakeet Ultra (740 MB) had it on disk 78.7 s after
launch (9 Dec).

Ways to show words sooner than the real model allows:

- **Taster model** (canvas B): 135 MB in ~10 s, but English only. It is not
  the model the person will use, and it means a second download.
- **Bundled model**: the app is 48.9 MB today. Adding even the 135 MB model
  makes it about 4× bigger, for every user and every update.
- **Use the wait that exists** (canvas A, C): the real model, shown as soon
  as it is in.

Clip voice: the sample meeting uses Kokoro-82M (Apache-2.0). Kokoro has no
German voice, and macOS voices may not ship in the app (Apple's licence,
`testdata/sample_meeting/build.py`). A German clip needs another voice with
a licence that allows shipping it, or a recorded person. Still open.

## 2. In-app dictation box without Accessibility

**Mac:** yes, if the box is started by a click inside Sokki and Sokki writes
the text into its own field.

- Sokki's global shortcut is a keyboard hook (`shortcut/native_keys.rs`). It
  refuses to start without Accessibility ("Shortcuts wait for
  Accessibility", `shortcut/mod.rs`).
- Pasting into another app posts keystrokes (enigo). That needs the
  PostEvent privilege, which macOS lists under Accessibility ([Apple DTS,
  forum 789896](https://developer.apple.com/forums/thread/789896)).
- A click or a key inside Sokki's own window needs no permission. Recording
  needs only the microphone.

What exists already:

- Recording can be started without the shortcut (`--toggle-transcription`,
  `lib.rs`; signals on Linux).
- Live text reaches the UI as `stream-text-event`.
- Try it already has an in-app note (`try-note-page`). Today it is filled by
  the shortcut and a paste, so it needs Accessibility.

To build: a start/stop command from the UI, and writing the transcript into
the box instead of pasting. No macOS prompt is involved in either.

**Windows:** Sokki needs no extra permission there today.

- Desktop apps share one microphone switch ("Let desktop apps access your
  microphone"), with no prompt per app in 24H2 ([Microsoft
  Support](https://support.microsoft.com/en-us/windows/turn-on-app-permissions-for-your-microphone-in-windows-94991183-f69d-b4cf-4679-c98ca45f577a),
  [app permissions](https://support.microsoft.com/en-us/Windows/Apps/app-permissions)).
- `SendInput` needs no permission. It is limited only by UIPI (no typing
  into apps running as admin) ([Microsoft
  Learn](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)).
- Insider builds are testing a per-app microphone prompt for desktop apps
  ([Windows IT Pro blog, Sep
  2026](https://techcommunity.microsoft.com/blog/windows-itpro-blog/giving-you-more-control-over-camera-microphone-and-location/4559374)).
  Once that ships, the first recording asks, like on the Mac. Part (b)'s
  order then fits Windows too.

## 3. The order macOS forces

- **Microphone:** the prompt comes at `requestAccess` or at the first capture,
  whichever is first. The answer is remembered, and `NSMicrophoneUsageDescription`
  is required ([Apple](https://developer.apple.com/documentation/avfoundation/requesting-authorization-to-capture-and-save-media)).
  So a click-to-dictate box can ask at the click, with no separate screen.
- **Accessibility / PostEvent:** asking shows the system window and Sokki
  watches for the grant. Apple's guidance is that a running process doesn't
  pick up changed trust, which is why System Settings offers to relaunch
  ([DTS, forum 720840](https://developer.apple.com/forums/thread/720840)).
  Sokki already handles this ("Welcome back" after the relaunch,
  `onboardingStore.welcomeBack`).
- **Screen Recording:** macOS offers "Quit & Reopen" after the grant, the same
  mechanism as above. Sokki asks only at the first "Meeting with screen",
  never in setup (Robin, 30 Nov and 8 Dec). macOS 15 asks again monthly for
  some capture APIs ([MacRumors](https://www.macrumors.com/2024/08/15/macos-sequoia-screen-recording-app-permissions/),
  [macOS 15.1 notes](https://developer.apple.com/documentation/macos-release-notes/macos-15_1-release-notes)).
  Nothing changes for this card.
- **System audio (Core Audio tap):** the prompt comes at the first recording
  from a tap, and `NSAudioCaptureUsageDescription` is required ([Apple](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps)).
  Apple says nothing about a relaunch. Sokki can't read the answer
  (`usePermissions.ts`). The sample meeting doesn't need it (stand-in capture).

So macOS forces no order on (a) and (b). The only hard steps are Accessibility
and Screen Recording, because of the relaunch. Asking them last costs nothing.

## 4. What exists, and where people drop out today

- `STEP_ORDER` (`onboardingStore.ts`): welcome, purpose, permissions,
  calendar, model, share, ai, demo, try, done. The flow filters it down to
  What for → Permissions → Calendar → Models → (Share) → (AI programs) →
  Try it → All set. "demo" (the drawn animation) left setup on 30 Nov.
- `SampleMeeting.tsx` plus `meeting/sample.rs`: a 2-minute invented call
  that runs without permissions. It is offered after setup, on Meetings.
- Setup step counts (`usage::setup_step`, sent only with "Help improve
  Sokki"). PostHog project 367071, all time, numbers only:

|                                                       | Count                                           |
| ----------------------------------------------------- | ----------------------------------------------- |
| Installs that sent setup steps                        | **2** (11 and 18 Dec)                           |
| reached purpose / permissions / model                 | 2 / 2 / 2                                       |
| reached try / done / finished                         | 1 / 1 / 1                                       |
| Time on Permissions (purpose → model)                 | 64 s and 80 s, the longest screen before Models |
| Website download clicks (60 days)                     | 243 events                                      |
| GitHub release asset downloads (all releases, 25 Dec) | 620                                             |

**The drop-off can't be measured today.** The opt-in question is the
"share" step, after Permissions and Models, so anyone who quits at
Permissions is never counted. Two data points are no funnel. Asking the
opt-in earlier, which part (c) would do, is the only way to see it within
the opt-in model (`sokki-data-consent-model`).

- Outside data on priming before a permission prompt (mobile, no desktop
  numbers found):
  - Asking only after the user acted raised grants from 67 % to 89 %
    ([Cluster via TechCrunch, 2014](https://techcrunch.com/2014/04/04/the-right-way-to-ask-users-for-ios-permissions/)).
  - The microphone was the permission denied most often, at 23 %
    ([Bonné et al., SOUPS 2017](https://www.usenix.org/conference/soups2017/technical-sessions/presentation/bonne)).

## 5. Rough effort

| Part | What                                                                                                                                                                                  | Effort                                        |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- |
| (a)  | Clip into the dictation transcriber (test_mic's file player is the base), no paste; "Hör mal" state in Try it; move Try it before Permissions; tests (fake app + `test-first-run.sh`) | 2–3 days, plus the German clip's voice (open) |
| (b)  | Start/stop from the UI, text into Sokki's own field; the microphone asked at the click; Accessibility after the first success; Permissions keeps system sound, Gmail and Screen       | 2–3 days                                      |
| (c)  | One screen listing every service (cloud/CLI notes model, Slack, mail, Workflows, phone link, usage report), each off until switched on; ties into Share and What for; 26 languages    | 2–3 days, plus the texts for Robin's OK       |

## Design

Canvas page "Offen · Erst ausprobieren, dann Erlaubnisse"
(`tests/try-first-versions.spec.ts`). It shows real setup screens from the
fake app, with only the new parts drawn in:

- **Flow-Heute:** the whole flow today, 8 screens and 15 pictures, every
  macOS prompt included (drawn; the prompt texts come from `Info.plist`).
- **Flow-Neu-A:** the whole flow with A, also 8 screens and 17 pictures:
  What for → Models (the download starts) → Share → Try it (clip, then a
  click to dictate with the microphone only, then Accessibility, then the
  shortcut) → Meeting permissions (system sound, optional screen) →
  Calendar → AI → All set.
- **A–D:** the four ways to place the first try:
  - A, in Try it's frame (Empfehlung; Robin, 25 Dec: "deine Empfehlung macht Sinn")
  - B, on the first screen with a taster model
  - C, inside Models
  - D, no clip, speak yourself first

Part (c) has no design yet.

## Sources

- Code: `src/components/onboarding/{onboardingStore.ts,OnboardingFlow.tsx,usePermissions.ts,useTryEngine.ts}`,
  `src-tauri/src/meeting/sample.rs`, `src-tauri/src/shortcut/{mod.rs,native_keys.rs}`,
  `src-tauri/src/usage.rs`, `src/lib/models/machine.ts`, `src-tauri/src/catalog/catalog.json`.
- Runs: `scripts/test-first-run.sh` (25 Dec, fresh), test-app log
  `~/Library/Logs/org.sokki.test.first/sokki.log` (9, 14 and 25 Dec), curl from
  huggingface.co (25 Dec).
- Earlier: `docs/research/first-impression-2026-12.md`.
