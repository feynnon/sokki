//! The mail for a meeting note: the summary part of the note (summary,
//! decisions, action items) as plain text; the transcript only as an
//! attached text file ([`transcript_file`], setting `meetings.mail_transcript`;
//! Robin, 2026-11-29: "bei Fathom kriegt man das ja auch"). It ends with the
//! note's own last line, the Sokki line, when the note has one: whether a
//! note carries it is decided where the note is written
//! (`sokki_engine::process::Settings`), so the mail follows that choice and
//! never adds a line of its own.

use meeting_core::note::split_note;

use crate::Attachment;

/// Subject and body of the notes mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composed {
    pub subject: String,
    pub body: String,
    /// "de" or "en": the note's language, which the mail is written in.
    pub language: &'static str,
}

struct Words {
    subject: &'static str,
    intro: &'static str,
    stop: &'static str,
    attached: &'static str,
    transcript: &'static str,
    meeting: &'static str,
}

const DE: Words = Words {
    subject: "Notizen: ",
    intro: "Hier sind die Notizen zu „{title}“.",
    stop: "Keine solchen Mails mehr? Antworte mit „stopp“.",
    attached: "Das Transkript hängt als Textdatei an.",
    transcript: "Transkript",
    meeting: "Meeting",
};

const EN: Words = Words {
    subject: "Notes: ",
    intro: "Here are the notes from “{title}”.",
    stop: "Rather not get these? Reply “stop”.",
    attached: "The transcript is attached as a text file.",
    transcript: "Transcript",
    meeting: "Meeting",
};

fn words(language: &str) -> &'static Words {
    if language == "de" {
        &DE
    } else {
        &EN
    }
}

/// The subject prefixes of Sokki's mails in every language, to find replies
/// to them: these notes, and the mail before a meeting (card
/// pre-meeting-mail), so a "stop" to either keeps the person off both.
pub const SUBJECT_PREFIXES: [&str; 4] = [DE.subject, EN.subject, "Notizen zu ", "Notes for "];

/// The mail for the note `md` titled `title`. `None` when the note has no
/// summary yet (nothing worth sending).
pub fn summary_mail(md: &str, title: &str) -> Option<Composed> {
    let summary = split_note(md).summary;
    let english = summary.lines().any(|l| {
        let l = l.trim_end();
        l == "## Summary" || l == "## Decisions" || l == "## Action items"
    });
    let german = summary.lines().any(|l| {
        let l = l.trim_end();
        l == "## Zusammenfassung" || l == "## Entscheidungen" || l == "## Aufgaben"
    });
    if !english && !german {
        // No summary sections: the "no summary" line, or an edited note.
        return None;
    }
    let (w, language) = if german { (&DE, "de") } else { (&EN, "en") };
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut body = String::new();
    body.push_str(&w.intro.replace("{title}", &title));
    body.push_str("\n\n");
    body.push_str(&plain_text(&summary));
    body.push_str("\n\n");
    body.push_str(w.stop);
    body.push('\n');
    Some(Composed {
        subject: format!("{}{}", w.subject, title),
        body,
        language,
    })
}

/// What the mail's "copy summary" button copies: the title, then the
/// summary, decisions and tasks as in the mail's text (with the note's
/// Sokki line, as the mail has it). `None` when the note has no summary.
pub fn summary_copy_text(md: &str, title: &str) -> Option<String> {
    summary_mail(md, title)?;
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let body = plain_text(&split_note(md).summary);
    Some(if title.is_empty() {
        format!("{body}\n")
    } else {
        format!("{title}\n\n{body}\n")
    })
}

/// The note's transcript as a text file to attach, named
/// "<title> <date> Transkript.txt" ("… Transcript.txt" in English) in the
/// mail's `language`. `date` is "YYYY-MM-DD". Only the transcript: not the
/// person's own notes ("## Meine Notizen"), not the summary. `None` when
/// the note has no transcript.
pub fn transcript_file(md: &str, title: &str, date: &str, language: &str) -> Option<Attachment> {
    let transcript = split_note(md).transcript;
    let transcript = transcript.trim();
    if transcript.is_empty() {
        return None;
    }
    let w = words(language);
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let name_title = file_name_part(&title);
    let name_title = if name_title.is_empty() {
        w.meeting.to_string()
    } else {
        name_title
    };
    let date = file_name_part(date);
    let file_name = [name_title.as_str(), date.as_str(), w.transcript]
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let heading = if title.is_empty() { w.meeting } else { &title };
    let mut content = String::new();
    content.push_str(heading);
    if !date.is_empty() {
        content.push_str(", ");
        content.push_str(&date);
    }
    content.push_str("\n\n");
    // One turn per paragraph, easier to read than one block.
    content.push_str(&transcript.lines().collect::<Vec<_>>().join("\n\n"));
    content.push('\n');
    Some(Attachment {
        file_name: format!("{file_name}.txt"),
        content,
    })
}

/// `c` with the line that says the transcript is attached, before the
/// "reply stop" line.
pub fn with_transcript_line(mut c: Composed) -> Composed {
    let w = words(c.language);
    let tail = format!("\n\n{}\n", w.stop);
    if let Some(head) = c.body.strip_suffix(&tail) {
        c.body = format!("{head}\n\n{}{tail}", w.attached);
    } else {
        c.body = format!("{}\n\n{}\n", c.body.trim_end(), w.attached);
    }
    c
}

