// Dictation in the keyboard: microphone (WebMic) → Rust (keyboard_voice.rs)
// → text at the cursor. The port of the Android keyboard's SokkiVoice.kt;
// what the messages mean is described in keyboard_voice.rs.
// SPDX-License-Identifier: GPL-3.0-only

import UIKit

@MainActor
final class Voice {
    enum State { case idle, listening, processing }

    /// One per keyboard process: iOS makes new keyboards while it lives.
    static let shared = Voice()

    private(set) var state = State.idle { didSet { onState?(state) } }
    var onState: ((State) -> Void)?
    /// The speech model is still loading; what is said meanwhile waits.
    var onLoading: ((Bool) -> Void)?
    /// Whether the microphone hears yet; nil once it takes long to start.
    /// After an update that was 4 s, and what is said before is lost.
    var onHearing: ((Bool?) -> Void)?
    private var hearing = false
    /// Loudness, 0 to 1.
    var onLevel: ((Float) -> Void)?
    var onError: ((String) -> Void)?
    /// A dictation ended with text: the next typed word gets a space.
    var onTyped: (() -> Void)?
    /// The field, whichever keyboard is on screen now.
    var field: (() -> UITextDocumentProxy?)?

    private let mic = WebMic()
    /// Rust's calls, in order, off the main thread.
    private let rust = DispatchQueue(label: "org.sokki.voice", qos: .userInitiated)
    private let warming = DispatchQueue(label: "org.sokki.warm", qos: .utility)
    private var registered = false
    private var warmed: Date?
    private var poll: Timer?

    // This dictation's text (SokkiVoice.kt has the same names).
    private var typedAny = false
    private var composing = false
    private var marked = ""
    private var lead: String?
    /// Characters typed for good.
    private var typed = 0
    private var lastText = ""
    private var drafted = false

    private init() {
        mic.onAudio = { [weak self] in self?.heard($0) }
        mic.onFailure = { [weak self] why in
            Shared.log.error("keyboard mic failed: \(why, privacy: .public)")
            self?.micFailed()
        }
    }

    private func register() {
        guard !registered else { return }
        registered = true
        sokki_keyboard_register(Shared.engine)
    }

    /// The keyboard opened: the recording page, the link to the Mac and the
    /// speech model get ready in the background.
    func prepare(in view: UIView) {
        guard let model = Shared.model, Shared.settings?.bool(forKey: Shared.Key.micAllowed) == true,
              Shared.hasModel || Shared.isPaired else { return }
        register()
        mic.prepare(in: view)
        let path = model.path
        rust.async { sokki_voice_link_up(path) }
        guard Shared.hasModel, state == .idle, warmed.map({ $0.timeIntervalSinceNow < -600 }) ?? true else { return }
        warmed = Date()
        warming.async { sokki_voice_warm_up(path) }
    }

    /// Listening: stop, the rest is still read. Processing: nearly done.
    func toggle(in view: UIView) {
        switch state {
        case .idle: start(in: view)
        case .listening: stop()
        case .processing: break
        }
    }

