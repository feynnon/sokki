// Which keys there are and how wide: where Apple's keyboard has them, in the
// layout the person has there, because their thumbs know it (the first tester
// missed keys on other places). Measured on Apple's keyboard, iPhone 14, iOS
// 26.5: docs/research/ios-app-2026-12.md.
// SPDX-License-Identifier: GPL-3.0-only

import Foundation

enum Key: Hashable {
    case text(String)
    case shift, delete, space, enter, globe
    case page(Page)
    case empty

    enum Page: Hashable { case letters, numbers, symbols }
}

struct Layout {
    /// Rows of keys with their widths; a row is centred.
    let rows: [[(key: Key, width: Double)]]

    /// The first of Apple's own keyboards in Settings that Sokki has too:
    /// "de_DE@sw=QWERTZ-German;hw=Automatic" is QWERTZ with ü ö ä.
    private static let apple: String? = {
        let on = UserDefaults.standard.stringArray(forKey: "AppleKeyboards") ?? []
        let names = on.compactMap { $0.components(separatedBy: "sw=").dropFirst().first?.components(separatedBy: ";").first }
        return names.first { ["QWERTY", "QWERTZ", "QWERTZ-German"].contains($0) }
    }()
    private static let name = apple
        ?? (Locale.preferredLanguages.first?.hasPrefix("de") == true ? "QWERTZ-German" : "QWERTY")

    static let german = name != "QWERTY" || Locale.preferredLanguages.contains { $0.hasPrefix("de") }
    /// Signs and address endings go with the layout, as on Apple's.
    private static let euro = name != "QWERTY"
    static let letters = switch name {
    case "QWERTZ-German": ["qwertzuiopü", "asdfghjklöä", "yxcvbnm"]
    case "QWERTZ": ["qwertzuiop", "asdfghjkl", "yxcvbnm"]
    default: ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
    }

    /// The keys around the space bar.
    enum Field { case plain, email, url, search }

    private static func keys(_ s: String, _ width: Double = 1) -> [(key: Key, width: Double)] {
        s.map { (.text(String($0)), width) }
    }

    static func full(_ page: Key.Page, globe: Bool, field: Field) -> Layout {
        // Ten keys in a row, or eleven with the umlauts.
        let letter = 10 / Double(max(10, letters[0].count))
        let gap = (10 - 2 * 1.3 - 7 * letter) / 2
        var rows: [[(key: Key, width: Double)]]
        switch page {
        case .letters:
            rows = [keys(letters[0], letter), keys(letters[1], letter)]
            rows.append([(.shift, 1.3), (.empty, gap)] + keys(letters[2], letter) + [(.empty, gap), (.delete, 1.3)])
        case .numbers:
            rows = [keys("1234567890"), keys(euro ? "-/:;()€&@\"" : "-/:;()$&@\"")]
            rows.append([(.page(.symbols), 1.3), (.empty, 0.2)] + keys(".,?!'", 1.4) + [(.empty, 0.2), (.delete, 1.3)])
        case .symbols:
            rows = [keys("[]{}#%^*+="), keys(euro ? "_\\|~<>$£¥•" : "_\\|~<>€£¥•")]
            rows.append([(.page(.numbers), 1.3), (.empty, 0.2)] + keys(".,?!'", 1.4) + [(.empty, 0.2), (.delete, 1.3)])
        }
        let other = Key.page(page == .letters ? .numbers : .letters)
        var bottom: [(key: Key, width: Double)] = globe ? [(other, 1.25), (.globe, 1.25)] : [(other, 2.5)]
        switch page == .letters ? field : .plain {
        case .plain: bottom += [(.space, 5)]
        case .email: bottom += [(.space, 2.5), (.text("@"), 1.25), (.text("."), 1.25)]
        case .search: bottom += [(.space, 3.75), (.text("."), 1.25)]
        case .url: bottom += [".", "/", euro ? ".de" : ".com"].map { (.text($0), 5.0 / 3) }
        }
        bottom.append((.enter, 2.5))
        return Layout(rows: rows + [bottom])
    }

    /// A field for digits only.
    static func digits(globe: Bool, corner: String?) -> Layout {
        func row(_ s: String) -> [(key: Key, width: Double)] { s.map { (.text(String($0)), 10.0 / 3) } }
        let left: (key: Key, width: Double) = corner.map { (.text($0), 10.0 / 3) }
            ?? (globe ? (.globe, 10.0 / 3) : (.empty, 10.0 / 3))
        return Layout(rows: [row("123"), row("456"), row("789"), [left, (.text("0"), 10.0 / 3), (.delete, 10.0 / 3)]])
    }

    /// What a held key offers, best first.
    static func more(_ key: String) -> [String] {
        let list: [String: String] = [
            "a": german ? "äàáâæãåā" : "àáâäæãåā", "o": german ? "öôòóõœøō" : "ôöòóœøōõ",
            "u": german ? "üûùúū" : "ûüùúū", "s": german ? "ßśš" : "ßśš",
            "e": "éèêëęėē", "i": "îïíīįì", "c": "çćč", "n": "ñń", "y": "ÿý", "z": "žźż", "l": "ł", "d": "ð",
            "-": "–—•", "/": "\\", "$": "€£¥₩¢", "€": "$£¥₩¢", "&": "§", "\"": "„“”»«", "'": "’‘‚`",
            ".": "…", "?": "¿", "!": "¡", "%": "‰", "=": "≠≈", "0": "°",
        ]
        return (list[key] ?? "").map(String.init)
    }
}
