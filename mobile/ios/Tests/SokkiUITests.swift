// The app and its keyboard on a simulator, the way a person uses them:
//   scripts/test.sh            everything
// Without a microphone: scripts/test.sh puts a spoken WAV into the shared
// folder, which debug builds of the keyboard hear instead (Voice.swift).
// SPDX-License-Identifier: GPL-3.0-only

import XCTest

final class SokkiUITests: XCTestCase {
    let app = XCUIApplication()

    override func setUp() {
        continueAfterFailure = false
        addUIInterruptionMonitor(withDescription: "permissions") { alert in
            for title in ["Allow", "OK", "Allow While Using App"] where alert.buttons[title].exists {
                alert.buttons[title].tap()
                return true
            }
            return false
        }
    }

    private func shot(_ name: String) {
        let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }

    private func tab(_ name: String) {
        let t = app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", name)).firstMatch
        XCTAssert(t.waitForExistence(timeout: 30), "no tab \(name)")
        t.tap()
    }

    func test1_recordsAMeeting() {
        app.launch()
        tab("Meeting")
        shot("meeting")
        app.buttons["Start recording"].tap()
        let stop = app.buttons["Stop recording"]
        if !stop.waitForExistence(timeout: 5) {
            app.tap() // lets the interruption monitor answer
        }
        XCTAssert(stop.waitForExistence(timeout: 20))
        // On with another app in front.
        XCUIDevice.shared.press(.home)
        sleep(4)
        app.activate()
        XCTAssert(stop.waitForExistence(timeout: 10))
        sleep(1) // the way back is animated
        shot("recording")
        stop.tap()
        XCTAssert(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Connect your Mac for a transcript'"))
            .firstMatch.waitForExistence(timeout: 10))
        shot("recorded")
    }

    func test1_showsTheLicenses() {
        app.launch()
        tab("Dictate")
        let open = app.buttons["Licenses"]
        XCTAssert(open.waitForExistence(timeout: 10))
        open.tap()
        // From the file every build makes (scripts/licenses.ts).
        XCTAssert(app.staticTexts["Libraries"].waitForExistence(timeout: 10))
        XCTAssert(app.links["Hex"].exists)
        shot("licenses")
        app.buttons["‹ Back"].tap()
        XCTAssert(open.waitForExistence(timeout: 10))
    }

    /// Settings › Apps › Sokki › Keyboards: Sokki and Full Access on.
    func test2_turnsOnTheKeyboard() {
        app.launch()
        tab("Dictate")
        shot("setup")
        let step = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Turn on the Sokki keyboard'")).firstMatch
        if step.waitForExistence(timeout: 5) {
            step.tap()
            let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
            let keyboards = settings.descendants(matching: .any).matching(NSPredicate(format: "label == 'Keyboards'")).firstMatch
            if !keyboards.waitForExistence(timeout: 5) {
                // The simulator's Settings gets the link to Sokki's page and
                // stays on its first page: go there by hand.
                for name in ["Apps", "Sokki"] {
                    let row = settings.buttons[name].firstMatch
                    for _ in 0..<8 where !(row.exists && row.isHittable) { settings.swipeUp() }
                    XCTAssert(row.exists, "no \(name) in Settings")
                    row.tap()
                }
            }
            XCTAssert(keyboards.waitForExistence(timeout: 20))
            keyboards.tap()
            for name in ["Sokki", "Allow Full Access"] {
                let s = settings.switches[name].firstMatch
                XCTAssert(s.waitForExistence(timeout: 10), "no switch \(name)")
                if s.value as? String == "0" {
                    s.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap()
                    let allow = settings.alerts.buttons["Allow"]
                    if allow.waitForExistence(timeout: 3) { allow.tap() }
                }
                XCTAssertEqual(s.value as? String, "1", name)
            }
            shot("settings")
            app.activate()
        }
        XCTAssert(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Turned on'")).firstMatch
            .waitForExistence(timeout: 10) || app.staticTexts["Sokki keyboard is on"].exists)
    }

