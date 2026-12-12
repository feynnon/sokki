// Prints 1 when the Mac's screen is locked, else 0. `ioreg -n Root` doesn't
// show CGSSessionScreenIsLocked on macOS 26 (4.12.2026: a locked screen read
// as unlocked, and the terminal night test opened no window).
import CoreGraphics
let d = CGSessionCopyCurrentDictionary() as? [String: Any] ?? [:]
print((d["CGSSessionScreenIsLocked"] as? Bool ?? false) ? 1 : 0)
