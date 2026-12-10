# Choosing what "Meeting with screen" records (2026-12-10)

Task (Robin, 10.12.2026): "When recording the screen, I'm not being asked
what screen to record. Could we do it like with screen sharing on google
meets?? That the virtual desktop, tab within chrome, etc etc can be chosen?
So that I can do stuff on my machine? I'd imagine we need it anyways for
multi screen setups?" Until now Sokki recorded the main display only
(`video::screen_config`, `display: null`).

## Decision (10.12.2026)

Four versions on the canvas (page "Offen"): 1 choose once and remember,
2 ask every time, 3 whole screen at once and switch in the pill, 4 only
the call's window by itself. Robin picked 2: "should ask every time, like
google meets screen sharing, loom, and many others! It's a known and
understood pattern." Dropped: 1 (remembering needs the permission and
macOS 15's monthly "bypass the private window picker" prompt), 3 (the first
seconds show the whole screen), 4 (guesses; a Chrome tab switch shows up
anyway). Built: every start with the screen opens the picker
(`video_capture.swift` `Picker`, `video::begin`), the meeting records from
the click; the pill shows "Wähle, was aufgenommen wird …", then the choice;
closing the picker means no screen and no error. No Screen Recording
permission is asked for at launch any more when the picker is there.

## Measured on this Mac (macOS 26.7.3, 10.12.2026)

A test program (`win.swift`, not in the repo) in a shell that may record the
screen opened its own window behind all others, captured it with a
single-window filter (`SCContentFilter(desktopIndependentWindow:)`, 5 fps)
and changed it every 3 s:

| Phase | Frames |
|---|---|
| Window behind every other window | 16 complete (full content, not the windows over it) |
| Minimized | 0 complete, status `suspended` |
| Restored | 16 complete again, same stream |
| Closed | `suspended`, no `didStopWithError` within 3 s |

So a window capture keeps the call while the person works in other windows;
a closed window doesn't end the stream by itself (Sokki has to notice).
`SCContentSharingPicker.shared.maximumStreamCount` is 1 by default.
Not measured: switching Spaces and full screen (need the front window; night
run).

### 1. What SCContentSharingPicker offers (macOS 14.0+)
- It is a singleton, `SCContentSharingPicker.shared`, and Apple says not to build your own picker object [D1]. The header calls it the app's "opt-in to Control Center's content picker" [H]. You must set `isActive = true` or the picker never appears [H][W23].
- Modes are `SCContentSharingPickerMode` option flags: `singleWindow`, `multipleWindows`, `singleApplication`, `multipleApplications`, `singleDisplay` [H][D2].
- `SCContentSharingPickerConfiguration` has these fields [H][D3]:
  - `allowedPickerModes`. The default is 0, meaning nothing is excluded.
  - `excludedWindowIDs` (CGWindowIDs) and `excludedBundleIDs`.
  - `allowsChangingSelectedContent`, default YES: the user may change the filter after the first choice.
  - The macOS 26 SDK adds `showsMicrophoneControl` and `showsCameraControl`.
- The picker takes a `defaultConfiguration`, and a stream can get its own with `setConfiguration(_:for:)` [H][W23].
- `maximumStreamCount` limits when Control Center offers a picker with no stream attached. Set to 0, Control Center never offers one [H].
- Presenting: `present()`, `present(using: SCShareableContentStyle)` (`.window`, `.display` or `.application`; it opens straight into that kind of choice), `present(for: stream)` and `present(for:using:)` to change a running stream [H][D1].
- Observer callbacks [H][D4]:
  - `contentSharingPicker(_:didUpdateWith: SCContentFilter, for: SCStream?)` gives the filter. You start a new SCStream with it, or call `updateContentFilter` on the running one [W23][D6].
  - `contentSharingPicker(_:didCancelFor:)`.
  - `contentSharingPickerStartDidFailWithError(_:)`.
- Reading back what the user picked: `filter.style` and `contentRect` work on macOS 14+. `includedDisplays`, `includedWindows` and `includedApplications` need **macOS 15.2** [H].
- **System UI.** Every SCStream appears in the Video menu-bar item / Control Center, with a live preview and controls. From there the user can open the picker to replace the content or end the share. Presenter Overlay lives there too, and an app can't turn it off [W23][NS]. Stopping from that menu ends the stream with `SCStreamError.userStopped` (-3817), which Apple says to treat as expected [D5][H].
- Chrome enables `allowsChangingSelectedContent` so users can "select a new window or screen to share without restarting the stream". It also "enables the capture to follow an app into its fullscreen presentation mode" [CR1].

