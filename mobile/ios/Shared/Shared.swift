// What the app and its keyboard share: a folder and a few settings in their
// App Group. The keyboard reaches both only with Full Access.
// SPDX-License-Identifier: GPL-3.0-only

import Foundation
import OSLog
import SokkiSpeech

enum Shared {
    static let log = Logger(subsystem: "org.sokki.mobile", category: "Sokki")

    static let group = Bundle.main.object(forInfoDictionaryKey: "SokkiAppGroup") as? String ?? ""
    /// nil without Full Access (keyboard) or without the entitlement.
    static let folder: URL? = FileManager.default
        .containerURL(forSecurityApplicationGroupIdentifier: group)
    static let settings = UserDefaults(suiteName: group)

    /// Where `dictation.rs` keeps the speech model (`MODEL_FILE`).
    static var model: URL? { folder?.appendingPathComponent("models/parakeet-ultra") }
    static var hasModel: Bool { model.map { FileManager.default.fileExists(atPath: $0.path) } ?? false }
    static var isPaired: Bool {
        folder.map { FileManager.default.fileExists(atPath: $0.appendingPathComponent("pairing.json").path) } ?? false
    }

    enum Key {
        /// Set by the keyboard once it runs with Full Access: the app can't ask iOS.
        static let keyboardSeen = "keyboard_full_access"
        /// Set by the app: the keyboard can't ask iOS for the app's permission.
        static let micAllowed = "mic_allowed"
        static let dictations = "keyboard_dictations"
        /// Set in the app: words to pick above the keys. Off by default, as
        /// on Android.
        static let suggestions = "keyboard_suggestions"
    }

    /// The speech engine for Rust (`speech.rs`).
    static let engine = SokkiEngine(
        load: { folder in
            guard let folder else { return nil }
            return Speech.load(folder: URL(fileURLWithPath: String(cString: folder))).flatMap { strdup($0) }
        },
        run: { samples, count in
            guard let samples else { return nil }
            return Speech.run(Array(UnsafeBufferPointer(start: samples, count: count))).flatMap { strdup($0) }
        },
        download: { folder, progress, context in
            guard let folder, let progress else { return nil }
            // Rust waits in this call, so its context outlives the download.
            nonisolated(unsafe) let context = context
            return Speech.download(to: URL(fileURLWithPath: String(cString: folder))) { done, total in
                progress(context, done, total)
            }.flatMap { strdup($0) }
        },
        log: { message in
            guard let message else { return }
            // Lengths and timings only (keyboard_voice.rs), so readable.
            Shared.log.info("\(String(cString: message), privacy: .public)")
        }
    )
}