/// A piece of a file name every mail app and file system takes: no path
/// separators, no characters Windows or macOS refuse (`/ \ : * ? " < > |`),
/// no control characters, no leading dots, at most 80 characters.
fn file_name_part(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = cleaned
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .trim();
    cleaned
        .chars()
        .take(80)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The summary's Markdown as plain text for a mail: headings as their own
/// line, bullets and tasks as "• ", `**bold**` without the stars.
fn plain_text(md: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for raw in md.lines() {
        let line = raw.trim_end();
        let text = if let Some(h) = line.strip_prefix("## ") {
            if lines.last().is_some_and(|l| !l.is_empty()) {
                lines.push(String::new());
            }
            h.trim().to_string()
        } else if let Some(t) = line
            .strip_prefix("- [ ] ")
            .or_else(|| line.strip_prefix("- [x] "))
            .or_else(|| line.strip_prefix("- "))
        {
            format!("• {}", t.trim())
        } else {
            line.trim().to_string()
        };
        let text = text.replace("**", "");
        if text.is_empty() && lines.last().is_none_or(|l| l.is_empty()) {
            continue;
        }
        lines.push(text);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\ntype: meeting\ndate: 2026-11-24\n---\n\n# Weekly Nordlicht\n\n\
## Zusammenfassung\n\nWir haben den Launch besprochen.\n\n\
## Entscheidungen\n\n- Show HN am 8.12.\n\n\
## Aufgaben\n\n- [ ] **Mira**: Video aufnehmen\n- [ ] Texte prüfen\n\n\
## Transkript\n\n**[00:03] Mira:** Hallo zusammen, geheim.\n\n\
Transkribiert auf meinem Mac mit sokki.org\n";

    #[test]
    fn the_copy_text_is_the_title_and_the_summary() {
        let t = summary_copy_text(NOTE, "Weekly  Nordlicht").unwrap();
        assert!(
            t.starts_with("Weekly Nordlicht\n\nZusammenfassung\n\nWir haben"),
            "{t}"
        );
        assert!(t.contains("• Mira: Video aufnehmen"));
        assert!(!t.contains("geheim"), "no transcript");
        assert!(!t.contains("stopp"), "no mail lines");
        assert_eq!(
            summary_copy_text("# x\n\n_Keine Zusammenfassung._\n", "x"),
            None
        );
    }

    #[test]
    fn the_mail_has_the_summary_and_no_transcript() {
        let m = summary_mail(NOTE, "Weekly  Nordlicht").unwrap();
        assert_eq!(m.subject, "Notizen: Weekly Nordlicht");
        assert_eq!(m.language, "de");
        assert_eq!(
            m.body,
            "Hier sind die Notizen zu „Weekly Nordlicht“.\n\n\
Zusammenfassung\n\nWir haben den Launch besprochen.\n\n\
Entscheidungen\n\n• Show HN am 8.12.\n\n\
Aufgaben\n\n• Mira: Video aufnehmen\n• Texte prüfen\n\n\
Transkribiert auf meinem Mac mit sokki.org\n\n\
Keine solchen Mails mehr? Antworte mit „stopp“.\n"
        );
        assert!(!m.body.contains("geheim"));
    }

    #[test]
    fn an_english_note_gets_an_english_mail() {
        let md = "# Sync\n\n## Summary\n\nWe met.\n\n## Transcript\n\n**[00:01] A:** hi\n";
        let m = summary_mail(md, "Sync").unwrap();
        assert_eq!(m.subject, "Notes: Sync");
        assert!(m
            .body
            .starts_with("Here are the notes from “Sync”.\n\nSummary\n\nWe met."));
        assert!(m.body.ends_with("Rather not get these? Reply “stop”.\n"));
    }

    #[test]
    fn the_transcript_goes_as_a_file() {
        let f = transcript_file(NOTE, "Weekly  Nordlicht", "2026-11-24", "de").unwrap();
        assert_eq!(f.file_name, "Weekly Nordlicht 2026-11-24 Transkript.txt");
        assert_eq!(
            f.content,
            "Weekly Nordlicht, 2026-11-24\n\n[00:03] Mira: Hallo zusammen, geheim.\n"
        );
        assert!(!f.content.contains("Zusammenfassung"));
        assert!(!f.content.contains("sokki.org"));

        let md = "# Sync\n\n## Summary\n\nWe met.\n\n## Transcript\n\n**[00:01] A:** hi\n";
        let f = transcript_file(md, "Q4: plan/budget? <draft>", "2026-11-29", "en").unwrap();
        assert_eq!(
            f.file_name,
            "Q4 plan budget draft 2026-11-29 Transcript.txt"
        );
        let f = transcript_file(md, " ../.. ", "2026-11-29", "en").unwrap();
        assert_eq!(f.file_name, "Meeting 2026-11-29 Transcript.txt");

        let none = "# Sync\n\n## Summary\n\nWe met.\n";
        assert_eq!(transcript_file(none, "Sync", "2026-11-29", "en"), None);
    }

    #[test]
    fn the_mail_says_the_transcript_is_attached() {
        let m = with_transcript_line(summary_mail(NOTE, "Weekly").unwrap());
        assert!(m.body.ends_with(
            "sokki.org\n\nDas Transkript hängt als Textdatei an.\n\n\
Keine solchen Mails mehr? Antworte mit „stopp“.\n"
        ));
        let md = "# Sync\n\n## Summary\n\nWe met.\n\n## Transcript\n\n**[00:01] A:** hi\n";
        let m = with_transcript_line(summary_mail(md, "Sync").unwrap());
        assert!(m.body.ends_with(
            "We met.\n\nThe transcript is attached as a text file.\n\nRather not get these? Reply “stop”.\n"
        ));
    }

    #[test]
    fn a_note_without_summary_sends_nothing() {
        let md = "# Meeting\n\n_Keine Zusammenfassung erstellt._\n\n## Transkript\n\n**[00:01] A:** hi\n";
        assert_eq!(summary_mail(md, "Meeting"), None);
    }
}
