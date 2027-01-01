// Draws the keys and turns touches into them. One view for all keys: a touch
// between two keys goes to the nearer one, and fast typing with two thumbs
// (the next key down before the last is up) keeps its order.
// SPDX-License-Identifier: GPL-3.0-only

import UIKit

/// Sokki's greys with its blue for enter: the Android themes "Sokki" and
/// "Sokki dark" (KeyboardTheme.kt).
struct Theme {
    let key, function, text, hint, popup, accent, accentText: UIColor

    static func hex(_ v: Int) -> UIColor {
        UIColor(red: CGFloat(v >> 16 & 255) / 255, green: CGFloat(v >> 8 & 255) / 255, blue: CGFloat(v & 255) / 255, alpha: 1)
    }
    static let light = Theme(
        key: .white, function: hex(0xD3D6DC), text: hex(0x111214), hint: hex(0x6B7079),
        popup: .white, accent: hex(0x3567CC), accentText: .white)
    static let dark = Theme(
        key: hex(0x323439), function: hex(0x25272B), text: hex(0xECEDEF), hint: hex(0x8D929B),
        popup: hex(0x3D4046), accent: hex(0x3567CC), accentText: .white)
    static let red = hex(0xFF453A)
}

@MainActor
protocol KeysDelegate: AnyObject {
    func tapped(_ key: Key)
    /// The held delete key: `words` once it has sped up.
    func repeatDelete(words: Bool)
    func doubleTappedShift()
    func moveCursor(_ by: Int)
}

final class KeysView: UIView {
    enum Shift { case off, on, locked }

    weak var delegate: KeysDelegate?
    var theme = Theme.light { didSet { restyle() } }
    var shift = Shift.off { didSet { if shift != oldValue { shiftChanged(from: oldValue) } } }
    var enterTitle = "return" { didSet { if enterTitle != oldValue { restyle() } } }
    /// iOS's own button for "next keyboard" (held: the list of keyboards).
    let globe = UIButton(type: .system)

    private struct Cap {
        let key: Key
        let touch: CGRect
        let view: KeyCap
    }
    private var caps: [Cap] = []
    private var layout: Layout?

    private final class Press {
        var cap: Int
        let start: CGPoint
        var done = false
        var moved = false
        var timer: Timer?
        init(_ cap: Int, _ start: CGPoint) { self.cap = cap; self.start = start }
    }
    private var presses: [UITouch: Press] = [:]
    /// In the order the fingers came down.
    private var order: [UITouch] = []
    private var lastShift = Date.distantPast
    private var popup: MorePopup?
    private var cursorAt: CGFloat = 0

    override init(frame: CGRect) {
        super.init(frame: frame)
        isMultipleTouchEnabled = true
        globe.setImage(UIImage(systemName: "globe"), for: .normal)
        globe.accessibilityLabel = "Next keyboard"
    }
    required init?(coder _: NSCoder) { fatalError("not from a storyboard") }

    func show(_ layout: Layout) {
        cancel()
        self.layout = layout
        caps.forEach { $0.view.removeFromSuperview() }
        globe.removeFromSuperview()
        caps = layout.rows.flatMap { $0 }.map { Cap(key: $0.key, touch: .zero, view: KeyCap()) }
        for cap in caps where cap.key != .empty { addSubview(cap.view) }
        if caps.contains(where: { $0.key == .globe }) { addSubview(globe) }
        restyle()
        place()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        place()
    }

    private func place() {
        guard let layout, bounds.width > 0 else { return }
        let side: CGFloat = 3
        let unit = (bounds.width - side * 2) / 10
        // As high up the screen as Apple's: 54 points a row on an iPhone. The
        // last row's gap ends 2.5 points below the keyboard.
        let top: CGFloat = 4.5
        let height = (bounds.height - top + 2.5) / CGFloat(layout.rows.count)
        let gapX: CGFloat = bounds.width > 600 ? 5 : 3
        let gapY: CGFloat = height > 46 ? 5.5 : 3
        var i = 0
        for (r, row) in layout.rows.enumerated() {
            var x = side + (10 - row.reduce(0) { $0 + $1.width }) * unit / 2
            for k in row {
                let touch = CGRect(x: x, y: top + CGFloat(r) * height, width: k.width * unit, height: height)
                caps[i] = Cap(key: k.key, touch: touch, view: caps[i].view)
                caps[i].view.frame = touch.insetBy(dx: gapX, dy: gapY)
                if k.key == .globe { globe.frame = touch }
                x += k.width * unit
                i += 1
            }
        }
    }

