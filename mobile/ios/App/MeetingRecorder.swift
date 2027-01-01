// Records a meeting into a file as it goes: AAC at 32 kbit/s in ADTS frames,
// which can be read and sent from any point while it grows, and stays whole
// up to its last frame if the app dies. The page reads it like a
// MediaRecorder (`NativeRecorder` in ios.ts), and deletes it once it keeps it.
// SPDX-License-Identifier: GPL-3.0-only

import AVFAudio
import UIKit

final class MeetingRecorder: @unchecked Sendable {
    static let shared = MeetingRecorder()

    private struct Running {
        let id: String
        let mic: Microphone
        let writer: AACWriter
    }

    private let lock = NSLock()
    private var running: Running?
    private var silencedAt: Date?

    var isRecording: Bool { lock.withLock { running != nil } }
    /// iOS gives the microphone to a call right now.
    var isSilenced: Bool { lock.withLock { silencedAt != nil } }

    private let folder: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let dir = base.appendingPathComponent("recordings")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }()

    /// The file's name is the start, in milliseconds since 1970.
    private func file(_ id: String) -> URL? {
        guard !id.isEmpty, id.allSatisfy(\.isNumber) else { return nil }
        return folder.appendingPathComponent("\(id).aac")
    }

    private func answer(_ id: String) -> [String: Any] {
        ["id": id, "startedAt": Int(id) ?? 0]
    }

    /// The running recording too: the page may have been reloaded meanwhile.
    func start() -> [String: Any] {
        if let id = lock.withLock({ running?.id }) { return answer(id) }
        let started = Date()
        let id = String(Int(started.timeIntervalSince1970 * 1000))
        do {
            guard let url = file(id), let writer = try AACWriter(url) else {
                return ["error": "The recording can't be written."]
            }
            let mic = Microphone(
                onAudio: { writer.write($0) },
                onSilenced: { [weak self] in self?.silenced($0, writer) })
            try mic.start()
            lock.withLock {
                running = Running(id: id, mic: mic, writer: writer)
                silencedAt = nil
            }
            return answer(id)
        } catch {
            if let url = file(id) { try? FileManager.default.removeItem(at: url) }
            return ["error": error.localizedDescription]
        }
    }

    /// The part a call took is silent in the recording, so its times stay right.
    private func silenced(_ on: Bool, _ writer: AACWriter) {
        let from: Date? = lock.withLock {
            let from = silencedAt
            silencedAt = on ? (from ?? Date()) : nil
            return from
        }
        if !on, let from { writer.silence(Date().timeIntervalSince(from)) }
        DispatchQueue.global().async { Bridge.shared.emitState() }
    }

    func read(_ id: String, from offset: Int) -> [String: Any] {
        guard let url = file(id), let handle = try? FileHandle(forReadingFrom: url) else { return ["data": "", "end": true] }
        defer { try? handle.close() }
        try? handle.seek(toOffset: UInt64(max(0, offset)))
        // At most 1 MB a time (4 minutes): it crosses to the page as text.
        let data = (try? handle.read(upToCount: 1 << 20)) ?? Data()
        return ["data": data.base64EncodedString(), "end": data.count < 1 << 20]
    }

    func stop() -> [String: Any]? {
        let was: Running? = lock.withLock {
            defer { running = nil; silencedAt = nil }
            return running
        }
        guard let was else { return nil }
        was.mic.stop()
        was.writer.finish()
        return answer(was.id)
    }

    func delete(_ id: String) {
        guard let url = file(id), lock.withLock({ running?.id != id }) else { return }
        try? FileManager.default.removeItem(at: url)
    }

    /// Recordings the page never took over (the app died), oldest first.
    func left() -> [[String: Any]] {
        let current = lock.withLock { running?.id }
        let files = (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.fileSizeKey])) ?? []
        return files.compactMap { url in
            let id = url.deletingPathExtension().lastPathComponent
            let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
            guard id != current, let ms = Int(id) else { return nil }
            guard size > 0 else {
                try? FileManager.default.removeItem(at: url)
                return nil
            }
            return ["id": id, "startedAt": ms, "seconds": AACWriter.seconds(of: url)]
        }.sorted { ($0["startedAt"] as? Int ?? 0) < ($1["startedAt"] as? Int ?? 0) }
    }
}

