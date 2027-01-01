// What the page asks the iPhone for: the iOS side of the `window.Sokki…`
// objects (`mobile/src/ios.ts`), as MainActivity.kt is on Android.
// SPDX-License-Identifier: GPL-3.0-only

import AVFAudio
import UIKit

final class Bridge: @unchecked Sendable {
    static let shared = Bridge()

    /// Both taken once by the page: a pairing link, "Record meeting" (Siri,
    /// Shortcuts, the Action button).
    private let lock = NSLock()
    private var ticket: String?
    private var record = false

    /// Never on the main thread, except "state" before the app runs.
    func call(_ name: String, _ args: [String: Any]) -> Any? {
        switch name {
        case "state": return state()
        case "opened": opened(args["url"] as? String ?? "")
        case "pending":
            return lock.withLock {
                defer { ticket = nil; record = false }
                return ["ticket": ticket as Any? ?? NSNull(), "record": record]
            }
        case "keepOn":
            let on = args["on"] as? Bool ?? false
            DispatchQueue.main.async { UIApplication.shared.isIdleTimerDisabled = on }
        case "copy":
            let text = args["text"] as? String ?? ""
            DispatchQueue.main.async { UIPasteboard.general.string = text }
        case "share": share(args["title"] as? String, args["text"] as? String ?? "")
        case "openSettings":
            DispatchQueue.main.async {
                guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
                UIApplication.shared.open(url)
            }
        case "allowMic": return askForMic()
        case "suggestions":
            Shared.settings?.set(args["on"] as? Bool ?? false, forKey: Shared.Key.suggestions)
            emitState()

        case "recordStart":
            guard askForMic() else { return ["error": Self.noMic] }
            return MeetingRecorder.shared.start()
        case "recordRead":
            return MeetingRecorder.shared.read(args["id"] as? String ?? "", from: args["offset"] as? Int ?? 0)
        case "recordStop": return MeetingRecorder.shared.stop()
        case "recordSaved": MeetingRecorder.shared.delete(args["id"] as? String ?? "")
        case "recordLeft": return MeetingRecorder.shared.left()

        case "micStart":
            guard askForMic() else { return ["error": Self.noMic] }
            return DictationMic.shared.start().map { ["error": $0] } ?? [String: Any]()
        case "micStop": DictationMic.shared.stop()

        case "notesWatch": NoteCheck.shared.watch(args["id"] as? String ?? "")
        case "notesSeen": NoteCheck.shared.seen(args["id"] as? String ?? "")
        case "notesAsk": NoteCheck.shared.askPermission()
        default: Shared.log.error("unknown call \(name, privacy: .public)")
        }
        return nil
    }

    private static let noMic = "Allow the microphone for Sokki in Settings."

    func emit(_ event: [String: Any]) {
        guard let json = try? JSONSerialization.data(withJSONObject: event) else { return }
        sokki_ios_emit(String(decoding: json, as: UTF8.self))
    }

    func emitState() { emit(["state": state()]) }

    private func state() -> [String: Any] {
        let mic = AVAudioApplication.shared.recordPermission == .granted
        Shared.settings?.set(mic, forKey: Shared.Key.micAllowed)
        let format = DateFormatter.dateFormat(fromTemplate: "j", options: 0, locale: .current) ?? ""
        return [
            "device": UIDevice.current.model,
            "uses24Hour": !format.contains("a"),
            "keyboard": keyboard(),
            "micAllowed": mic,
            "keyboardDictations": Shared.settings?.integer(forKey: Shared.Key.dictations) ?? 0,
            "suggestions": Shared.settings?.bool(forKey: Shared.Key.suggestions) ?? false,
            "silenced": MeetingRecorder.shared.isSilenced,
            "recording": MeetingRecorder.shared.isRecording,
        ]
    }

    /// iOS has no call for this. The keyboards switched on in Settings are in
    /// the system's defaults, which every app can read; Full Access shows only
    /// once the keyboard ran with it.
    private func keyboard() -> String {
        let on = UserDefaults.standard.stringArray(forKey: "AppleKeyboards") ?? []
        let ours = (Bundle.main.bundleIdentifier ?? "") + ".keyboard"
        guard on.contains(where: { $0.hasPrefix(ours) }) else { return "off" }
        return Shared.settings?.bool(forKey: Shared.Key.keyboardSeen) == true ? "active" : "on"
    }

