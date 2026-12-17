//! meeting-chat: post one line into the chat of the meeting the person is
//! in, from their own account, and watch that chat for a "stop".
//!
//! No bot and no API: the meeting app's own chat field, driven through
//! macOS Accessibility (the permission Sokki already has for pasting).
//! Wispr Flow posts its recording notice the same way.
//!
//! # How a post works
//!
//! 1. Find the app's process and its meeting window (for a browser: the
//!    window whose active tab is Google Meet).
//! 2. Find the chat's text field; if the chat panel is closed, open it with
//!    its own button (or the app's chat shortcut) and look again.
//! 3. Bring the app to the front for a moment, put the text into the field
//!    (set as its value, else typed key by key), press Return, then give the
//!    front back to the app that had it.
//! 4. Check that the field emptied, and find the sent line in the chat. The
//!    chat region found that way is what [`Posted::stop_requested`] watches.
//!
//! Key presses go to the meeting app's process only (`CGEventPostToPid`), so
//! no keystroke can land in another app if the person switches meanwhile.
//! A field that already holds a draft is never touched.
//!
//! # Platforms
//!
//! macOS only. Elsewhere [`post`] returns [`PostError::Unsupported`].

/// The Accessibility wrapper, shared with `sokki-journal`.
#[cfg(target_os = "macos")]
pub mod ax;
#[cfg(target_os = "macos")]
mod keys;
#[cfg(target_os = "macos")]
mod mac;

use std::fmt;

/// Where the meeting runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The Zoom app.
    Zoom,
    /// The Microsoft Teams app (new and classic).
    Teams,
    /// Google Meet in a Chromium browser; the bundle ids of that browser.
    Meet { browser: &'static str, bundle_ids: &'static [&'static str] },
}

impl Target {
    /// The target for a `meeting-detect` app id ("zoom", "chrome", …), if
    /// Sokki can post into that app's meeting chat.
    pub fn for_app(app_id: &str) -> Option<Target> {
        Some(match app_id {
            "zoom" => Target::Zoom,
            "teams" => Target::Teams,
            "chrome" => Target::Meet {
                browser: "Google Chrome",
                bundle_ids: &[
                    "com.google.Chrome",
                    "com.google.Chrome.beta",
                    "com.google.Chrome.dev",
                    "com.google.Chrome.canary",
                ],
            },
            "arc" => Target::Meet { browser: "Arc", bundle_ids: &["company.thebrowser.Browser"] },
            "edge" => Target::Meet {
                browser: "Microsoft Edge",
                bundle_ids: &[
                    "com.microsoft.edgemac",
                    "com.microsoft.edgemac.Beta",
                    "com.microsoft.edgemac.Dev",
                    "com.microsoft.edgemac.Canary",
                ],
            },
            "brave" => Target::Meet { browser: "Brave", bundle_ids: &["com.brave.Browser"] },
            _ => return None,
        })
    }

    /// The name people know the meeting by: "Zoom", "Teams", "Google Meet".
    pub fn name(&self) -> &'static str {
        match self {
            Target::Zoom => "Zoom",
            Target::Teams => "Teams",
            Target::Meet { .. } => "Google Meet",
        }
    }

    pub(crate) fn bundle_ids(&self) -> &'static [&'static str] {
        match self {
            Target::Zoom => &["us.zoom.xos"],
            Target::Teams => &["com.microsoft.teams2", "com.microsoft.teams"],
            Target::Meet { bundle_ids, .. } => bundle_ids,
        }
    }
}

/// Why a post did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostError {
    /// Not on macOS.
    Unsupported,
    /// This process has no Accessibility permission.
    NotTrusted,
    /// The app isn't running.
    NotRunning,
    /// No meeting window (for a browser: no window shows Meet in front).
    NoMeeting,
    /// The meeting has no chat field Sokki can find, even after trying to
    /// open the chat (chat switched off by the host, waiting room, an app
    /// version that looks different).
    NoChatField,
    /// The person has an unsent draft in the chat field; Sokki leaves it.
    DraftInField,
    /// The typed text never showed in the field (the meeting app lost the
    /// front while Sokki typed); nothing was sent.
    NotTyped,
    /// The text went into the field but pressing Return did not send it.
    NotSent,
}

impl PostError {
    /// Worth trying again in a few seconds: the meeting may not be on
    /// screen yet, or the person may still be joining or typing.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            PostError::NoMeeting | PostError::NoChatField | PostError::DraftInField | PostError::NotTyped
        )
    }
}

