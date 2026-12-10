// Records one window through Sokki's screen capture code
// (src-tauri/swift/video_capture.swift), the way a window chosen in macOS's
// picker is recorded, for `seconds`, and prints what came out. Run by
// run.sh from a shell that may record the screen.
import AppKit
import Foundation

// ScreenCaptureKit needs a connection to the window server, as in the app.
_ = NSApplication.shared

let args = CommandLine.arguments
guard args.count == 4, let windowID = UInt32(args[1]), let seconds = Double(args[3]) else {
    FileHandle.standardError.write("usage: picker-check <window id> <out.mov> <seconds>\n".data(using: .utf8)!)
    exit(2)
}
let config = #"{"screen":{"test_window_id":\#(windowID),"path":"\#(args[2])","max_height":1080,"fps":2,"quality":0.5,"key_frame_s":10}}"#
var error: UnsafeMutablePointer<CChar>?
let started = Date()
guard let handle = config.withCString({ sokki_video_start($0, &error) }) else {
    print("start failed: \(error.map { String(cString: $0) } ?? "?")")
    exit(1)
}
print(String(format: "started in %.0f ms", Date().timeIntervalSince(started) * 1000))
let picked = sokki_video_picked(handle)!
print("picked: \(String(cString: picked))")
sokki_video_free(picked)
Thread.sleep(forTimeInterval: seconds)
let report = sokki_video_stop(handle)!
print("report: \(String(cString: report))")
sokki_video_free(report)