    /// The field in the app's setup card, with the Sokki keyboard under it.
    private func openKeyboard() -> XCUIElement {
        app.launch()
        tab("Dictate")
        let field = app.textViews.firstMatch
        XCTAssert(field.waitForExistence(timeout: 10))
        field.tap()
        let mic = app.buttons["sokki mic"]
        for _ in 0..<5 where !app.keys["Space"].waitForExistence(timeout: 3) || !mic.exists {
            let next = app.buttons["Next keyboard"].exists ? app.buttons["Next keyboard"] : app.buttons["Emoji"]
            if next.exists { next.tap() }
            // iOS explains the globe key once, over the keys.
            let tip = app.buttons["Continue"]
            if tip.waitForExistence(timeout: 1) { tip.tap() }
        }
        XCTAssert(app.keys["Space"].exists, "the Sokki keyboard didn't come up")
        return field
    }

    private func type(_ text: String) {
        for c in text {
            let name = c == " " ? "Space" : String(c)
            let key = app.keys[name].exists ? app.keys[name] : app.keys[name.uppercased()]
            key.tap()
        }
    }

    func test3_typesAndFixesTypos() {
        let field = openKeyboard()
        shot("keyboard")
        type("das ist nciht ")
        XCTAssertEqual(field.value as? String, "Das ist nicht ")
        // Delete right after a fix puts back what was typed, and keeps it.
        app.keys["Delete"].tap()
        XCTAssertEqual(field.value as? String, "Das ist nciht ")
        type("und nciht ")
        XCTAssertEqual(field.value as? String, "Das ist nciht und nciht ")
        app.keys["a"].press(forDuration: 1)
        shot("typed")
        app.keys["Delete"].press(forDuration: 5)
        app.keys["Numbers"].tap()
        shot("numbers")
        // In a light app; iOS stays with the keyboard used last.
        let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        settings.launch()
        settings.searchFields.firstMatch.tap()
        XCTAssert(settings.keys["Space"].waitForExistence(timeout: 10))
        sleep(1)
        shot("keyboard light")
    }

    /// Quick typing in three kinds of fields: iOS tells the keyboard about the
    /// text a moment late there, or not at all.
    func test3_fixesFastTypingInAPage() throws {
        try typeFast(into: openKeyboard(), in: app, "the app's page", undo: ("wirklcih", "wirklich"))
    }

    func test3_fixesFastTypingInANativeField() throws {
        _ = openKeyboard() // iOS stays with the keyboard used last
        let reminders = XCUIApplication(bundleIdentifier: "com.apple.reminders")
        reminders.launch()
        for _ in 0..<3 {
            let go = reminders.buttons["Continue"].firstMatch
            guard go.waitForExistence(timeout: 3) else { break }
            go.tap()
        }
        let new = reminders.buttons["New Reminder"].firstMatch
        XCTAssert(new.waitForExistence(timeout: 10), "no new reminder")
        new.tap()
        let title = reminders.descendants(matching: .any).matching(NSPredicate(format: "hasKeyboardFocus == true")).firstMatch
        XCTAssert(title.waitForExistence(timeout: 10), "no field for the new reminder")
        try typeFast(into: title, in: reminders, "a native field", undo: ("ricthig", "richtig"))
    }

    /// An editor of its own in a web page (scripts/test.sh serves it).
    func test3_fixesFastTypingInCodeMirror() throws {
        _ = openKeyboard()
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        safari.launch()
        safari.open(URL(string: "http://localhost:8765/editor.html")!)
        let editor = safari.webViews.textViews["editor"].firstMatch
        guard editor.waitForExistence(timeout: 20) else { throw XCTSkip("the editor's page didn't load") }
        editor.tap()
        try typeFast(into: editor, in: safari, "CodeMirror", undo: ("vieleicht", "vielleicht"))
    }

    /// Two quick taps on space after a word, as on Apple's keyboard.
    func test3_makesAFullStop() throws {
        let field = openKeyboard()
        func text() -> String { (field.value as? String ?? "").replacingOccurrences(of: "\u{a0}", with: " ") }
        try type("das  ist", in: app)
        XCTAssertEqual(text(), "Das. Ist")
        try type(" ", in: app) // waits a second
        try type(" ", in: app)
        XCTAssertEqual(text(), "Das. Ist  ", "two slow taps")
        try type("  ", in: app)
        XCTAssertEqual(text(), "Das. Ist    ", "after a space")
    }

