//! `sokki settings`: Sokki's settings window on Omarchy, a terminal UI in
//! Omarchy's floating terminal, as Superwhisper's settings are there. Four
//! tabs: Settings, Vocabulary, History, Usage. Every change is saved to
//! `sokki.toml` at once and the service reloads it; the file stays the one
//! place settings live (`sokki config` and hand edits see the same).

use crate::config::Config;
use crate::history;
use anyhow::Result;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Bar, BarChart, BarGroup, Block, Cell, Clear, Paragraph, Row, Table, TableState, Wrap,
};
use ratatui::{DefaultTerminal, Frame};
use std::path::PathBuf;

/// The languages the dictation model knows best; "" lets it decide.
const LANGUAGES: &[(&str, &str)] = &[
    ("", "Automatic"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("es", "Español"),
    ("it", "Italiano"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("pt", "Português"),
];
const OUTPUTS: &[(&str, &str)] = &[
    ("paste", "Paste, like Super + V"),
    ("type", "Type letter by letter"),
    ("clipboard", "Copy only"),
];
const INDICATORS: &[(&str, &str)] = &[
    ("glow", "Glow along the bottom edge"),
    ("pill", "Small pill"),
    ("off", "Nothing"),
];

/// How a setting is changed.
#[derive(Clone, Copy)]
enum Kind {
    Toggle(fn(&Config) -> bool, fn(&mut Config, bool)),
    Choice(
        &'static [(&'static str, &'static str)],
        fn(&Config) -> String,
        fn(&mut Config, String),
    ),
    Text(fn(&Config) -> String, fn(&mut Config, String)),
    Number(fn(&Config) -> u32, fn(&mut Config, u32)),
}

#[derive(Clone, Copy)]
struct Item {
    group: &'static str,
    label: &'static str,
    help: &'static str,
    kind: Kind,
}

fn items() -> Vec<Item> {
    use Kind::*;
    vec![
        Item {
            group: "Dictation",
            label: "Language",
            help: "Automatic lets the speech model hear which language you speak.",
            kind: Choice(
                LANGUAGES,
                |c| c.dictation.language.clone(),
                |c, v| c.dictation.language = v,
            ),
        },
        Item {
            group: "Dictation",
            label: "Your text",
            help: "Paste is one step and works in terminals too (Ctrl + Shift + V there).",
            kind: Choice(
                OUTPUTS,
                |c| c.dictation.output.clone(),
                |c, v| c.dictation.output = v,
            ),
        },
        Item {
            group: "Dictation",
            label: "While you speak",
            help: "In your theme's accent colour.",
            kind: Choice(
                INDICATORS,
                |c| c.dictation.indicator.clone(),
                |c, v| c.dictation.indicator = v,
            ),
        },
        Item {
            group: "Dictation",
            label: "Esc cancels",
            help: "Only while you dictate; the window still gets the key.",
            kind: Toggle(
                |c| c.dictation.escape_cancels,
                |c, v| c.dictation.escape_cancels = v,
            ),
        },
        Item {
            group: "Dictation",
            label: "Keep a history",
            help: "Your dictations, only on this computer: History, Usage, search.",
            kind: Toggle(|c| c.dictation.history, |c, v| c.dictation.history = v),
        },
        Item {
            group: "Meetings",
            label: "Ask when a call starts",
            help: "When a call app starts using the microphone.",
            kind: Toggle(
                |c| c.meetings.detect_calls,
                |c, v| c.meetings.detect_calls = v,
            ),
        },
        Item {
            group: "Meetings",
            label: "Your name in notes",
            help: "How you appear in meeting notes.",
            kind: Text(
                |c| c.meetings.user_name.clone(),
                |c, v| c.meetings.user_name = v,
            ),
        },
        Item {
            group: "Meetings",
            label: "Notes folder",
            help: "~/ is your home folder.",
            kind: Text(
                |c| c.meetings.notes_dir.clone(),
                |c, v| c.meetings.notes_dir = v,
            ),
        },
        Item {
            group: "Meetings",
            label: "Tell speakers apart",
            help: "Sokki recognises voices you have named before.",
            kind: Toggle(|c| c.meetings.speakers, |c, v| c.meetings.speakers = v),
        },
        Item {
            group: "Meetings",
            label: "Summary, decisions, tasks",
            help: "Written by the local language model.",
            kind: Toggle(|c| c.meetings.summary, |c, v| c.meetings.summary = v),
        },
        Item {
            group: "Meetings",
            label: "Keep audio (days)",
            help: "0 deletes a meeting's audio once its note is written.",
            kind: Number(
                |c| c.meetings.keep_audio_days,
                |c, v| c.meetings.keep_audio_days = v,
            ),
        },
        Item {
            group: "Updates",
            label: "Look for updates daily",
            help: "One request to GitHub a day; a notification offers the new version.",
            kind: Toggle(|c| c.updates.check, |c, v| c.updates.check = v),
        },
    ]
}

fn value_text(item: &Item, cfg: &Config) -> String {
    match item.kind {
        Kind::Toggle(get, _) => if get(cfg) { "On" } else { "Off" }.into(),
        Kind::Choice(options, get, _) => {
            let v = get(cfg);
            options
                .iter()
                .find(|(key, _)| *key == v)
                .map(|(_, label)| (*label).to_string())
                .unwrap_or(v)
        }
        Kind::Text(get, _) => get(cfg),
        Kind::Number(get, _) => get(cfg).to_string(),
    }
}

/// The next option after the current one (an unknown value starts over).
fn next_choice(options: &[(&str, &str)], current: &str, step: isize) -> String {
    let n = options.len() as isize;
    let at = options
        .iter()
        .position(|(k, _)| *k == current)
        .map_or(-1, |i| i as isize);
    let next = if at < 0 { 0 } else { (at + step).rem_euclid(n) };
    options[next as usize].0.to_string()
}

/// "  2026-12-18 00:13" and a gap.
const WHEN_WIDTH: u16 = 19;

/// `text` cut to `width` characters, the last one an ellipsis when cut.
fn ellipsize(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Settings,
    Vocabulary,
    History,
    Usage,
}

const TABS: [Tab; 4] = [Tab::Settings, Tab::Vocabulary, Tab::History, Tab::Usage];

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Settings => "Settings",
            Tab::Vocabulary => "Vocabulary",
            Tab::History => "History",
            Tab::Usage => "Usage",
        }
    }
    fn index(self) -> usize {
        TABS.iter().position(|t| *t == self).unwrap_or(0)
    }
}

