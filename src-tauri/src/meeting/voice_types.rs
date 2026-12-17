//! What the Sprecher page and a meeting's name proposals send to the app
//! (`voices.rs`, macOS only); here so every platform has the same bindings.

/// Something a voice said, to recognise it by.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct VoiceLine {
    pub meeting_id: String,
    pub meeting_title: String,
    pub started_at: String,
    pub speaker: String,
    pub start_s: f64,
    pub text: String,
    /// The meeting's audio is still there, so the line can be played.
    pub audio: bool,
}

/// A name proposed for a voice, with why.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct VoiceSuggestion {
    pub name: String,
    pub email: Option<String>,
    /// Meetings of this voice the person was invited to.
    pub invited: u32,
    /// Meetings of this voice with a known guest list.
    pub of: u32,
}

/// One voice on the Sprecher page.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct VoiceInfo {
    pub id: String,
    pub name: Option<String>,
    pub is_user: bool,
    pub meetings: u32,
    /// Meetings where the voice is still "Speaker N".
    pub unnamed: u32,
    pub last: String,
    pub members: Vec<VoiceMember>,
    pub emails: Vec<String>,
    /// Sokki keeps this voice (the person agreed) and recognises it.
    pub remembered: bool,
    /// When true, Sokki never sends meeting summaries by mail to this person.
    pub no_mail: bool,
    pub suggestion: Option<VoiceSuggestion>,
    pub lines: Vec<VoiceLine>,
    /// The person's tags: automatic, their own, and their domain's.
    pub tags: Vec<PersonTagInfo>,
}

/// One tag of a person.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct PersonTagInfo {
    pub tag: String,
    /// "auto" (`internal`/`external` from the domain), "manual" or "domain".
    pub source: String,
    /// The email domain behind an "auto" or "domain" tag.
    pub domain: Option<String>,
}

/// A tag in use, for suggestions and the filter.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct KnownTag {
    pub tag: String,
    /// How many known people have it.
    pub people: u32,
}

/// "`tag` for everyone @`domain`?", asked after a person got a tag.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct DomainAsk {
    pub domain: String,
    pub tag: String,
    /// Other known people with an address there.
    pub others: Vec<String>,
}

/// A person's tags after a change, and the domain question if any.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct TagChange {
    pub tags: Vec<PersonTagInfo>,
    pub ask: Option<DomainAsk>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, specta::Type)]
pub struct VoiceMember {
    pub meeting_id: String,
    pub speaker: String,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct VoicesPage {
    /// Voices with a name, and voices without one heard in 2+ meetings.
    pub voices: Vec<VoiceInfo>,
    /// Voices without a name heard in one meeting only (named there).
    pub once: u32,
}

/// A name proposed for a speaker of a meeting, for the app.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct NameCandidate {
    pub name: String,
    pub email: Option<String>,
    /// "voice": the same voice has this name elsewhere; "invited".
    pub source: String,
}

/// What Sokki proposes for one unnamed speaker, for the app.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct SpeakerProposal {
    pub speaker: String,
    pub candidates: Vec<NameCandidate>,
}

/// What happened to a speaker's voice when it was given to someone Sokki
/// knows ("Speaker 3" is Lea: the two are merged).
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct VoiceSampleCheck {
    pub learned: bool,
    /// The other person the voice is closer to; then nothing is learned.
    pub closer_to: Option<String>,
    /// "learned", "closer", "short", "no_consent", "no_profile" or
    /// "no_sample".
    pub reason: String,
}

/// How a speaker of a meeting got its name, for the chip and its card
/// (design B "Sprecher korrigieren", Robin 16 Dec 2026).
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct SpeakerNaming {
    pub speaker: String,
    /// Who gave the name: "user", "me", "voice", "call_app", "guest_list";
    /// `None` for a placeholder and for names from before 2026-12-16.
    pub named_by: Option<String>,
    /// Whether the meeting's guest list has this person; `None` without a
    /// guest list or for a placeholder.
    pub invited: Option<bool>,
    /// Which of the meeting's lists has this person, by the notes mail's
    /// rule (`mail::listed`): "invited" (the guest list) or "in_call" (the
    /// call's or the huddle's list); `None` when none does, and for a
    /// placeholder. A name Sokki gave someone on a list is no guess: no
    /// dotted line, no "Stimmt" (Robin, 17 Dec 2026).
    pub on_list: Option<String>,
    /// Meetings this person speaks in ("gilt überall, in 7 Meetings").
    pub meetings: u32,
    /// Sokki keeps the person's voice ("Stimme merken").
    pub remembered: bool,
    /// How long the speaker talks in this meeting, seconds.
    pub speech_s: Option<f64>,
}

/// Another meeting where Sokki gave the same voice the same wrong name.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct SameGuess {
    pub meeting_id: String,
    pub speaker: String,
    pub title: String,
    pub started_at: String,
    pub source_app: Option<String>,
    pub speech_s: Option<f64>,
    /// The meeting's sound or the speaker's sample is still there.
    pub audio: bool,
    /// Sokki gave the name (voice, call app, guest list); false for a name
    /// from before 2026-12-16 that nobody recorded, which the user may have
    /// typed: offered, but not ticked.
    pub guessed: bool,
}

/// What "Das war jemand anderes" did in one meeting.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct Reassigned {
    /// Transcript lines that changed speaker.
    pub lines: u32,
    /// The person picked already spoke here: one chip now.
    pub merged: bool,
    /// Whether the picked person learned the voice (only with consent).
    pub check: Option<VoiceSampleCheck>,
    /// Other meetings with the same voice under the same unconfirmed name.
    pub elsewhere: Vec<SameGuess>,
}

impl VoiceSampleCheck {
    pub fn not(reason: &str) -> Self {
        Self {
            learned: false,
            closer_to: None,
            reason: reason.into(),
        }
    }
}