    // MARK: Suggestions

    /// The switch in the Dictate tab; the keyboard reads it when it opens.
    private func suggestions(_ on: Bool) {
        app.launch()
        tab("Dictate")
        let name = NSPredicate(format: "label == 'Suggest words while typing' AND elementType IN %@",
                               [XCUIElement.ElementType.switch, .checkBox].map(\.rawValue))
        let s = app.descendants(matching: .any).matching(name).firstMatch
        XCTAssert(s.waitForExistence(timeout: 10), "no switch for suggestions")
        for _ in 0..<5 where !s.isHittable { app.swipeUp() }
        if (s.value as? String == "1") != on { s.tap() }
        XCTAssertEqual(s.value as? String, on ? "1" : "0")
    }

    /// The words above the keys.
    private func offered(in app: XCUIApplication) -> [XCUIElement] {
        app.buttons.matching(identifier: "sokki word").allElementsBoundByIndex.filter { $0.exists && !$0.label.isEmpty }
    }

    private func type(_ text: String, in app: XCUIApplication) throws {
        let points = text.map { c -> CGPoint in
            let label = c == " " ? "Space" : String(c)
            let key = app.keys[label].exists ? app.keys[label] : app.keys[label.uppercased()]
            return CGPoint(x: key.frame.midX, y: key.frame.midY)
        }
        try FastTaps.tap(points, every: 0.15)
        sleep(1)
    }

    /// Three words, one picked, the full stop after it, and delete.
    private func pickAWord(into field: XCUIElement, in app: XCUIApplication, _ name: String) throws {
        XCTAssert(app.buttons["sokki mic"].waitForExistence(timeout: 10), "no Sokki keyboard in \(name)")
        sleep(1)
        func text() -> String { (field.value as? String ?? "").replacingOccurrences(of: "\u{a0}", with: " ").lowercased() }
        try type("ich hab", in: app)
        let words = offered(in: app)
        shot("suggestions in \(name)")
        XCTAssertEqual(words.count, 3, name)
        let word = words[0].label.lowercased()
        XCTAssert(word.hasPrefix("hab"), "\(word) in \(name)")
        words[0].tap()
        sleep(1)
        XCTAssertEqual(text(), "ich \(word) ", name)
        XCTAssertEqual(offered(in: app).count, 0, "after a pick in \(name)")
        app.keys["Numbers"].tap() // the letters page has no full stop
        app.keys["."].tap()
        sleep(1)
        XCTAssertEqual(text().trimmingCharacters(in: .newlines), "ich \(word).", name)
        app.keys["Delete"].tap()
        app.keys["Delete"].tap()
        sleep(1)
        XCTAssertEqual(text(), "ich \(word.dropLast())", name)
        app.keys["Letters"].tap()
        app.keys["Delete"].press(forDuration: 4)
        sleep(1)
    }

    func test3_suggestsInAPage() throws {
        suggestions(true)
        let field = openKeyboard()
        try pickAWord(into: field, in: app, "the app's page")
        try typeFast(into: field, in: app, "the app's page with suggestions", undo: ("wirklcih", "wirklich"))
        // During a dictation there are none.
        guard app.buttons["sokki mic"].isEnabled else { return }
        try type(" hab", in: app)
        XCTAssertEqual(offered(in: app).count, 3)
        app.buttons["sokki mic"].tap()
        sleep(1)
        XCTAssertEqual(offered(in: app).count, 0, "during a dictation")
        // Switched off.
        suggestions(false)
        _ = openKeyboard()
        try type("ich hab", in: app)
        XCTAssertEqual(offered(in: app).count, 0, "switched off")
    }

