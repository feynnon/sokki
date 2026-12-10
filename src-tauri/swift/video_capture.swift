// Screen recording for "Meeting with screen", and one video of it with the
// meeting's sound. C ABI in video_capture.h; Rust side in src/video/bridge.rs.
//
// Screen: ScreenCaptureKit (macOS 12.3+), Sokki's own windows (the recording
// pill) left out. ScreenCaptureKit scales the screen down and limits the frame
// rate; AVAssetWriter encodes it with the hardware HEVC encoder at a fixed
// quality as a .mov file (settings from Rust, measured in
// docs/research/screen-recording-size-2026-11.md). Frame times are host-clock
// times; the first one is turned into wall-clock microseconds so it lines up
// with the meeting's audio tracks.
//
// Render: AVMutableComposition of the screen video and the audio tracks,
// written as one .mp4. The video is copied as it is (no second encode); the
// audio tracks are mixed into one AAC track.

import AVFoundation
import CoreGraphics
import CoreMedia
import Foundation
import ScreenCaptureKit

// MARK: - Helpers

private func cString(_ s: String) -> UnsafeMutablePointer<CChar>? { strdup(s) }

private func json(_ value: Any) -> UnsafeMutablePointer<CChar>? {
    let data = (try? JSONSerialization.data(withJSONObject: value)) ?? Data("{}".utf8)
    return cString(String(decoding: data, as: UTF8.self))
}

private func parse(_ config: UnsafePointer<CChar>?) -> [String: Any] {
    guard let config else { return [:] }
    let data = Data(String(cString: config).utf8)
    return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
}

private func setError(_ out: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?, _ message: String) {
    out?.pointee = strdup(message)
}

/// Wall-clock microseconds of a host-clock time.
private func wallMicros(ofHostTime time: CMTime) -> UInt64 {
    let hostNow = CMClockGetTime(CMClockGetHostTimeClock())
    let ago = CMTimeGetSeconds(CMTimeSubtract(hostNow, time))
    let wall = Date().timeIntervalSince1970 - max(0, ago)
    return UInt64(wall * 1_000_000)
}

/// Waits for an async call from a C function. The work runs on a detached task.
private func blocking<T>(_ work: @escaping () async -> T) -> T {
    let semaphore = DispatchSemaphore(value: 0)
    var result: T?
    Task.detached {
        result = await work()
        semaphore.signal()
    }
    semaphore.wait()
    return result!
}

// MARK: - Writer

/// How the screen is encoded. Defaults are only a fallback; Rust sends them.
private struct Encoding {
    /// Frames are scaled to at most this many pixels high (0: native).
    var maxHeight = 0
    /// At most this many frames per second; an unchanged screen sends none.
    var fps = 30.0
    /// HEVC constant quality, 0...1 (0: the encoder's default bit rate).
    var quality = 0.0
    /// Seconds between key frames.
    var keyFrameSeconds = 10.0

    init(_ cfg: [String: Any]) {
        if let v = cfg["max_height"] as? NSNumber { maxHeight = v.intValue }
        if let v = cfg["fps"] as? NSNumber, v.doubleValue > 0 { fps = v.doubleValue }
        if let v = cfg["quality"] as? NSNumber { quality = v.doubleValue }
        if let v = cfg["key_frame_s"] as? NSNumber, v.doubleValue > 0 { keyFrameSeconds = v.doubleValue }
    }

    /// The capture size for a display of `width` x `height` pixels: scaled
    /// down to `maxHeight`, even numbers (the encoder needs them).
    func size(width: Int, height: Int) -> (Int, Int) {
        guard maxHeight > 0, height > maxHeight else { return (width & ~1, height & ~1) }
        let w = Int((Double(width) * Double(maxHeight) / Double(height)).rounded())
        return (w & ~1, maxHeight & ~1)
    }
}

