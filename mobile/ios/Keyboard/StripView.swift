// The strip above the keys: only the mic, at the top right, and what the
// dictation is doing (four dots, as on Android). Something to put right is a
// button that opens Sokki. SPDX-License-Identifier: GPL-3.0-only

import SwiftUI
import UIKit

final class StripView: UIView {
    let mic = UIButton(type: .system)
    private let dots = DotsView()
    private let message = UILabel()
    /// Words to pick (a switch in the app, off by default).
    private let words = UIStackView()
    /// The first dictation after iOS ended the keyboard: the model loads again,
    /// and without a word it looks broken.
    var loading = false { didSet { if loading != oldValue { show(Voice.shared.state) } } }
    /// See `Voice.onHearing`.
    var hearing: Bool? = false { didSet { if hearing != oldValue { show(Voice.shared.state) } } }
    var onPick: ((String) -> Void)?
    private var link: UIView?
    private var hide: Task<Void, Never>?
    private var theme = Theme.light

    override init(frame: CGRect) {
        super.init(frame: frame)
        message.font = .systemFont(ofSize: 14)
        message.numberOfLines = 2
        message.adjustsFontSizeToFitWidth = true
        message.minimumScaleFactor = 0.8
        words.distribution = .fillEqually
        for _ in 0..<3 {
            let b = UIButton(type: .system)
            b.titleLabel?.font = .systemFont(ofSize: 17)
            b.titleLabel?.adjustsFontSizeToFitWidth = true
            b.titleLabel?.minimumScaleFactor = 0.7
            b.addTarget(self, action: #selector(picked), for: .touchUpInside)
            b.accessibilityIdentifier = "sokki word"
            words.addArrangedSubview(b)
        }
        for v in [message, words, dots, mic] {
            v.translatesAutoresizingMaskIntoConstraints = false
            addSubview(v)
        }
        NSLayoutConstraint.activate([
            mic.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4),
            mic.topAnchor.constraint(equalTo: topAnchor),
            mic.bottomAnchor.constraint(equalTo: bottomAnchor),
            mic.widthAnchor.constraint(equalToConstant: 52),
            words.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 4),
            words.trailingAnchor.constraint(equalTo: mic.leadingAnchor),
            words.topAnchor.constraint(equalTo: topAnchor),
            words.bottomAnchor.constraint(equalTo: bottomAnchor),
            dots.centerXAnchor.constraint(equalTo: centerXAnchor),
            dots.topAnchor.constraint(equalTo: topAnchor),
            dots.bottomAnchor.constraint(equalTo: bottomAnchor),
            dots.widthAnchor.constraint(equalToConstant: 80),
            message.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
            message.trailingAnchor.constraint(equalTo: mic.leadingAnchor, constant: -4),
            message.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
        show(.idle)
    }
    required init?(coder _: NSCoder) { fatalError("not from a storyboard") }

    @objc private func picked(_ b: UIButton) {
        if let word = b.title(for: .normal), !word.isEmpty { onPick?(word) }
    }

    /// At most three words; none while a dictation or a message is there.
    func offer(words list: [String]) {
        let free = Voice.shared.state == .idle && message.text == nil && link == nil
        UIView.performWithoutAnimation {
            for (i, v) in words.arrangedSubviews.enumerated() {
                guard let b = v as? UIButton else { continue }
                let word = free && i < list.count ? list[i] : nil
                b.setTitle(word, for: .normal)
                b.isEnabled = word != nil
                b.isAccessibilityElement = word != nil
                b.layoutIfNeeded()
            }
        }
    }

    func theme(_ t: Theme) {
        theme = t
        words.arrangedSubviews.forEach { $0.tintColor = t.text }
        message.textColor = t.text
        dots.color = t.text
        show(Voice.shared.state)
    }

    func show(_ state: Voice.State) {
        let listening = state == .listening
        mic.setImage(UIImage(systemName: listening ? "stop.fill" : "mic.fill",
                             withConfiguration: UIImage.SymbolConfiguration(pointSize: 19, weight: .medium)), for: .normal)
        mic.tintColor = listening ? Theme.red : theme.text
        mic.isEnabled = state != .processing
        mic.accessibilityIdentifier = "sokki mic" // the app's page and iOS have a "Dictate" too
        mic.accessibilityLabel = listening ? "Stop dictating" : "Dictate"
        dots.state = state
        if state != .idle { clear() }
        let notice: String? = switch state {
        case .idle: nil
        // Nobody should talk before the microphone is there.
        case .listening where hearing == nil || (loading && hearing == false):
            "The microphone is starting. One moment."
        case .listening where loading: "The speech model is loading. Keep talking, nothing gets lost."
        case .processing where loading && hearing == true: "The speech model is loading. Your text comes right after."
        default: nil
        }
        guard let notice else { return }
        dots.isHidden = true
        message.text = notice
        if listening { UIAccessibility.post(notification: .announcement, argument: notice) }
    }

    func level(_ l: Float) { dots.level = CGFloat(l) }

    func clear() {
        hide?.cancel()
        message.text = nil
        offer(words: [])
        link?.removeFromSuperview()
        link = nil
    }

    func say(_ text: String) {
        clear()
        message.text = text
        UIAccessibility.post(notification: .announcement, argument: text)
        hide = Task { [weak self] in
            try? await Task.sleep(for: .seconds(6))
            if !Task.isCancelled { self?.clear() }
        }
    }

    /// A keyboard can't open its app by itself; a SwiftUI link can.
    func offer(_ text: String, in parent: UIViewController) {
        clear()
        let view = Link(destination: URL(string: "sokki://keyboard")!) {
            HStack(spacing: 6) {
                Text(text).font(.system(size: 14)).lineLimit(2).minimumScaleFactor(0.8)
                    .multilineTextAlignment(.leading)
                Image(systemName: "arrow.up.forward.app").font(.system(size: 14, weight: .medium))
                Spacer(minLength: 0)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
        }
        .tint(Color(theme.text))
        let host = UIHostingController(rootView: view)
        host.view.backgroundColor = .clear
        host.view.translatesAutoresizingMaskIntoConstraints = false
        parent.addChild(host)
        addSubview(host.view)
        NSLayoutConstraint.activate([
            host.view.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
            host.view.trailingAnchor.constraint(equalTo: mic.leadingAnchor, constant: -4),
            host.view.topAnchor.constraint(equalTo: topAnchor),
            host.view.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        host.didMove(toParent: parent)
        link = host.view
    }
}

/// Four dots that grow with the voice, and run left to right while it's read.
private final class DotsView: UIView {
    var color = UIColor.label { didSet { bars.forEach { $0.backgroundColor = color } } }
    var level: CGFloat = 0
    var state = Voice.State.idle {
        didSet {
            isHidden = state == .idle
            link?.invalidate()
            link = nil
            guard state != .idle else { return }
            since = CACurrentMediaTime()
            link = CADisplayLink(target: Weak(self), selector: #selector(Weak.tick))
            link?.add(to: .main, forMode: .common)
        }
    }
    private let bars = (0..<4).map { _ in UIView() }
    private var link: CADisplayLink?
    private var since = 0.0
    private var smooth: CGFloat = 0

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        bars.forEach { $0.layer.cornerRadius = 3.5; addSubview($0) }
        isHidden = true
    }
    required init?(coder _: NSCoder) { fatalError("not from a storyboard") }

    private final class Weak: NSObject {
        weak var view: DotsView?
        init(_ v: DotsView) { view = v }
        @objc func tick(_ link: CADisplayLink) {
            guard let view else { return link.invalidate() }
            MainActor.assumeIsolated { view.draw() }
        }
    }

    private func draw() {
        let t = CACurrentMediaTime() - since
        smooth += (level - smooth) * (level > smooth ? 0.5 : 0.12) // fast up, slow down
        let still = UIAccessibility.isReduceMotionEnabled
        for (i, bar) in bars.enumerated() {
            var h: CGFloat = 7
            if state == .listening {
                let wobble = still ? 1 : 0.72 + 0.28 * sin(t * 2 * .pi * 1.7 + Double(i) * 1.3)
                h += min(1, smooth * 1.25) * 17 * wobble
                bar.alpha = 1
            } else {
                let p = (t.truncatingRemainder(dividingBy: 1)) * 5.5 - 1
                bar.alpha = still ? 0.6 : 0.35 + 0.65 * exp(-pow(Double(i) - p, 2))
            }
            bar.frame = CGRect(x: bounds.midX - 23 + CGFloat(i) * 13, y: bounds.midY - h / 2, width: 7, height: h)
        }
    }
}
