//! The notes mail as HTML, the part Gmail shows next to the plain text
//! ([`crate::compose`]). Robin picked the design on 30 Nov 2026 (canvas
//! "Sokki app", version D1; `docs/research/notes-mail-design-2026-11.md`):
//! a white card on a grey ground with a header (the Sokki mark, "Notizen",
//! the date), the title and who was there, the summary, decisions with a
//! green check, tasks with a box and the owner's initial, and under the card
//! the whole Sokki logo with the note's Sokki line. Every Sokki logo, mark
//! and "sokki.org" links to <https://sokki.org>.
//!
//! Built to work everywhere, with nothing loaded from the network:
//! - Layout is tables only, styles inline (Gmail drops `<style>` on reply
//!   and forward, Outlook for Windows renders with Word).
//! - The mark is coloured table cells, not an image or SVG: nothing to
//!   block, no tracking.
//! - Fonts are the device's own: Gmail and Outlook load no web fonts. An
//!   `mso` block pins Segoe UI, else Outlook falls back to Times.
//! - Dark mode: `color-scheme` plus a `prefers-color-scheme` block (Apple
//!   Mail, Outlook.com via `[data-ogsc]`); Gmail keeps the light colours.
//! - No timestamps or quotes from the transcript (Robin, 30 Nov 2026:
//!   "Keine Belege in den Nachrichten").

use meeting_core::note::{is_footer, split_note};

use crate::copy_link::{self, Kind as CopyKind};

pub const SOKKI_URL: &str = "https://sokki.org";

/// Gmail clips a mail whose HTML passes about 102 KB (not documented by
/// Google). Above this the mail goes as text only.
pub const MAX_BYTES: usize = 90_000;

/// When the meeting was, for the header: "Mi, 26. Nov. · 10:00 · 34 Min.".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct When {
    /// 0 = Monday … 6 = Sunday.
    pub weekday: u32,
    pub day: u32,
    /// 1 = January.
    pub month: u32,
    pub hour: u32,
    pub minute: u32,
    /// Length in minutes, rounded.
    pub minutes: u32,
}

// Sokki's colours (`ds/sokki/tokens.json`, `src/styles/theme.css`).
const GROUND: &str = "#F0F1F3";
const CARD: &str = "#FFFFFF";
const INK: &str = "#0F0F0F";
const INK2: &str = "#4A4F57";
const INK3: &str = "#656A73";
const LINE: &str = "#E3E4E7";
/// The copy buttons' edge: a step darker than the card's lines.
const BUTTON_EDGE: &str = "#D3D5DA";
const ACCENT: &str = "#2F5FC4";
const CHECK: &str = "#2F7D5B";
// The app icon's colours (icon.svg: a #2A2C32 → #141518 gradient; Gmail
// drops gradients, so its middle).
const ICON_BG: &str = "#1F2025";
const ICON_BAR: &str = "#ECEDEF";
const ICON_MID: &str = "#8AB4FF";
/// icon.svg's 8 % white edge, so the square stays visible on dark mail.
const ICON_EDGE: &str = "#3A3C42";
const CHECK_BG: &str = "#E4F2EA";
const FONT: &str = "-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif";
const DISPLAY: &str = "-apple-system,BlinkMacSystemFont,'SF Pro Display','Segoe UI',Roboto,Helvetica,Arial,sans-serif";
/// Initials' fills: white text on each is at least 4.5:1.
const PEOPLE: [&str; 6] = [
    "#B05E3C", "#3F7A5E", "#6A58A8", "#2F5FC4", "#A34A6C", "#7A6A2E",
];

const DARK_CSS: &str = "\
.sk-ground{background:#1E1E1F!important}\
.sk-card{background:#26272B!important;border-color:#3A3C41!important}\
.sk-ink{color:#ECEDEF!important}\
.sk-ink2{color:#B3B7BF!important}\
.sk-ink3{color:#9A9EA6!important}\
.sk-line{border-color:#3A3C41!important}\
.sk-acc{color:#8AB4FF!important}\
.sk-chk{background:#1E3A2D!important;color:#86C9A4!important}\
.sk-box{border-color:#9A9EA6!important}\
.sk-btn{background:#2E2F34!important;border-color:#4A4C53!important}";