### 2. A single Chrome tab
- Not possible. The modes only cover windows, apps and displays [H]. The tab option in Google Meet comes from Chrome's own `getDisplayMedia` picker.
- The closest the system picker gets is the Chrome window, which records whatever tab is in front, or the whole Chrome app. *Inference:* tab switches in that window are recorded too.

### 3. Capturing one window or one app
- **Single-window filter** (`desktopIndependentWindow`):
  - Apple: "When the source window is occluded or partially occluded, the stream output always includes the window's full content". That also holds when the window "is completely off-screen or moved to other displays". It is "display and space independent" [W22b].
  - So the user can keep working in other apps and on other screens, and none of that appears.
  - Child windows (menus, sheets) only come in with `includeChildWindows`, macOS 14.2+ [OBS].
- **App filters** (`display` + `includingApplications`):
  - They are display-bound.
  - New and child windows of the app are included automatically. Windows moved off-screen are removed from the output [W22b].
  - With the system picker in app mode, Webex reports that if you move the shared app to another display, the other participants no longer see it [WX].

### 4. Move, minimize, close, Spaces, full screen
- **Move to another display:** a window filter keeps capturing. The scale factor can change (Retina 2 to 1) and is reported per frame [W22b].
- **Minimize:** "the stream output is paused, and it resumes when the source window is no longer minimized" [W22b].
- **Frame status:** `SCFrameStatus` is one of complete, idle, blank ("display has gone blank"), suspended, started or stopped [H][D7]. Apple does not document which status a minimized window produces.
- **Window closed / app quits:** Apple documents nothing.
  - *Community* reports conflict. Some see `didStopWithError` with -3815 (`noCaptureSource`). Others see frames simply stop with no callback.
  - Plan for both: watch the delegate, notice when frames stall, and check `SCShareableContent` again.
- **Errors to handle:** `systemStoppedStream` (-3821, macOS 15+), `userStopped` (-3817) [H].
- **Spaces and full screen:**
  - A window filter is Space-independent [W22b].
  - *Inference:* a display filter records whatever that display shows, so switching Spaces records the new Space.
  - When an app goes full screen, its window moves to a new Space. Chrome relies on `allowsChangingSelectedContent` so the capture follows the app into full screen [CR1].

### 5. Remembering the choice across meetings
- `SCContentFilter` can't be saved. The usual way is what OBS does:
  - It stores `display_uuid` (from `CGDisplayCreateUUIDFromDisplayID`), the `window` CGWindowID and the `application` bundle ID.
  - Next time it rebuilds the filter from `SCShareableContent`. If the window or display is gone, it logs "Invalid target window ID" and captures nothing [OBS].
  - A CGWindowID only lives as long as its window, so to restore a window, match on bundle ID plus title, and fall back to the display.
- **Permission without the picker:**
  - Calling `SCShareableContent` and building filters yourself needs Screen Recording (TCC). Apple's sample: "The first time you run this sample, the system prompts you to grant the app Screen Recording permission … restart the app" [D8].
  - Exception: `getCurrentProcessShareableContent` (macOS 14.4+) returns, without TCC consent, what the app's own process may capture [H].
- **macOS 15 (Sequoia):**
  - Apps that capture without the picker get the alert "[App] is requesting to bypass the system private window picker and directly access your screen and audio". The choices are "Allow For One Month" or open Settings. It also applies to ScreenCaptureKit apps [9to5].
  - The macOS 15 release notes tell developers to "migrate to ScreenCaptureKit and SCContentSharingPicker" [RN15].
  - macOS 15.1: "Users will see fewer dialogs if they regularly use apps in which they have already acknowledged" [RN151]. Managed Macs can turn the alert off with the MDM key `forceBypassScreenCaptureAlert` [RN151].
  - The only entitlement that avoids it, `persistent-content-capture`, is only for VNC/remote-desktop apps and Apple must approve it [ENT].
