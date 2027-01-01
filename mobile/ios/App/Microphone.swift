// The iPhone's microphone as 16 kHz mono, for meetings and the Dictate tab.
// Native rather than the page's getUserMedia, so a meeting goes on while the
// phone is locked or another app is in front ("audio" background mode).
// SPDX-License-Identifier: GPL-3.0-only

import AVFAudio

final class Microphone: @unchecked Sendable {
    static let rate = 16_000.0
    static let format = AVAudioFormat(
        commonFormat: .pcmFormatInt16, sampleRate: rate, channels: 1, interleaved: true)!

    /// Everything below happens on this queue.
    private let queue = DispatchQueue(label: "org.sokki.microphone")
    private var engine: AVAudioEngine?
    private var observers: [NSObjectProtocol] = []
    private let onAudio: (AVAudioPCMBuffer) -> Void
    private let onSilenced: (Bool) -> Void

    /// `onAudio`: on a thread of its own, in order. `onSilenced`: iOS took the
    /// microphone away (a call), or gave it back.
    init(onAudio: @escaping (AVAudioPCMBuffer) -> Void, onSilenced: @escaping (Bool) -> Void = { _ in }) {
        self.onAudio = onAudio
        self.onSilenced = onSilenced
    }

    func start() throws {
        try queue.sync {
            try AVAudioSession.sharedInstance().setCategory(.playAndRecord, mode: .default, options: [.allowBluetoothHFP, .defaultToSpeaker])
            try AVAudioSession.sharedInstance().setActive(true)
            try run()
            watch()
        }
    }

    func stop() {
        queue.sync {
            observers.forEach(NotificationCenter.default.removeObserver)
            observers = []
            halt()
            try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        }
    }

    private func run() throws {
        halt()
        let engine = AVAudioEngine()
        let input = engine.inputNode
        let from = input.outputFormat(forBus: 0)
        guard from.sampleRate > 0, let converter = AVAudioConverter(from: from, to: Self.format) else {
            throw NSError(domain: "Sokki", code: 1, userInfo: [NSLocalizedDescriptionKey: "no input"])
        }
        let onAudio = onAudio
        input.installTap(onBus: 0, bufferSize: 4096, format: from) { buffer, _ in
            let room = AVAudioFrameCount(Double(buffer.frameLength) * Self.rate / from.sampleRate) + 32
            guard let out = AVAudioPCMBuffer(pcmFormat: Self.format, frameCapacity: room) else { return }
            var given = false
            converter.convert(to: out, error: nil) { _, status in
                status.pointee = given ? .noDataNow : .haveData
                defer { given = true }
                return given ? nil : buffer
            }
            if out.frameLength > 0 { onAudio(out) }
        }
        engine.prepare()
        try engine.start()
        self.engine = engine
    }

    private func halt() {
        engine?.inputNode.removeTap(onBus: 0)
        engine?.stop()
        engine = nil
    }

    private func watch() {
        let center = NotificationCenter.default
        func on(_ name: Notification.Name, _ act: @escaping (Notification) -> Void) {
            observers.append(center.addObserver(forName: name, object: nil, queue: nil) { [weak self] note in
                self?.queue.async { act(note) }
            })
        }
        on(AVAudioSession.interruptionNotification) { [weak self] note in
            guard let self, !observers.isEmpty,
                  let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt else { return }
            if raw == AVAudioSession.InterruptionType.began.rawValue {
                halt()
                onSilenced(true)
            } else {
                resume()
            }
        }
        // Headphones came or went: the engine stopped, its format may differ.
        on(.AVAudioEngineConfigurationChange) { [weak self] _ in
            guard let self, !observers.isEmpty, engine != nil else { return }
            resume()
        }
        on(AVAudioSession.mediaServicesWereResetNotification) { [weak self] _ in
            guard let self, !observers.isEmpty else { return }
            resume()
        }
    }

    /// Tries for a while: right after a call iOS may still say no.
    private func resume(attempt: Int = 0) {
        guard !observers.isEmpty else { return }
        do {
            try AVAudioSession.sharedInstance().setActive(true)
            try run()
            onSilenced(false)
        } catch {
            if attempt == 0 { onSilenced(true) }
            Shared.log.error("microphone not back yet: \(error.localizedDescription, privacy: .public)")
            guard attempt < 60 else { return }
            queue.asyncAfter(deadline: .now() + 1) { [weak self] in self?.resume(attempt: attempt + 1) }
        }
    }
}

/// The Dictate tab's microphone: straight to Rust (`dictation.rs`).
final class DictationMic: @unchecked Sendable {
    static let shared = DictationMic()
    private var mic: Microphone?

    /// nil, or what went wrong.
    func start() -> String? {
        guard !MeetingRecorder.shared.isRecording else { return "A meeting is being recorded." }
        stop()
        let mic = Microphone { buffer in
            sokki_ios_dictation_push(buffer.int16ChannelData![0], Int(buffer.frameLength))
        }
        do { try mic.start() } catch { return error.localizedDescription }
        self.mic = mic
        return nil
    }

    func stop() {
        mic?.stop()
        mic = nil
    }
}
