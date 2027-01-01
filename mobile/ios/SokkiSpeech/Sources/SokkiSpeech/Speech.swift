// Parakeet Ultra on the iPhone's Neural Engine: the model the Mac and the
// Android app dictate with, as Core ML files (FluidInference/parakeet-ultra-coreml).
// The calls come from Rust's own threads (speech.rs) and block until done.
// SPDX-License-Identifier: GPL-3.0-only

import CoreML
import FluidAudio
import Foundation

public enum Speech {
    private static let version = AsrModelVersion.ultra
    /// Parakeet refuses less than 0.3 s; a short word gets silence after it.
    private static let shortest = 16_000

    private actor Engine {
        private var manager: AsrManager?

        func load(_ folder: URL) async throws {
            if manager != nil { return }
            // Else FluidAudio deletes a model that doesn't load and fetches all
            // of it again, unasked, maybe over mobile data.
            ModelHub.offlineMode = true
            Speech.dropOldCopies()
            #if targetEnvironment(simulator)
            let units: [MLComputeUnits] = [.cpuOnly]
            #else
            // On the CPU all 600 MB count as the keyboard's own memory, and iOS
            // ends it at about 80 MB.
            let keyboard = Bundle.main.bundleURL.pathExtension == "appex"
            let units: [MLComputeUnits] = keyboard ? [.cpuAndNeuralEngine] : [.cpuAndNeuralEngine, .cpuOnly]
            #endif
            var failure: Error?
            for unit in units {
                do {
                    let config = MLModelConfiguration()
                    config.computeUnits = unit
                    let models = try await AsrModels.load(from: folder, configuration: config, version: version)
                    let new = AsrManager(config: ASRConfig(
                        tdtConfig: TdtConfig(blankId: version.blankId),
                        encoderHiddenSize: version.encoderHiddenSize))
                    try await new.loadModels(models)
                    manager = new
                    return
                } catch {
                    failure = error
                }
            }
            if let failure { throw failure }
        }

        func run(_ samples: [Float]) async -> String? {
            guard let manager else { return nil }
            var audio = samples
            if audio.count < shortest {
                audio += [Float](repeating: 0, count: shortest - audio.count)
            }
            var state = TdtDecoderState.make(decoderLayers: version.decoderLayers)
            return try? await manager.transcribe(audio, decoderState: &state).text
        }
    }

    private static let engine = Engine()

    /// Core ML prepares the model for each installed version anew and leaves
    /// the last one's files behind, 37 MB for the app and as much for the
    /// keyboard, more after a load that was cut off: 1 GB on the first
    /// tester's iPhone after a week. The app's and the keyboard's are separate, so
    /// each clears its own, once per version and before it loads the model.
    private static func dropOldCopies() {
        let key = "speech_prepared_for"
        let version = Bundle.main.bundlePath // iOS gives every install a new one
        guard UserDefaults.standard.string(forKey: key) != version,
              let caches = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first else { return }
        let old = caches.appendingPathComponent(Bundle.main.bundleIdentifier ?? "")
            .appendingPathComponent("com.apple.e5rt.e5bundlecache")
        if FileManager.default.fileExists(atPath: old.path) {
            do { try FileManager.default.removeItem(at: old) } catch { return } // again next time
        }
        UserDefaults.standard.set(version, forKey: key)
    }

    private final class Box<T>: @unchecked Sendable { var value: T? }

    /// Waits for async work on a thread that isn't Swift's.
    private static func wait<T: Sendable>(_ work: @escaping @Sendable () async -> T) -> T {
        let box = Box<T>()
        let done = DispatchSemaphore(value: 0)
        Task.detached(priority: .userInitiated) {
            box.value = await work()
            done.signal()
        }
        done.wait()
        return box.value!
    }

    /// nil when it's loaded, else what went wrong.
    public static func load(folder: URL) -> String? {
        wait {
            do {
                try await engine.load(folder)
                return nil
            } catch {
                return "Loading the speech model failed: \(error.localizedDescription)"
            }
        }
    }

    public static func run(_ samples: [Float]) -> String? {
        wait { await engine.run(samples) }
    }

    /// Fetches the model (about 630 MB) next to `folder` and moves it there
    /// once complete, so a folder that exists is a model that works. An
    /// interrupted download goes on where it stopped.
    public static func download(
        to folder: URL, progress: @escaping @Sendable (UInt64, UInt64) -> Void
    ) -> String? {
        wait {
            do {
                let files = FileManager.default
                let waiting = folder.deletingLastPathComponent().appendingPathComponent("download")
                try files.createDirectory(at: waiting, withIntermediateDirectories: true)
                let part = waiting.appendingPathComponent(folder.lastPathComponent)
                // Not AsrModels.download: it also compiles the model, for this
                // folder only, and leaves 1.2 GB behind. Half of FluidAudio's
                // progress is for that step.
                ModelHub.offlineMode = false
                defer { ModelHub.offlineMode = true }
                try await ModelHub.download(.parakeetUltra, to: waiting) { p in
                    progress(UInt64(min(1, p.fractionCompleted * 2) * 1000), 1000)
                }
                try files.moveItem(at: part, to: folder)
                try? files.removeItem(at: waiting)
                // It can be downloaded again: not in the iCloud backup.
                var values = URLResourceValues()
                values.isExcludedFromBackup = true
                var target = folder
                try? target.setResourceValues(values)
                return nil
            } catch {
                return "The download failed: \(error.localizedDescription)"
            }
        }
    }
}