/// One video file written from sample buffers as they arrive.
private final class VideoWriter {
    let url: URL
    private let encoding: Encoding
    private let writer: AVAssetWriter
    private var input: AVAssetWriterInput?
    private let queue = DispatchQueue(label: "org.sokki.video.writer")
    private(set) var frames = 0
    private(set) var firstMicros: UInt64 = 0
    private var started = false
    private var finished = false
    private(set) var error: String?

    init(url: URL, encoding: Encoding) throws {
        self.url = url
        self.encoding = encoding
        try? FileManager.default.removeItem(at: url)
        writer = try AVAssetWriter(outputURL: url, fileType: .mov)
    }

    func append(_ buffer: CMSampleBuffer) {
        queue.sync {
            guard !finished, let image = CMSampleBufferGetImageBuffer(buffer) else { return }
            if input == nil {
                let width = CVPixelBufferGetWidth(image)
                let height = CVPixelBufferGetHeight(image)
                var compression: [String: Any] = [
                    AVVideoExpectedSourceFrameRateKey: encoding.fps,
                    AVVideoMaxKeyFrameIntervalDurationKey: encoding.keyFrameSeconds,
                    AVVideoAllowFrameReorderingKey: false,
                ]
                if encoding.quality > 0 { compression[AVVideoQualityKey] = encoding.quality }
                let settings: [String: Any] = [
                    AVVideoCodecKey: AVVideoCodecType.hevc,
                    AVVideoWidthKey: width,
                    AVVideoHeightKey: height,
                    AVVideoCompressionPropertiesKey: compression,
                ]
                let input = AVAssetWriterInput(mediaType: .video, outputSettings: settings)
                input.expectsMediaDataInRealTime = true
                guard writer.canAdd(input) else {
                    error = "The video file could not be set up."
                    finished = true
                    return
                }
                writer.add(input)
                self.input = input
            }
            let time = CMSampleBufferGetPresentationTimeStamp(buffer)
            if !started {
                guard writer.startWriting() else {
                    error = writer.error?.localizedDescription ?? "The video file could not be started."
                    finished = true
                    return
                }
                writer.startSession(atSourceTime: time)
                firstMicros = wallMicros(ofHostTime: time)
                started = true
                // Kept next to the file, so a recording cut by a quit still
                // lines up with its sound.
                try? String(firstMicros).write(toFile: url.path + ".first_us", atomically: true, encoding: .utf8)
            }
            if let input, input.isReadyForMoreMediaData, input.append(buffer) {
                frames += 1
            }
        }
    }

    func finish() {
        var wait = false
        queue.sync {
            guard !finished else { return }
            finished = true
            if started {
                input?.markAsFinished()
                wait = true
            }
        }
        guard wait else {
            try? FileManager.default.removeItem(at: url)
            return
        }
        let done = DispatchSemaphore(value: 0)
        writer.finishWriting { done.signal() }
        done.wait()
        if writer.status != .completed {
            error = writer.error?.localizedDescription ?? "The video file could not be finished."
        }
    }

    var report: [String: Any] {
        var r: [String: Any] = ["path": url.path, "first_us": firstMicros, "frames": frames]
        if let error { r["error"] = error }
        return r
    }
}

// MARK: - Screen

@available(macOS 12.3, *)
private final class ScreenRecorder: NSObject, SCStreamOutput, SCStreamDelegate {
    let writer: VideoWriter
    private var stream: SCStream?
    private let queue = DispatchQueue(label: "org.sokki.video.screen")
    private(set) var stopError: String?
    private(set) var stoppedByPerson = false
    private let encoding: Encoding

    init(path: String, encoding: Encoding) throws {
        self.encoding = encoding
        writer = try VideoWriter(url: URL(fileURLWithPath: path), encoding: encoding)
    }

    func start(displayID: CGDirectDisplayID) async throws {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
        guard let display = content.displays.first(where: { $0.displayID == displayID }) ?? content.displays.first else {
            throw NSError(domain: "Sokki", code: 1, userInfo: [NSLocalizedDescriptionKey: "No screen to record."])
        }
        // Sokki's own windows (the camera bubble, the bar) stay out of the video.
        let ownBundle = Bundle.main.bundleIdentifier
        let own = content.applications.filter { $0.bundleIdentifier == ownBundle || $0.processID == getpid() }
        let filter = SCContentFilter(display: display, excludingApplications: own, exceptingWindows: [])
        let scale = CGFloat(CGDisplayPixelsWide(display.displayID)) / CGFloat(max(display.width, 1))
        let factor = max(scale, 1)
        try await start(filter: filter, width: CGFloat(display.width) * factor, height: CGFloat(display.height) * factor)
    }