/// What a text field is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Editing {
    Setting(usize),
    Word(Option<usize>),
}

struct App {
    path: PathBuf,
    cfg: Config,
    /// The settings as last read or saved: a save writes only what changed
    /// since, so edits made to the file meanwhile stay.
    saved: Config,
    items: Vec<Item>,
    tab: Tab,
    sel: [usize; 4],
    editing: Option<(Editing, String)>,
    status: String,
    history: Vec<history::Entry>,
    usage: history::Usage,
    help: bool,
    confirm_clear: bool,
    quit: bool,
}

impl App {
    fn new(path: PathBuf, cfg: Config) -> App {
        let mut app = App {
            path,
            saved: cfg.clone(),
            cfg,
            items: items(),
            tab: Tab::Settings,
            sel: [0; 4],
            editing: None,
            status: String::new(),
            history: Vec::new(),
            usage: history::Usage::default(),
            help: false,
            confirm_clear: false,
            quit: false,
        };
        app.load_history();
        app
    }

    fn load_history(&mut self) {
        let path = history::path();
        self.history = history::list(&path, 500).unwrap_or_default();
        self.usage = history::usage(
            &history::all(&path).unwrap_or_default(),
            history::local_day_hour,
        );
    }

    /// Saves the file and asks the service to read it again.
    fn save(&mut self) {
        self.status = match self.cfg.save_changes(&self.path, &self.saved) {
            Err(e) => format!("Not saved: {e:#}"),
            Ok(()) => {
                self.saved = self.cfg.clone();
                match crate::client::request(&sokki_api::Request::Reload) {
                    Ok(_) => "Saved".into(),
                    Err(_) => "Saved; Sokki starts with it next time".into(),
                }
            }
        };
    }