    func test3_suggestsInANativeField() throws {
        suggestions(true)
        _ = openKeyboard()
        for look in [XCUIDevice.Appearance.light, .dark] {
            XCUIDevice.shared.appearance = look
            let reminders = XCUIApplication(bundleIdentifier: "com.apple.reminders")
            reminders.launch()
            let new = reminders.buttons["New Reminder"].firstMatch
            XCTAssert(new.waitForExistence(timeout: 10), "no new reminder")
            new.tap()
            let title = reminders.descendants(matching: .any).matching(NSPredicate(format: "hasKeyboardFocus == true")).firstMatch
            XCTAssert(title.waitForExistence(timeout: 10), "no field for the new reminder")
            try pickAWord(into: title, in: reminders, look == .dark ? "a native field, dark" : "a native field, light")
        }
        XCUIDevice.shared.appearance = .light
    }

    func test3_suggestsInCodeMirror() throws {
        suggestions(true)
        _ = openKeyboard()
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        safari.launch()
        safari.open(URL(string: "http://localhost:8765/editor.html")!)
        let editor = safari.webViews.textViews["editor"].firstMatch
        guard editor.waitForExistence(timeout: 20) else { throw XCTSkip("the editor's page didn't load") }
        editor.tap()
        try pickAWord(into: editor, in: safari, "CodeMirror")
        try typeFast(into: editor, in: safari, "CodeMirror with suggestions", undo: ("vieleicht", "vielleicht"))
    }

    func test3_suggestsNothingElsewhere() throws {
        suggestions(true)
        _ = openKeyboard()
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        safari.launch()
        safari.open(URL(string: "http://localhost:8765/fields.html")!)
        for (name, count) in [("plain", 3), ("mail", 0), ("address", 0)] {
            let field = safari.webViews.textFields[name].firstMatch
            XCTAssert(field.waitForExistence(timeout: 20), "no field \(name)")
            field.tap()
            XCTAssert(safari.buttons["sokki mic"].waitForExistence(timeout: 10), "no Sokki keyboard in \(name)")
            sleep(1)
            try type("hab", in: safari)
            XCTAssertEqual(offered(in: safari).count, count, name)
        }
        // iOS itself brings its own keyboard for a password.
        safari.webViews.secureTextFields["password"].firstMatch.tap()
        sleep(2)
        XCTAssert(!safari.buttons["sokki mic"].exists || offered(in: safari).isEmpty, "password")
    }

    private func typeFast(into field: XCUIElement, in app: XCUIApplication, _ name: String,
                          undo: (typed: String, fixed: String)) throws {
        XCTAssert(app.keys["Space"].waitForExistence(timeout: 10), "no Sokki keyboard in \(name)")
        XCTAssert(app.buttons["sokki mic"].exists, "another keyboard in \(name)")
        sleep(1) // the word tables load
        var keys: [Character: CGPoint] = [:]
        for c in "abcdefghijklmnopqrstuvwxyz " {
            let label = c == " " ? "Space" : String(c)
            let key = app.keys[label].exists ? app.keys[label] : app.keys[label.uppercased()]
            keys[c] = CGPoint(x: key.frame.midX, y: key.frame.midY)
        }
        // 80 ms a key: quicker than nearly anyone types.
        for every in [0.2, 0.08] {
            try FastTaps.tap("das ist nciht see you tommorow becuase my keybaord ".map { keys[$0]! }, every: every)
        }
        sleep(1)
        shot("fast typing in \(name)")
        func text() -> String {
            (field.value as? String ?? "").lowercased().split(whereSeparator: \.isWhitespace).joined(separator: " ")
        }
        let right = "das ist nicht see you tomorrow because my keyboard"
        XCTAssertEqual(text(), "\(right) \(right)", name)
        // Its own word in every field: an undone fix is never made again.
        try FastTaps.tap("\(undo.typed) ".map { keys[$0]! }, every: 0.08)
        sleep(1)
        XCTAssertEqual(text(), "\(right) \(right) \(undo.fixed)", name)
        app.keys["Delete"].tap()
        sleep(1)
        XCTAssertEqual(text(), "\(right) \(right) \(undo.typed)", "undo in \(name)")
    }

    func test4_dictates() {
        dictate(into: openKeyboard(), shots: "dictat")
    }