impl fmt::Display for PostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PostError::Unsupported => "posting into a meeting chat is macOS only",
            PostError::NotTrusted => "no Accessibility permission",
            PostError::NotRunning => "the meeting app is not running",
            PostError::NoMeeting => "no meeting window in front",
            PostError::NoChatField => "no chat field found",
            PostError::DraftInField => "the chat field holds an unsent draft",
            PostError::NotTyped => "the text did not arrive in the chat field",
            PostError::NotSent => "the message was not sent",
        })
    }
}

impl std::error::Error for PostError {}

/// A line Sokki posted, and the chat it went into.
pub struct Posted {
    pub target: Target,
    #[cfg(target_os = "macos")]
    inner: mac::Chat,
}

impl Posted {
    /// Whether someone has written "stop" (or "stopp") into the chat since
    /// the post, as a message of its own. `None` when the chat can't be
    /// read any more (panel closed, meeting over).
    pub fn stop_requested(&mut self) -> Option<bool> {
        #[cfg(target_os = "macos")]
        {
            self.inner.stop_requested()
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }

    /// Posts a second line into the same chat (the "stopped" reply).
    pub fn reply(&mut self, text: &str) -> Result<(), PostError> {
        #[cfg(target_os = "macos")]
        {
            self.inner.reply(text)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = text;
            Err(PostError::Unsupported)
        }
    }
}

/// Posts `text` into the chat of the meeting running in `target`.
pub fn post(target: Target, text: &str) -> Result<Posted, PostError> {
    #[cfg(target_os = "macos")]
    {
        mac::post(target, text).map(|inner| Posted { target, inner })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (target, text);
        Err(PostError::Unsupported)
    }
}

/// Prints the accessibility tree of the app's windows (for the `chat`
/// example, to see how an app version names its chat).
pub fn dump(target: Target, max: usize) -> Result<String, PostError> {
    #[cfg(target_os = "macos")]
    {
        mac::dump(target, max)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (target, max);
        Err(PostError::Unsupported)
    }
}

/// Who is speaking in a call, as the call app shows it: Meet's captions
/// (each line starts with the speaker's name) and Zoom's "active speaker"
/// on a video tile. Poll it a few times a second while recording.
#[cfg(target_os = "macos")]
pub use mac::SpeakerWatch;

/// Off macOS the call app's speaker can't be read yet:
/// [`SpeakerWatch::new`] answers [`PostError::Unsupported`].
#[cfg(not(target_os = "macos"))]
pub struct SpeakerWatch;

#[cfg(not(target_os = "macos"))]
impl SpeakerWatch {
    pub fn new(_target: Target) -> Result<Self, PostError> {
        Err(PostError::Unsupported)
    }

    pub fn poll(&mut self) -> Vec<String> {
        Vec::new()
    }

    pub fn roster(&mut self) -> Option<Vec<String>> {
        None
    }

    pub fn meet_code(&self) -> Option<String> {
        None
    }
}

/// The meeting code in a Meet link or address bar text
/// ("meet.google.com/abc-defg-hij?authuser=1" → "abc-defg-hij").
pub fn meet_code(text: &str) -> Option<String> {
    let at = text.find("meet.google.com/")? + "meet.google.com/".len();
    let code: String = text[at..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect::<String>()
        .to_lowercase();
    let parts: Vec<&str> = code.split('-').collect();
    (parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase())))
    .then_some(code)
}

/// Which of a call window's web pages (their addresses, `None` when
/// unreadable) are Meet's: those whose host is meet.google.com; when none
/// is, the one page whose address can't be read (an older browser, an
/// installed Meet app); never a page of another site, so a second page
/// beside the call (split view) adds no names to the roster.
pub fn meet_page_indices(urls: &[Option<&str>]) -> Vec<usize> {
    let meet: Vec<usize> = urls
        .iter()
        .enumerate()
        .filter(|(_, u)| {
            u.and_then(url_host)
                .is_some_and(|h| h.trim_end_matches('.').eq_ignore_ascii_case("meet.google.com"))
        })
        .map(|(i, _)| i)
        .collect();
    if !meet.is_empty() {
        return meet;
    }
    let unread: Vec<usize> = urls
        .iter()
        .enumerate()
        .filter(|(_, u)| u.is_none())
        .map(|(i, _)| i)
        .collect();
    if unread.len() == 1 {
        unread
    } else {
        Vec::new()
    }
}

/// The host of an address ("https://meet.google.com/abc?x" →
/// "meet.google.com"), lower case kept as given; `None` without a scheme.
fn url_host(url: &str) -> Option<&str> {
    let rest = &url[url.find("://")? + 3..];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    // No user info, no port.
    let host = host.rsplit('@').next().unwrap_or(host);
    Some(host.split(':').next().unwrap_or(host))
}

