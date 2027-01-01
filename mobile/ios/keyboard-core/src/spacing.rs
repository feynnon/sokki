//! The space after punctuation that was typed without one: a port of the
//! Android keyboard's `Spacing.kt`, which has the reasons and the numbers.
//! Keep the two in step (the test compares the word lists).

/// "name.<this>" is a web address or a file, not two sentences.
const ENDINGS: &[&str] = &[
    "ac",
    "ae",
    "af",
    "ag",
    "ai",
    "al",
    "ar",
    "au",
    "aw",
    "az",
    "ba",
    "bb",
    "bd",
    "bg",
    "bh",
    "bi",
    "bj",
    "bm",
    "bn",
    "bo",
    "br",
    "bs",
    "bt",
    "bw",
    "bz",
    "ca",
    "cc",
    "cd",
    "cf",
    "cg",
    "ch",
    "ci",
    "cl",
    "cm",
    "cn",
    "co",
    "cr",
    "cu",
    "cv",
    "cw",
    "cx",
    "cy",
    "cz",
    "de",
    "dj",
    "dk",
    "dm",
    "dz",
    "ec",
    "ee",
    "eg",
    "eu",
    "fi",
    "fj",
    "fk",
    "fm",
    "fo",
    "fr",
    "ga",
    "gd",
    "ge",
    "gf",
    "gg",
    "gh",
    "gi",
    "gl",
    "gm",
    "gn",
    "gp",
    "gr",
    "gt",
    "gu",
    "gy",
    "hk",
    "hn",
    "hr",
    "ht",
    "hu",
    "id",
    "ie",
    "il",
    "iq",
    "ir",
    "jm",
    "jo",
    "jp",
    "ke",
    "kg",
    "kh",
    "ki",
    "km",
    "kn",
    "kr",
    "kw",
    "ky",
    "kz",
    "lb",
    "lc",
    "li",
    "lk",
    "lr",
    "ls",
    "lt",
    "lu",
    "lv",
    "ly",
    "mc",
    "md",
    "me",
    "mg",
    "mk",
    "ml",
    "mm",
    "mn",
    "mp",
    "mq",
    "mt",
    "mu",
    "mv",
    "mw",
    "mx",
    "mz",
    "nc",
    "nf",
    "ng",
    "ni",
    "nl",
    "np",
    "nr",
    "nz",
    "om",
    "pa",
    "pf",
    "pg",
    "ph",
    "pk",
    "pl",
    "pr",
    "pt",
    "pw",
    "py",
    "qa",
    "ro",
    "rs",
    "ru",
    "rw",
    "sb",
    "sc",
    "sd",
    "se",
    "sg",
    "sh",
    "si",
    "sk",
    "sl",
    "sm",
    "sn",
    "sr",
    "st",
    "sv",
    "sx",
    "sy",
    "sz",
    "tc",
    "td",
    "tg",
    "th",
    "tj",
    "tk",
    "tl",
    "tm",
    "tn",
    "tr",
    "tt",
    "tv",
    "tw",
    "tz",
    "ua",
    "ug",
    "uk",
    "us",
    "uy",
    "uz",
    "va",
    "vc",
    "ve",
    "vg",
    "vi",
    "vn",
    "vu",
    "ws",
    "ye",
    "yt",
    "za",
    "zm",
    "zw",
    "com",
    "org",
    "net",
    "edu",
    "gov",
    "mil",
    "int",
    "info",
    "biz",
    "name",
    "mobi",
    "app",
    "dev",
    "page",
    "io",
    "xyz",
    "site",
    "store",
    "shop",
    "tech",
    "blog",
    "cloud",
    "news",
    "live",
    "design",
    "studio",
    "agency",
    "digital",
    "email",
    "space",
    "website",
    "club",
    "media",
    "group",
    "solutions",
    "software",
    "academy",
    "berlin",
    "hamburg",
    "koeln",
    "bayern",
    "nrw",
    "wien",
    "swiss",
    "gmbh",
    "txt",
    "md",
    "pdf",
    "doc",
    "docx",
    "xls",
    "xlsx",
    "ppt",
    "pptx",
    "csv",
    "json",
    "xml",
    "html",
    "htm",
    "php",
    "js",
    "ts",
    "tsx",
    "jsx",
    "py",
    "kt",
    "java",
    "rs",
    "sh",
    "yml",
    "yaml",
    "toml",
    "png",
    "jpg",
    "jpeg",
    "gif",
    "svg",
    "webp",
    "heic",
    "mp3",
    "mp4",
    "mov",
    "wav",
    "m4a",
    "zip",
    "apk",
    "exe",
    "dmg",
    "ics",
    "vcf",
];