    private func title(_ key: Key) -> String {
        if case .text(let s) = key { return shift == .off || s.count > 1 ? s : s.uppercased() }
        return ""
    }

    /// While typing: the letters when they change, and the shift key. All keys
    /// anew at every capital would cost time between two fast taps.
    private func shiftChanged(from old: Shift) {
        let same = (old == .off) == (shift == .off)
        restyle(caps.filter {
            switch $0.key {
            case .shift: true
            case .text(let s): !same && s.first!.isLetter
            default: false
            }
        })
    }

    private func restyle() { restyle(caps) }

    private func restyle(_ caps: [Cap]) {
        for cap in caps {
            let v = cap.view
            v.theme(theme, function: false)
            v.isAccessibilityElement = true
            v.accessibilityTraits = .keyboardKey
            switch cap.key {
            case .text(let s):
                v.set(text: s.count == 1 && s.first!.isLetter ? title(cap.key) : s, size: s.count > 1 ? 16 : 23)
                v.accessibilityLabel = title(cap.key)
            case .space:
                v.set(text: "Sokki", size: 13, color: theme.hint)
                v.accessibilityLabel = "Space"
            case .shift:
                v.theme(theme, function: shift == .off)
                v.set(icon: shift == .locked ? "capslock.fill" : shift == .on ? "shift.fill" : "shift")
                v.accessibilityLabel = shift == .locked ? "Caps lock" : "Shift"
            case .delete:
                v.theme(theme, function: true)
                v.set(icon: "delete.left")
                v.accessibilityLabel = "Delete"
            case .page(let p):
                v.theme(theme, function: true)
                v.set(text: p == .letters ? "ABC" : p == .numbers ? "123" : "#+=", size: 16)
                v.accessibilityLabel = p == .letters ? "Letters" : p == .numbers ? "Numbers" : "Symbols"
            case .enter:
                v.theme(theme, function: true)
                v.backgroundColor = theme.accent
                if enterTitle == "return" {
                    v.set(icon: "return", color: theme.accentText)
                } else {
                    v.set(text: enterTitle, size: 16, color: theme.accentText)
                }
                v.accessibilityLabel = enterTitle
            case .globe:
                v.theme(theme, function: true)
                v.isAccessibilityElement = false
                globe.tintColor = theme.text
            case .empty: break
            }
        }
    }

    // MARK: Touches

    /// The nearest key; a gap belongs to its neighbours.
    private func cap(at p: CGPoint) -> Int? {
        caps.indices.filter { caps[$0].key != .empty && caps[$0].key != .globe }.min {
            distance(caps[$0].touch, p) < distance(caps[$1].touch, p)
        }
    }

    private func distance(_ r: CGRect, _ p: CGPoint) -> CGFloat {
        let dx = max(r.minX - p.x, 0, p.x - r.maxX), dy = max(r.minY - p.y, 0, p.y - r.maxY)
        return dx * dx + dy * dy
    }

