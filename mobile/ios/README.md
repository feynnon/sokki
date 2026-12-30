# Sokki for iPhone

The Android app on iOS: record a meeting, get the note back from the Mac,
and dictate in every app with Sokki's keyboard. The page (`../src`) and the
Rust behind it (`../src-tauri`) are the same as on Android; this folder adds
what only iOS needs.

| Folder           | What                                                                                                                                                             |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `App/`           | Swift around the page: the recorder (keeps going while the phone is locked), microphone, notifications, sharing, "Record meeting" for Siri and the Action button |
| `Keyboard/`      | the keyboard: keys, strip, and the microphone (`WebMic.swift`)                                                                                                   |
| `keyboard-core/` | the keyboard's Rust: dictation (the phone's `keyboard_voice.rs`), autocorrect (`sokki-autocorrect`)                                                              |
| `SokkiSpeech/`   | Parakeet Ultra on the Neural Engine through FluidAudio                                                                                                           |
| `Shared/`        | what app and keyboard share: C header, shared folder                                                                                                             |
| `Tests/`         | UI tests on a simulator                                                                                                                                          |

## How the keyboard gets the microphone

iOS gives keyboards no microphone. Sokki's keyboard holds a web view of 2×2
points that records with `getUserMedia`; WebKit records under the
permission the Sokki app has. This needs **Allow Full Access**, and the
microphone must have been allowed in the app once. The other way (open the
app, record there, go back) and why not:
`docs/research/ios-app-2026-12.md`.

Speech goes to the paired Mac first, else to the model on the phone
(630 MB, downloaded in the app's Dictate tab), as on Android.

## Build

Needs Xcode, [XcodeGen](https://github.com/yonaskolb/XcodeGen), Bun, Rust
with `aarch64-apple-ios` and `aarch64-apple-ios-sim`.

```sh
(cd mobile && bun install)
cd mobile/ios
scripts/test.sh          # builds, runs Tests/ on a simulator, screenshots in build/shots
xcodegen                 # Sokki.xcodeproj, to open in Xcode
```

**On your iPhone:** write your own values into `Local.xcconfig` (not in git),
run `xcodegen`, open the project and press Run:

```
DEVELOPMENT_TEAM = ABCDE12345
SOKKI_ID = com.example.sokki
```

Then in Sokki: allow the microphone, and follow the Dictate tab to turn on
the keyboard.

## Not ported from Android

- The keyboard is written new in Swift (HeliBoard is Android only): German
  and English letters, numbers, symbols, autocorrect with undo. The keys are
  where Apple's keyboard has them, in the layout chosen there (QWERTY, QWERTZ,
  QWERTZ with ü ö ä); two taps on space make a full stop. New here:
  words to pick above the keys, off until switched on in the Dictate tab. No swipe
  typing, no emoji page (the globe key goes to Apple's), no clipboard page.
- The word judge and the typing journal.
- The Quick Settings tile; the Action button and Siri do it instead.

License: GPL-3.0 like the rest of `mobile/`; other people's work in
[THIRD_PARTY.md](THIRD_PARTY.md). The app shows it at the bottom ("Licenses"),
with the license of every library inside, which `../scripts/licenses.ts`
collects in each build.