    /// Records what the person chose in macOS's picker (`filter`), sized to
    /// its content.
    @available(macOS 14.0, *)
    func start(picked filter: SCContentFilter) async throws {
        let scale = CGFloat(filter.pointPixelScale)
        let rect = filter.contentRect
        try await start(filter: filter, width: rect.width * max(scale, 1), height: rect.height * max(scale, 1))
    }

    private func start(filter: SCContentFilter, width pixelsWide: CGFloat, height pixelsHigh: CGFloat) async throws {
        let config = SCStreamConfiguration()
        // ScreenCaptureKit scales on the GPU, so a smaller size also costs less.
        let (width, height) = encoding.size(width: max(Int(pixelsWide), 2), height: max(Int(pixelsHigh), 2))
        config.width = width
        config.height = height
        config.minimumFrameInterval = CMTime(seconds: 1 / encoding.fps, preferredTimescale: 600)
        config.pixelFormat = kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        config.showsCursor = true
        config.queueDepth = 6

        let stream = SCStream(filter: filter, configuration: config, delegate: self)
        try stream.addStreamOutput(self, type: .screen, sampleHandlerQueue: queue)
        try await stream.startCapture()
        self.stream = stream
    }

    /// The person chose something else for this recording (macOS's menu-bar
    /// item for screen sharing, or the picker shown again): records that from
    /// now on, in the same file.
    func update(_ filter: SCContentFilter) {
        stream?.updateContentFilter(filter) { error in
            if let error { NSLog("Sokki screen: the new choice could not be applied: \(error.localizedDescription)") }
        }
    }

    func owns(_ other: SCStream?) -> Bool {
        guard let other, let stream else { return false }
        return other === stream
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer buffer: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen, buffer.isValid else { return }
        // Only complete frames carry an image; idle frames mean "nothing changed".
        guard
            let attachments = CMSampleBufferGetSampleAttachmentsArray(buffer, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
            let raw = attachments.first?[.status] as? Int,
            SCFrameStatus(rawValue: raw) == .complete
        else { return }
        writer.append(buffer)
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        // Stopped in macOS's menu-bar item for screen sharing: the person
        // ended it on purpose; the file so far is kept.
        if (error as NSError).code == SCStreamError.Code.userStopped.rawValue {
            NSLog("Sokki screen: stopped in macOS's screen sharing menu")
            stoppedByPerson = true
            return
        }
        stopError = error.localizedDescription
    }

    func stop() async {
        if let stream {
            try? await stream.stopCapture()
        }
        stream = nil
        writer.finish()
    }
}

// MARK: - macOS's picker

/// What the person chose in macOS's picker, for the pill: {"kind":
/// "window|application|display", "name": app name or ""}. The name is known
/// only on macOS 15.2+.
@available(macOS 14.0, *)
private func describe(_ filter: SCContentFilter) -> [String: Any] {
    var kind = "display"
    switch filter.style {
    case .window: kind = "window"
    case .application: kind = "application"
    default: kind = "display"
    }
    var name = ""
    if #available(macOS 15.2, *) {
        if kind == "window" {
            name = filter.includedWindows.first?.owningApplication?.applicationName ?? ""
        } else if kind == "application" {
            name = filter.includedApplications.first?.applicationName ?? ""
        }
    }
    return ["kind": kind, "name": name]
}