- **Trade-off:**
  - Remembering the choice and capturing without asking (today's behaviour) means keeping TCC plus the monthly alert.
  - The picker means one click per meeting and no TCC.
  - A hybrid is possible: offer the picker, and use the stored choice only where TCC is already granted.

### 6. Does the picker need Screen Recording permission?
- Apple, WWDC23 "What's new in privacy": "Because of the explicit action to record the screen, your app is permitted to record selected content for the duration of the screen capture session. This means your app is not required to obtain separate permission to capture the screen" [W23P].
- So the picker grants access for one session instead of the TCC entry, on macOS 14 and 15.
- It does not avoid the recording indicator in the menu bar [CF].
- Caveat: in the Sonoma beta 1, apps using the picker were still asked for authorization (a bug, FB12331920) [NS]. Test on 14.2, 15.x and 26.
- *Community:* using the picker removes the "bypass the private window picker" alert, without any entitlement [CF].

### 7. What other apps do
- **Chrome:** uses `SCContentSharingPicker` behind `kUseSCContentSharingPicker`. That flag is on by default but used only "on macOS 26.4 and later due to OS issues in earlier versions". Chrome uses single-display / single-window modes, `present(using:)`, and excludes its own hidden windows. Older macOS gets Chrome's own picker with tabs [CR2][CR1].
- **Zoom:** has its own share dialog. Users on Sequoia 15.2 get the "bypass system window picker" alert, so Zoom captures directly [ZM]. Zoom still appears in the system Video menu (Presenter Overlay), as every SCK app does [MS].
- **Webex:** the system picker is an opt-in setting on macOS 15+. With it you can't share a file or camera or use remote control, and there's no orange outline [WX].
- **OBS:** builds its own lists of displays, windows and apps from `SCShareableContent` and saves the choice. It does not use the system picker [OBS].
- **Loom:** its own modes: display, window and "custom size" region. A region can't be chosen in the system picker. Loom doesn't say anything about the picker [LM].
- **CleanShot X:** its changelog has fixes for the "screen capture alert" on Sequoia, which means it captures directly with TCC rather than through the picker [CS].

## Sources

- [H] macOS SDK 26.5 headers, `ScreenCaptureKit.framework/Headers/SCContentSharingPicker.h`, `SCStream.h`, `SCShareableContent.h`, `SCError.h` (Xcode / Command Line Tools)
- [D1] https://developer.apple.com/documentation/screencapturekit/sccontentsharingpicker
- [D2] https://developer.apple.com/documentation/screencapturekit/sccontentsharingpickermode
- [D3] https://developer.apple.com/documentation/screencapturekit/sccontentsharingpickerconfiguration-swift.struct
- [D4] https://developer.apple.com/documentation/screencapturekit/sccontentsharingpickerobserver
- [D5] https://developer.apple.com/documentation/screencapturekit/scstreamdelegate/stream(_:didstopwitherror:)
- [D6] https://developer.apple.com/documentation/screencapturekit/scstream/updatecontentfilter(_:completionhandler:)
- [D7] https://developer.apple.com/documentation/screencapturekit/scframestatus
- [D8] https://developer.apple.com/documentation/screencapturekit/capturing-screen-content-in-macos
- [W23] WWDC23 "What's new in ScreenCaptureKit": https://developer.apple.com/videos/play/wwdc2023/10136/
- [W23P] WWDC23 "What's new in privacy": https://developer.apple.com/videos/play/wwdc2023/10053/?time=1421
- [W22b] WWDC22 "Take ScreenCaptureKit to the next level": https://developer.apple.com/videos/play/wwdc2022/10155/
- WWDC22 "Meet ScreenCaptureKit": https://developer.apple.com/videos/play/wwdc2022/10156/
- [RN15] https://developer.apple.com/documentation/macos-release-notes/macos-15-release-notes
- [RN151] https://developer.apple.com/documentation/macos-release-notes/macos-15_1-release-notes
- [ENT] https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.persistent-content-capture
- Apple DTS on the Sequoia prompt: https://developer.apple.com/forums/thread/760483
- [9to5] https://9to5mac.com/2024/08/14/macos-sequoia-screen-recording-prompt-monthly/
- [NS] https://nonstrict.eu/blog/2023/a-look-at-screencapturekit-on-macos-sonoma/
- [CF] https://docs.crabfleet.ai/screen-recording-indicator.html
- [CR1] https://chromium.googlesource.com/chromium/src/+/HEAD/content/browser/media/capture/native_screen_capture_picker_mac.mm
- [CR2] https://chromium.googlesource.com/chromium/src/+/HEAD/media/base/media_switches.cc
- [OBS] https://github.com/obsproject/obs-studio/blob/master/plugins/mac-capture/mac-sck-video-capture.m and mac-sck-common.m
- [WX] https://help.webex.com/en-us/article/jgczxu
- [ZM] https://community.zoom.com/meetings-2/why-is-zoom-prompting-for-permission-to-bypass-system-window-picker-on-macos-sequoia-15-2-14762
- [MS] https://www.macstories.net/stories/macos-sonoma-the-macstories-review/7/
- [LM] https://support.atlassian.com/loom/docs/get-started-with-loom-for-macos/
- [CS] https://cleanshot.com/changelog