    override func touchesBegan(_ touches: Set<UITouch>, with _: UIEvent?) {
        for touch in touches {
            let p = touch.location(in: self)
            guard let i = cap(at: p) else { continue }
            // The next key is down: the ones before it count now.
            for t in order { finish(t) }
            let press = Press(i, p)
            presses[touch] = press
            order.append(touch)
            UIDevice.current.playInputClick()
            caps[i].view.press(true, preview: preview(caps[i].key), in: self, theme: theme)
            switch caps[i].key {
            case .delete:
                press.done = true
                delegate?.tapped(.delete)
                holdDelete(press)
            case .shift:
                press.done = true
                if Date().timeIntervalSince(lastShift) < 0.3 {
                    delegate?.doubleTappedShift()
                } else {
                    delegate?.tapped(.shift)
                }
                lastShift = Date()
            case .page:
                press.done = true
                let key = caps[i].key
                forget(touch)
                delegate?.tapped(key)
            case .text(let s):
                press.timer = .scheduledTimer(withTimeInterval: 0.35, repeats: false) { [weak self, weak press] _ in
                    MainActor.assumeIsolated {
                        guard let self, let press, !press.done else { return }
                        self.offerMore(s, press)
                    }
                }
            case .space:
                press.timer = .scheduledTimer(withTimeInterval: 0.35, repeats: false) { [weak self, weak press] _ in
                    MainActor.assumeIsolated {
                        guard let self, let press, !press.done else { return }
                        press.moved = true // from here on the bar moves the cursor
                        self.cursorAt = press.start.x
                        self.alpha = 0.5
                    }
                }
            default: break
            }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with _: UIEvent?) {
        for touch in touches {
            guard let press = presses[touch], caps.indices.contains(press.cap) else { continue }
            let p = touch.location(in: self)
            if let popup {
                popup.choose(at: convert(p, to: popup).x)
            } else if press.moved {
                let steps = Int((p.x - cursorAt) / 9)
                if steps != 0 {
                    cursorAt += CGFloat(steps) * 9
                    delegate?.moveCursor(steps)
                }
            } else if !press.done, case .text = caps[press.cap].key, let i = cap(at: p), i != press.cap,
                      distance(caps[press.cap].touch, p) > 100, case .text = caps[i].key {
                // Slid onto another key: that one counts.
                caps[press.cap].view.press(false, preview: nil, in: self, theme: theme)
                press.timer?.invalidate()
                press.cap = i
                caps[i].view.press(true, preview: preview(caps[i].key), in: self, theme: theme)
            }
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with _: UIEvent?) {
        for t in order where touches.contains(t) {
            finish(t)
            forget(t)
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with _: UIEvent?) {
        // iOS took the touch away, for a gesture at the edge of the screen for
        // example. A finger that stayed on its key was still typing.
        for t in order where touches.contains(t) {
            if let press = presses[t], popup == nil, !press.moved {
                let p = t.location(in: self)
                let still = hypot(p.x - press.start.x, p.y - press.start.y) < 10
                if still, caps.indices.contains(press.cap) {
                    switch caps[press.cap].key {
                    case .text, .space: finish(t)
                    default: break
                    }
                }
            }
            forget(t)
        }
    }

    /// Types the key of this touch, once.
    private func finish(_ touch: UITouch) {
        guard let press = presses[touch], !press.done, caps.indices.contains(press.cap) else { return }
        press.done = true
        press.timer?.invalidate()
        let key = caps[press.cap].key
        if let popup {
            let chosen = popup.chosen
            popup.removeFromSuperview()
            self.popup = nil
            delegate?.tapped(.text(chosen))
        } else if !press.moved {
            if case .text = key { delegate?.tapped(.text(title(key))) } else { delegate?.tapped(key) }
        }
        if caps.indices.contains(press.cap) { caps[press.cap].view.press(false, preview: nil, in: self, theme: theme) }
    }

    private func forget(_ touch: UITouch) {
        guard let press = presses.removeValue(forKey: touch) else { return }
        order.removeAll { $0 == touch }
        press.timer?.invalidate()
        if press.moved { alpha = 1 }
        if caps.indices.contains(press.cap) { caps[press.cap].view.press(false, preview: nil, in: self, theme: theme) }
        if presses.isEmpty {
            popup?.removeFromSuperview()
            popup = nil
        }
    }

    func cancel() { Array(presses.keys).forEach(forget) }

    /// Letter by letter, after 1 s two at a time, after 2.5 s whole words.
    private func holdDelete(_ press: Press) {
        let began = Date()
        press.timer = .scheduledTimer(withTimeInterval: 0.4, repeats: false) { [weak self, weak press] _ in
            MainActor.assumeIsolated {
                guard let self, let press else { return }
                press.timer = .scheduledTimer(withTimeInterval: 0.08, repeats: true) { [weak self] _ in
                    MainActor.assumeIsolated {
                        let held = Date().timeIntervalSince(began)
                        self?.delegate?.repeatDelete(words: held > 2.5)
                        if held > 1, held <= 2.5 { self?.delegate?.repeatDelete(words: false) }
                    }
                }
            }
        }
    }

    private func preview(_ key: Key) -> String? {
        guard case .text = key, traitCollection.userInterfaceIdiom == .phone else { return nil }
        return title(key)
    }

    private func offerMore(_ s: String, _ press: Press) {
        let more = Layout.more(s.lowercased())
        guard !more.isEmpty else { return }
        let cap = caps[press.cap]
        cap.view.press(true, preview: nil, in: self, theme: theme)
        // ß has no capital of its own here: "SS" is two letters.
        let shown = more.map { shift == .off || $0.uppercased().count > 1 ? $0 : $0.uppercased() }
        let popup = MorePopup(shown, theme: theme, keyWidth: cap.view.frame.width)
        popup.place(over: cap.view.frame, in: self)
        addSubview(popup)
        self.popup = popup
    }
}

/// One key's look.
final class KeyCap: UIView {
    private let label = UILabel()
    private let icon = UIImageView()
    private var bubble: UIView?
    private var normal = UIColor.clear

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        layer.cornerRadius = 7
        layer.cornerCurve = .continuous
        layer.shadowColor = UIColor.black.cgColor
        layer.shadowOpacity = 0.22
        layer.shadowRadius = 0
        layer.shadowOffset = CGSize(width: 0, height: 1)
        label.textAlignment = .center
        label.adjustsFontSizeToFitWidth = true
        label.minimumScaleFactor = 0.6
        icon.contentMode = .center
        for v in [label, icon] {
            v.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            addSubview(v)
        }
    }
    required init?(coder _: NSCoder) { fatalError("not from a storyboard") }

    override func layoutSubviews() {
        super.layoutSubviews()
        layer.shadowPath = UIBezierPath(roundedRect: bounds, cornerRadius: 7).cgPath
    }

    func theme(_ t: Theme, function: Bool) {
        normal = function ? t.function : t.key
        backgroundColor = normal
        label.textColor = t.text
        icon.tintColor = t.text
    }

    func set(text: String, size: CGFloat, color: UIColor? = nil) {
        icon.image = nil
        label.text = text
        label.font = .systemFont(ofSize: size)
        if let color { label.textColor = color }
    }

    func set(icon name: String, color: UIColor? = nil) {
        label.text = nil
        icon.image = UIImage(systemName: name, withConfiguration: UIImage.SymbolConfiguration(pointSize: 17))
        if let color { icon.tintColor = color }
    }

    func press(_ down: Bool, preview: String?, in keys: UIView, theme: Theme) {
        bubble?.removeFromSuperview()
        bubble = nil
        alpha = down && preview == nil ? 0.6 : 1
        guard down, let preview else { return }
        // Above the finger, as every iPhone keyboard shows it.
        let b = UILabel(frame: CGRect(x: frame.midX - 26, y: max(frame.minY - 54, -44), width: 52, height: 54))
        b.text = preview
        b.font = .systemFont(ofSize: 32)
        b.textAlignment = .center
        b.textColor = theme.text
        b.backgroundColor = theme.popup
        b.layer.cornerRadius = 9
        b.layer.masksToBounds = true
        b.layer.borderWidth = 0.5
        b.layer.borderColor = theme.hint.withAlphaComponent(0.4).cgColor
        b.isAccessibilityElement = false
        b.frame.origin.x = min(max(2, b.frame.origin.x), keys.bounds.width - 54)
        keys.addSubview(b)
        bubble = b
    }
}

/// The letters a held key offers; slide to one and let go.
final class MorePopup: UIView {
    private let texts: [String]
    private var labels: [UILabel] = []
    private let theme: Theme
    private let cell: CGFloat
    private var picked = 0
    /// Best first, next to the finger; the rest runs away from the edge.
    private var reversed = false
    var chosen: String { texts[picked] }

    init(_ texts: [String], theme: Theme, keyWidth: CGFloat) {
        self.texts = texts
        self.theme = theme
        cell = max(34, min(44, keyWidth))
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        backgroundColor = theme.popup
        layer.cornerRadius = 9
        layer.borderWidth = 0.5
        layer.borderColor = theme.hint.withAlphaComponent(0.4).cgColor
        for t in texts {
            let l = UILabel()
            l.text = t
            l.font = .systemFont(ofSize: 23)
            l.textAlignment = .center
            l.layer.cornerRadius = 7
            l.layer.masksToBounds = true
            addSubview(l)
            labels.append(l)
        }
    }
    required init?(coder _: NSCoder) { fatalError("not from a storyboard") }

    func place(over key: CGRect, in keys: UIView) {
        let width = cell * CGFloat(texts.count) + 8
        reversed = key.midX > keys.bounds.midX
        let x = reversed ? key.maxX - width + 4 : key.minX - 4
        frame = CGRect(x: min(max(2, x), max(2, keys.bounds.width - width - 2)), y: max(key.minY - 54, -44), width: width, height: 50)
        for (i, l) in labels.enumerated() {
            let at = reversed ? texts.count - 1 - i : i
            l.frame = CGRect(x: 4 + CGFloat(at) * cell, y: 4, width: cell, height: 42)
        }
        color()
    }

    func choose(at x: CGFloat) {
        let at = min(max(0, Int((x - 4) / cell)), texts.count - 1)
        picked = reversed ? texts.count - 1 - at : at
        color()
    }

    private func color() {
        for (i, l) in labels.enumerated() {
            l.backgroundColor = i == picked ? theme.accent : .clear
            l.textColor = i == picked ? theme.accentText : theme.text
        }
    }
}