/// A display chosen in the picker shows Sokki's own pill. With Screen
/// Recording allowed and macOS 15.2+, the same display without Sokki's
/// windows; otherwise the picker's filter as it is.
@available(macOS 14.0, *)
private func withoutSokki(_ filter: SCContentFilter) async -> SCContentFilter {
    guard filter.style == .display, CGPreflightScreenCaptureAccess() else { return filter }
    guard #available(macOS 15.2, *), let picked = filter.includedDisplays.first else { return filter }
    guard let content = try? await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true),
          let display = content.displays.first(where: { $0.displayID == picked.displayID })
    else { return filter }
    let ownBundle = Bundle.main.bundleIdentifier
    let own = content.applications.filter { $0.bundleIdentifier == ownBundle || $0.processID == getpid() }
    return SCContentFilter(display: display, excludingApplications: own, exceptingWindows: [])
}

/// macOS's own picker (`SCContentSharingPicker`, macOS 14+), the one Chrome
/// and other apps show when sharing: window, app or display. Content chosen
/// there may be recorded without the Screen Recording permission, for that
/// one recording (WWDC23 "What's new in privacy"). One choice at a time;
/// changes the person makes later (macOS's menu-bar item) go to the
/// recording that owns the stream.
@available(macOS 14.0, *)
private final class Picker: NSObject, SCContentSharingPickerObserver {
    static let shared = Picker()

    enum Outcome {
        case picked(SCContentFilter)
        case cancelled
        case failed(String)
    }

    private let lock = NSLock()
    private var waiting: ((Outcome) -> Void)?
    /// The recordings running now, to pass a changed choice on to.
    private var recorders: [ScreenRecorder] = []
    private var installed = false

    /// Shows the picker and waits for the choice, at most `timeout` seconds.
    func pick(timeout: Double) -> Outcome {
        let done = DispatchSemaphore(value: 0)
        var outcome: Outcome = .cancelled
        lock.lock()
        if waiting != nil {
            lock.unlock()
            return .failed("macOS's picker is open already.")
        }
        waiting = { result in
            outcome = result
            done.signal()
        }
        lock.unlock()
        DispatchQueue.main.async {
            let picker = SCContentSharingPicker.shared
            if !self.installed {
                picker.add(self)
                self.installed = true
            }
            var config = SCContentSharingPickerConfiguration()
            config.allowedPickerModes = [.singleWindow, .singleApplication, .singleDisplay]
            config.allowsChangingSelectedContent = true
            if let own = Bundle.main.bundleIdentifier { config.excludedBundleIDs = [own] }
            picker.defaultConfiguration = config
            picker.isActive = true
            picker.present()
        }
        if done.wait(timeout: .now() + timeout) == .timedOut {
            lock.lock()
            waiting = nil
            lock.unlock()
            return .cancelled
        }
        return outcome
    }

    func track(_ recorder: ScreenRecorder) {
        lock.lock(); recorders.append(recorder); lock.unlock()
    }

    func untrack(_ recorder: ScreenRecorder) {
        lock.lock(); recorders.removeAll { $0 === recorder }; lock.unlock()
    }

    private func finish(_ outcome: Outcome) -> Bool {
        lock.lock()
        let callback = waiting
        waiting = nil
        lock.unlock()
        guard let callback else { return false }
        callback(outcome)
        return true
    }

    func contentSharingPicker(_ picker: SCContentSharingPicker, didUpdateWith filter: SCContentFilter, for stream: SCStream?) {
        if stream == nil, finish(.picked(filter)) { return }
        lock.lock()
        let owner = recorders.first { $0.owns(stream) } ?? (stream == nil ? recorders.last : nil)
        lock.unlock()
        guard let owner else { return }
        Task {
            let filter = await withoutSokki(filter)
            owner.update(filter)
            NSLog("Sokki screen: the person chose something else to record: \(describe(filter))")
        }
    }

    func contentSharingPicker(_ picker: SCContentSharingPicker, didCancelFor stream: SCStream?) {
        if stream == nil { _ = finish(.cancelled) }
    }

    func contentSharingPickerStartDidFailWithError(_ error: Error) {
        _ = finish(.failed(error.localizedDescription))
    }
}

