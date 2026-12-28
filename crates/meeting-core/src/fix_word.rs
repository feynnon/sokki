//! Correcting a misheard word in a written note: "Colibrie" → "Kolibri" in
//! the title, the summary (tasks and decisions included) and the transcript,
//! as plain text. The summary is not written again, so its time marks and
//! cited lines stay where they are.
//!
//! A word matches only as a whole word ("Colibrie" not in "Colibries"), as
//! written. A word written in small letters also matches at a sentence
//! start with a capital ("kosten" → "Kosten"), and the fix takes that
//! capital along. The person's own notes ("Meine Notizen") are theirs and
//! never change.

use crate::note::{is_footer, is_transcript_heading};

/// Where an occurrence sits in a note, in the parts the app shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The `# ` heading and the front matter's title.
    Title,
    Summary,
    Transcript,
}

/// Byte ranges of `from` as a whole word in `text`, with the replacement
/// each takes ("kosten" at a sentence start → "Kosten" for "kosten").
fn matches(text: &str, from: &str, to: &str) -> Vec<(usize, usize, String)> {
    let from = from.trim();
    let to = to.trim();
    if from.is_empty() {
        return Vec::new();
    }
    let mut forms: Vec<(String, String)> = vec![(from.to_string(), to.to_string())];
    if from.chars().next().is_some_and(char::is_lowercase) {
        forms.push((capitalize(from), capitalize(to)));
    }
    let word_char = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    for (f, t) in &forms {
        let mut start = 0;
        while let Some(pos) = text[start..].find(f.as_str()) {
            let a = start + pos;
            let b = a + f.len();
            let before_ok = !text[..a].chars().next_back().is_some_and(word_char);
            let after_ok = !text[b..].chars().next().is_some_and(word_char);
            if before_ok && after_ok {
                out.push((a, b, t.clone()));
            }
            start = a + f.chars().next().map_or(1, char::len_utf8);
        }
    }
    out.sort_by_key(|m| m.0);
    out.dedup_by_key(|m| m.0);
    out
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// How often `from` stands as a whole word in `text`: every place, also
/// those that overlap ("ja ja" twice in "ja ja ja"), as `countWord` in
/// FixWord.tsx counts them, so a place's index means the same in both.
pub fn count(text: &str, from: &str) -> usize {
    matches(text, from, "").len()
}

/// `text` with every whole-word `from` replaced by `to`, and how many.
pub fn replace(text: &str, from: &str, to: &str) -> (String, usize) {
    replace_where(text, from, to, |_| true)
}

/// `text` with only the `index`-th whole-word `from` (counted as [`count`]
/// counts) replaced by `to`, and how many (0 or 1).
pub fn replace_nth(text: &str, from: &str, to: &str, index: usize) -> (String, usize) {
    replace_where(text, from, to, |i| i == index)
}

fn replace_where(
    text: &str,
    from: &str,
    to: &str,
    mut take: impl FnMut(usize) -> bool,
) -> (String, usize) {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut n = 0;
    for (i, (a, b, t)) in matches(text, from, to).into_iter().enumerate() {
        // Of places that overlap, the first is replaced.
        if !take(i) || a < last {
            continue;
        }
        out.push_str(&text[last..a]);
        out.push_str(&t);
        last = b;
        n += 1;
    }
    out.push_str(&text[last..]);
    (out, n)
}

/// Which part each line of `md` belongs to, `None` for lines that never
/// change (own notes, footer, headings, the transcript heading). Follows
/// [`crate::note::split_note`]: what it shows as the summary is `Summary`
/// here, its transcript lines are `Transcript`.
pub fn line_parts(md: &str) -> Vec<Option<Part>> {
    let lines: Vec<&str> = md.split_inclusive('\n').collect();
    let mut out = vec![None; lines.len()];
    // Front matter: only its title line.
    let mut body_start = 0;
    if lines.first().map(|l| l.trim_end()) == Some("---") {
        if let Some(end) = lines.iter().skip(1).position(|l| l.trim_end() == "---") {
            body_start = end + 2;
            for (i, l) in lines.iter().enumerate().take(end + 1).skip(1) {
                if l.starts_with("title:") {
                    out[i] = Some(Part::Title);
                }
            }
        }
    }
    let body: Vec<&str> = lines[body_start..]
        .iter()
        .map(|l| l.trim_end_matches(['\n', '\r']))
        .collect();
    let own = crate::own_notes::section_ranges(&body);
    let mut in_transcript = false;
    for (j, line) in body.iter().copied().enumerate() {
        let i = body_start + j;
        if own.iter().any(|&(a, b)| j >= a && j < b) || is_footer(line) {
            continue;
        }
        if is_transcript_heading(line) {
            in_transcript = true;
            continue;
        }
        if in_transcript {
            if line.starts_with("> [!info]") {
                in_transcript = false;
                continue;
            }
            if !line.trim().is_empty() {
                out[i] = Some(Part::Transcript);
            }
        } else if line.starts_with("# ") {
            out[i] = Some(Part::Title);
        } else if !line.starts_with('>') {
            out[i] = Some(Part::Summary);
        }
    }
    out
}

/// How often `from` stands in each part of the note `md`: (title, summary,
/// transcript).
pub fn count_in_note(md: &str, from: &str) -> (usize, usize, usize) {
    let mut c = (0, 0, 0);
    for (line, part) in md.split_inclusive('\n').zip(line_parts(md)) {
        let n = count(line, from);
        match part {
            Some(Part::Title) => c.0 += n,
            Some(Part::Summary) => c.1 += n,
            Some(Part::Transcript) => c.2 += n,
            None => {}
        }
    }
    // The front matter's title and the heading are one title.
    c.0 = c.0.min(1);
    c
}

/// How often `from` stands in one part of the note `md`, every line
/// counted (the title's heading and front matter separately).
pub fn count_in_part(md: &str, from: &str, part: Part) -> usize {
    md.split_inclusive('\n')
        .zip(line_parts(md))
        .filter(|(_, p)| *p == Some(part))
        .map(|(line, _)| count(line, from))
        .sum()
}

/// `md` with `from` replaced in the title, summary and transcript. With
/// `only` (a part and the occurrence's index within that part, counted as
/// [`count_in_note`] counts them), just that one. Returns the new text and
/// how many places changed (the title counts once).
pub fn fix_note(md: &str, from: &str, to: &str, only: Option<(Part, usize)>) -> (String, usize) {
    let mut out = String::with_capacity(md.len());
    let mut changed = 0;
    let mut title_changed = false;
    let mut seen = [0usize; 3];
    for (line, part) in md.split_inclusive('\n').zip(line_parts(md)) {
        let Some(part) = part else {
            out.push_str(line);
            continue;
        };
        let k = part as usize;
        let (new, n) = match only {
            None => replace(line, from, to),
            Some((p, idx)) if p == part => {
                let base = seen[k];
                replace_where(line, from, to, |i| base + i == idx)
            }
            Some(_) => (line.to_string(), 0),
        };
        seen[k] += count(line, from);
        if part == Part::Title {
            if n > 0 && !title_changed {
                title_changed = true;
                changed += 1;
            }
        } else {
            changed += n;
        }
        out.push_str(&new);
    }
    (out, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\ntitle: Angebot für Colibrie\ndate: 2026-11-30\n---\n\n# Angebot für Colibrie\n\n## Meine Notizen\n\n- Colibrie anrufen\n\n## Zusammenfassung\n\n- Colibrie will die Lieferung bis Ende Januar.\n- Die Colibries kommen nicht.\n\n## Aufgaben\n\n- [ ] **Mara**: Angebot an Colibrie schicken\n\n## Transkript\n\n**[00:00] Mara:** Heute geht es um Colibrie.\n\n**[02:15] Jonas:** Colibrie, ja. ColibrieX nicht.\n";

    #[test]
    fn replaces_whole_words_everywhere_but_own_notes() {
        let (new, n) = fix_note(NOTE, "Colibrie", "Kolibri", None);
        assert_eq!(n, 5, "title once, 2 summary, 2 transcript");
        assert!(new.contains("title: Angebot für Kolibri\n"));
        assert!(new.contains("# Angebot für Kolibri\n"));
        assert!(new.contains("- Kolibri will die Lieferung"));
        assert!(new.contains("Angebot an Kolibri schicken"));
        assert!(new.contains("**[00:00] Mara:** Heute geht es um Kolibri."));
        assert!(new.contains("Kolibri, ja. ColibrieX nicht."));
        assert!(
            new.contains("Die Colibries kommen"),
            "not inside a longer word"
        );
        assert!(new.contains("- Colibrie anrufen"), "own notes stay");
    }

    #[test]
    fn overlapping_places_keep_their_index_and_are_replaced_once() {
        // The same numbers as `countWord` (tests/fix-word.spec.ts).
        let text = "ja ja ja ja ja";
        assert_eq!(count(text, "ja ja"), 4);
        assert_eq!(count("Ja ja ja", "ja ja"), 2);
        assert_eq!(
            replace_nth(text, "ja ja", "na gut", 2),
            ("ja ja na gut ja".into(), 1)
        );
        let (new, n) = replace("Lied Lied Lied Lied.", "Lied Lied Lied", "Lead Lead Lead");
        assert_eq!((new.as_str(), n), ("Lead Lead Lead Lied.", 1));
    }

    #[test]
    fn counts_each_part() {
        assert_eq!(count_in_note(NOTE, "Colibrie"), (1, 2, 2));
        assert_eq!(count_in_note(NOTE, "Kolibri"), (0, 0, 0));
    }

    #[test]
    fn only_one_place() {
        let (new, n) = fix_note(NOTE, "Colibrie", "Kolibri", Some((Part::Summary, 1)));
        assert_eq!(n, 1);
        assert!(new.contains("- Colibrie will die Lieferung"));
        assert!(new.contains("Angebot an Kolibri schicken"));
        assert!(new.contains("# Angebot für Colibrie"));
        let (new, _) = fix_note(NOTE, "Colibrie", "Kolibri", Some((Part::Transcript, 0)));
        assert!(new.contains("Heute geht es um Kolibri."));
        assert!(new.contains("**[02:15] Jonas:** Colibrie, ja."));
    }

    #[test]
    fn a_small_word_takes_the_sentence_capital() {
        assert_eq!(
            replace("kosten sind hoch. Die kosten.", "kosten", "posten"),
            ("posten sind hoch. Die posten.".into(), 2)
        );
        assert_eq!(
            replace("Kosten sind hoch.", "kosten", "posten"),
            ("Posten sind hoch.".into(), 1)
        );
        // A capitalized word stays as written: "Kosten" never touches "kosten".
        assert_eq!(count("die kosten", "Kosten"), 0);
    }

    #[test]
    fn words_with_umlauts_and_several_words() {
        assert_eq!(
            replace(
                "Wir nutzen Off Dar. Off Dart nicht. Größe",
                "Off Dar",
                "Ofdar"
            ),
            ("Wir nutzen Ofdar. Off Dart nicht. Größe".into(), 1)
        );
        assert_eq!(replace("Größen Größe", "Größe", "Gröse").1, 1);
    }

    #[test]
    fn parts_agree_with_split_note() {
        let p = crate::note::split_note(NOTE);
        let mut summary = Vec::new();
        let mut transcript = Vec::new();
        for (line, part) in NOTE.split_inclusive('\n').zip(line_parts(NOTE)) {
            match part {
                Some(Part::Summary) => summary.push(line.trim_end()),
                Some(Part::Transcript) => transcript.push(line.trim()),
                _ => {}
            }
        }
        assert_eq!(summary.join("\n").trim(), p.summary);
        assert_eq!(transcript.len(), p.transcript.lines().count());
    }
}