/// The space goes in, but no capital after them ("bzw. das").
const ABBREVIATIONS: &[&str] = &[
    "bzw", "usw", "ca", "evtl", "ggf", "inkl", "vgl", "sog", "bspw", "zzgl", "ggü", "nr", "dr",
    "hr", "fr", "str", "tel", "mio", "mrd", "ehem", "geb", "jh", "etc", "vs", "mr", "mrs", "ms",
    "approx", "incl", "fig", "st", "jr", "sr",
];

/// `token` is the text before the cursor back to the last whitespace, just
/// after a word was finished. Returns it with the missing space, and the next
/// word capitalised after a sentence end, or `None` to leave it.
pub fn fix(token: &str, auto_caps: bool) -> Option<String> {
    let t: Vec<char> = token.chars().collect();
    // Links, mail addresses, paths, handles, code.
    if t.len() < 4
        || t.iter().any(|c| "@/\\=_#&%+<>|~".contains(*c))
        || token.to_lowercase().contains("www.")
    {
        return None;
    }
    // The last word: letters only, right after one punctuation mark.
    let start = t.iter().rposition(|c| !c.is_alphabetic())? + 1;
    let right = &t[start..];
    if right.is_empty() || start < 2 {
        return None;
    }
    let p = t[start - 1];
    if !".,!?;:".contains(p) {
        return None;
    }
    // The word before: at least two letters. One letter is an abbreviation
    // ("z.B."), digits are numbers and versions.
    let left_start = t[..start - 1]
        .iter()
        .rposition(|c| !c.is_alphabetic())
        .map_or(0, |i| i + 1);
    let left: String = t[left_start..start - 1].iter().collect();
    if left.chars().count() < 2 {
        return None;
    }
    // Something else glued before it: "a.b.c", "v1.2", "...".
    if p == '.' && left_start > 0 && !"\"'(„“‚‘«»".contains(t[left_start - 1]) {
        return None;
    }
    let word: String = right.iter().collect();
    let capitalised = right[0].is_uppercase() && right.iter().any(|c| c.is_lowercase());
    if p == '.' && !capitalised && ENDINGS.contains(&word.to_lowercase().as_str()) {
        return None;
    }
    if (p == ':' || p == ';') && right.len() < 2 {
        return None; // smileys ":D", ";P"
    }
    let capital =
        auto_caps && ".!?".contains(p) && !ABBREVIATIONS.contains(&left.to_lowercase().as_str());
    let next: String = if capital {
        right[0]
            .to_uppercase()
            .chain(right[1..].iter().copied())
            .collect()
    } else {
        word
    };
    Some(format!("{} {next}", t[..start].iter().collect::<String>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_missing_space() {
        let f = |s| fix(s, true);
        assert_eq!(f("done.we").as_deref(), Some("done. We"));
        assert_eq!(f("klar,dass").as_deref(), Some("klar, dass"));
        assert_eq!(f("bzw.das").as_deref(), Some("bzw. das"));
        assert_eq!(f("ende.Berlin").as_deref(), Some("ende. Berlin"));
        for same in [
            "sokki.org",
            "z.B",
            "v1.2",
            "a@b.de",
            "www.x.es",
            "1,5",
            "gut:D",
            "name.pdf",
        ] {
            assert_eq!(f(same), None, "{same}");
        }
    }

    #[test]
    fn has_the_android_keyboards_words() {
        let kt = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../keyboard/src/main/java/dev/verbatim/sokki/Spacing.kt"
        ));
        for (name, ours) in [("ENDINGS", ENDINGS), ("ABBREVIATIONS", ABBREVIATIONS)] {
            let from = kt.split(&format!("val {name} = setOf(")).nth(1).unwrap();
            let theirs: Vec<&str> = from
                .split("\n    )")
                .next()
                .unwrap()
                .split('"')
                .skip(1)
                .step_by(2)
                .collect();
            assert_eq!(theirs, ours, "{name}");
        }
    }
}
