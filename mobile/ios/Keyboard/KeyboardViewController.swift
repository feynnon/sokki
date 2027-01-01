// The Sokki keyboard for iPhone and iPad: types like a normal keyboard, fixes
// typos only, and has a mic at the top right. The Android one is
// mobile/keyboard; mobile/README.md says how both behave and why.
// SPDX-License-Identifier: GPL-3.0-only

import UIKit

final class KeyboardViewController: UIInputViewController, KeysDelegate {
    private let strip = StripView()
    private let keys = KeysView()
    private var height: NSLayoutConstraint?
    private var page = Key.Page.letters
    private var shown = ""
    /// Shift was tapped by hand: automatic capitals leave it alone.
    private var shiftByHand = false

    // Autocorrect
    private static let typos = DispatchQueue(label: "org.sokki.typos", qos: .userInitiated)
    private static var typosReady = false
    /// What was typed here key by key: only such words are fixed, never
    /// dictated or pasted ones.
    private var run = ""
    /// The fix just made, for one tap on delete.
    private var undo: (typed: String, fixed: String, end: String)?
    /// Words above the keys: on or off, the newest question to the word
    /// lists, and whether the last space came with a picked word.
    private var suggesting = false
    private var asked = 0
    private var pickedSpace = false
    private var lastSpace = Date.distantPast
    /// After a dictation the next word gets a space.
    private var spaceBefore = false

    // MARK: Life

