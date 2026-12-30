//! What happens when a word ends: the typo fixer (`sokki-typos`, the same
//! model as the Android keyboard's `Typos.kt`) and the missing space after
//! punctuation (`Spacing.kt`, in `spacing.rs`).

use std::path::Path;
use std::sync::Mutex;

use sokki_autocorrect::text::{Utf16, suffix_from_u16, u16_len, word_before};
use sokki_typos::Typos;

use crate::spacing;

static TYPOS: Mutex<Option<Typos>> = Mutex::new(None);

pub fn load(folder: &Path, rows: &str) -> Result<(), String> {
    let mut slot = TYPOS.lock().unwrap();
    if slot.is_none() {
        *slot = Some(Typos::load(folder, folder)?);
    }
    if let Some(t) = slot.as_mut() {
        t.set_keyboard(&rows.split(' ').collect::<Vec<_>>());
    }
    Ok(())
}

/// The text up to the cursor. iOS may tell the keyboard about it late:
/// after quick taps the last letters may be missing, and some editors give
/// nothing at all. `run`, what was typed here key by key, fills that in.
/// `None`: the last word isn't the one typed (the app changed it).
fn up_to_cursor(before: &str, run: &str) -> Option<String> {
    // Web pages put a no-break space where a space was typed.
    let before = &before.replace('\u{a0}', " ");
    if before.is_empty() {
        return Some(run.to_string());
    }
    // `run` whole first, then without its last letters. It may reach further
    // back than `before`: iOS shows only the last part, and a message app
    // empties the field. At least one letter has to be there.
    let ends = run.char_indices().skip(1).map(|(i, _)| i);
    let ends: Vec<usize> = ends.chain([run.len()]).collect();
    ends.into_iter()
        .rev()
        .find(|&i| i > 0 && (before.ends_with(&run[..i]) || run[..i].ends_with(before)))
        .map(|i| format!("{before}{}", &run[i..]))
        // Markdown editors hide what was typed around a word (`**`, `- `).
        .or_else(|| {
            let word = run.rsplit(char::is_whitespace).next()?;
            let rest = before.strip_suffix(word)?;
            let whole = rest
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            (!word.is_empty() && whole).then(|| before.to_string())
        })
}

/// The fix for the word that just ended, as (typed, fixed). Only for what was
/// typed here just now (`run`), never for dictated or pasted words.
pub fn fix_typed(before: &str, run: &str, kept: &str) -> Option<(String, String)> {
    let text = up_to_cursor(before, run)?;
    let (n, fixed) = fix(&text, kept)?;
    let typed = suffix_from_u16(&text, u16_len(&text) - n);
    run.ends_with(&typed).then_some((typed, fixed))
}

/// Words to offer while one is typed: the letters typed so far, then at most
/// three words. First what the fixer would make of them, then the most common
/// words that go on from them.
pub fn suggest(before: &str, run: &str, kept: &str) -> Option<Vec<String>> {
    let text = up_to_cursor(before, run)?;
    let u = Utf16::new(&text);
    let (_, word, prevs) = word_before(&u, u16_len(&text))?;
    if !run.ends_with(&word) || word.chars().count() < 2 {
        return None;
    }
    let slot = TYPOS.lock().unwrap();
    let typos = slot.as_ref()?;
    let first = word_fix(typos, &text, kept).map(|(_, w)| w);
    let prev = prevs.last().map(String::as_str);
    let mut words: Vec<String> = Vec::new();
    // A fix across the space would replace more than this word.
    let first = first.filter(|w| !w.contains(' '));
    for w in first.into_iter().chain(typos.completions(&word, prev, 4)) {
        let w = match word.chars().next() {
            Some(c) if c.is_uppercase() => capital(&w),
            _ => w,
        };
        if w != word && !words.contains(&w) {
            words.push(w);
        }
    }
    words.truncate(3);
    (!words.is_empty()).then(|| [vec![word], words].concat())
}