    /// A native text field: the app's page is a web view.
    func test5_dictatesInAnotherApp() {
        _ = openKeyboard() // iOS stays with the keyboard used last
        let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        settings.launch()
        let field = settings.searchFields.firstMatch
        field.tap()
        dictate(into: field, in: settings, shots: "search dictat")
    }

    /// A dictation while the model still loads says so. Only the first one in a
    /// new keyboard process waits, so each of these needs a run of its own:
    /// installing the app ends the keyboard.
    func test6_saysTheModelLoads() throws { try dictateAtOnce(stop: false) }
    func test6_saysTheModelLoadsAfterStop() throws { try dictateAtOnce(stop: true) }

    private func dictateAtOnce(stop: Bool) throws {
        XCUIDevice.shared.appearance = stop ? .dark : .light
        sleep(2) // the colours change
        let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        settings.launch()
        let field = settings.searchFields.firstMatch
        field.tap()
        let mic = settings.buttons["sokki mic"]
        XCTAssert(mic.waitForExistence(timeout: 10))
        let at = CGPoint(x: mic.frame.midX, y: mic.frame.midY)
        // Stop half a second later, or all of the speech.
        try FastTaps.tap(stop ? [at, at] : [at], every: 0.5)
        shot("right after the taps")
        let loading = settings.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'The speech model is loading'")).firstMatch
        // A quick Mac may have the model before the test has looked.
        guard loading.waitForExistence(timeout: 3), let seen = try? loading.snapshot() else {
            throw XCTSkip("the model was there already")
        }
        shot(stop ? "loading, stopped" : "loading")
        XCTAssert(seen.frame.maxX <= mic.frame.minX, "the notice runs into the mic")
        XCTAssert(loading.waitForNonExistence(timeout: 60))
        if stop {
            let end = Date(timeIntervalSinceNow: 60)
            while !(mic.isEnabled && mic.label == "Dictate"), Date() < end { usleep(300_000) }
            XCTAssertNotEqual(field.value as? String ?? "", "", "what was said before the model was there")
            shot("loaded, stopped")
        } else {
            let words = ["meeting", "garden", "kitchen", "holidays", "garage"]
            let end = Date(timeIntervalSinceNow: 90)
            while !(mic.isEnabled && mic.label == "Dictate"), Date() < end { usleep(300_000) }
            let text = check(field, words)
            for word in ["hello"] + words { XCTAssert(text.contains(word), "\(word) in: \(text)") }
        }
        XCUIDevice.shared.appearance = .light
    }

    /// Plays `sokki_test.wav` (scripts/test.sh): five sentences with a pause
    /// between them, each with a word of its own. A word stays once the
    /// next one has begun.
    private func dictate(into field: XCUIElement, in app: XCUIApplication? = nil, shots: String) {
        let app = app ?? self.app
        let words = ["meeting", "garden", "kitchen", "holidays", "garage"]
        let mic = app.buttons["sokki mic"]
        XCTAssert(mic.waitForExistence(timeout: 10))
        mic.tap()
        XCTAssert(app.buttons["Stop dictating"].waitForExistence(timeout: 5))
        sleep(2)
        shot(shots + "ing")
        // The model may load for the first time, on the simulator's CPU.
        let end = Date(timeIntervalSinceNow: 180)
        while !(mic.isEnabled && mic.label == "Dictate"), Date() < end {
            check(field, words)
            usleep(300_000)
        }
        shot(shots + "ed")
        let text = check(field, words)
        for word in words {
            XCTAssertEqual(text.components(separatedBy: word).count, 2, "\(word) once in: \(text)")
        }
    }

    /// No gap before the last of `words` that is there, and all in order.
    @discardableResult
    private func check(_ field: XCUIElement, _ words: [String]) -> String {
        let text = (field.value as? String ?? "").lowercased()
        let at = words.map { text.range(of: $0)?.lowerBound }
        let begun = at.prefix((at.lastIndex { $0 != nil } ?? -1) + 1)
        XCTAssert(!begun.contains { $0 == nil }, "lost words: \(text)")
        XCTAssertEqual(begun.compactMap { $0 }, begun.compactMap { $0 }.sorted(), "wrong order: \(text)")
        return text
    }
}
