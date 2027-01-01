// "Note ready": the iPhone tells you when the Mac has finished a meeting,
// also while Sokki is closed (NoteCheck.kt on Android). The page reports each
// recording the Mac has taken (`watch`) and each note it fetched itself
// (`seen`). For the rest iOS runs a background refresh when it sees fit
// (15 minutes at the earliest, often much later): Rust asks the Mac, and each
// finished note becomes a notification. Nothing runs when no note is open.
// SPDX-License-Identifier: GPL-3.0-only

import BackgroundTasks
import UIKit
import UserNotifications

final class NoteCheck: NSObject, UNUserNotificationCenterDelegate, @unchecked Sendable {
    static let shared = NoteCheck()
    /// Also in Info.plist (project.yml). Run it now, in the debugger:
    /// `e -l objc -- (void)[[BGTaskScheduler sharedScheduler] _simulateLaunchForTaskWithIdentifier:@"org.sokki.notes"]`
    private static let task = "org.sokki.notes"
    private let lock = NSLock()

    private var ids: [String] {
        get { UserDefaults.standard.stringArray(forKey: "note_check") ?? [] }
        set { UserDefaults.standard.set(newValue, forKey: "note_check") }
    }

    /// Before the app has finished launching, as iOS wants it.
    func setUp() {
        BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.task, using: nil) { task in
            self.schedule()
            DispatchQueue.global().async {
                self.check()
                task.setTaskCompleted(success: true)
            }
        }
        NotificationCenter.default.addObserver(
            forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: nil
        ) { _ in self.schedule() }
        let center = UNUserNotificationCenter.current()
        center.delegate = self
        let copy = UNNotificationAction(identifier: "copy", title: "Copy summary", options: .foreground)
        center.setNotificationCategories([
            UNNotificationCategory(identifier: "note", actions: [copy], intentIdentifiers: []),
        ])
    }

    func watch(_ id: String) {
        lock.withLock { if !id.isEmpty, !ids.contains(id) { ids.append(id) } }
    }

    func seen(_ id: String) {
        lock.withLock { ids.removeAll { $0 == id } }
        UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: [id])
    }

    func askPermission() {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }

    private func schedule() {
        guard !lock.withLock({ ids.isEmpty }) else { return }
        let request = BGAppRefreshTaskRequest(identifier: Self.task)
        request.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(request)
    }

    private func check() {
        let open = lock.withLock { ids }
        guard !open.isEmpty,
              let json = try? JSONSerialization.data(withJSONObject: open),
              let reply = sokki_ios_note_status(String(decoding: json, as: UTF8.self)) else { return }
        defer { free(reply) }
        let answers = try? JSONSerialization.jsonObject(with: Data(String(cString: reply).utf8)) as? [[String: Any]]
        for a in answers ?? [] {
            guard let id = a["id"] as? String, let status = a["status"] as? String else { continue }
            if status == "done" { notify(id, a) }
            if status == "done" || status == "failed" { lock.withLock { ids.removeAll { $0 == id } } }
        }
    }

    private func notify(_ id: String, _ note: [String: Any]) {
        let title = (note["title"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "Your meeting"
        let summary = Self.plain(note["summary"] as? String ?? "")
        let lines = summary.components(separatedBy: "\n")
        let first = lines.first { $0.hasPrefix("• ") }.map { String($0.dropFirst(2)) }
        let tasks = lines.filter { $0.hasPrefix("☐ ") }.count
        let content = UNMutableNotificationContent()
        content.title = "Note ready: \(title)"
        content.body = [first, tasks > 0 ? "\(tasks) \(tasks == 1 ? "task" : "tasks")." : nil]
            .compactMap { $0 }.joined(separator: " ")
        content.sound = .default
        content.categoryIdentifier = "note"
        content.userInfo = ["text": "\(title)\n\n\(summary)"]
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: id, content: content, trigger: nil))
    }

    /// The Mac's summary (Markdown) as plain text, like NoteCheck.plain on Android.
    static func plain(_ md: String) -> String {
        md.components(separatedBy: "\n").map { raw in
            let l = raw.replacingOccurrences(of: "**", with: "")
            for (from, to) in [("## ", ""), ("- [ ] ", "☐ "), ("- [x] ", "☑ "), ("- ", "• ")] where l.hasPrefix(from) {
                return to + l.dropFirst(from.count)
            }
            return l
        }.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func userNotificationCenter(
        _: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler done: @escaping () -> Void
    ) {
        if response.actionIdentifier == "copy" {
            UIPasteboard.general.string = response.notification.request.content.userInfo["text"] as? String
        }
        done()
    }
}
