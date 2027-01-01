// "Record meeting" for Siri, Shortcuts, Spotlight and the Action button: what
// the Quick Settings tile is on Android. It opens Sokki, already recording:
// iOS starts a recording only for an app that is on screen.
// SPDX-License-Identifier: GPL-3.0-only

import AppIntents

struct RecordMeeting: AppIntent {
    static let title: LocalizedStringResource = "Record meeting"
    static let description = IntentDescription("Opens Sokki and starts recording.")
    static let openAppWhenRun = true

    func perform() async throws -> some IntentResult {
        Bridge.shared.recordMeeting()
        return .result()
    }
}

struct SokkiShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: RecordMeeting(),
            phrases: ["Record a meeting with \(.applicationName)", "Record with \(.applicationName)"],
            shortTitle: "Record meeting", systemImageName: "mic.fill")
    }
}
