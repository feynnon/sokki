//! Links that copy a meeting's summary or transcript in one tap (Robin,
//! 3 Dec 2026: "buttons, die mit einem klick die summary oder transcript
//! kopieren"). Mail apps run no JavaScript, so a button in the mail can't
//! copy by itself. It links to <https://sokki.org/copy/> instead, with the
//! text in the part after `#`: browsers never send that part to a server
//! (RFC 3986 §3.5, RFC 9112 §3.2, RFC 9110 §10.1.3), so sokki.org never sees the text, and
//! nothing is stored anywhere. The page (`website/copy/`) unpacks the text,
//! copies it, or shows it with one "Copy" button where the browser needs a
//! tap first. `docs/research/mail-copy-buttons-2026-12.md`.
//!
//! The fragment is `1.<kind>.<language>.<data>`: version 1, `s` (summary)
//! or `t` (transcript), `de` or `en` for the page's words, and the UTF-8
//! text gzipped and in base64url without padding. Gzip, not raw deflate,
//! for its CRC and length: a link a mail app cut short fails the check, so
//! the page says so instead of copying half a transcript.

use std::io::Write;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use flate2::write::GzEncoder;
use flate2::Compression;

pub const COPY_URL: &str = "https://sokki.org/copy/";

/// Links longer than this get no button. Outlook for Windows cut links at
/// 2,084 characters until build 16116 and at 8,192 since; Gmail and Apple
/// Mail open far longer ones (tested 3 Dec 2026). The cap keeps the mail
/// below Gmail's clip together with the HTML ([`crate::html::MAX_BYTES`]);
/// the longest transcript measured, a 2-hour meeting, needs about 47,000.
pub const MAX_LINK: usize = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Summary,
    Transcript,
}

/// The copy link for `text`, or `None` when it would be longer than
/// [`MAX_LINK`].
pub fn link(kind: Kind, language: &str, text: &str) -> Option<String> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::best());
    gz.write_all(text.as_bytes()).ok()?;
    let packed = gz.finish().ok()?;
    let k = match kind {
        Kind::Summary => 's',
        Kind::Transcript => 't',
    };
    let lang = if language == "de" { "de" } else { "en" };
    let url = format!("{COPY_URL}#1.{k}.{lang}.{}", URL_SAFE_NO_PAD.encode(packed));
    (url.len() <= MAX_LINK).then_some(url)
}

/// The text a link carries, read back: what the page does in the browser.
/// For tests and the `mail` example.
pub fn read(url: &str) -> Option<(Kind, String, String)> {
    use std::io::Read;
    let frag = url.split_once('#')?.1;
    let mut parts = frag.splitn(4, '.');
    if parts.next()? != "1" {
        return None;
    }
    let kind = match parts.next()? {
        "s" => Kind::Summary,
        "t" => Kind::Transcript,
        _ => return None,
    };
    let lang = parts.next()?.to_string();
    let packed = URL_SAFE_NO_PAD.decode(parts.next()?).ok()?;
    let mut text = String::new();
    flate2::read::GzDecoder::new(&packed[..])
        .read_to_string(&mut text)
        .ok()?;
    Some((kind, lang, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_carries_the_text_after_the_hash() {
        let text = "Wochenplanung Nordlicht\n\nZusammenfassung\nDer Launch rückt auf den 8. Dezember. „Gut“ – 12.000 €\n• Mira: Screenshots";
        let url = link(Kind::Summary, "de", text).unwrap();
        assert!(url.starts_with("https://sokki.org/copy/#1.s.de."), "{url}");
        let (path, frag) = url.split_once('#').unwrap();
        // Only the fragment holds the text: the part a browser sends to a
        // server is the bare page.
        assert_eq!(path, COPY_URL);
        assert!(frag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.'));
        assert_eq!(read(&url), Some((Kind::Summary, "de".into(), text.into())));
    }

    #[test]
    fn english_and_transcripts() {
        let url = link(Kind::Transcript, "en", "[00:01] Ana: hi").unwrap();
        assert!(url.starts_with("https://sokki.org/copy/#1.t.en."));
        assert_eq!(read(&url).unwrap().2, "[00:01] Ana: hi");
        // Any other language gets the English page.
        assert!(link(Kind::Summary, "fr", "x").unwrap().contains("#1.s.en."));
    }

    #[test]
    fn a_link_cut_short_does_not_read() {
        let text = "Ein Satz über das Meeting. ".repeat(50);
        let url = link(Kind::Transcript, "de", &text).unwrap();
        for cut in [1, 5, 20] {
            assert_eq!(read(&url[..url.len() - cut]), None, "cut {cut}");
        }
    }

    #[test]
    fn texts_too_long_get_no_link() {
        // Random-looking text doesn't compress: about 4/3 of its length.
        let mut x: u64 = 7;
        let noise: String = (0..120_000)
            .map(|_| {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                char::from(b'a' + (x >> 59) as u8 % 26)
            })
            .collect();
        assert_eq!(link(Kind::Transcript, "de", &noise), None);
        // A long but ordinary transcript (2 hours, ~110 KB) fits.
        let turn = "[00:12] Sprecher 2: Wir sollten den Lasttest vor der Pressemail machen, sonst wissen wir nicht, ob das Hosting hält.\n";
        let long: String = (0..900)
            .map(|i| turn.replace("12", &format!("{i}")))
            .collect();
        assert!(long.len() > 100_000);
        assert!(link(Kind::Transcript, "de", &long).is_some());
    }
}
