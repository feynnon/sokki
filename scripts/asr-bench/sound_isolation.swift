// Runs macOS's Sound Isolation audio unit (AUSoundIsolation, the engine behind
// the Voice Isolation mic mode, macOS 13+) over WAV files, offline.
//
//   swiftc -O scripts/asr-bench/sound_isolation.swift -o /tmp/sound_isolation
//   /tmp/sound_isolation [--mix 0..100] IN.wav OUT.wav [IN.wav OUT.wav ...]
//
// --mix sets the unit's wet/dry mix in percent (default 100 = full isolation).
// Used by scripts/asr-bench/denoise.sh to test denoising before speech
// recognition; not part of the app.
import AVFoundation
import AudioToolbox

func isolate(_ inURL: URL, _ outURL: URL, mix: Float) throws {
    let inFile = try AVAudioFile(forReading: inURL)
    let format = inFile.processingFormat
    let engine = AVAudioEngine()
    let player = AVAudioPlayerNode()
    let desc = AudioComponentDescription(
        componentType: kAudioUnitType_Effect,
        componentSubType: 0x766F_6973,  // 'vois' = kAudioUnitSubType_AUSoundIsolation
        componentManufacturer: kAudioUnitManufacturer_Apple,
        componentFlags: 0, componentFlagsMask: 0)
    let effect = AVAudioUnitEffect(audioComponentDescription: desc)
    engine.attach(player)
    engine.attach(effect)
    engine.connect(player, to: effect, format: format)
    engine.connect(effect, to: engine.mainMixerNode, format: format)
    // Parameter 95782 is the wet/dry mix in AUSoundIsolation (percent); set
    // it when present, ignore otherwise.
    if let tree = effect.auAudioUnit.parameterTree {
        for p in tree.allParameters where p.identifier.lowercased().contains("mix") || p.address == 95782 {
            p.value = mix
        }
    }
    try engine.enableManualRenderingMode(.offline, format: format, maximumFrameCount: 4096)
    try engine.start()
    player.scheduleFile(inFile, at: nil)
    player.play()
    let out = try AVAudioFile(forWriting: outURL, settings: inFile.fileFormat.settings,
                              commonFormat: format.commonFormat, interleaved: format.isInterleaved)
    let buf = AVAudioPCMBuffer(pcmFormat: engine.manualRenderingFormat,
                               frameCapacity: engine.manualRenderingMaximumFrameCount)!
    // Render the file plus a short tail for the unit's latency.
    let total = inFile.length + AVAudioFramePosition(format.sampleRate * 0.5)
    while engine.manualRenderingSampleTime < total {
        let n = min(AVAudioFrameCount(total - engine.manualRenderingSampleTime), buf.frameCapacity)
        let status = try engine.renderOffline(n, to: buf)
        if status == .success { try out.write(from: buf) } else if status == .error { break }
    }
    player.stop()
    engine.stop()
}

var args = Array(CommandLine.arguments.dropFirst())
var mix: Float = 100
if args.first == "--mix" { mix = Float(args[1]) ?? 100; args.removeFirst(2) }
guard args.count >= 2, args.count % 2 == 0 else {
    FileHandle.standardError.write("usage: sound_isolation [--mix P] IN OUT [IN OUT ...]\n".data(using: .utf8)!)
    exit(2)
}
for i in stride(from: 0, to: args.count, by: 2) {
    do { try isolate(URL(fileURLWithPath: args[i]), URL(fileURLWithPath: args[i + 1]), mix: mix) }
    catch { FileHandle.standardError.write("\(args[i]): \(error)\n".data(using: .utf8)!); exit(1) }
}