/// 16 kHz mono PCM → AAC-LC, each packet with an ADTS header.
final class AACWriter: @unchecked Sendable {
    private static let packetFrames: AVAudioFrameCount = 1024
    private let handle: FileHandle
    private let converter: AVAudioConverter
    private let out: AVAudioCompressedBuffer
    private let queue = DispatchQueue(label: "org.sokki.recording")
    /// Audio waiting to be encoded.
    private var waiting: [AVAudioPCMBuffer] = []

    init?(_ url: URL) throws {
        // Not `.completeUnlessOpen`: the page reads it while the phone is locked.
        try Data().write(to: url, options: .completeFileProtectionUntilFirstUserAuthentication)
        handle = try FileHandle(forWritingTo: url)
        var aac = AudioStreamBasicDescription(
            mSampleRate: Microphone.rate, mFormatID: kAudioFormatMPEG4AAC, mFormatFlags: 0,
            mBytesPerPacket: 0, mFramesPerPacket: Self.packetFrames, mBytesPerFrame: 0,
            mChannelsPerFrame: 1, mBitsPerChannel: 0, mReserved: 0)
        guard let to = AVAudioFormat(streamDescription: &aac),
              let converter = AVAudioConverter(from: Microphone.format, to: to) else { return nil }
        converter.bitRate = 32_000
        self.converter = converter
        out = AVAudioCompressedBuffer(format: to, packetCapacity: 16, maximumPacketSize: converter.maximumOutputPacketSize)
    }

    func write(_ buffer: AVAudioPCMBuffer) {
        queue.async {
            self.waiting.append(buffer)
            self.encode()
        }
    }

    func silence(_ seconds: TimeInterval) {
        queue.async {
            var left = Int(seconds * Microphone.rate)
            while left > 0 {
                let n = AVAudioFrameCount(min(left, 16_000))
                guard let quiet = AVAudioPCMBuffer(pcmFormat: Microphone.format, frameCapacity: n) else { return }
                quiet.frameLength = n
                memset(quiet.int16ChannelData![0], 0, Int(n) * 2)
                self.waiting.append(quiet)
                self.encode()
                left -= Int(n)
            }
        }
    }

    /// Everything handed over so far is in the file.
    func finish() { queue.sync {} }

    private func encode() {
        while true {
            out.byteLength = 0
            out.packetCount = 0
            let status = converter.convert(to: out, error: nil) { [self] _, status in
                guard !waiting.isEmpty else { status.pointee = .noDataNow; return nil }
                status.pointee = .haveData
                return waiting.removeFirst()
            }
            guard status != .error, out.packetCount > 0, let packets = out.packetDescriptions else { return }
            var bytes = Data()
            for i in 0..<Int(out.packetCount) {
                let p = packets[i]
                bytes.append(contentsOf: Self.header(Int(p.mDataByteSize)))
                bytes.append(out.data.advanced(by: Int(p.mStartOffset)).assumingMemoryBound(to: UInt8.self), count: Int(p.mDataByteSize))
            }
            try? handle.write(contentsOf: bytes)
            if status != .haveData { return }
        }
    }

    deinit { try? handle.close() }

    /// ADTS: AAC-LC, 16 kHz (index 8), mono, no checksum.
    static func header(_ size: Int) -> [UInt8] {
        let n = size + 7
        return [0xFF, 0xF1, (1 << 6) | (8 << 2), (1 << 6) | UInt8(n >> 11),
                UInt8((n >> 3) & 0xFF), UInt8((n & 7) << 5) | 0x1F, 0xFC]
    }

    static func seconds(of url: URL) -> Double {
        guard let data = try? Data(contentsOf: url, options: .alwaysMapped) else { return 0 }
        var at = 0, packets = 0
        while at + 7 <= data.count, data[at] == 0xFF {
            let n = (Int(data[at + 3] & 3) << 11) | (Int(data[at + 4]) << 3) | Int(data[at + 5] >> 5)
            guard n > 7 else { break }
            at += n
            packets += 1
        }
        return Double(packets) * Double(packetFrames) / Microphone.rate
    }
}
