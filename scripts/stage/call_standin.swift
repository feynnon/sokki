// A stand-in for the call (Meet tab, Zoom) in the stage test of "Join"
// (scripts/stage/test-join-focus.sh). Sokki Test opens the link in this app
// (SOKKI_TEST_OPEN_WITH) instead of the person's browser. It puts its one
// window on the display STANDIN_DISPLAY (the hidden stage) and appends each
// link it gets to STANDIN_LOG.
import AppKit

let env = ProcessInfo.processInfo.environment
func note(_ s: String) {
  guard let path = env["STANDIN_LOG"], let h = FileHandle(forWritingAtPath: path)
    ?? { FileManager.default.createFile(atPath: path, contents: nil); return FileHandle(forWritingAtPath: path) }()
  else { return }
  h.seekToEndOfFile(); h.write((s + "\n").data(using: .utf8)!); h.closeFile()
}

final class Delegate: NSObject, NSApplicationDelegate {
  var window: NSWindow!
  func applicationDidFinishLaunching(_ n: Notification) {
    let want = env["STANDIN_DISPLAY"].flatMap { UInt32($0) }
    let screen = NSScreen.screens.first {
      ($0.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value == want
    }
    guard let screen else { note("no stage display \(want.map(String.init) ?? "-")"); exit(2) }
    let f = screen.frame
    window = NSWindow(contentRect: NSRect(x: f.minX + 80, y: f.minY + 80, width: 640, height: 360),
                      styleMask: [.titled], backing: .buffered, defer: false, screen: screen)
    window.title = "Sokki stage test: call"
    let label = NSTextField(labelWithString: "A stand-in for the call.")
    label.frame = NSRect(x: 24, y: 160, width: 600, height: 24)
    window.contentView?.addSubview(label)
    window.setFrameOrigin(NSPoint(x: f.minX + 80, y: f.minY + 80))
    window.orderFront(nil)
    note("ready pid \(ProcessInfo.processInfo.processIdentifier)")
  }
  func application(_ app: NSApplication, open urls: [URL]) {
    for u in urls { note("opened \(u.absoluteString)") }
  }
}

let app = NSApplication.shared
let delegate = Delegate()
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()