/// Names Meet and Zoom show for the person using the computer.
pub const SELF_NAMES: &[&str] = &["Ich", "You", "Du", "Me", "Sie", "Vous", "Tú", "Tu", "Io"];

/// The person a Zoom video tile marks as speaking, from the tile's
/// accessibility text ("Lena Vogt, Computer audio unmuted, Active speaker").
pub fn zoom_active_speaker(tile: &str) -> Option<String> {
    let mut parts = tile.split(',').map(str::trim);
    let name = parts.next()?.to_string();
    let speaking = parts.any(|p| {
        let p = p.to_lowercase();
        p == "active speaker"
            || p == "aktiver sprecher"
            || p == "aktive sprecherin"
            || p == "aktiver redner"
    });
    (speaking && !name.is_empty()).then_some(name)
}

/// The person on a Zoom video tile, from the tile's accessibility text
/// ("Lena Vogt, Computer audio unmuted"): the part before the first comma.
/// A text without a comma is no tile's.
pub fn zoom_tile_name(tile: &str) -> Option<String> {
    let (name, rest) = tile.split_once(',')?;
    (!rest.trim().is_empty())
        .then(|| name.trim().to_string())
        .filter(|n| !n.is_empty())
}

/// A name as the call window shows it, cleaned for the roster: a trailing
/// note in brackets goes ("Lena Vogt (Präsentation)", "(Ich)"); the user's
/// own label ("Ich", "You"), texts with digits (a clock, a count) and
/// overlong texts are no names.
pub fn roster_name(text: &str) -> Option<String> {
    let mut n = text.trim().to_string();
    while n.ends_with(')') {
        match n.rfind('(') {
            Some(i) => n = n[..i].trim_end().to_string(),
            None => break,
        }
    }
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    // A name, not a banner ("Waiting for others to join", "You're
    // presenting!"): few words, no sentence marks.
    if n.is_empty()
        || n.chars().count() > 60
        || n.split(' ').count() > 5
        || meet_code(&format!("meet.google.com/{n}")).as_deref() == Some(n.as_str())
        || n.chars().any(|c| c.is_ascii_digit() || "!?:…".contains(c))
        || SELF_NAMES.iter().any(|s| s.eq_ignore_ascii_case(&n))
    {
        return None;
    }
    Some(n)
}

/// Follows Meet's caption lines between polls: a name whose latest line
/// grew since the last poll is speaking now.
#[derive(Debug, Default)]
pub struct CaptionTracker {
    last: std::collections::HashMap<String, String>,
}

impl CaptionTracker {
    /// `blocks`: the caption region's lines, oldest first, as (name, text).
    /// Returns the names speaking now.
    pub fn update(&mut self, blocks: &[(String, String)]) -> Vec<String> {
        let mut latest: Vec<(&str, &str)> = Vec::new();
        for (name, text) in blocks {
            match latest.iter_mut().find(|(n, _)| *n == name.as_str()) {
                Some(l) => l.1 = text.as_str(),
                None => latest.push((name.as_str(), text.as_str())),
            }
        }
        let mut speaking = Vec::new();
        for (name, text) in latest {
            if text.trim().is_empty() {
                continue;
            }
            if self.last.get(name).map(String::as_str) != Some(text) {
                speaking.push(name.to_string());
                self.last.insert(name.to_string(), text.to_string());
            }
        }
        speaking
    }
}

/// Words in a chat field's name or placeholder. Meet with a Workspace
/// account ("continuous meeting chat", a Google Chat conversation) names
/// its field after the history switch, "Verlauf ist aktiviert" / "History
/// is on" (seen in Robin's log, 17 Dec 2026), not "Nachricht senden".
pub const FIELD_WORDS: &[&str] = &[
    "message", "nachricht", "chat", "type", "eingeben", "schreib", "mensaje", "envoyer",
    "messaggio", "bericht", "verlauf ist", "history is",
];