struct Words {
    notes: &'static str,
    with: &'static str,
    attached: &'static str,
    copy_summary: &'static str,
    copy_transcript: &'static str,
    stop: &'static str,
    weekdays: [&'static str; 7],
    months: [&'static str; 12],
    minutes: &'static str,
    task: (&'static str, &'static str),
    decision: (&'static str, &'static str),
}

const DE: Words = Words {
    notes: "Notizen",
    with: "Mit",
    attached: "Das Transkript hängt als Textdatei an.",
    copy_summary: "Zusammenfassung kopieren",
    copy_transcript: "Transkript kopieren",
    stop: "Keine solchen Mails mehr? Antworte mit „stopp“.",
    weekdays: ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    months: [
        "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.",
        "Dez.",
    ],
    minutes: "Min.",
    task: ("Aufgabe", "Aufgaben"),
    decision: ("Entscheidung", "Entscheidungen"),
};

const EN: Words = Words {
    notes: "Notes",
    with: "With",
    attached: "The transcript is attached as a text file.",
    copy_summary: "Copy summary",
    copy_transcript: "Copy transcript",
    stop: "Rather not get these? Reply “stop”.",
    weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    months: [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
    minutes: "min",
    task: ("task", "tasks"),
    decision: ("decision", "decisions"),
};

/// The note's summary, read into its parts.
#[derive(Debug, Default)]
struct Parts {
    /// Sections in order: heading and its lines (without the "- " of list
    /// items, which are kept apart).
    sections: Vec<Section>,
    footer: Option<String>,
}

#[derive(Debug)]
struct Section {
    heading: String,
    kind: Kind,
    paragraphs: Vec<String>,
    items: Vec<Item>,
}

#[derive(Debug, PartialEq)]
enum Kind {
    Summary,
    Decisions,
    Tasks,
    Other,
}

#[derive(Debug)]
struct Item {
    owner: Option<String>,
    text: String,
}

fn kind_of(heading: &str) -> Kind {
    match heading {
        "Zusammenfassung" | "Summary" => Kind::Summary,
        "Entscheidungen" | "Decisions" => Kind::Decisions,
        "Aufgaben" | "Action items" => Kind::Tasks,
        _ => Kind::Other,
    }
}

fn parse(summary: &str) -> Parts {
    let mut p = Parts::default();
    for raw in summary.lines() {
        let line = raw.trim();
        if is_footer(line) {
            p.footer = Some(line.to_string());
            continue;
        }
        if let Some(h) = line.strip_prefix("## ") {
            p.sections.push(Section {
                heading: h.trim().to_string(),
                kind: kind_of(h.trim()),
                paragraphs: Vec::new(),
                items: Vec::new(),
            });
            continue;
        }
        if line.is_empty() {
            continue;
        }
        if p.sections.is_empty() {
            p.sections.push(Section {
                heading: String::new(),
                kind: Kind::Other,
                paragraphs: Vec::new(),
                items: Vec::new(),
            });
        }
        let s = p.sections.last_mut().expect("a section");
        let item = line
            .strip_prefix("- [ ] ")
            .or_else(|| line.strip_prefix("- [x] "))
            .or_else(|| line.strip_prefix("- "));
        match item {
            Some(t) => {
                // "**Mira**: Video aufnehmen"
                let t = t.trim();
                let (owner, text) = match t.strip_prefix("**").and_then(|r| r.split_once("**: ")) {
                    Some((o, rest)) if !o.trim().is_empty() => {
                        (Some(o.trim().to_string()), rest.trim().to_string())
                    }
                    _ => (None, t.to_string()),
                };
                s.items.push(Item { owner, text });
            }
            None => s.paragraphs.push(line.to_string()),
        }
    }
    p
}

/// HTML-escaped `s` with Markdown `**bold**` as `<strong>`.
fn inline(s: &str) -> String {
    let mut out = String::new();
    for (i, part) in s.split("**").enumerate() {
        // "12.000 €", "30 %": the unit stays on the number's line.
        let part = esc(part).replace(" €", "&nbsp;€").replace(" %", "&nbsp;%");
        if i % 2 == 1 && !part.is_empty() {
            out.push_str(&format!("<strong>{part}</strong>"));
        } else {
            out.push_str(&part);
        }
    }
    out
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Names of the people who spoke, in order, without generic labels
/// ("Speaker 2", "Sprecher 3") and without the person themself ("Ich", "Me").
fn speakers(transcript: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in transcript.lines() {
        let Some(rest) = line.trim().strip_prefix('[') else {
            continue;
        };
        let Some((_, rest)) = rest.split_once("] ") else {
            continue;
        };
        let Some((who, _)) = rest.split_once(": ") else {
            continue;
        };
        let who = who.trim();
        let generic = ["Speaker ", "Sprecher ", "Sprecherin "].iter().any(|p| {
            who.strip_prefix(p)
                .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
        });
        if who.is_empty() || generic || who == "Ich" || who == "Me" {
            continue;
        }
        // First names only, as in the header of the design; but "Frau
        // Sonnenschein" stays whole (a title is no first name).
        let mut words = who.split_whitespace();
        let first_word = words.next().unwrap_or(who);
        let title = [
            "Frau", "Herr", "Dr.", "Prof.", "Mr.", "Mrs.", "Ms.", "Mx.", "Mr", "Mrs", "Ms",
        ]
        .contains(&first_word);
        let first = if title {
            who.to_string()
        } else {
            first_word.to_string()
        };
        if !out.contains(&first) {
            out.push(first);
        }
    }
    out
}

fn when_line(w: &Words, when: &When) -> String {
    let wd = w.weekdays[(when.weekday % 7) as usize];
    let mo = w.months[((when.month.clamp(1, 12)) - 1) as usize];
    let time = format!("{:02}:{:02}", when.hour, when.minute);
    if std::ptr::eq(w, &DE) {
        format!(
            "{wd}, {}. {mo} · {time} · {} {}",
            when.day, when.minutes, w.minutes
        )
    } else {
        format!(
            "{wd}, {mo} {} · {time} · {} {}",
            when.day, when.minutes, w.minutes
        )
    }
}

/// The inbox preview line: "3 Aufgaben, 2 Entscheidungen." and the first
/// sentence of the summary.
fn preheader(w: &Words, parts: &Parts) -> String {
    let count = |k: Kind| -> usize {
        parts
            .sections
            .iter()
            .filter(|s| s.kind == k)
            .map(|s| s.items.len())
            .sum()
    };
    let n =
        |c: usize, (one, many): (&str, &str)| format!("{c} {}", if c == 1 { one } else { many });
    let mut bits = Vec::new();
    let tasks = count(Kind::Tasks);
    let decisions = count(Kind::Decisions);
    if tasks > 0 {
        bits.push(n(tasks, w.task));
    }
    if decisions > 0 {
        bits.push(n(decisions, w.decision));
    }
    let mut out = String::new();
    if !bits.is_empty() {
        let s = bits.join(", ");
        let mut c = s.chars();
        let first: String = c
            .next()
            .map(|f| f.to_uppercase().collect())
            .unwrap_or_default();
        out = format!("{first}{}.", c.as_str());
    }
    let first_sentence = parts
        .sections
        .iter()
        .find(|s| s.kind == Kind::Summary)
        .and_then(|s| {
            s.paragraphs
                .first()
                .cloned()
                .or_else(|| s.items.first().map(|i| i.text.clone()))
        })
        .map(|p| {
            let p = p.replace("**", "");
            // The first ". " not after a digit ("8. Dezember" goes on).
            let chars: Vec<char> = p.chars().collect();
            let end = (1..chars.len().saturating_sub(1))
                .find(|&i| chars[i] == '.' && chars[i + 1] == ' ' && !chars[i - 1].is_ascii_digit())
                .map(|i| i + 1)
                .unwrap_or(chars.len());
            chars[..end].iter().take(110).collect::<String>()
        });
    if let Some(s) = first_sentence {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&s);
    }
    out
}

/// The app icon as table cells: the Sokki mark (seven bars stepping down
/// into a V, the middle one blue) in light bars on a dark rounded square,
/// in both modes, as in the Dock and the sidebar
/// (`src-tauri/brands/sokki/src/icon.svg`; Robin, 30 Nov 2026: "immer mit
/// Dark background … auch bei den hellen Karten"). No image: nothing to
/// block. `size`: the square's side in pixels (32 or 44 look right).
fn icon(size: u32) -> String {
    const BARS: [(f64, f64); 7] = [
        (0.0, 22.0),
        (6.0, 22.0),
        (12.0, 22.0),
        (18.0, 26.0),
        (12.0, 22.0),
        (6.0, 22.0),
        (0.0, 22.0),
    ];
    // icon.svg: a 824 square, bars 50 wide every 80 (85 around the middle),
    // 220 tall stepping 60, starting 237 from the top.
    let unit = size as f64 * 10.0 / 824.0;
    let w = ((size as f64 * 50.0 / 824.0).round() as u32).max(2);
    let gap = ((size as f64 * 30.0 / 824.0).round() as u32).max(1);
    let top = (size as f64 * 237.0 / 824.0).round() as u32;
    let mut cells = String::new();
    for (i, (y, h)) in BARS.iter().enumerate() {
        if i > 0 {
            cells.push_str(&format!(
                "<td width=\"{gap}\" style=\"width:{gap}px;font-size:0;line-height:0\"></td>"
            ));
        }
        let pad = (y * unit).round() as u32;
        let height = (h * unit).round() as u32;
        let fill = if i == 3 { ICON_MID } else { ICON_BAR };
        cells.push_str(&format!(
            "<td valign=\"top\" style=\"padding-top:{pad}px;font-size:0;line-height:0\">\
<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr>\
<td width=\"{w}\" height=\"{height}\" bgcolor=\"{fill}\" style=\"width:{w}px;height:{height}px;\
background:{fill};border-radius:{r}px;font-size:0;line-height:0;mso-line-height-rule:exactly\">&nbsp;</td>\
</tr></table></td>",
            r = w / 2 + w % 2,
        ));
    }
    let radius = (size as f64 * 185.0 / 824.0).round() as u32;
    format!(
        "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" aria-hidden=\"true\"><tr>\
<td width=\"{size}\" height=\"{size}\" align=\"center\" valign=\"top\" bgcolor=\"{ICON_BG}\" style=\"width:{size}px;\
min-width:{size}px;height:{size}px;background:{ICON_BG};border:1px solid {ICON_EDGE};border-radius:{radius}px;padding:0;font-size:0;line-height:0\">\
<div style=\"height:{top}px;font-size:0;line-height:0\"></div>\
<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" align=\"center\"><tr>{cells}</tr></table>\
</td></tr></table>"
    )
}

fn link(inner: &str, style: &str) -> String {
    format!("<a href=\"{SOKKI_URL}\" target=\"_blank\" style=\"text-decoration:none;{style}\">{inner}</a>")
}

/// The whole logo: the mark and the name, linking to sokki.org.
fn logo() -> String {
    let inner = format!(
        "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" align=\"center\"><tr>\
<td valign=\"middle\">{}</td><td width=\"10\" style=\"width:10px\"></td>\
<td valign=\"middle\" class=\"sk-ink\" style=\"font-family:{FONT};font-size:19px;line-height:24px;font-weight:700;\
letter-spacing:-0.02em;color:{INK}\">Sokki</td></tr></table>",
        icon(44)
    );
    link(&inner, &format!("color:{INK};display:inline-block"))
}

/// The owner's initial in a coloured circle; `n`: the owner's place among
/// the mail's owners, so each person keeps one colour.
fn initial(name: &str, n: usize) -> String {
    let c: String = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".into());
    let fill = PEOPLE[n % PEOPLE.len()];
    format!(
        "<td width=\"22\" height=\"22\" align=\"center\" valign=\"middle\" bgcolor=\"{fill}\" style=\"width:22px;min-width:22px;height:22px;\
border-radius:11px;background:{fill};color:#FFFFFF;font-family:{FONT};font-size:11px;line-height:22px;font-weight:700;\
text-align:center\">{}</td>",
        esc(&c)
    )
}

fn label(text: &str) -> String {
    format!(
        "<h2 class=\"sk-ink3\" style=\"margin:0 0 12px;font-family:{FONT};font-size:11px;line-height:14px;font-weight:600;\
letter-spacing:0.09em;text-transform:uppercase;color:{INK3}\">{}</h2>",
        esc(text)
    )
}

fn section_html(s: &Section, owners: &[String]) -> String {
    let mut out = String::new();
    if !s.heading.is_empty() {
        out.push_str(&label(&s.heading));
    }
    for p in &s.paragraphs {
        out.push_str(&format!(
            "<p class=\"sk-ink\" style=\"margin:0 0 12px;font-size:15px;line-height:24px;color:{INK}\">{}</p>",
            inline(p)
        ));
    }
    match s.kind {
        Kind::Decisions => {
            let rows: String = s
                .items
                .iter()
                .map(|i| {
                    format!(
                        "<tr><td valign=\"top\" width=\"22\" style=\"width:22px;padding:1px 0 10px\">\
<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr>\
<td class=\"sk-chk\" width=\"22\" height=\"22\" align=\"center\" valign=\"middle\" bgcolor=\"{CHECK_BG}\" style=\"width:22px;\
height:22px;border-radius:11px;background:{CHECK_BG};color:{CHECK};font-size:13px;line-height:22px;font-weight:700;\
text-align:center\">&#10003;</td></tr></table></td>\
<td width=\"12\" style=\"width:12px\"></td>\
<td valign=\"top\" class=\"sk-ink\" style=\"padding:0 0 10px;font-size:15px;line-height:24px;font-weight:500;color:{INK}\">{}</td></tr>",
                        inline(&i.text)
                    )
                })
                .collect();
            out.push_str(&format!(
                "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\">{rows}</table>"
            ));
        }
        Kind::Tasks => {
            let rows: String = s
                .items
                .iter()
                .map(|i| {
                    let who = match &i.owner {
                        Some(o) => format!(
                            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" align=\"right\"><tr>{}\
<td class=\"sk-ink2\" style=\"padding-left:7px;font-size:13px;line-height:22px;color:{INK2};\
white-space:nowrap\">{}</td></tr></table>",
                            initial(o, owners.iter().position(|x| x == o).unwrap_or(0)),
                            esc(o)
                        ),
                        None => String::new(),
                    };
                    format!(
                        "<tr><td valign=\"top\" width=\"16\" class=\"sk-line\" style=\"width:16px;padding:16px 0 12px;\
border-top:1px solid {LINE}\"><div class=\"sk-box\" style=\"width:12px;height:12px;border:2px solid {INK3};\
border-radius:4px;font-size:0;line-height:0\">&nbsp;</div></td>\
<td valign=\"top\" class=\"sk-ink sk-line\" style=\"padding:11px 0 11px 12px;border-top:1px solid {LINE};font-size:15px;\
line-height:24px;color:{INK}\">{}</td>\
<td valign=\"top\" align=\"right\" class=\"sk-line\" style=\"padding:12px 0 12px 12px;border-top:1px solid {LINE};\
white-space:nowrap\">{who}</td></tr>",
                        inline(&i.text)
                    )
                })
                .collect();
            out.push_str(&format!(
                "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" class=\"sk-line\" \
style=\"border-bottom:1px solid {LINE}\">{rows}</table>"
            ));
        }
        _ => {
            let items: String = s
                .items
                .iter()
                .map(|i| {
                    let text = match &i.owner {
                        Some(o) => format!("<strong>{}</strong>: {}", esc(o), inline(&i.text)),
                        None => inline(&i.text),
                    };
                    format!("<li style=\"margin:0 0 6px\">{text}</li>")
                })
                .collect();
            if !items.is_empty() {
                out.push_str(&format!(
                    "<ul class=\"sk-ink\" style=\"margin:0 0 12px;padding:0 0 0 20px;font-size:15px;line-height:24px;color:{INK}\">{items}</ul>"
                ));
            }
        }
    }
    out
}

/// A quiet button: the label in ink on the card, a thin edge. Its own
/// left-aligned table, so a second button wraps below on a narrow phone.
fn button(url: &str, text: &str) -> String {
    format!(
        "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" align=\"left\" style=\"margin:0 8px 8px 0\"><tr>\
<td class=\"sk-btn\" bgcolor=\"{CARD}\" style=\"background:{CARD};border:1px solid {BUTTON_EDGE};border-radius:8px\">\
<a href=\"{}\" target=\"_blank\" class=\"sk-ink\" style=\"display:inline-block;padding:8px 14px;font-family:{FONT};font-size:13px;\
line-height:18px;font-weight:600;color:{INK};text-decoration:none;white-space:nowrap\">{}</a></td></tr></table>",
        esc(url),
        esc(text)
    )
}

/// The HTML part of the notes mail for the note `md` titled `title`, in the
/// mail's `language` ("de" or "en"). `when`: the meeting's start and length
/// for the header. `transcript`: the attached transcript file's text, when
/// the transcript goes along. `None` when the note has no summary.
///
/// Under the notes, buttons copy the summary and the transcript
/// ([`copy_link`]); the transcript's only when it goes along anyway, and
/// only while the mail stays below Gmail's clip.
pub fn notes_html(
    md: &str,
    title: &str,
    language: &str,
    when: Option<&When>,
    transcript: Option<&str>,
) -> Option<String> {
    let attached = transcript.is_some();
    let note = split_note(md);
    let parts = parse(&note.summary);
    if !parts.sections.iter().any(|s| s.kind != Kind::Other) {
        return None;
    }
    let w = if language == "de" { &DE } else { &EN };
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let people = speakers(&note.transcript);

    let mut body = String::new();
    // Header: mark, "Notizen", the date.
    let date = when.map(|t| when_line(w, t)).unwrap_or_default();
    body.push_str(&format!(
        "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"margin:0 0 18px\"><tr>\
<td valign=\"middle\" width=\"32\" style=\"width:32px\">{}</td><td width=\"10\" style=\"width:10px\"></td>\
<td valign=\"middle\" class=\"sk-ink2\" style=\"font-size:13px;line-height:18px;font-weight:600;color:{INK2}\">{}</td>\
<td valign=\"middle\" align=\"right\" class=\"sk-ink3\" style=\"font-size:12px;line-height:18px;color:{INK3};white-space:nowrap\">{}</td>\
</tr></table>",
        link(&icon(32), "display:inline-block"),
        w.notes,
        esc(&date)
    ));
    body.push_str(&format!(
        "<h1 class=\"sk-ink\" style=\"margin:0 0 4px;font-family:{DISPLAY};font-size:25px;line-height:31px;font-weight:600;\
letter-spacing:-0.022em;color:{INK}\">{}</h1>",
        esc(&title)
    ));
    if people.is_empty() {
        body.push_str("<div style=\"height:22px;line-height:22px;font-size:0\">&nbsp;</div>");
    } else {
        body.push_str(&format!(
            "<p class=\"sk-ink3\" style=\"margin:0 0 26px;font-size:13px;line-height:18px;color:{INK3}\">{} {}</p>",
            w.with,
            esc(&people.join(", "))
        ));
    }
    let mut owners: Vec<String> = Vec::new();
    for o in parts
        .sections
        .iter()
        .flat_map(|s| &s.items)
        .filter_map(|i| i.owner.clone())
    {
        if !owners.contains(&o) {
            owners.push(o);
        }
    }
    let n = parts.sections.len();
    for (i, s) in parts.sections.iter().enumerate() {
        body.push_str(&section_html(s, &owners));
        if i + 1 < n {
            body.push_str("<div style=\"height:14px;line-height:14px;font-size:0\">&nbsp;</div>");
        }
    }
    // The copy buttons. The summary's link is small (at most ~2,400
    // characters measured); the transcript's can be 47,000 for two hours, so
    // it is left out when it would push the mail past Gmail's clip.
    let summary_link = crate::compose::summary_copy_text(md, &title)
        .and_then(|t| copy_link::link(CopyKind::Summary, language, &t));
    let transcript_link =
        transcript.and_then(|t| copy_link::link(CopyKind::Transcript, language, t));
    let mut buttons: Vec<String> = Vec::new();
    if let Some(u) = &summary_link {
        buttons.push(button(u, w.copy_summary));
    }
    if let Some(u) = &transcript_link {
        if body.len() + u.len() + 4_000 < MAX_BYTES - 8_000 {
            buttons.push(button(u, w.copy_transcript));
        } else {
            log::info!("Notes mail: the transcript's copy link would clip the mail; no button");
        }
    }
    if !buttons.is_empty() {
        body.push_str(&format!(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"margin:22px 0 0\">\
<tr><td style=\"padding:0;font-size:0;line-height:0\">{}</td></tr></table>",
            buttons.concat()
        ));
    }
    if attached {
        body.push_str(&format!(
            "<p class=\"sk-ink2\" style=\"margin:10px 0 0;font-size:13px;line-height:20px;color:{INK2}\">{}</p>",
            esc(w.attached)
        ));
    }

    // Under the card: the logo and the note's Sokki line, when the note has
    // one (whether it does is the person's setting), then "reply stop".
    let mut foot = String::new();
    if let Some(f) = &parts.footer {
        let line = esc(f).replace(
            "sokki.org",
            &link("sokki.org", &format!("color:{ACCENT}"))
                .replace("style=\"", "class=\"sk-acc\" style=\""),
        );
        foot.push_str(&format!(
            "<tr><td align=\"center\" style=\"padding:26px 8px 0\">{}</td></tr>",
            logo()
        ));
        foot.push_str(&format!(
            "<tr><td align=\"center\" class=\"sk-ink3\" style=\"padding:10px 24px 0;font-size:12px;line-height:18px;color:{INK3}\">{line}</td></tr>"
        ));
    }
    foot.push_str(&format!(
        "<tr><td align=\"center\" class=\"sk-ink3\" style=\"padding:{}px 24px 0;font-size:12px;line-height:18px;color:{INK3}\">{}</td></tr>",
        if parts.footer.is_some() { 2 } else { 20 },
        esc(w.stop)
    ));

    let lang = if language == "de" { "de" } else { "en" };
    if body.len() + foot.len() > MAX_BYTES - 8_000 {
        log::info!(
            "Notes mail: {} bytes of HTML, too long for Gmail; text only",
            body.len()
        );
        return None;
    }
    let pre = esc(&preheader(w, &parts));
    // Padding after the preview text, so mail apps don't fill the preview
    // with the start of the mail.
    // Gmail showed the mail's text after a short preview line with the
    // lighter "&#847;&zwnj;&nbsp;" (tested 30 Nov 2026); figure space and
    // zero-width no-break space fill it.
    let filler = "&#8199;&#65279;&#847; ".repeat(100);
    Some(format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\" xmlns=\"http://www.w3.org/1999/xhtml\">\n<head>\n<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n\
<meta name=\"color-scheme\" content=\"light dark\">\n<meta name=\"supported-color-schemes\" content=\"light dark\">\n\
<meta name=\"format-detection\" content=\"telephone=no,date=no,address=no,email=no\">\n<title>{t}</title>\n\
<style>\n:root{{color-scheme:light dark;supported-color-schemes:light dark}}\n\
a[x-apple-data-detectors]{{color:inherit!important;text-decoration:none!important;font-size:inherit!important;\
font-family:inherit!important;font-weight:inherit!important;line-height:inherit!important}}\n\
@media (prefers-color-scheme:dark){{{DARK_CSS}}}\n{ogsc}\n</style>\n\
<!--[if mso]><style>body,table,td,p,h1,h2,a,li{{font-family:'Segoe UI',Arial,sans-serif!important}}</style><![endif]-->\n\
</head>\n<body class=\"sk-ground\" style=\"margin:0;padding:0;background:{GROUND};-webkit-text-size-adjust:100%\">\n\
<div style=\"display:none;max-height:0;overflow:hidden;mso-hide:all;font-size:1px;line-height:1px;color:{GROUND}\">{pre}{filler}</div>\n\
<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" class=\"sk-ground\" bgcolor=\"{GROUND}\" style=\"background:{GROUND}\">\
<tr><td align=\"center\" style=\"padding:32px 12px\">\n\
<!--[if mso]><table role=\"presentation\" width=\"560\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr><td><![endif]-->\n\
<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"max-width:560px;font-family:{FONT}\">\
<tr><td class=\"sk-card\" bgcolor=\"{CARD}\" style=\"background:{CARD};border:1px solid {LINE};border-radius:16px;padding:26px 30px;\
font-family:{FONT};color:{INK}\">\n{body}\n</td></tr>\n{foot}\n</table>\n\
<!--[if mso]></td></tr></table><![endif]-->\n\
</td></tr></table>\n</body>\n</html>\n",
        t = esc(&title),
        ogsc = DARK_CSS
            .split('}')
            .filter(|r| !r.is_empty())
            .map(|r| format!("[data-ogsc] {r}}}"))
            .collect::<String>(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up meeting (no real names), in the note format Sokki writes.
    pub(crate) const NOTE: &str = "---\ntype: meeting\ndate: 2026-11-26\n---\n\n# Wochenplanung Nordlicht\n\n\
## Zusammenfassung\n\nDer Launch der neuen Website rückt auf den 8. Dezember. Die Texte sind fertig, offen sind noch die \
Screenshots und die Pressemail.\n\n\
## Entscheidungen\n\n- Launch am Montag, 8. Dezember, 10 Uhr.\n- Die Pressemail geht erst nach dem Lasttest raus.\n\n\
## Aufgaben\n\n- [ ] **Mira**: Screenshots für die Startseite\n- [ ] **Jonas**: Lasttest auf dem neuen Hosting\n\
- [ ] Pressemail <entwerfen> & prüfen\n\n\
## Transkript\n\n**[00:03] Mira Kessler:** Die Texte sind durch.\n\n**[00:09] Jonas:** Den Lasttest mache ich.\n\n\
**[00:12] Speaker 3:** Gut.\n\n**[00:15] Ich:** Danke.\n\n\
Von KI zusammengefasst. Lokal, kostenlos, Open Source. Diktier-App und Meeting-Notetaker: sokki.org\n";

    /// The attached transcript file's text for [`NOTE`].
    const TRANSCRIPT: &str = "Wochenplanung Nordlicht, 2026-11-26\n\n**[00:03] Mira Kessler:** Die Texte sind durch.\n\n**[00:09] Jonas:** Den Lasttest mache ich.\n";

    const WHEN: When = When {
        weekday: 2,
        day: 26,
        month: 11,
        hour: 10,
        minute: 0,
        minutes: 34,
    };

    fn html() -> String {
        notes_html(
            NOTE,
            "Wochenplanung  Nordlicht",
            "de",
            Some(&WHEN),
            Some(TRANSCRIPT),
        )
        .unwrap()
    }

    #[test]
    fn the_mail_has_the_parts_of_the_design() {
        let h = html();
        assert!(h.contains("<html lang=\"de\""));
        assert!(h.contains(">Wochenplanung Nordlicht</h1>"));
        assert!(h.contains("Mi, 26. Nov. · 10:00 · 34 Min."));
        assert!(
            h.contains(">Mit Mira, Jonas</p>"),
            "people: no generic speaker, not the person themself"
        );
        assert!(
            h.contains(">Zusammenfassung</h2>")
                && h.contains(">Entscheidungen</h2>")
                && h.contains(">Aufgaben</h2>")
        );
        assert_eq!(h.matches("&#10003;").count(), 2, "a check per decision");
        assert!(
            h.contains(">M</td>") && h.contains(">J</td>"),
            "owners' initials"
        );
        assert!(
            h.contains("Pressemail &lt;entwerfen&gt; &amp; prüfen"),
            "text is escaped"
        );
        assert!(h.contains("Das Transkript hängt als Textdatei an."));
        assert!(h.contains("Keine solchen Mails mehr? Antworte mit „stopp“."));
        // The preview line in the inbox.
        assert!(h.contains(">3 Aufgaben, 2 Entscheidungen. Der Launch der neuen Website rückt auf den 8. Dezember.&#8199;"));
        // Nothing from the transcript beyond first names.
        assert!(!h.contains("Die Texte sind durch"));
        assert!(!h.contains("Den Lasttest mache ich"));
    }

    #[test]
    fn every_sokki_logo_and_name_links_to_sokki_org() {
        let h = html();
        // Mark in the header, logo under the card, "sokki.org" in the line.
        assert_eq!(h.matches("<a href=\"https://sokki.org\"").count(), 3);
        let hrefs: Vec<&str> = h
            .split("href=\"")
            .skip(1)
            .map(|s| s.split('"').next().unwrap())
            .collect();
        // The rest: the two copy buttons.
        assert!(
            hrefs
                .iter()
                .all(|u| *u == SOKKI_URL || u.starts_with("https://sokki.org/copy/#1.")),
            "{hrefs:?}"
        );
        assert_eq!(hrefs.len(), 5);
    }

    #[test]
    fn nothing_is_loaded_from_the_network() {
        let h = html().to_lowercase();
        for bad in [
            "<img",
            "src=",
            "url(",
            "@import",
            "<link",
            "<script",
            "<svg",
            "data:",
            "background-image",
        ] {
            assert!(!h.contains(bad), "{bad}");
        }
        // The only http(s) addresses: the sokki.org links and the XHTML namespace.
        for (i, _) in h.match_indices("http") {
            let rest = &h[i..];
            assert!(
                rest.starts_with("https://sokki.org\"")
                    || rest.starts_with("https://sokki.org/copy/#1.")
                    || rest.starts_with("http://www.w3.org/1999/xhtml\""),
                "{}",
                &rest[..40.min(rest.len())]
            );
        }
    }

    #[test]
    fn the_mail_stays_far_below_gmails_clip() {
        let long = |decisions: usize, tasks: usize| {
            let mut md = String::from("# Lang\n\n## Zusammenfassung\n\n");
            md.push_str(&"Ein längerer Absatz über das Meeting. ".repeat(40));
            md.push_str("\n\n## Entscheidungen\n\n");
            for i in 0..decisions {
                md.push_str(&format!("- Entscheidung Nummer {i} mit etwas Text dazu.\n"));
            }
            md.push_str("\n## Aufgaben\n\n");
            for i in 0..tasks {
                md.push_str(&format!(
                    "- [ ] **Person {i}**: Aufgabe Nummer {i} mit etwas Text dazu\n"
                ));
            }
            notes_html(&md, "Lang", "de", Some(&WHEN), Some(TRANSCRIPT))
        };
        // A long meeting: 20 decisions, 30 tasks.
        let h = long(20, 30).unwrap();
        assert!(h.len() < MAX_BYTES, "{} bytes", h.len());
        // Far beyond: no HTML (the text goes alone) rather than a clipped mail.
        assert_eq!(long(100, 200), None);
        // The usual meeting is small.
        assert!(html().len() < 25_000, "{} bytes", html().len());
    }

    #[test]
    fn without_the_sokki_line_there_is_no_logo_at_the_bottom() {
        let md = NOTE.replace(
            "Von KI zusammengefasst. Lokal, kostenlos, Open Source. Diktier-App und Meeting-Notetaker: sokki.org\n",
            "",
        );
        let h = notes_html(&md, "Wochenplanung Nordlicht", "de", Some(&WHEN), None).unwrap();
        assert_eq!(
            h.matches("<a href=\"https://sokki.org\"").count(),
            1,
            "only the mark in the header"
        );
        assert!(!h.contains(">Sokki</td>"));
        assert!(!h.contains("Das Transkript hängt"));
        assert!(h.contains("Antworte mit „stopp“"));
    }

    #[test]
    fn an_english_note_gets_english_words() {
        let md = "# Sync\n\n## Summary\n\nWe met. Then we left.\n\n## Action items\n\n- [ ] **Ana**: Send it\n\n\
## Transcript\n\n**[00:01] Ana:** hi\n";
        let h = notes_html(md, "Sync", "en", Some(&WHEN), None).unwrap();
        assert!(h.contains("<html lang=\"en\""));
        assert!(h.contains("Wed, Nov 26 · 10:00 · 34 min"));
        assert!(h.contains(">With Ana</p>"));
        assert!(h.contains(">1 task. We met.&#8199;"));
        assert!(h.contains("Reply “stop”"));
    }

    #[test]
    fn titles_stay_with_the_name_and_units_with_the_number() {
        let md =
            "# K\n\n## Zusammenfassung\n\nBudget 12.000 € und 30 % Rabatt.\n\n## Transkript\n\n\
**[00:01] Frau Sonnenschein:** Hallo.\n\n**[00:02] Ali Demir:** Hi.\n";
        let h = notes_html(md, "K", "de", None, None).unwrap();
        assert!(h.contains(">Mit Frau Sonnenschein, Ali</p>"));
        assert!(h.contains("12.000&nbsp;€ und 30&nbsp;% Rabatt"));
    }

    #[test]
    fn a_note_without_summary_has_no_html() {
        let md = "# Meeting\n\n_Keine Zusammenfassung erstellt._\n\n## Transkript\n\n**[00:01] A:** hi\n";
        assert_eq!(notes_html(md, "Meeting", "de", None, None), None);
    }

    fn hrefs(h: &str) -> Vec<String> {
        h.split("href=\"")
            .skip(1)
            .map(|s| s.split('"').next().unwrap().replace("&amp;", "&"))
            .filter(|u| u.contains("/copy/"))
            .collect()
    }

    #[test]
    fn buttons_copy_the_summary_and_the_transcript() {
        let h = html();
        assert!(h.contains(">Zusammenfassung kopieren</a>"));
        assert!(h.contains(">Transkript kopieren</a>"));
        let links = hrefs(&h);
        assert_eq!(links.len(), 2);
        let (kind, lang, text) = copy_link::read(&links[0]).unwrap();
        assert_eq!((kind, lang.as_str()), (CopyKind::Summary, "de"));
        assert!(text.starts_with("Wochenplanung Nordlicht\n\nZusammenfassung\n\nDer Launch"));
        assert!(text.contains("• Mira: Screenshots für die Startseite"));
        assert!(
            !text.contains("Die Texte sind durch"),
            "no transcript in the summary"
        );
        let (kind, _, text) = copy_link::read(&links[1]).unwrap();
        assert_eq!(kind, CopyKind::Transcript);
        assert_eq!(text, TRANSCRIPT);
        // The transcript itself is only behind the link, not in the mail.
        assert!(!h.contains("Die Texte sind durch"));
    }

    #[test]
    fn no_transcript_button_when_the_transcript_does_not_go_along() {
        let h = notes_html(NOTE, "Wochenplanung Nordlicht", "de", Some(&WHEN), None).unwrap();
        assert!(h.contains(">Zusammenfassung kopieren</a>"));
        assert!(!h.contains("Transkript kopieren"));
        let h = notes_html(
            NOTE.replace("## Zusammenfassung", "## Summary").as_str(),
            "W",
            "en",
            None,
            Some("x"),
        )
        .unwrap();
        assert!(h.contains(">Copy summary</a>") && h.contains(">Copy transcript</a>"));
    }

    #[test]
    fn a_transcript_too_long_for_the_mail_gets_no_button() {
        // Text that doesn't compress, ~100,000 characters: its link is too long
        // for the mail (MAX_LINK).
        let mut x: u64 = 3;
        let noise: String = (0..100_000)
            .map(|_| {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                char::from(b'a' + (x >> 59) as u8 % 26)
            })
            .collect();
        let h = notes_html(NOTE, "W", "de", Some(&WHEN), Some(&noise)).unwrap();
        assert!(h.contains(">Zusammenfassung kopieren</a>"));
        assert!(!h.contains("Transkript kopieren"));
        assert!(h.contains("Das Transkript hängt als Textdatei an."));
        assert!(h.len() < MAX_BYTES);
    }

    #[test]
    fn snapshot() {
        // The whole HTML, so any change to the mail shows in review. Update
        // with SOKKI_UPDATE_SNAPSHOTS=1.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/snapshots/notes_mail.html");
        let h = html();
        if std::env::var_os("SOKKI_UPDATE_SNAPSHOTS").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &h).unwrap();
        }
        let want =
            std::fs::read_to_string(&path).expect("snapshot; run with SOKKI_UPDATE_SNAPSHOTS=1");
        assert_eq!(
            h, want,
            "the HTML changed; check it and update the snapshot"
        );
    }
}