    override func viewDidLoad() {
        super.viewDidLoad()
        guard let view = inputView else { return }
        // iOS hands a keyboard only touches on something it can see: taps
        // between two keys were lost, 35 of 79 in a sweep over the letters.
        view.backgroundColor = UIColor(white: 0.5, alpha: 0.01)
        for v in [strip, keys] {
            v.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(v)
        }
        let height = view.heightAnchor.constraint(equalToConstant: 260)
        height.priority = .init(999) // iOS sets its own first
        self.height = height
        NSLayoutConstraint.activate([
            height,
            strip.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            strip.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            strip.topAnchor.constraint(equalTo: view.topAnchor),
            strip.heightAnchor.constraint(equalToConstant: 42),
            keys.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            keys.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            keys.topAnchor.constraint(equalTo: strip.bottomAnchor),
            keys.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])
        keys.delegate = self
        keys.globe.addTarget(self, action: #selector(handleInputModeList(from:with:)), for: .allTouchEvents)
        strip.mic.addTarget(self, action: #selector(micTapped), for: .touchUpInside)
        strip.onPick = { [weak self] in self?.pick($0) }
        loadTypos()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        page = .letters
        run = ""
        undo = nil
        spaceBefore = false
        pickedSpace = false
        suggesting = Shared.settings?.bool(forKey: Shared.Key.suggestions) == true
        strip.offer(words: [])
        update()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // iOS holds touches near the edges back, in case they become one of its
        // gestures: q, a and p would come late, after the next key.
        view.window?.gestureRecognizers?.forEach { $0.delaysTouchesBegan = false }
        let voice = Voice.shared
        voice.field = { [weak self] in self?.textDocumentProxy }
        voice.onState = { [weak self] in self?.strip.show($0) }
        voice.onLoading = { [weak self] in self?.strip.loading = $0 }
        voice.onHearing = { [weak self] in self?.strip.hearing = $0 }
        voice.onLevel = { [weak self] in self?.strip.level($0) }
        voice.onError = { [weak self] in self?.strip.say($0) }
        voice.onTyped = { [weak self] in
            self?.spaceBefore = true
            self?.run = ""
            self?.updateShift()
        }
        strip.show(voice.state)
        guard hasFullAccess else { return }
        Shared.settings?.set(true, forKey: Shared.Key.keyboardSeen)
        voice.prepare(in: view)
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        keys.cancel()
        // The keyboard goes away: what was said is read, nothing more is heard.
        Voice.shared.stop()
    }

    override func viewWillLayoutSubviews() {
        super.viewWillLayoutSubviews()
        let screen = view.window?.windowScene?.screen.bounds ?? UIScreen.main.bounds
        let wanted: CGFloat = traitCollection.userInterfaceIdiom == .pad ? 320
            : screen.width > screen.height ? 200 : 260
        if height?.constant != wanted { height?.constant = wanted }
        update()
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        update()
    }

    override func traitCollectionDidChange(_ previous: UITraitCollection?) {
        super.traitCollectionDidChange(previous)
        update()
    }

    /// The keys for this field, its colours and its enter key.
    private func update() {
        let dark = textDocumentProxy.keyboardAppearance == .dark || traitCollection.userInterfaceStyle == .dark
        let look = dark ? Theme.dark : Theme.light
        let type = textDocumentProxy.keyboardType ?? .default
        let globe = needsInputModeSwitchKey
        let now = "\(page) \(type.rawValue) \(globe) \(dark)"
        if now != shown {
            shown = now
            keys.theme = look
            strip.theme(look)
            switch type {
            case .numberPad, .asciiCapableNumberPad: keys.show(.digits(globe: globe, corner: nil))
            case .decimalPad: keys.show(.digits(globe: globe, corner: Locale.current.decimalSeparator ?? "."))
            case .phonePad: keys.show(.digits(globe: globe, corner: "+"))
            case .emailAddress: keys.show(.full(page, globe: globe, field: .email))
            case .URL: keys.show(.full(page, globe: globe, field: .url))
            case .webSearch: keys.show(.full(page, globe: globe, field: .search))
            default: keys.show(.full(page, globe: globe, field: .plain))
            }
        }
        keys.enterTitle = switch textDocumentProxy.returnKeyType ?? .default {
        case .go: "Go"
        case .google, .search, .yahoo: "Search"
        case .join: "Join"
        case .next: "Next"
        case .route: "Route"
        case .send: "Send"
        case .done: "Done"
        case .continue: "Continue"
        default: "return"
        }
        updateShift()
    }

    // MARK: Mic

    @objc private func micTapped() {
        strip.clear()
        guard hasFullAccess else {
            return strip.offer("To dictate, allow Full Access for Sokki in Settings", in: self)
        }
        guard Shared.settings?.bool(forKey: Shared.Key.micAllowed) == true else {
            return strip.offer("Allow the microphone in Sokki first", in: self)
        }
        // Either is enough: the Mac reads it, or the phone does.
        guard Shared.hasModel || Shared.isPaired else {
            return strip.offer("Download the speech model in Sokki first", in: self)
        }
        if Voice.shared.state == .idle {
            run = ""
            undo = nil
        }
        Voice.shared.toggle(in: view)
    }

    // MARK: Typing

    func tapped(_ key: Key) {
        switch key {
        case .text(let s): type(s)
        case .space: end(with: " ")
        case .enter: end(with: "\n")
        case .delete: delete()
        case .shift:
            shiftByHand = true
            keys.shift = keys.shift == .off ? .on : .off
        case .page(let p):
            page = p
            update()
        case .globe, .empty: break
        }
        suggest()
    }

    private func type(_ s: String) {
        let word = s.first.map { $0.isLetter || $0.isNumber } ?? false
        guard word else {
            // The ' in "don't" doesn't end the word.
            return ".,!?;:)".contains(s) ? end(with: s) : insert(s)
        }
        if spaceBefore {
            spaceBefore = false
            if let last = textDocumentProxy.documentContextBeforeInput?.last, !last.isWhitespace {
                textDocumentProxy.insertText(" ")
            }
        }
        insert(s)
    }

    private func insert(_ s: String) {
        undo = nil
        pickedSpace = false
        textDocumentProxy.insertText(s)
        typed(s)
        if keys.shift == .on {
            shiftByHand = false
            keys.shift = .off
        }
        updateShift()
    }

    /// A word ends: fix it if it is a typo, then the character that ended it.
    private func end(with s: String) {
        spaceBefore = false
        undo = nil
        if s == " ", fullStop() { return }
        // "Hallo ." after a picked word: the point goes where the space is.
        if pickedSpace, s != " ", run.last == " " {
            textDocumentProxy.deleteBackward()
            run.removeLast()
        }
        pickedSpace = false
        if let fix = correction() {
            // Only from the first wrong letter on: the less is taken out, the
            // less an editor can mix up with the next tap.
            let same = zip(fix.typed, fix.fixed).prefix { $0 == $1 }.count
            for _ in 0..<(fix.typed.count - same) { textDocumentProxy.deleteBackward() }
            textDocumentProxy.insertText(fix.fixed.dropFirst(same) + s)
            undo = (fix.typed, fix.fixed, s)
            run = run.dropLast(fix.typed.count) + fix.fixed
        } else {
            textDocumentProxy.insertText(s)
        }
        if s == "\n" { run = "" } else { typed(s) }
        if s == " ", page != .letters {
            page = .letters
            update()
        }
        shiftByHand = false
        updateShift()
    }

    /// Two quick taps on space after a word: a full stop, as on Apple's
    /// keyboard. The letters page has no key for one.
    private func fullStop() -> Bool {
        let quick = Date().timeIntervalSince(lastSpace) < 0.7
        lastSpace = Date()
        guard quick, run.last == " ", let end = run.dropLast().last, end.isLetter || end.isNumber,
              textDocumentProxy.isSecureTextEntry != true else { return false }
        lastSpace = .distantPast
        textDocumentProxy.deleteBackward()
        textDocumentProxy.insertText(". ")
        run = run.dropLast() + ". "
        pickedSpace = false
        shiftByHand = false
        updateShift()
        return true
    }

    /// Enough for a word and the ones before it.
    private func typed(_ s: String) { run = String((run + s).suffix(200)) }

    /// Whether this field takes fixes and suggestions, and a word was typed.
    private var helps: Bool {
        Self.typosReady && run.count > 1 && textDocumentProxy.autocorrectionType != .no
            && textDocumentProxy.isSecureTextEntry != true
            && ![.emailAddress, .URL, .webSearch].contains(textDocumentProxy.keyboardType ?? .default)
    }

    /// Off the main thread, so no key waits for it.
    private func suggest() {
        guard suggesting else { return }
        asked += 1
        guard helps, run.last?.isWhitespace == false else { return strip.offer(words: []) }
        let (question, run) = (asked, self.run)
        let before = textDocumentProxy.documentContextBeforeInput ?? ""
        let kept = self.kept.joined(separator: "\n")
        Self.typos.async { [weak self] in
            var words: [String] = []
            if let p = sokki_typing_suggest(before, run, kept) {
                words = String(cString: p).split(separator: "\u{1}").dropFirst().map(String.init)
                sokki_free(p)
            }
            DispatchQueue.main.async {
                guard let self, self.asked == question else { return }
                self.strip.offer(words: words)
            }
        }
    }

    /// The picked word takes the place of the one being typed, with a space.
    private func pick(_ word: String) {
        let typed = run.reversed().prefix { $0.isLetter }.count
        guard typed > 0 else { return strip.offer(words: []) }
        for _ in 0..<typed { textDocumentProxy.deleteBackward() }
        textDocumentProxy.insertText(word + " ")
        run = run.dropLast(typed) + word + " "
        undo = nil
        pickedSpace = true
        shiftByHand = false
        updateShift()
        suggest()
    }

    private func correction() -> (typed: String, fixed: String)? {
        guard helps,
              let p = sokki_typing_fix(textDocumentProxy.documentContextBeforeInput ?? "", run,
                                       kept.joined(separator: "\n")) else { return nil }
        defer { sokki_free(p) }
        let parts = String(cString: p).split(separator: "\u{1}", maxSplits: 1, omittingEmptySubsequences: false)
        guard parts.count == 2 else { return nil }
        return (String(parts[0]), String(parts[1]))
    }

    private func delete() {
        spaceBefore = false
        pickedSpace = false
        if let u = undo {
            // Right after a fix: back to what was typed, and it stays that way.
            undo = nil
            for _ in 0..<(u.fixed.count + u.end.count) { textDocumentProxy.deleteBackward() }
            textDocumentProxy.insertText(u.typed + u.end)
            run = run.dropLast(u.fixed.count + u.end.count) + u.typed + u.end
            keep(u.typed)
        } else {
            textDocumentProxy.deleteBackward()
            run = String(run.dropLast())
        }
        shiftByHand = false
        updateShift()
    }

    func repeatDelete(words: Bool) {
        undo = nil
        guard textDocumentProxy.hasText else { return }
        var n = 1
        if words, let before = textDocumentProxy.documentContextBeforeInput {
            let spaces = before.reversed().prefix { $0.isWhitespace }.count
            n = max(1, spaces + before.dropLast(spaces).reversed().prefix { !$0.isWhitespace }.count)
        }
        for _ in 0..<n { textDocumentProxy.deleteBackward() }
        run = String(run.dropLast(n))
        updateShift()
    }

    func doubleTappedShift() {
        shiftByHand = true
        keys.shift = .locked
    }

    func moveCursor(_ by: Int) {
        run = ""
        undo = nil
        suggest()
        textDocumentProxy.adjustTextPosition(byCharacterOffset: by)
    }

    /// Capitals at the start of a sentence, as the field asks for them.
    private func updateShift() {
        guard keys.shift != .locked, !shiftByHand else { return }
        let before = textDocumentProxy.documentContextBeforeInput ?? ""
        let capital: Bool = switch textDocumentProxy.autocapitalizationType ?? .sentences {
        case .none: false
        case .allCharacters: true
        case .words: before.last?.isWhitespace ?? true
        default: Self.startsSentence(before)
        }
        keys.shift = capital ? .on : .off
    }

    static func startsSentence(_ before: String) -> Bool {
        guard let last = before.last else { return true }
        if last.isNewline { return true }
        guard last.isWhitespace else { return false }
        let text = before.reversed().drop { $0 == " " || "\"'”“)".contains($0) }
        guard let end = text.first else { return true }
        return end.isNewline || ".!?".contains(end)
    }

    // MARK: Typo fixer

    /// Words whose fix was undone; here rather than in the shared folder, so
    /// it works without Full Access.
    private var kept: [String] { UserDefaults.standard.stringArray(forKey: "kept_words") ?? [] }

    private func keep(_ typed: String) {
        let word = typed.split(whereSeparator: \.isWhitespace).last.map(String.init) ?? typed
        guard !kept.contains(word) else { return }
        UserDefaults.standard.set(Array((kept + [word]).suffix(1000)), forKey: "kept_words")
    }

    private func loadTypos() {
        guard !Self.typosReady, let folder = Bundle.main.resourceURL?.appendingPathComponent("typos") else { return }
        let rows = Layout.letters.joined(separator: " ")
        Self.typos.async {
            let ok = sokki_typing_load(folder.path, rows)
            if !ok { Shared.log.error("typo fixer: no word tables") }
            DispatchQueue.main.async { Self.typosReady = ok }
        }
    }
}