    private func start(in view: UIView) {
        guard let model = Shared.model else { return }
        register()
        finishDraft()
        typedAny = false
        composing = false
        lead = nil
        typed = 0
        lastText = ""
        onLoading?(false)
        hearing = false
        onHearing?(false)
        state = .listening // at once, on the tap
        let path = model.path
        rust.async { sokki_voice_start(path) }
        #if DEBUG
        if let test = testRecording() { play(test) } else { mic.start(in: view) }
        #else
        mic.start(in: view)
        #endif
        Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(800))
            if let self, state == .listening, !hearing { onHearing?(nil) }
        }
        poll?.invalidate()
        poll = Timer.scheduledTimer(withTimeInterval: 0.04, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.read() }
        }
    }

    func stop() {
        guard state == .listening else { return }
        state = .processing
        Task {
            await mic.stop()
            rust.async { sokki_voice_stop() }
        }
    }

    /// Without the microphone what was said so far still counts.
    private func micFailed() {
        guard state == .listening else { return }
        state = .processing
        rust.async { sokki_voice_stop() }
        onError?("The microphone isn't free. Pause other audio and tap the mic again.")
    }

    private func heard(_ samples: [Int16]) {
        guard state != .idle else { return }
        if !hearing {
            hearing = true
            onHearing?(true)
        }
        // -50 dB (quiet room) to -8 dB (loud voice), so syllables show.
        let power = samples.reduce(0.0) { $0 + Double($1) * Double($1) } / Double(max(1, samples.count))
        let db = 20 * log10(max(power.squareRoot() / 32768, 1e-5))
        onLevel?(Float(min(1, max(0, (db + 50) / 42))))
        rust.async { samples.withUnsafeBufferPointer { sokki_voice_push($0.baseAddress!, $0.count) } }
    }

    #if DEBUG
    /// `sokki_test.wav` (16 kHz mono) in the shared folder is "spoken"
    /// instead of the microphone, for tests on the simulator.
    private func testRecording() -> [Int16]? {
        guard let url = Shared.folder?.appendingPathComponent("sokki_test.wav"),
              let data = try? Data(contentsOf: url), data.count > 44 else { return nil }
        return data.dropFirst(44).withUnsafeBytes { raw in
            (0..<raw.count / 2).map { raw.loadUnaligned(fromByteOffset: $0 * 2, as: Int16.self) }
        }
    }

    private func play(_ samples: [Int16]) {
        Task {
            for at in stride(from: 0, to: samples.count, by: 800) where state == .listening {
                heard(Array(samples[at..<min(at + 800, samples.count)]))
                try? await Task.sleep(for: .milliseconds(50))
            }
            stop()
        }
    }
    #endif

    // MARK: Text

    private func read() {
        while let p = sokki_voice_poll() {
            let message = String(cString: p)
            sokki_free(p)
            let (kind, text) = message.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
                .map(String.init).pair
            switch kind {
            case "done": return done(nil)
            case "error": return done(text)
            case "loading":
                mic.patient = true
                onLoading?(true)
            case "ready":
                mic.patient = false
                onLoading?(false)
            case "live": showLive(text)
            case "text": show(text, stable: text.lastIndex(of: " ").map { text.distance(from: text.startIndex, to: $0) } ?? 0)
            case "parts":
                let (kept, growing) = text.split(separator: "\u{1}", maxSplits: 1, omittingEmptySubsequences: false)
                    .map(String.init).pair
                show(growing.isEmpty ? kept : "\(kept) \(growing)".trimmingCharacters(in: .whitespaces), stable: kept.count)
            case "draft":
                // The whole dictation, ready to send; a cleaned text may follow.
                show(text, stable: text.count)
                drafted = true
                state = .idle
                if typedAny { onTyped?() }
            case "final": if drafted { swapIn(text) } else { show(text, stable: text.count) }
            default: break
            }
        }
    }

    private func done(_ error: String?) {
        poll?.invalidate()
        poll = nil
        // An error midway: the words so far stay.
        if composing, let f = field?() { commit(marked, f) }
        if error == nil, typedAny {
            Shared.settings?.set((Shared.settings?.integer(forKey: Shared.Key.dictations) ?? 0) + 1, forKey: Shared.Key.dictations)
        }
        warmed = Date()
        mic.patient = false
        onLoading?(false)
        let wasDrafted = drafted
        drafted = false
        state = .idle
        if typedAny, !wasDrafted { onTyped?() }
        if let error {
            Task { await mic.stop() }
            onError?(error)
        }
    }

    /// A new dictation before the last one's cleaned text came: its draft stays.
    private func finishDraft() {
        drafted = false
    }

    /// The space before the first text, after a word already there.
    private func space(_ f: UITextDocumentProxy) -> String {
        if typedAny { return " " }
        if let lead { return lead }
        let last = f.documentContextBeforeInput?.last
        let l = last.map { $0.isWhitespace ? "" : " " } ?? ""
        lead = l
        return l
    }

    private func mark(_ text: String, _ f: UITextDocumentProxy) {
        f.setMarkedText(text, selectedRange: NSRange(location: (text as NSString).length, length: 0))
        composing = !text.isEmpty
        marked = text
    }

    private func commit(_ text: String, _ f: UITextDocumentProxy) {
        // Replaces the underlined words, if any. Not setMarkedText and
        // unmarkText: the next words follow at once, and iOS then put them
        // in the place of these.
        f.insertText(text)
        composing = false
    }

    /// Through the Mac: all of it may still change, so all of it underlined.
    private func showLive(_ text: String) {
        guard let f = field?() else { return }
        if !text.trimmingCharacters(in: .whitespaces).isEmpty {
            mark(space(f) + text, f)
        } else if composing {
            mark("", f)
        }
        lastText = text
    }

    /// The text so far: its first `stable` characters for good, the rest
    /// underlined until the next text.
    private func show(_ text: String, stable: Int) {
        guard let f = field?() else { return }
        if stable > typed {
            let add = String(text.dropFirst(typed).prefix(stable - typed))
            commit(typed == 0 ? space(f) + add : add, f)
            typed = stable
            typedAny = true
        }
        let rest = String(text.dropFirst(typed))
        if !rest.trimmingCharacters(in: .whitespaces).isEmpty {
            mark(typed == 0 ? space(f) + rest : rest, f)
        } else if composing {
            mark("", f)
        }
        lastText = text
    }

    /// The cleaned text after a draft, only while the field still ends with
    /// that draft (nothing typed, sent or moved since).
    private func swapIn(_ cleaned: String) {
        let draft = lastText
        guard cleaned != draft, !cleaned.trimmingCharacters(in: .whitespaces).isEmpty,
              let f = field?(), (f.selectedText ?? "").isEmpty,
              let before = f.documentContextBeforeInput, !before.isEmpty,
              // iOS may show only the last part of a long text.
              before.hasSuffix(draft) || draft.hasSuffix(before) else { return }
        let same = zip(draft, cleaned).prefix { $0 == $1 }.count
        for _ in 0..<(draft.count - same) { f.deleteBackward() }
        f.insertText(String(cleaned.dropFirst(same)))
        lastText = cleaned
    }
}

private extension Array where Element == String {
    var pair: (String, String) { (first ?? "", count > 1 ? self[1] : "") }
}
