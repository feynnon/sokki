// For each window of a process: its size and level, and whether a click on it
// leaves the app in front alone (the window server's "prevents activation"
// tag, which a non-activating panel carries). Reads only; needs no
// permission. Used by scripts/test-popup-focus.sh.
//
//   swiftc -O -o window-tags scripts/window-tags.swift && ./window-tags <pid>
import CoreGraphics
import Foundation

@_silgen_name("_CGSDefaultConnection") func CGSDefaultConnection() -> Int32
@_silgen_name("CGSGetWindowTags")
func CGSGetWindowTags(_ c: Int32, _ w: UInt32, _ tags: UnsafeMutablePointer<UInt32>, _ bits: Int32) -> Int32

let preventsActivation: UInt32 = 1 << 16

guard let pid = CommandLine.arguments.dropFirst().first.flatMap({ Int($0) }) else {
    FileHandle.standardError.write("usage: window-tags <pid>\n".data(using: .utf8)!)
    exit(2)
}
let all = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
for w in all where w[kCGWindowOwnerPID as String] as? Int == pid {
    let id = w[kCGWindowNumber as String] as? UInt32 ?? 0
    let bounds = w[kCGWindowBounds as String] as? [String: CGFloat] ?? [:]
    var tags: [UInt32] = [0, 0]
    let err = CGSGetWindowTags(CGSDefaultConnection(), id, &tags, 64)
    let onscreen = w[kCGWindowIsOnscreen as String] as? Bool ?? false
    print("window \(id) \(Int(bounds["Width"] ?? 0))x\(Int(bounds["Height"] ?? 0))"
        + " layer=\(w[kCGWindowLayer as String] as? Int ?? 0) onscreen=\(onscreen)"
        + (err == 0 ? " prevents_activation=\(tags[0] & preventsActivation != 0)" : " tags_error=\(err)"))
}