/// Whether this macOS has the picker (macOS 14+). Never shows anything.
@_cdecl("sokki_video_picker_available")
public func sokki_video_picker_available() -> Bool {
    if #available(macOS 14.0, *) { return true }
    return false
}

// MARK: - Recording handle

private final class Recording {
    var screen: AnyObject?
    /// What the person chose in macOS's picker, if it was used.
    var picked: [String: Any]?
}

// MARK: - Sources and permissions

@_cdecl("sokki_video_sources")
public func sokki_video_sources() -> UnsafeMutablePointer<CChar>? {
    var displays: [[String: Any]] = []
    var count: UInt32 = 0
    CGGetActiveDisplayList(0, nil, &count)
    var ids = [CGDirectDisplayID](repeating: 0, count: Int(count))
    CGGetActiveDisplayList(count, &ids, &count)
    for id in ids.prefix(Int(count)) {
        let bounds = CGDisplayBounds(id)
        displays.append([
            "id": id,
            "width": Int(bounds.width),
            "height": Int(bounds.height),
            "main": CGDisplayIsMain(id) != 0,
        ])
    }
    return json([
        "screen": CGPreflightScreenCaptureAccess() ? "allowed" : "not_allowed",
        "displays": displays,
    ])
}

@_cdecl("sokki_video_request_screen")
public func sokki_video_request_screen() -> Bool {
    if CGPreflightScreenCaptureAccess() { return true }
    return CGRequestScreenCaptureAccess()
}

// MARK: - Start / stop

@_cdecl("sokki_video_start")
public func sokki_video_start(
    _ config: UnsafePointer<CChar>?,
    _ outError: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?
) -> UnsafeMutableRawPointer? {
    let cfg = parse(config)
    let recording = Recording()
    guard let screen = cfg["screen"] as? [String: Any], let path = screen["path"] as? String else {
        setError(outError, "Nothing to record.")
        return nil
    }
    guard #available(macOS 12.3, *) else {
        setError(outError, "Screen recording needs macOS 12.3 or later.")
        return nil
    }
    do {
        let recorder = try ScreenRecorder(path: path, encoding: Encoding(screen))
        if let windowID = (screen["test_window_id"] as? NSNumber)?.uint32Value {
            // Test only (scripts/screen-picker/run.sh): records this window
            // the way a window chosen in the picker is recorded, without
            // showing the picker (which needs a person).
            guard #available(macOS 14.0, *) else {
                setError(outError, "picker_unavailable")
                return nil
            }
            let error: Error? = blocking {
                do {
                    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
                    guard let window = content.windows.first(where: { $0.windowID == windowID }) else {
                        throw NSError(domain: "Sokki", code: 2, userInfo: [NSLocalizedDescriptionKey: "No such window."])
                    }
                    let filter = SCContentFilter(desktopIndependentWindow: window)
                    recording.picked = describe(filter)
                    try await recorder.start(picked: filter)
                    return nil
                } catch { return error }
            }
            if let error { throw error }
        } else if screen["pick"] as? Bool == true {
            // macOS's picker: the person chooses a window, an app or a display.
            guard #available(macOS 14.0, *) else {
                setError(outError, "picker_unavailable")
                return nil
            }
            let timeout = (screen["pick_timeout_s"] as? NSNumber)?.doubleValue ?? 120
            switch Picker.shared.pick(timeout: timeout) {
            case .cancelled:
                setError(outError, "cancelled")
                try? FileManager.default.removeItem(atPath: path)
                return nil
            case .failed(let message):
                setError(outError, "picker_failed: \(message)")
                return nil
            case .picked(let chosen):
                let error: Error? = blocking {
                    let filter = await withoutSokki(chosen)
                    do { try await recorder.start(picked: filter); return nil } catch { return error }
                }
                if let error { throw error }
                recording.picked = describe(chosen)
                Picker.shared.track(recorder)
            }
        } else {
            let display = (screen["display"] as? NSNumber)?.uint32Value ?? CGMainDisplayID()
            let error: Error? = blocking {
                do { try await recorder.start(displayID: display); return nil } catch { return error }
            }
            if let error { throw error }
        }
        recording.screen = recorder
    } catch {
        setError(outError, error.localizedDescription)
        return nil
    }
    return Unmanaged.passRetained(recording).toOpaque()
}