    fn rows(&self) -> usize {
        match self.tab {
            Tab::Settings => self.items.len(),
            Tab::Vocabulary => self.cfg.meetings.glossary.len(),
            Tab::History => self.history.len(),
            Tab::Usage => 0,
        }
    }

    fn selected(&self) -> usize {
        self.sel[self.tab.index()].min(self.rows().saturating_sub(1))
    }

    fn move_by(&mut self, step: isize) {
        let rows = self.rows() as isize;
        if rows == 0 {
            return;
        }
        let i = self.tab.index();
        self.sel[i] = (self.sel[i] as isize + step).clamp(0, rows - 1) as usize;
    }

    fn switch_tab(&mut self, step: isize) {
        let i = (self.tab.index() as isize + step).rem_euclid(TABS.len() as isize);
        self.tab = TABS[i as usize];
        self.confirm_clear = false;
        if self.tab == Tab::History || self.tab == Tab::Usage {
            self.load_history();
        }
    }

    fn key(&mut self, k: KeyEvent) {
        if k.kind != KeyEventKind::Press {
            return;
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if self.editing.is_some() {
            self.edit_key(k);
            return;
        }
        if self.help {
            self.help_key(k);
            return;
        }
        if self.confirm_clear {
            self.confirm_clear = false;
            if matches!(k.code, KeyCode::Char('y') | KeyCode::Char('Y')) {
                self.status = match history::clear(&history::path()) {
                    Ok(n) => format!("Deleted {n} dictations"),
                    Err(e) => format!("Not deleted: {e:#}"),
                };
                self.load_history();
            } else {
                self.status = "Kept".into();
            }
            return;
        }
        match k.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('?') => self.help = true,
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => self.switch_tab(1),
            KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => self.switch_tab(-1),
            KeyCode::Char(c @ '1'..='4') => {
                self.tab = TABS[c as usize - '1' as usize];
                self.switch_tab(0);
            }
            KeyCode::Down | KeyCode::Char('j') => self.move_by(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_by(-1),
            _ => match self.tab {
                Tab::Settings => self.settings_key(k),
                Tab::Vocabulary => self.vocabulary_key(k),
                Tab::History => self.history_key(k),
                Tab::Usage => {}
            },
        }
    }

    fn settings_key(&mut self, k: KeyEvent) {
        let i = self.selected();
        let Some(item) = self.items.get(i).copied() else {
            return;
        };
        let step = if k.code == KeyCode::Backspace { -1 } else { 1 };
        if !matches!(
            k.code,
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Backspace
        ) {
            return;
        }
        match item.kind {
            Kind::Toggle(get, set) => {
                let v = !get(&self.cfg);
                set(&mut self.cfg, v);
                self.save();
            }
            Kind::Choice(options, get, set) => {
                let v = next_choice(options, &get(&self.cfg), step);
                set(&mut self.cfg, v);
                self.save();
            }
            Kind::Text(get, _) => self.editing = Some((Editing::Setting(i), get(&self.cfg))),
            Kind::Number(get, _) => {
                self.editing = Some((Editing::Setting(i), get(&self.cfg).to_string()))
            }
        }
    }

    fn vocabulary_key(&mut self, k: KeyEvent) {
        let i = self.selected();
        let words = &self.cfg.meetings.glossary;
        match k.code {
            KeyCode::Char('a') | KeyCode::Char('n') => {
                self.editing = Some((Editing::Word(None), String::new()))
            }
            KeyCode::Enter if !words.is_empty() => {
                self.editing = Some((Editing::Word(Some(i)), words[i].clone()))
            }
            KeyCode::Char('d') | KeyCode::Delete if !words.is_empty() => {
                let gone = self.cfg.meetings.glossary.remove(i);
                self.save();
                self.status = format!("Removed \u{201c}{gone}\u{201d}");
            }
            _ => {}
        }
    }

    fn history_key(&mut self, k: KeyEvent) {
        let i = self.selected();
        let Some(e) = self.history.get(i).cloned() else {
            return;
        };
        match k.code {
            KeyCode::Enter | KeyCode::Char('c') => {
                self.status = match crate::output::copy(&e.text) {
                    Ok(()) => "Copied: Super + V pastes it".into(),
                    Err(err) => format!("Not copied: {err:#}"),
                }
            }
            KeyCode::Char('d') | KeyCode::Delete => {
                self.status = match history::delete(&history::path(), e.id) {
                    Ok(_) => "Deleted".into(),
                    Err(err) => format!("Not deleted: {err:#}"),
                };
                self.load_history();
            }
            KeyCode::Char('D') => {
                self.confirm_clear = true;
                // The list shows at most 500; all of them go.
                self.status = format!("Delete all {} dictations? y / n", self.usage.dictations);
            }
            _ => {}
        }
    }

    fn edit_key(&mut self, k: KeyEvent) {
        let Some((what, mut buf)) = self.editing.take() else {
            return;
        };
        match k.code {
            KeyCode::Esc => return,
            KeyCode::Enter => {
                self.commit(what, buf.trim().to_string());
                return;
            }
            KeyCode::Backspace => {
                buf.pop();
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => buf.push(c),
            _ => {}
        }
        self.editing = Some((what, buf));
    }

    fn commit(&mut self, what: Editing, value: String) {
        match what {
            Editing::Setting(i) => match self.items[i].kind {
                Kind::Text(_, set) => {
                    set(&mut self.cfg, value);
                    self.save();
                }
                Kind::Number(_, set) => match value.parse::<u32>() {
                    Ok(n) => {
                        set(&mut self.cfg, n);
                        self.save();
                    }
                    Err(_) => self.status = "A whole number, please".into(),
                },
                _ => {}
            },
            Editing::Word(at) => {
                let words = &mut self.cfg.meetings.glossary;
                match (at, value.is_empty()) {
                    (None, true) => return,
                    (None, false) => {
                        words.push(value);
                        self.sel[Tab::Vocabulary.index()] = words.len() - 1;
                    }
                    (Some(i), true) => {
                        words.remove(i);
                    }
                    (Some(i), false) => words[i] = value,
                }
                self.save();
            }
        }
    }

    fn help_key(&mut self, k: KeyEvent) {
        self.help = false;
        let open = |url: &str| crate::output::open_url(url);
        match k.code {
            KeyCode::Char('i') => open("https://github.com/feynnon/sokki/issues/new"),
            KeyCode::Char('d') => {
                open("https://github.com/feynnon/sokki/blob/main/docs/omarchy.md")
            }
            KeyCode::Char('c') => open("https://github.com/feynnon/sokki/releases"),
            KeyCode::Char('u') => {
                crate::output::spawn_detached(
                    "omarchy-launch-floating-terminal-with-presentation",
                    &["sokki update"],
                );
                self.status = "Updating in a new window".into();
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ drawing

    fn draw(&self, f: &mut Frame) {
        let [top, body, hint, foot] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(4),
            Constraint::Length(2),
            Constraint::Length(1),
        ])
        .areas(f.area());

        let mut tabs = vec![Span::from(" Sokki ").bold(), Span::from("  ")];
        for (n, t) in TABS.iter().enumerate() {
            let label = format!(" {} {} ", n + 1, t.title());
            tabs.push(if *t == self.tab {
                Span::from(label).add_modifier(Modifier::REVERSED)
            } else {
                Span::from(label).dim()
            });
            tabs.push(Span::from(" "));
        }
        f.render_widget(Paragraph::new(Line::from(tabs)), top);

        match self.tab {
            Tab::Settings => self.draw_settings(f, body, hint),
            Tab::Vocabulary => self.draw_vocabulary(f, body, hint),
            Tab::History => self.draw_history(f, body, hint),
            Tab::Usage => self.draw_usage(f, body),
        }

        let keys = if self.editing.is_some() {
            "Enter save · Esc cancel"
        } else {
            match self.tab {
                Tab::Settings => "↑↓ move · Enter change · ←→ tabs · ? help · q close",
                Tab::Vocabulary => "a add · Enter edit · d remove · ←→ tabs · ? help · q close",
                Tab::History => "Enter copy · d delete · D delete all · ←→ tabs · ? help · q close",
                Tab::Usage => "←→ tabs · ? help · q close",
            }
        };
        let foot_line = Line::from(vec![
            Span::from(keys).dim(),
            Span::from("   "),
            Span::from(self.status.as_str()).bold(),
        ]);
        f.render_widget(Paragraph::new(foot_line), foot);

        if self.help {
            self.draw_help(f);
        }
    }

    fn editing_text(&self, what: Editing) -> Option<String> {
        match &self.editing {
            Some((w, buf)) if *w == what => Some(format!("{buf}▏")),
            _ => None,
        }
    }

    fn draw_settings(&self, f: &mut Frame, body: Rect, hint: Rect) {
        let sel = self.selected();
        let mut rows = Vec::new();
        let mut selected_row = 0;
        let mut group = "";
        for (i, item) in self.items.iter().enumerate() {
            if item.group != group {
                if !group.is_empty() {
                    rows.push(Row::new(vec![Cell::from("")]));
                }
                group = item.group;
                rows.push(Row::new(vec![Cell::from(group).bold()]));
            }
            if i == sel {
                selected_row = rows.len();
            }
            let value = self
                .editing_text(Editing::Setting(i))
                .unwrap_or_else(|| value_text(item, &self.cfg));
            rows.push(Row::new(vec![
                Cell::from(format!("  {}", item.label)),
                Cell::from(value),
            ]));
        }
        let table = Table::new(rows, [Constraint::Length(30), Constraint::Min(10)])
            .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED));
        let mut state = TableState::default().with_selected(Some(selected_row));
        f.render_stateful_widget(table, body, &mut state);
        if let Some(item) = self.items.get(sel) {
            f.render_widget(
                Paragraph::new(item.help).dim().wrap(Wrap { trim: true }),
                hint,
            );
        }
    }

    fn draw_vocabulary(&self, f: &mut Frame, body: Rect, hint: Rect) {
        let words = &self.cfg.meetings.glossary;
        let mut rows: Vec<Row> = words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let text = self
                    .editing_text(Editing::Word(Some(i)))
                    .unwrap_or_else(|| w.clone());
                Row::new(vec![Cell::from(format!("  {text}"))])
            })
            .collect();
        if let Some(text) = self.editing_text(Editing::Word(None)) {
            rows.push(Row::new(vec![Cell::from(format!("  {text}"))]));
        }
        if rows.is_empty() {
            rows.push(Row::new(vec![
                Cell::from("  No words yet: a adds one").dim()
            ]));
        }
        let table = Table::new(rows, [Constraint::Min(10)])
            .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED));
        let sel = if self.editing == Some((Editing::Word(None), String::new()))
            || matches!(self.editing, Some((Editing::Word(None), _)))
        {
            words.len()
        } else {
            self.selected()
        };
        let mut state = TableState::default()
            .with_selected((!words.is_empty() || self.editing.is_some()).then_some(sel));
        f.render_widget(
            Paragraph::new(
                "Names and terms meeting summaries spell right (dictation learns them later).",
            )
            .dim(),
            hint,
        );
        f.render_stateful_widget(table, body, &mut state);
    }

    fn draw_history(&self, f: &mut Frame, body: Rect, hint: Rect) {
        if self.history.is_empty() {
            let text = if self.cfg.dictation.history {
                "  No dictations yet. Alt + Space, or hold Right Alt, and speak."
            } else {
                "  Sokki keeps no history: turn on \u{201c}Keep a history\u{201d} under Settings."
            };
            f.render_widget(Paragraph::new(text).dim(), body);
            return;
        }
        // The text column: what is left after the date; cut with an ellipsis.
        let text_width = (body.width as usize).saturating_sub(WHEN_WIDTH as usize + 1);
        let rows: Vec<Row> = self
            .history
            .iter()
            .map(|e| {
                let when = history::when_text(e.at_ms);
                Row::new(vec![
                    Cell::from(format!("  {when}")).dim(),
                    Cell::from(ellipsize(&e.text.replace('\n', " "), text_width)),
                ])
            })
            .collect();
        let table = Table::new(rows, [Constraint::Length(WHEN_WIDTH), Constraint::Min(10)])
            .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED));
        let mut state = TableState::default().with_selected(Some(self.selected()));
        f.render_stateful_widget(table, body, &mut state);
        if let Some(e) = self.history.get(self.selected()) {
            let line = format!(
                "d:{} · {} words · text {:.1} s after you stopped",
                e.id,
                e.words(),
                e.ms_to_text as f64 / 1000.0
            );
            f.render_widget(Paragraph::new(line).dim(), hint);
        }
    }

    fn draw_usage(&self, f: &mut Frame, body: Rect) {
        let u = &self.usage;
        let [numbers, chart] =
            Layout::vertical([Constraint::Length(7), Constraint::Min(3)]).areas(body);
        let mut lines = vec![
            Line::from(vec![
                Span::from("  Time saved     ").dim(),
                Span::from(history::duration_text(u.saved_ms)).bold(),
            ]),
            Line::from(vec![
                Span::from("  Words          ").dim(),
                Span::from(u.words.to_string()),
            ]),
            Line::from(vec![
                Span::from("  Dictations     ").dim(),
                Span::from(u.dictations.to_string()),
            ]),
            Line::from(vec![
                Span::from("  You speak at   ").dim(),
                Span::from(format!("{} words a minute", u.speaking_wpm)),
            ]),
        ];
        if let Some(h) = u.busiest_hour {
            lines.push(Line::from(vec![
                Span::from("  Busiest hour   ").dim(),
                Span::from(format!("{h:02}:00")),
            ]));
        }
        lines.push(
            Line::from(format!(
                "  Time saved: typing the same words at {} words a minute, minus speaking.",
                history::TYPING_WPM
            ))
            .dim(),
        );
        f.render_widget(Paragraph::new(lines), numbers);

        let days: Vec<(String, u64)> = u
            .days
            .iter()
            .rev()
            .take(14)
            .map(|(d, w)| (d.get(8..10).unwrap_or(d).to_string(), *w))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if days.is_empty() {
            return;
        }
        let bars: Vec<Bar> = days
            .iter()
            .map(|(d, w)| Bar::default().value(*w).label(Line::from(d.clone())))
            .collect();
        let chart_widget = BarChart::default()
            .block(Block::new().title(" Words a day ").dim())
            .data(BarGroup::default().bars(&bars))
            .bar_width(3)
            .bar_gap(1);
        f.render_widget(chart_widget, chart);
    }

    fn draw_help(&self, f: &mut Frame) {
        let area = f.area();
        let w = 46.min(area.width);
        let h = 10.min(area.height);
        let rect = Rect::new(
            area.x + (area.width - w) / 2,
            area.y + (area.height - h) / 2,
            w,
            h,
        );
        let lines = vec![
            Line::from(format!(" Sokki {}", env!("SOKKI_VERSION"))).bold(),
            Line::from(""),
            Line::from(" i  Report an issue"),
            Line::from(" d  Docs"),
            Line::from(" c  What's new"),
            Line::from(" u  Update now"),
            Line::from(""),
            Line::from(" Any other key closes this").dim(),
        ];
        f.render_widget(Clear, rect);
        f.render_widget(Paragraph::new(lines).block(Block::bordered()), rect);
    }
}

