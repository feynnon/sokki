// Logs every app activation ("<ms since epoch> <bundle id> <pid>") to
// stdout, for the stage test of "Join" (scripts/stage/test-join-focus.sh).
import AppKit

// `activations front <pid>` instead brings that app back in front (the
// person's app, after the test).
setvbuf(stdout, nil, _IOLBF, 0)
if CommandLine.arguments.count == 3, CommandLine.arguments[1] == "front",
   let pid = Int32(CommandLine.arguments[2]),
   let a = NSRunningApplication(processIdentifier: pid) {
  exit(a.activate(options: []) ? 0 : 1)
}
NSWorkspace.shared.notificationCenter.addObserver(
  forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
) { n in
  guard let a = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication else { return }
  print("\(Int(Date().timeIntervalSince1970 * 1000)) \(a.bundleIdentifier ?? "-") \(a.processIdentifier)")
}
signal(SIGTERM) { _ in exit(0) }
RunLoop.main.run()