@_cdecl("sokki_video_stop")
public func sokki_video_stop(_ handle: UnsafeMutableRawPointer?) -> UnsafeMutablePointer<CChar>? {
    guard let handle else { return json(["screen": NSNull(), "errors": []]) }
    let recording = Unmanaged<Recording>.fromOpaque(handle).takeRetainedValue()
    var errors: [String] = []
    var screenReport: Any = NSNull()
    var stoppedInMenu = false
    if #available(macOS 12.3, *), let screen = recording.screen as? ScreenRecorder {
        if #available(macOS 14.0, *) { Picker.shared.untrack(screen) }
        blocking { await screen.stop() }
        if let e = screen.stopError { errors.append("Screen: \(e)") }
        if screen.stoppedByPerson { stoppedInMenu = true }
        if screen.writer.frames > 0 { screenReport = screen.writer.report }
        if let e = screen.writer.error { errors.append("Screen: \(e)") }
    }
    return json(["screen": screenReport, "errors": errors, "stopped_in_menu": stoppedInMenu])
}

/// What the person chose in macOS's picker for this recording:
/// {"kind","name"}, or {} when the picker wasn't used.
@_cdecl("sokki_video_picked")
public func sokki_video_picked(_ handle: UnsafeMutableRawPointer?) -> UnsafeMutablePointer<CChar>? {
    guard let handle else { return json([:]) }
    let recording = Unmanaged<Recording>.fromOpaque(handle).takeUnretainedValue()
    return json(recording.picked ?? [:])
}

@_cdecl("sokki_video_free")
public func sokki_video_free(_ s: UnsafeMutablePointer<CChar>?) {
    free(s)
}

// MARK: - Render

private struct Source {
    let url: URL
    let firstMicros: UInt64
}

private func source(_ value: Any?) -> Source? {
    guard let dict = value as? [String: Any], let path = dict["path"] as? String else { return nil }
    let first = (dict["first_us"] as? NSNumber)?.uint64Value ?? 0
    return Source(url: URL(fileURLWithPath: path), firstMicros: first)
}

private func fail(_ code: Int, _ message: String) -> NSError {
    NSError(domain: "Sokki", code: code, userInfo: [NSLocalizedDescriptionKey: message])
}

/// The screen video with the meeting's sound, lined up by first-frame and
/// first-sample times, as one .mp4.
private func render(_ cfg: [String: Any]) async throws {
    guard let out = cfg["out"] as? String else { throw fail(12, "No output path.") }
    guard let screen = source(cfg["screen"]) else { throw fail(13, "Nothing to render.") }
    let audio = (cfg["audio"] as? [Any] ?? []).compactMap(source)

    // The video starts with the screen's first frame. Sound from before it
    // is cut: a screen added to a meeting that was already recording
    // starts later than its sound, and a video that shows nothing for its
    // first half hour is no use. (A meeting with screen from the start: the
    // screen's first frame comes a moment after the sound.)
    let origin = screen.firstMicros > 0
        ? screen.firstMicros
        : (audio.map(\.firstMicros).filter { $0 > 0 }.min() ?? 0)
    func offset(_ s: Source) -> CMTime {
        let us = s.firstMicros > origin ? s.firstMicros - origin : 0
        return CMTime(value: CMTimeValue(us), timescale: 1_000_000)
    }
    /// How much of a track lies before the origin, and is cut.
    func cut(_ s: Source) -> CMTime {
        let us = origin > s.firstMicros && s.firstMicros > 0 ? origin - s.firstMicros : 0
        return CMTime(value: CMTimeValue(us), timescale: 1_000_000)
    }

    let composition = AVMutableComposition()
    let asset = AVURLAsset(url: screen.url)
    guard let track = try await asset.loadTracks(withMediaType: .video).first,
          let target = composition.addMutableTrack(withMediaType: .video, preferredTrackID: kCMPersistentTrackID_Invalid)
    else { throw fail(14, "The recorded video could not be read.") }
    let (range, transform) = try await track.load(.timeRange, .preferredTransform)
    try target.insertTimeRange(range, of: track, at: offset(screen))
    target.preferredTransform = transform
    let end = CMTimeAdd(offset(screen), range.duration)

    // Trimmed copies of tracks that start before the video, until the
    // export is written.
    var trimmed: [URL] = []
    defer { for url in trimmed { try? FileManager.default.removeItem(at: url) } }
    for s in audio {
        var url = s.url
        let skip = cut(s)
        if CMTimeCompare(skip, .zero) > 0 {
            guard let copy = try? trim(s.url, skipping: skip.seconds) else { continue }
            trimmed.append(copy)
            url = copy
        }
        let a = AVURLAsset(url: url)
        guard let t = try? await a.loadTracks(withMediaType: .audio).first,
              let full = try? await t.load(.timeRange),
              CMTimeCompare(full.duration, .zero) > 0,
              let dst = composition.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid)
        else { continue }
        try dst.insertTimeRange(full, of: t, at: offset(s))
    }

    let outURL = URL(fileURLWithPath: out)
    try? FileManager.default.removeItem(at: outURL)
    try await write(composition, end: end, to: outURL)
}