/// Runs the window until q or Esc.
pub fn run() -> Result<()> {
    let path = crate::paths::config_file();
    let cfg = Config::load(&path)?;
    let mut app = App::new(path, cfg);
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    while !app.quit {
        terminal.draw(|f| app.draw(f))?;
        if let Event::Key(k) = event::read()? {
            app.key(k);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn press(app: &mut App, code: KeyCode) {
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn temp_app(name: &str) -> (App, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("sokki-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sokki.toml");
        let cfg = Config::load(&path).unwrap();
        (App::new(path, cfg), dir)
    }

    fn screen(app: &App) -> String {
        let mut t = Terminal::new(TestBackend::new(90, 24)).unwrap();
        t.draw(|f| app.draw(f)).unwrap();
        let buf = t.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn long_rows_end_in_an_ellipsis_and_durations_read_alike() {
        assert_eq!(ellipsize("short", 10), "short");
        assert_eq!(ellipsize("slides on Friday", 12), "slides on F…");
        assert_eq!(history::duration_text(19_000), "19 s");
        assert_eq!(history::duration_text(95_000), "2 min");
        assert_eq!(history::duration_text(3_900_000), "1 h 5 min");
        // Rounded before the unit is picked.
        assert_eq!(history::duration_text(59_600), "1 min");
        assert_eq!(history::duration_text(3_580_000), "1 h 0 min");
    }

    #[test]
    fn choices_cycle_both_ways_and_unknown_values_start_over() {
        assert_eq!(next_choice(INDICATORS, "glow", 1), "pill");
        assert_eq!(next_choice(INDICATORS, "off", 1), "glow");
        assert_eq!(next_choice(INDICATORS, "glow", -1), "off");
        assert_eq!(next_choice(INDICATORS, "sparkle", 1), "glow");
    }

    #[test]
    fn a_change_is_saved_to_the_file_at_once() {
        let (mut app, dir) = temp_app("save");
        // Down to "While you speak", Enter: glow → pill.
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        assert_eq!(Config::load(&app.path).unwrap().dictation.indicator, "pill");
        assert!(app.status.starts_with("Saved"));
        // "Esc cancels" off.
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        assert!(!Config::load(&app.path).unwrap().dictation.escape_cancels);
        // A number field takes digits only.
        let keep = app
            .items
            .iter()
            .position(|i| i.label == "Keep audio (days)")
            .unwrap();
        app.sel[0] = keep;
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, "A whole number, please");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Char('7'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(Config::load(&app.path).unwrap().meetings.keep_audio_days, 7);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn vocabulary_adds_edits_and_removes_words() {
        let (mut app, dir) = temp_app("vocab");
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(app.tab, Tab::Vocabulary);
        let before = app.cfg.meetings.glossary.len();
        press(&mut app, KeyCode::Char('a'));
        for c in "Kubernetes".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        assert!(screen(&app).contains("Kubernetes▏"));
        press(&mut app, KeyCode::Enter);
        let saved = Config::load(&app.path).unwrap().meetings.glossary;
        assert_eq!(saved.len(), before + 1);
        assert_eq!(saved.last().unwrap(), "Kubernetes");
        press(&mut app, KeyCode::Char('d'));
        assert_eq!(
            Config::load(&app.path).unwrap().meetings.glossary.len(),
            before
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_tab_draws() {
        let (mut app, dir) = temp_app("draw");
        let s = screen(&app);
        assert!(s.contains("1 Settings") && s.contains("4 Usage"), "{s}");
        assert!(
            s.contains("While you speak") && s.contains("Glow along the bottom edge"),
            "{s}"
        );
        for _ in 0..3 {
            press(&mut app, KeyCode::Right);
            screen(&app);
        }
        assert_eq!(app.tab, Tab::Usage);
        assert!(screen(&app).contains("Time saved"));
        press(&mut app, KeyCode::Char('?'));
        assert!(screen(&app).contains("Report an issue"));
        press(&mut app, KeyCode::Char('x'));
        assert!(!app.help);
        press(&mut app, KeyCode::Char('q'));
        assert!(app.quit);
        let _ = std::fs::remove_dir_all(dir);
    }
}