    private func askForMic() -> Bool {
        switch AVAudioApplication.shared.recordPermission {
        case .granted: return true
        case .denied: return false
        default:
            let done = DispatchSemaphore(value: 0)
            AVAudioApplication.requestRecordPermission { _ in done.signal() }
            done.wait()
            emitState()
            return AVAudioApplication.shared.recordPermission == .granted
        }
    }

    /// Settings are changed outside the app: look again whenever it returns.
    func watchTheApp() {
        NotificationCenter.default.addObserver(
            forName: UIApplication.didBecomeActiveNotification, object: nil, queue: nil
        ) { _ in
            DispatchQueue.global().async { Bridge.shared.emitState() }
            DispatchQueue.main.async { Bridge.shared.coverTheClock() }
        }
    }

    /// Scrolled text would run through the clock. Not in the page: with the
    /// keyboard open iOS moves all of it, fixed parts too.
    @MainActor private func coverTheClock() {
        guard let page = Self.root?.view, page.viewWithTag(Self.coverTag) == nil else { return }
        let cover = UIView()
        cover.tag = Self.coverTag
        cover.backgroundColor = UIColor(named: "Launch")
        cover.isUserInteractionEnabled = false
        cover.translatesAutoresizingMaskIntoConstraints = false
        page.addSubview(cover)
        NSLayoutConstraint.activate([
            cover.topAnchor.constraint(equalTo: page.topAnchor),
            cover.leadingAnchor.constraint(equalTo: page.leadingAnchor),
            cover.trailingAnchor.constraint(equalTo: page.trailingAnchor),
            cover.bottomAnchor.constraint(equalTo: page.safeAreaLayoutGuide.topAnchor),
        ])
    }
    private static let coverTag = 0x50CC1

    /// Tauri's window. It isn't always the key window (not at the start).
    @MainActor private static var root: UIViewController? {
        UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            .flatMap(\.windows).compactMap(\.rootViewController).first
    }

    /// sokki://pair#sokki1:… (a pairing link: opens the scan page, never pairs
    /// by itself), sokki://keyboard (from the keyboard, when something is missing).
    private func opened(_ text: String) {
        guard let url = URL(string: text) else { return }
        if let t = url.fragment, t.hasPrefix("sokki1:") {
            lock.withLock { ticket = t }
            emit(["pending": true])
        } else if url.host == "keyboard",
                  AVAudioApplication.shared.recordPermission == .undetermined {
            // Not here: this is the main thread, and asking waits.
            DispatchQueue.global().async { _ = self.askForMic() }
        }
    }

    func recordMeeting() {
        lock.withLock { record = true }
        emit(["pending": true])
    }

    private func share(_ title: String?, _ text: String) {
        DispatchQueue.main.async {
            guard var top = Self.root else { return }
            while let next = top.presentedViewController { top = next }
            let sheet = UIActivityViewController(activityItems: [ShareText(text, title)], applicationActivities: nil)
            sheet.popoverPresentationController?.sourceView = top.view
            sheet.popoverPresentationController?.sourceRect =
                CGRect(x: top.view.bounds.midX, y: top.view.bounds.maxY - 40, width: 1, height: 1)
            top.present(sheet, animated: true)
        }
    }
}

/// The note's text, with its title as the subject of a mail.
private final class ShareText: NSObject, UIActivityItemSource {
    let text: String
    let title: String?
    init(_ text: String, _ title: String?) { self.text = text; self.title = title }
    func activityViewControllerPlaceholderItem(_: UIActivityViewController) -> Any { text }
    func activityViewController(_: UIActivityViewController, itemForActivityType _: UIActivity.ActivityType?) -> Any? { text }
    func activityViewController(_: UIActivityViewController, subjectForActivityType _: UIActivity.ActivityType?) -> String { title ?? "" }
}
