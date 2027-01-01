// The iOS app's start: gives Rust its Swift functions, then Tauri takes over
// (window, page, Mac link). SPDX-License-Identifier: GPL-3.0-only

import Foundation

// An interrupted pipe must not end the app (sockets of the Mac link).
signal(SIGPIPE, SIG_IGN)

let sharedFolder = Shared.folder
    ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
try? FileManager.default.createDirectory(at: sharedFolder, withIntermediateDirectories: true)

sokki_ios_register(sharedFolder.path, Shared.engine) { name, args in
    let name = name.map { String(cString: $0) } ?? ""
    let args = args.flatMap { try? JSONSerialization.jsonObject(with: Data(String(cString: $0).utf8)) }
    guard let answer = Bridge.shared.call(name, args as? [String: Any] ?? [:]),
          let json = try? JSONSerialization.data(withJSONObject: answer, options: .fragmentsAllowed)
    else { return nil }
    return strdup(String(decoding: json, as: UTF8.self))
}
Bridge.shared.watchTheApp()
NoteCheck.shared.setUp()
start_app()