/// A copy of an audio file without its first `seconds`, as 16-bit PCM in a
/// temporary .caf; nil when nothing is left. AVFoundation can't start a
/// FLAC track (the meeting's tracks) part way in: from about 8 s on the
/// track came back empty and the video had no sound (measured 7.12.2026,
/// a screen added 13 s into a meeting). So the file is read from the top.
private func trim(_ url: URL, skipping seconds: Double) throws -> URL? {
    let input = try AVAudioFile(forReading: url)
    let format = input.processingFormat
    let skip = AVAudioFramePosition(seconds * format.sampleRate)
    guard skip < input.length,
          let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 65_536)
    else { return nil }
    let out = FileManager.default.temporaryDirectory
        .appendingPathComponent("sokki-audio-\(UUID().uuidString).caf")
    let output = try AVAudioFile(
        forWriting: out,
        settings: [
            AVFormatIDKey: kAudioFormatLinearPCM,
            AVSampleRateKey: format.sampleRate,
            AVNumberOfChannelsKey: format.channelCount,
            AVLinearPCMBitDepthKey: 16,
            AVLinearPCMIsFloatKey: false,
            AVLinearPCMIsBigEndianKey: false,
        ],
        commonFormat: format.commonFormat,
        interleaved: format.isInterleaved)
    var position: AVAudioFramePosition = 0
    while input.framePosition < input.length {
        try input.read(into: buffer)
        let n = AVAudioFramePosition(buffer.frameLength)
        if n == 0 { break }
        defer { position += n }
        if position + n <= skip { continue }
        let from = max(0, skip - position)
        if from > 0 {
            // Drop the buffer's first `from` frames.
            let rest = AVAudioFrameCount(n - from)
            guard let part = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: rest) else { continue }
            part.frameLength = rest
            let bytes = Int(format.streamDescription.pointee.mBytesPerFrame)
            let src = UnsafeMutableAudioBufferListPointer(buffer.mutableAudioBufferList)
            let dst = UnsafeMutableAudioBufferListPointer(part.mutableAudioBufferList)
            for (i, b) in src.enumerated() where i < dst.count {
                guard let s = b.mData, let d = dst[i].mData else { continue }
                memcpy(d, s.advanced(by: Int(from) * bytes), Int(rest) * bytes)
            }
            try output.write(from: part)
        } else {
            try output.write(from: buffer)
        }
    }
    return out
}