/// Which of a window's text inputs is the chat field, from each input's
/// accessibility role and lower-case label; `None` when none is.
///
/// A combo box is a picker (Meet's captions language, "Deutsch"): it doesn't
/// make a lone field ambiguous and is never taken unnamed. A named field
/// first, else the only field that isn't a combo box if it is a text area,
/// else a combo box named like a chat field. Before
/// 17 Dec 2026 a lone combo box was taken, and Sokki tried to type into
/// Meet's captions language.
pub fn pick_chat_field(inputs: &[(&str, &str)]) -> Option<usize> {
    let named = |i: &usize| FIELD_WORDS.iter().any(|w| inputs[*i].1.contains(w));
    let fields: Vec<usize> =
        (0..inputs.len()).filter(|&i| inputs[i].0 != "AXComboBox").collect();
    fields
        .iter()
        .copied()
        .find(named)
        // Unnamed: the window's only input (as before 17 Dec 2026, for
        // Zoom and Teams in languages the words miss), or the only text
        // area beside pickers; never a one-line field beside them.
        .or_else(|| {
            (fields.len() == 1 && (inputs.len() == 1 || inputs[fields[0]].0 == "AXTextArea"))
                .then(|| fields[0])
        })
        // A composer that calls itself a combo box (mentions, autocomplete)
        // only by its name, and only when nothing else will do.
        .or_else(|| (0..inputs.len()).find(|i| inputs[*i].0 == "AXComboBox" && named(i)))
}

/// A chat message that asks to stop: "stop" or "stopp", any case, alone,
/// with or without quotes and punctuation ("Stopp!", "'stop'", "stop 🙏").
pub fn is_stop(message: &str) -> bool {
    let word: String = message
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    matches!(word.as_str(), "stop" | "stopp")
}