fn capital(w: &str) -> String {
    let mut chars = w.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The fix for the word at the end of `before`: how many UTF-16 units to
/// replace, and with what. `kept`: words the person put back (undid a fix),
/// one per line; they stay as typed.
pub fn fix(before: &str, kept: &str) -> Option<(usize, String)> {
    let slot = TYPOS.lock().unwrap();
    let typos = slot.as_ref();
    let token_at = before.rfind(char::is_whitespace).map_or(0, |i| {
        i + before[i..].chars().next().map_or(1, char::len_utf8)
    });
    let token = &before[token_at..];
    if let Some(spaced) = spacing::fix(token, true) {
        // The new last word stands on its own now, so it is looked at too.
        let text = format!("{}{spaced}", &before[..token_at]);
        let text = match typos.and_then(|t| word_fix(t, &text, kept)) {
            Some((n, with)) => {
                format!(
                    "{}{with}",
                    sokki_autocorrect::text::prefix_u16(&text, u16_len(&text) - n)
                )
            }
            None => text,
        };
        return Some((u16_len(token), text[token_at..].to_string()));
    }
    word_fix(typos?, before, kept)
}

fn word_fix(typos: &Typos, before: &str, kept: &str) -> Option<(usize, String)> {
    let is_kept = |w: &str| {
        let w = sokki_typos::fold(w);
        kept.lines().any(|k| sokki_typos::fold(k) == w)
    };
    let u = Utf16::new(before);
    let end = u16_len(before);
    let (start, word, prevs) = word_before(&u, end)?;
    if is_kept(&word) {
        return None;
    }
    let prevs: Vec<&str> = prevs.iter().map(String::as_str).collect();
    let fixed = typos.correction(&word, &prevs, None).filter(|f| *f != word);
    // A letter that slipped across the space ("wi rhaben" -> "wir haben").
    if start > 0
        && u.char_before(start) == Some(' ')
        && let Some((from, prev, _)) = word_before(&u, start - 1)
        && !is_kept(&prev)
        && let Some((a, b)) = typos.boundary_slip(&prev, &word, fixed.as_deref())
    {
        return Some((end - from, format!("{a} {b}")));
    }
    let fixed = fixed.or_else(|| typos.last_letter(&word))?;
    debug_assert_eq!(suffix_from_u16(before, start), word);
    Some((end - start, fixed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let folder = std::env::temp_dir().join(format!("sokki-typing-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // One folder, as in the keyboard's bundle (project.yml).
        for dir in [
            "mobile/keyboard/src/main/assets/sokki",
            "crates/sokki-typos/data",
        ] {
            for f in std::fs::read_dir(root.join(dir)).unwrap() {
                let f = f.unwrap();
                if f.file_type().unwrap().is_file() {
                    std::fs::copy(f.path(), folder.join(f.file_name())).unwrap();
                }
            }
        }
        load(&folder, "qwertzuiop asdfghjkl yxcvbnm").unwrap();
        let _ = std::fs::remove_dir_all(folder);
    }

    fn typed(before: &str) -> String {
        match fix(before, "") {
            Some((n, t)) => {
                format!(
                    "{}{t}",
                    sokki_autocorrect::text::prefix_u16(before, u16_len(before) - n)
                )
            }
            None => before.to_string(),
        }
    }

    #[test]
    fn fixes_typos_and_leaves_words() {
        ready();
        assert_eq!(typed("ich habe das nciht"), "ich habe das nicht");
        assert_eq!(typed("this is teh"), "this is the");
        assert_eq!(typed("das ist geil"), "das ist geil");
        assert_eq!(typed("wi rhaben"), "wir haben");
        // Emoji are two UTF-16 units: the length counts from the end.
        assert_eq!(typed("👍 das ist nciht"), "👍 das ist nicht");
        // Put back once: stays.
        assert_eq!(fix("ich habe das nciht", "nciht"), None);
        // An address isn't a word.
        assert_eq!(typed("sokki.org"), "sokki.org");
        // Space after punctuation, and the word after it fixed too.
        assert_eq!(typed("klar.we"), "klar. We");
        assert_eq!(typed("klar,dass"), "klar, dass");
    }

    #[test]
    fn fixes_what_ios_has_not_told_yet() {
        ready();
        let fix = |before, run| fix_typed(before, run, "");
        let nicht = Some(("nciht".to_string(), "nicht".to_string()));
        assert_eq!(fix("das ist nciht", "das ist nciht"), nicht);
        // The last letters are still on their way.
        assert_eq!(fix("das ist nci", "das ist nciht"), nicht);
        assert_eq!(fix("das ist ", "ist nciht"), nicht);
        // The field was emptied after a message, or iOS shows only its end.
        assert_eq!(fix("ist nciht", "bis morgen das ist nciht"), nicht);
        assert_eq!(fix("ist nci", "bis morgen das ist nciht"), nicht);
        // An editor that says nothing.
        assert_eq!(fix("", "das ist nciht"), nicht);
        // Obsidian hides the ** of bold text; web pages change the space.
        assert_eq!(fix("das ist nciht", "das **ist** nciht"), nicht);
        assert_eq!(fix("das\u{a0}ist\u{a0}nciht", "das ist nciht"), nicht);
        // Pasted, or changed by the app: left alone.
        assert_eq!(fix("das ist xnciht", "* nciht"), None);
        assert_eq!(fix("das ist nciht", ""), None);
        assert_eq!(fix("das ist nciht", "ht"), None);
        assert_eq!(fix("etwas anderes!", "nciht"), None);
    }

    #[test]
    fn offers_words() {
        ready();
        let offer = |t: &str| suggest(t, t, "").unwrap_or_default();
        assert_eq!(offer("ich ha")[..2], ["ha", "habe"]);
        assert_eq!(offer("see yo")[..2], ["yo", "you"]);
        assert!(offer("Mee").contains(&"Meeting".into()) || offer("Mee").contains(&"Meet".into()));
        // What a space would make of it comes first.
        assert_eq!(offer("das ist nciht")[..2], ["nciht", "nicht"]);
        // One letter, or a word that wasn't typed here: nothing.
        assert!(offer("ich h").is_empty());
        assert_eq!(suggest("ich hab", "ab", ""), None);
    }
}