/// Writes the composition as .mp4: the video samples as they are (they were
/// encoded during the recording, a second encode would only add size and
/// time), the audio tracks mixed into one AAC track.
private func write(_ composition: AVComposition, end: CMTime, to url: URL) async throws {
    guard let videoTrack = composition.tracks(withMediaType: .video).first else {
        throw fail(14, "The recorded video could not be read.")
    }
    let audioTracks = composition.tracks(withMediaType: .audio)
    let reader = try AVAssetReader(asset: composition)
    reader.timeRange = CMTimeRange(start: .zero, duration: end)
    let writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
    writer.shouldOptimizeForNetworkUse = true

    let videoOut = AVAssetReaderTrackOutput(track: videoTrack, outputSettings: nil)
    videoOut.alwaysCopiesSampleData = false
    guard reader.canAdd(videoOut) else { throw fail(15, "The video could not be exported.") }
    reader.add(videoOut)
    let hint = (try? await videoTrack.load(.formatDescriptions))?.first
    let videoIn = AVAssetWriterInput(mediaType: .video, outputSettings: nil, sourceFormatHint: hint)
    videoIn.transform = videoTrack.preferredTransform
    videoIn.expectsMediaDataInRealTime = false
    guard writer.canAdd(videoIn) else { throw fail(15, "The video could not be exported.") }
    writer.add(videoIn)

    var pairs: [(AVAssetReaderOutput, AVAssetWriterInput)] = [(videoOut, videoIn)]
    if !audioTracks.isEmpty {
        // Speech, recorded at 16 kHz: one channel, 32 kbit/s AAC (0.24 MB a minute).
        let audioOut = AVAssetReaderAudioMixOutput(audioTracks: audioTracks, audioSettings: [
            AVFormatIDKey: kAudioFormatLinearPCM,
            AVSampleRateKey: 16_000,
            AVNumberOfChannelsKey: 1,
            AVLinearPCMBitDepthKey: 16,
            AVLinearPCMIsFloatKey: false,
            AVLinearPCMIsBigEndianKey: false,
            AVLinearPCMIsNonInterleaved: false,
        ])
        let audioIn = AVAssetWriterInput(mediaType: .audio, outputSettings: [
            AVFormatIDKey: kAudioFormatMPEG4AAC,
            AVSampleRateKey: 16_000,
            AVNumberOfChannelsKey: 1,
            AVEncoderBitRateKey: 32_000,
        ])
        audioIn.expectsMediaDataInRealTime = false
        if reader.canAdd(audioOut), writer.canAdd(audioIn) {
            reader.add(audioOut)
            writer.add(audioIn)
            pairs.append((audioOut, audioIn))
        }
    }

    guard reader.startReading() else {
        throw reader.error ?? fail(15, "The video could not be exported.")
    }
    guard writer.startWriting() else {
        reader.cancelReading()
        throw writer.error ?? fail(15, "The video could not be exported.")
    }
    writer.startSession(atSourceTime: .zero)

    await withTaskGroup(of: Void.self) { group in
        for (index, (output, input)) in pairs.enumerated() {
            group.addTask {
                await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
                    let queue = DispatchQueue(label: "org.sokki.video.render.\(index)")
                    input.requestMediaDataWhenReady(on: queue) {
                        while input.isReadyForMoreMediaData {
                            guard reader.status == .reading, let buffer = output.copyNextSampleBuffer() else {
                                input.markAsFinished()
                                done.resume()
                                return
                            }
                            if !input.append(buffer) {
                                input.markAsFinished()
                                done.resume()
                                return
                            }
                        }
                    }
                }
            }
        }
    }

    if reader.status == .failed || writer.status == .failed {
        writer.cancelWriting()
        throw writer.error ?? reader.error ?? fail(16, "The video could not be exported.")
    }
    writer.endSession(atSourceTime: end)
    await writer.finishWriting()
    if writer.status != .completed {
        throw writer.error ?? fail(16, "The video could not be exported.")
    }
}

@_cdecl("sokki_video_render")
public func sokki_video_render(
    _ config: UnsafePointer<CChar>?,
    _ outError: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?
) -> Bool {
    let cfg = parse(config)
    let error: Error? = blocking {
        do { try await render(cfg); return nil } catch { return error }
    }
    if let error {
        setError(outError, error.localizedDescription)
        return false
    }
    return true
}