/// Text normalised for comparing what was typed with what the chat shows:
/// whitespace collapsed, typographic quotes made plain.
pub fn normalize(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}'], "'")
        .replace(['\u{201C}', '\u{201D}', '\u{201E}', '\u{201F}'], "\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_words() {
        for yes in ["stop", "Stop", "STOPP", " stopp! ", "'stop'", "„Stopp“", "stop 🙏", "stop."] {
            assert!(is_stop(yes), "{yes:?}");
        }
        for no in [
            "",
            "stop the recording please",
            "Stop Video",
            "Not okay? Type 'stop'. sokki.org",
            "unstoppable",
            "top",
        ] {
            assert!(!is_stop(no), "{no:?}");
        }
    }

    #[test]
    fn targets() {
        assert_eq!(Target::for_app("zoom"), Some(Target::Zoom));
        assert_eq!(Target::for_app("teams").map(|t| t.name()), Some("Teams"));
        assert_eq!(Target::for_app("brave").map(|t| t.name()), Some("Google Meet"));
        assert_eq!(Target::for_app("slack"), None);
        assert_eq!(Target::for_app("safari"), None);
    }

    #[test]
    fn zoom_tiles() {
        assert_eq!(
            zoom_active_speaker("Lena Vogt, Computer audio unmuted, Active speaker").as_deref(),
            Some("Lena Vogt")
        );
        assert_eq!(
            zoom_active_speaker("Lena Berg, Computer audio unmuted"),
            None
        );
        assert_eq!(
            zoom_active_speaker("Jonas, Aktiver Sprecher").as_deref(),
            Some("Jonas")
        );
    }

    #[test]
    fn meet_codes_from_links() {
        assert_eq!(
            meet_code("https://meet.google.com/abc-defg-hij").as_deref(),
            Some("abc-defg-hij")
        );
        assert_eq!(
            meet_code("meet.google.com/xio-itfc-zkg?pli=1").as_deref(),
            Some("xio-itfc-zkg")
        );
        assert_eq!(meet_code("https://meet.google.com/new"), None);
        assert_eq!(meet_code("https://meet.google.com/"), None);
        assert_eq!(meet_code("zoom.us/j/123"), None);
    }

    #[test]
    fn only_meet_pages_give_names() {
        // Split view: the call and a prep page side by side.
        assert_eq!(
            meet_page_indices(&[
                Some("https://docs.example.org/prep"),
                Some("https://meet.google.com/abc-defg-hij?authuser=1"),
            ]),
            vec![1]
        );
        // A window without the call's page: no names at all.
        assert!(meet_page_indices(&[Some("https://claude.ai/artifact/x")]).is_empty());
        // A look-alike host, or a Meet link inside another address: not Meet.
        assert!(meet_page_indices(&[Some("https://meet.google.com.example.org/")]).is_empty());
        assert!(meet_page_indices(&[Some(
            "https://example.org/r?u=https://meet.google.com/abc-defg-hij"
        )])
        .is_empty());
        // Any case, a trailing dot, the host alone, a query straight after it.
        assert_eq!(meet_page_indices(&[Some("https://Meet.Google.com./x")]), vec![0]);
        assert_eq!(meet_page_indices(&[Some("https://meet.google.com")]), vec![0]);
        assert_eq!(meet_page_indices(&[Some("https://meet.google.com?authuser=1")]), vec![0]);
        // No address readable: the one page, as before; two: neither.
        assert_eq!(meet_page_indices(&[None]), vec![0]);
        assert!(meet_page_indices(&[None, None]).is_empty());
        assert_eq!(
            meet_page_indices(&[None, Some("https://meet.google.com/abc-defg-hij")]),
            vec![1]
        );
        // The call's page unreadable beside a readable other page: the call's.
        assert_eq!(
            meet_page_indices(&[None, Some("https://docs.example.org/prep")]),
            vec![0]
        );
    }

    #[test]
    fn roster_names() {
        assert_eq!(roster_name(" Lena  Vogt ").as_deref(), Some("Lena Vogt"));
        assert_eq!(
            roster_name("Lena Vogt (Präsentation)").as_deref(),
            Some("Lena Vogt")
        );
        assert_eq!(roster_name("(Ich)"), None);
        assert_eq!(roster_name("Ich"), None);
        assert_eq!(roster_name("22:38"), None);
        assert_eq!(roster_name(&"x".repeat(80)), None);
        assert_eq!(roster_name("Waiting for others to join the call"), None);
        assert_eq!(roster_name("You're presenting!"), None);
        assert_eq!(roster_name("abc-defg-hij"), None);
        assert_eq!(
            roster_name("Anna-Lena Vogt").as_deref(),
            Some("Anna-Lena Vogt")
        );
        assert_eq!(
            zoom_tile_name("Lena Vogt, Computer audio unmuted").as_deref(),
            Some("Lena Vogt")
        );
        assert_eq!(zoom_tile_name("Toolbar"), None);
    }

    #[test]
    fn captions_that_grow_are_speaking() {
        let mut t = CaptionTracker::default();
        let b = |v: &[(&str, &str)]| {
            v.iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(t.update(&b(&[("Lena", "Hallo")])), ["Lena"]);
        assert!(
            t.update(&b(&[("Lena", "Hallo")])).is_empty(),
            "no change, nobody"
        );
        assert_eq!(t.update(&b(&[("Lena", "Hallo"), ("Ich", "Hi")])), ["Ich"]);
        assert_eq!(
            t.update(&b(&[("Lena", "Hallo zusammen"), ("Ich", "Hi")])),
            ["Lena"]
        );
    }

    /// Robin's Meet call, 17 Dec 2026: the captions language box and the
    /// Workspace chat field named after its history switch.
    #[test]
    fn chat_field_choice() {
        let robin = [
            ("AXComboBox", "in der videokonferenz gesprochene sprache | in der videokonferenz gesprochene sprache"),
            ("AXTextArea", "verlauf ist aktiviert | verlauf ist aktiviert"),
        ];
        assert_eq!(pick_chat_field(&robin), Some(1));
        let english = [
            ("AXComboBox", "spoken language"),
            ("AXTextArea", "history is on"),
        ];
        assert_eq!(pick_chat_field(&english), Some(1));
        // A personal account's Meet.
        assert_eq!(
            pick_chat_field(&[("AXTextArea", "nachricht senden | nachricht senden")]),
            Some(0)
        );
        // Only the captions box is left (the chat closed): no field.
        assert_eq!(pick_chat_field(&[robin[0]]), None);
        // An unnamed field beside the captions box is the chat.
        assert_eq!(pick_chat_field(&[robin[0], ("AXTextArea", "")]), Some(1));
        // A real field beats a combo box named like a chat.
        assert_eq!(pick_chat_field(&[("AXComboBox", "chat language"), ("AXTextArea", "")]), Some(1));
        // A composer that is a combo box, by its name only.
        assert_eq!(pick_chat_field(&[("AXComboBox", "type a message")]), Some(0));
        // The window's only input, whatever it is called.
        assert_eq!(pick_chat_field(&[("AXTextField", "メッセージ")]), Some(0));
        // An unnamed one-line field beside a picker is no chat box.
        assert_eq!(pick_chat_field(&[robin[0], ("AXTextField", "")]), None);
        // Two unnamed fields: neither.
        assert_eq!(
            pick_chat_field(&[("AXTextArea", ""), ("AXTextField", "")]),
            None
        );
        // Zoom and Teams.
        assert_eq!(
            pick_chat_field(&[("AXTextArea", "type message here…")]),
            Some(0)
        );
        assert_eq!(
            pick_chat_field(&[("AXTextField", "nachricht eingeben")]),
            Some(0)
        );
    }

    #[test]
    fn normalizing() {
        assert_eq!(normalize("Type  ‘stop’.\n x"), "Type 'stop'. x");
    }
}
