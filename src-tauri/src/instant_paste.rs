//! A cleaned-up dictation appears in the text field right after the stop, and its last part
//! is cleaned in place about two seconds later (Robin, 26.11.2026: "Text erscheint SOFORT …
//! und wird dann nochmal nach 2,4 s edited").
//!
//! 1. At the stop, with the dictation cleanup on, Sokki checks that it can read and select
//!    text in the focused field (Accessibility). If not, it pastes once, cleaned, as before.
//! 2. Right after the second transcription the cleanup hands over its draft
//!    (`sokki_engine::cleanup::Draft`): the paragraphs cleaned while speaking, then the rest
//!    as transcribed. That is pasted at once.
//! 3. When the last cleanup step is done, only the end that changed is replaced
//!    (`sokki_autocorrect::tail`): selected through Accessibility and pasted over. Only while
//!    the same app is in front and its field still ends with exactly the draft at the cursor,
//!    with no key pressed since. Otherwise the field is left as it is; the history has the
//!    cleaned text.
//!
//! Where the field shows no text to Accessibility (T3 Code's composer, some web editors), the
//! draft is pasted all the same and its end swapped with keys: Shift+Left over exactly the
//! characters that change, then paste (Robin, 3.12.2026: "Text direkt nachdem Transkription
//! fertig ist als getippter Text … und nur den letzten Teil verändern"). Only while the same
//! app is in front and no key was pressed and no mouse button clicked since the paste, and
//! only when the part to select has no line break (`sokki_autocorrect::tail::blind_tail`).
//!
//! Between the paste and the edit the live panel shrinks to its pill ("Verarbeite …").
//! Undo in the app: the first Cmd+Z brings the draft back, the second removes the paste.
//! In test mode nothing is pasted; with `SOKKI_TEST_INSTANT_PASTE=1` the draft and the edit
//! are logged with their times after the stop.

use log::{info, warn};
use sokki_engine::cleanup::Draft;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// How long the edit waits for the draft's paste to finish. A paste waits up
/// to 12 s for a busy app to read the text (`clipboard::DELIVERY_WAIT`).
const PASTE_WAIT: Duration = Duration::from_secs(13);

enum State {
    /// No draft yet.
    Waiting,
    /// The draft is being pasted.
    Pasting,
    Pasted(Pasted),
    /// The draft's paste failed: the cleaned text is pasted as before.
    Failed,
    /// No app read the draft in time; it stays on the clipboard. Not pasted
    /// again: a busy app may still take the first one.
    Unread,
    /// The dictation went in another way (the X skipped the processing before the draft
    /// came): a draft that comes late is not pasted, or the text would be in twice.
    Closed,
}

/// How the draft's end is edited afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Read and selected through Accessibility, checked afterwards.
    Readable,
    /// Selected with Shift+Left in a field Sokki can't read.
    Blind,
}

struct Pasted {
    /// Exactly what was pasted, with the trailing space if the setting adds one.
    text: String,
    /// When the paste was done, for "no click since".
    at: Instant,
    trailing_space: bool,
    /// The app it went into: (pid, bundle id).
    front: Option<(i32, String)>,
    /// Key presses counted right after the paste.
    keys: u64,
}

/// One dictation's instant paste.
#[derive(Clone)]
pub struct InstantPaste {
    app: AppHandle,
    stop: Instant,
    mode: Mode,
    state: Arc<(Mutex<State>, Condvar)>,
    /// `finish` found the draft unread (`State::Unread`).
    unread: Arc<std::sync::atomic::AtomicBool>,
}

impl InstantPaste {
    /// An instant paste for the dictation that stopped at `stop`, if Sokki can edit the
    /// focused field afterwards; `None` means paste once, as before.
    pub fn at_stop(
        app: &AppHandle,
        stop: Instant,
        paste_field: &PasteField,
    ) -> Option<InstantPaste> {
        // the draft's paste follows at once, and the eligibility reads the focused field:
        // after the focus is back
        paste_field.refocus(app, stop);
        let mode = match eligible(app) {
            Ok(mode) => mode,
            Err(why) => {
                info!("Instant paste: not here ({why}); pasting once, cleaned");
                return None;
            }
        };
        if mode == Mode::Blind {
            info!("Instant paste: the field isn't readable; its end will be swapped with keys");
        }
        Some(InstantPaste {
            app: app.clone(),
            stop,
            mode,
            state: Arc::new((Mutex::new(State::Waiting), Condvar::new())),
            unread: Default::default(),
        })
    }

    fn set(&self, s: State) {
        let (m, c) = &*self.state;
        *m.lock().unwrap_or_else(|e| e.into_inner()) = s;
        c.notify_all();
    }

    /// For the cleanup's `on_draft`: pastes the draft on a thread of its own, so the last
    /// cleanup steps start at once.
    pub fn on_draft(&self) -> Box<dyn FnOnce(Draft) + Send> {
        let me = self.clone();
        Box::new(move |draft: Draft| {
            if !claim_for_draft(&me.state) {
                info!("Instant paste: the dictation went in already; the late draft is not pasted");
                return;
            }
            let spawned = std::thread::Builder::new()
                .name("instant-paste".into())
                .spawn({
                    let me = me.clone();
                    // A field Sokki can't read gets the part still to be swapped on one
                    // line, so Shift+Left can count it (`tail::blind_tail`).
                    let text = match me.mode {
                        Mode::Blind => draft.text_one_line_rest(),
                        Mode::Readable => draft.text(),
                    };
                    move || me.paste_draft(text)
                });
            if spawned.is_err() {
                me.set(State::Failed);
            }
        })
    }

    fn paste_draft(&self, text: String) {
        let settings = crate::settings::get_settings(&self.app);
        let trailing_space = settings.append_trailing_space;
        let front = front();
        let pasted = if logged_only() {
            info!(
                "Test mode, first paste ({:?} after the stop): {text}",
                self.stop.elapsed()
            );
            Ok(crate::utils::PasteOutcome::Pasted)
        } else {
            crate::utils::paste(text.clone(), self.app.clone())
        };
        match pasted {
            Ok(crate::utils::PasteOutcome::Pasted) => {
                // The text is in the field: the panel shrinks to its pill
                // ("Verarbeite …") until the end is cleaned, so it covers
                // nothing (Robin chose this of four versions, 26.11.2026).
                use tauri_specta::Event;
                let _ = crate::managers::transcription::StreamTextEvent {
                    cleaned: String::new(),
                    committed: String::new(),
                    tentative: String::new(),
                    cleanup: true,
                }
                .emit(&self.app);
                // The paste's own Cmd+V may still reach the key counter.
                std::thread::sleep(Duration::from_millis(60));
                info!(
                    "Instant paste: draft pasted {} ms after the stop ({} chars)",
                    self.stop.elapsed().as_millis(),
                    text.chars().count()
                );
                self.set(State::Pasted(Pasted {
                    at: Instant::now(),
                    text: if trailing_space {
                        format!("{text} ")
                    } else {
                        text
                    },
                    trailing_space,
                    front,
                    keys: sokki_keys::key_downs(),
                }));
            }
            Ok(crate::utils::PasteOutcome::Unconfirmed) => {
                warn!("Instant paste: no app read the draft; it stays on the clipboard");
                self.set(State::Unread);
            }
            other => {
                warn!("Instant paste: the draft's paste failed ({other:?}); pasting once");
                self.set(State::Failed);
            }
        }
    }

    /// `finish` left the field because no app read the draft.
    pub fn unread(&self) -> bool {
        self.unread.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// After the cleanup: `Some(final_text)` when the caller still has to paste it (no
    /// draft was pasted), `None` when the draft is in the field (and edited if possible).
    /// `cleaned`: the cleaned dictation, `None` when the cleanup failed.
    pub fn finish(&self, final_text: String, cleaned: Option<&str>) -> Option<String> {
        let pasted = match take_for_finish(&self.state, PASTE_WAIT) {
            Taken::Pasted(p) => p,
            Taken::PasteYourself => return Some(final_text),
            Taken::StillPasting => {
                warn!("Instant paste: the draft's paste didn't finish; leaving the field");
                return None;
            }
            Taken::Unread => {
                self.unread.store(true, std::sync::atomic::Ordering::SeqCst);
                return None;
            }
        };
        let Some(cleaned) = cleaned else {
            info!("Instant paste: the cleanup failed; the draft stays as pasted");
            return None;
        };
        let wanted = if pasted.trailing_space {
            format!("{cleaned} ")
        } else {
            cleaned.to_string()
        };
        let t0 = Instant::now();
        let outcome = self.edit(&pasted, &wanted);
        info!(
            "Instant paste: {} {} ms after the stop ({} ms)",
            describe(&outcome),
            self.stop.elapsed().as_millis(),
            t0.elapsed().as_millis()
        );
        None
    }

    fn edit(&self, pasted: &Pasted, wanted: &str) -> sokki_autocorrect::tail::TailEdit {
        use sokki_autocorrect::tail::TailEdit;
        if self.mode == Mode::Blind {
            return self.edit_blind(pasted, wanted);
        }
        if logged_only() {
            info!(
                "Test mode, edited ({:?} after the stop): {wanted}",
                self.stop.elapsed()
            );
            return if sokki_autocorrect::tail::same_text(&pasted.text, wanted) {
                TailEdit::Same
            } else {
                TailEdit::Replaced {
                    exact: true,
                    chars: 0,
                }
            };
        }
        #[cfg(target_os = "macos")]
        {
            let now = front();
            if now.as_ref().map(|f| f.0) != pasted.front.as_ref().map(|f| f.0) {
                return TailEdit::Skipped("another app in front");
            }
            let Some(field) = sokki_autocorrect::mac::pasted_into(now) else {
                return TailEdit::Skipped("no text field");
            };
            let app = self.app.clone();
            sokki_autocorrect::tail::replace_tail(
                &field,
                &pasted.text,
                wanted,
                &sokki_keys::key_downs,
                pasted.keys,
                &|s| crate::clipboard::paste_plain(s.to_string(), app.clone()).is_ok(),
            )
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (pasted, wanted);
            TailEdit::Skipped("not on this system")
        }
    }
}

impl InstantPaste {
    /// The end swapped with keys, in a field Sokki can't read.
    fn edit_blind(&self, pasted: &Pasted, wanted: &str) -> sokki_autocorrect::tail::TailEdit {
        use sokki_autocorrect::tail::{blind_tail, same_text, TailEdit};
        if same_text(&pasted.text, wanted) {
            return TailEdit::Same;
        }
        let Some((n, tail)) = blind_tail(&pasted.text, wanted) else {
            return TailEdit::Skipped("the change spans a line break");
        };
        if logged_only() {
            info!(
                "Test mode, edited blind ({:?} after the stop): {n} chars back, then: {tail}",
                self.stop.elapsed()
            );
            return TailEdit::Replaced {
                exact: false,
                chars: n,
            };
        }
        #[cfg(target_os = "macos")]
        {
            if front().map(|f| f.0) != pasted.front.as_ref().map(|f| f.0) {
                return TailEdit::Skipped("another app in front");
            }
            if sokki_keys::key_downs() != pasted.keys {
                return TailEdit::Skipped("typed after the paste");
            }
            if clicked_within(pasted.at.elapsed()) {
                return TailEdit::Skipped("clicked after the paste");
            }
            if crate::clipboard::select_back(&self.app, n).is_err() {
                return TailEdit::Skipped("can't select");
            }
            if crate::clipboard::paste_plain(tail, self.app.clone()).is_err() {
                return TailEdit::Skipped("can't paste");
            }
            TailEdit::Replaced {
                exact: false,
                chars: n,
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = tail;
            TailEdit::Skipped("not on this system")
        }
    }
}

/// Whether a mouse button went down in the last `within`.
#[cfg(target_os = "macos")]
fn clicked_within(within: Duration) -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    }
    // Combined session state; left, right and other mouse down.
    [1u32, 3, 25].iter().any(|&t| {
        let s = unsafe { CGEventSourceSecondsSinceLastEventType(0, t) };
        s >= 0.0 && Duration::from_secs_f64(s) < within
    })
}

type Shared = (Mutex<State>, Condvar);

/// The draft may be pasted: false when the dictation already went in another way (the X
/// skipped the processing before the draft came), so its text never goes in twice.
fn claim_for_draft(state: &Shared) -> bool {
    let mut s = state.0.lock().unwrap_or_else(|e| e.into_inner());
    if matches!(*s, State::Closed) {
        return false;
    }
    *s = State::Pasting;
    true
}

/// What [`take_for_finish`] found.
enum Taken {
    /// The draft is in the field: edit its end.
    Pasted(Pasted),
    /// No draft went in: the caller pastes the text itself.
    PasteYourself,
    /// The draft's paste didn't finish in time: leave the field alone.
    StillPasting,
    /// No app read the draft: leave the field alone and say so.
    Unread,
}

/// Waits up to `wait` for a draft being pasted, then closes the gate for a late one.
fn take_for_finish(state: &Shared, wait: Duration) -> Taken {
    let (m, c) = state;
    let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
    let until = Instant::now() + wait;
    while matches!(*s, State::Pasting) && Instant::now() < until {
        s = c
            .wait_timeout(s, until.saturating_duration_since(Instant::now()))
            .map(|r| r.0)
            .unwrap_or_else(|e| e.into_inner().0);
    }
    match std::mem::replace(&mut *s, State::Closed) {
        State::Pasted(p) => Taken::Pasted(p),
        State::Waiting | State::Failed | State::Closed => Taken::PasteYourself,
        State::Pasting => Taken::StillPasting,
        State::Unread => Taken::Unread,
    }
}

fn describe(o: &sokki_autocorrect::tail::TailEdit) -> String {
    use sokki_autocorrect::tail::TailEdit;
    match o {
        TailEdit::Same => "nothing to edit, the cleanup kept the draft".into(),
        TailEdit::Replaced { exact: true, chars } => format!("edited the end ({chars} chars)"),
        TailEdit::Replaced {
            exact: false,
            chars,
        } => {
            format!("edited the end ({chars} chars), but the field doesn't hold what was meant or can't be read")
        }
        TailEdit::Skipped(why) => format!("left the draft: {why}"),
    }
}

fn front() -> Option<(i32, String)> {
    #[cfg(target_os = "macos")]
    {
        crate::autocorrect::front_app()
    }
    #[cfg(not(target_os = "macos"))]
    None
}

/// Wakes the app in front so its text field is readable at the stop (Chrome needs about 2 s
/// the first time). Called when a dictation with the cleanup starts.
pub fn wake() {
    #[cfg(target_os = "macos")]
    if !logged_only() && crate::accessibility::trusted() {
        let _ = std::thread::Builder::new()
            .name("instant-paste-wake".into())
            .spawn(|| sokki_autocorrect::mac::wake(front()));
    }
}

/// What one dictation keeps from its start for its stop, written by a thread that may finish
/// late: a value from an older dictation, or after the stop, is dropped.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct ForThisDictation<T> {
    /// Counts starts and stops.
    generation: std::sync::atomic::AtomicU64,
    slot: Mutex<Option<T>>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl<T> ForThisDictation<T> {
    const fn new() -> Self {
        Self {
            generation: std::sync::atomic::AtomicU64::new(0),
            slot: Mutex::new(None),
        }
    }

    /// A dictation starts: what an older one kept goes; returns its generation.
    fn start(&self) -> u64 {
        let mut slot = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        *slot = None;
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1
    }

    /// Whether `generation` is still the dictation running.
    fn current(&self, generation: u64) -> bool {
        self.generation.load(std::sync::atomic::Ordering::SeqCst) == generation
    }

    /// Keeps `value` for the dictation `generation`, if it still runs; false when too late.
    fn put(&self, generation: u64, value: T) -> bool {
        let mut slot = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        // checked under the lock: a newer dictation, or this one's stop, wins
        let ok = self.current(generation);
        if ok {
            *slot = Some(value);
        }
        ok
    }

    /// The dictation stops: what it kept, and nothing written later.
    fn stop(&self) -> Option<T> {
        let mut slot = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        slot.take()
    }
}

/// The text field in front when the dictation started (`remember_field`), for `PasteField`.
#[cfg(target_os = "macos")]
static FIELD_AT_START: ForThisDictation<sokki_autocorrect::mac::FocusAtStart> =
    ForThisDictation::new();

/// How long the start may wait for an app to show its fields: Chrome and Electron show none
/// until asked, about 2 s the first time.
#[cfg(target_os = "macos")]
const SHOW_FIELDS: Duration = Duration::from_millis(2500);

/// Keeps the text field in front as the dictation starts, on a thread of its own (the start
/// never waits for another app). Called when any dictation starts. Chrome and Electron are
/// asked to show their fields only where Sokki asks them anyway: autocorrect or the cleanup on
/// (their screen-reader mode, KNOWN_ISSUES M1).
pub fn remember_field(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let generation = FIELD_AT_START.start();
        if logged_only() || !crate::accessibility::trusted() {
            return;
        }
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("paste-field".into())
            .spawn(move || {
                let Some(at_start) = front() else { return };
                // as the instant paste: never in a terminal or code editor
                if terminal_or_code(&at_start.1) {
                    return;
                }
                let s = crate::settings::get_settings(&app);
                let ask = s.autocorrect_enabled || s.dictation_cleanup_enabled;
                let pid = at_start.0;
                let bundle = at_start.1.clone();
                let field = sokki_autocorrect::mac::FocusAtStart::wait_for(
                    at_start,
                    ask,
                    Instant::now() + SHOW_FIELDS,
                    &|| FIELD_AT_START.current(generation),
                );
                // found by a later try: only if the user is still in that app
                let still_front = front().map(|f| f.0) == Some(pid);
                match field {
                    Some(field) if still_front => {
                        let role = field.role().to_string();
                        if FIELD_AT_START.put(generation, field) {
                            info!("Paste field: kept the {role} at the start");
                        } else {
                            info!("Paste field: found the {role} after the stop; not kept");
                        }
                    }
                    Some(_) => info!("Paste field: found, but another app is in front now"),
                    // roles only, never text (night run 31 Dec 2026: none kept, cause unseen)
                    None if !sokki_autocorrect::mac::FocusAtStart::may_touch(&bundle) => {
                        info!("Paste field: none kept at the start (not looked at: secure input or Sokki)")
                    }
                    None if !FIELD_AT_START.current(generation) => {
                        info!("Paste field: none kept at the start (the dictation had stopped)")
                    }
                    None => info!(
                        "Paste field: none kept at the start (focused {:?})",
                        sokki_autocorrect::mac::focused_role(pid)
                    ),
                }
            });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// The field one dictation started in, taken at its stop (`PasteField::at_stop`), so a
/// dictation started while this one is still transcribed keeps its own. Shared by the
/// dictation's paste paths: `InstantPaste::at_stop` (before its check, the draft follows) and
/// the one paste use it (`PasteField::refocus`).
#[derive(Clone)]
pub struct PasteField {
    #[cfg(target_os = "macos")]
    field: Arc<Mutex<Option<sokki_autocorrect::mac::FocusAtStart>>>,
}

impl PasteField {
    /// At the stop (`TranscribeAction::stop`): this dictation's field; a start thread still
    /// looking for it is too late now.
    pub fn at_stop() -> PasteField {
        PasteField {
            #[cfg(target_os = "macos")]
            field: Arc::new(Mutex::new(FIELD_AT_START.stop())),
        }
    }

    /// Right before a paste: if the app the dictation started in is still in front but its
    /// focus has moved off every text field in the same window and page (29 Dec 2026, T3
    /// Code: the focus was on another element after a two-minute dictation, the paste went
    /// nowhere), the field gets the focus back, so the text lands where the user was writing.
    /// Another app, window, tab, field or editor is the user's choice and stays. Takes at most
    /// about 150 ms (`mac::RESTORE_BUDGET`, then it leaves the focus alone). Called in
    /// `InstantPaste::at_stop` (before its check; the draft follows) and again before the one
    /// paste; only for the paste methods that send
    /// keys into the app in front.
    pub fn refocus(&self, app: &AppHandle, stop: Instant) {
        #[cfg(target_os = "macos")]
        {
            use crate::settings::PasteMethod;
            let keys = matches!(
                crate::settings::get_settings(app).paste_method,
                PasteMethod::CtrlV
                    | PasteMethod::Direct
                    | PasteMethod::ShiftInsert
                    | PasteMethod::CtrlShiftV
            );
            let field = self.field.lock().unwrap_or_else(|e| e.into_inner());
            if let (true, Some(field)) = (keys, field.as_ref()) {
                refocus_now(field, stop);
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app, stop);
    }
}

#[cfg(target_os = "macos")]
fn refocus_now(field: &sokki_autocorrect::mac::FocusAtStart, stop: Instant) {
    if front().map(|f| f.0) != Some(field.pid()) {
        info!("Paste field: another app in front than at the start; not refocused");
        return;
    }
    let t = Instant::now();
    use sokki_autocorrect::mac::Refocus;
    let r = field.restore();
    let took = format!(
        "{} ms, done {} ms after the stop",
        t.elapsed().as_millis(),
        stop.elapsed().as_millis()
    );
    match r {
        Refocus::Kept => {}
        Refocus::OtherField(role) => {
            info!("Paste field: another field ({role}) has the focus; it stays")
        }
        Refocus::OtherPlace(role) => {
            info!("Paste field: the focus ({role}) is in another window or tab; it stays")
        }
        Refocus::NoAnswer => info!("Paste field: the app didn't answer ({took}); left as it is"),
        Refocus::Restored(role) => info!(
            "Paste field: the focus had moved to {role}; back on the {} ({took})",
            field.role()
        ),
        Refocus::Failed(role) => info!(
            "Paste field: the focus had moved to {role}; the {} didn't take it back ({took})",
            field.role()
        ),
    }
}

/// Test mode without a real paste: the pastes and edits are logged, not made.
fn logged_only() -> bool {
    crate::test_mic::active() && !crate::test_mic::real_paste()
}

/// How the draft's end can be edited here, or why the dictation is pasted once instead.
fn eligible(app: &AppHandle) -> Result<Mode, &'static str> {
    if crate::test_mic::active() {
        return match std::env::var("SOKKI_TEST_INSTANT_PASTE").as_deref() {
            Ok("1") => Ok(Mode::Readable),
            Ok("blind") => Ok(Mode::Blind),
            _ if crate::test_mic::real_paste() => eligible_here(app),
            _ => Err("test mode"),
        };
    }
    eligible_here(app)
}

/// [`eligible`] for the app in front, as outside test mode.
fn eligible_here(app: &AppHandle) -> Result<Mode, &'static str> {
    let s = crate::settings::get_settings(app);
    if s.paste_method != crate::settings::PasteMethod::CtrlV {
        return Err("paste method");
    }
    if s.auto_submit {
        return Err("auto-submit is on");
    }
    if crate::transcription_hook::present(app) {
        return Err("a transcription hook changes the text");
    }
    #[cfg(target_os = "macos")]
    {
        use sokki_autocorrect::Field;
        if !crate::accessibility::trusted() {
            return Err("no Accessibility access");
        }
        let front = front();
        // Before the readable check: Terminal shows its scrollback to
        // Accessibility as a readable text area, but its end can't be
        // selected, so the cleaned end was added after the draft
        // (12.12.2026 night test: both texts in Terminal.app and Claude Code).
        if let Some((_, app)) = &front {
            if terminal_or_code(app) {
                return Err("a terminal or code editor");
            }
        }
        let readable = sokki_autocorrect::mac::pasted_into(front.clone()).is_some_and(|field| {
            field.value().is_some() && field.selection().is_some() && field.replaceable()
        });
        if readable {
            return Ok(Mode::Readable);
        }
        blind_ok(front.as_ref())?;
        Ok(Mode::Blind)
    }
    #[cfg(not(target_os = "macos"))]
    Err("not on this system")
}

/// A terminal, code editor or Sokki itself: the draft's end can't be edited
/// in place there, so the dictation is pasted once, cleaned.
fn terminal_or_code(app: &str) -> bool {
    (!sokki_autocorrect::allowed(app, &[]) && !app.starts_with("com.apple."))
        || app == "com.apple.Terminal"
        || app.starts_with("org.sokki.")
}

/// Roles of a focused element that takes typed text, though it shows none to Accessibility
/// (a web editor is often an AXGroup or AXWebArea).
const BLIND_ROLES: &[&str] = &[
    "AXTextArea",
    "AXTextField",
    "AXComboBox",
    "AXGroup",
    "AXWebArea",
];

/// Whether the end may be swapped with keys in the app in front: not in a terminal or code
/// editor (Shift+Left doesn't select there, or selects code), and only with a text-taking
/// element focused.
#[cfg(target_os = "macos")]
fn blind_ok(front: Option<&(i32, String)>) -> Result<(), &'static str> {
    let Some((pid, app)) = front else {
        return Err("no app in front");
    };
    if terminal_or_code(app) {
        return Err("a terminal or code editor");
    }
    match sokki_autocorrect::mac::focused_role(*pid) {
        Some(role) if BLIND_ROLES.contains(&role.as_str()) => Ok(()),
        Some(_) => Err("no text field in front"),
        None => Err("no readable text field in front"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_field_never_lands_in_the_wrong_dictation() {
        let kept: ForThisDictation<&str> = ForThisDictation::new();
        let first = kept.start();
        let second = kept.start();
        // the first dictation's thread answers after the second started
        assert!(!kept.put(first, "first"));
        assert!(kept.put(second, "second"));
        assert_eq!(kept.stop(), Some("second"));
        // and after the stop, nothing more
        assert!(!kept.put(second, "late"));
        assert_eq!(kept.stop(), None);
        // two dictations back to back: each stop takes its own field, even when the next
        // dictation starts while the first is still transcribed (30 Dec 2026 review)
        let a = kept.start();
        assert!(kept.put(a, "a"));
        let field_a = kept.stop();
        let b = kept.start();
        assert!(kept.put(b, "b"));
        assert_eq!(field_a, Some("a"));
        assert_eq!(kept.stop(), Some("b"));
        // a start clears what an earlier one kept and never stopped
        let third = kept.start();
        assert!(kept.put(third, "third"));
        kept.start();
        assert_eq!(kept.stop(), None);
    }

    #[test]
    fn terminals_never_get_the_instant_paste() {
        for app in [
            "com.apple.Terminal",
            "com.googlecode.iterm2",
            "com.mitchellh.ghostty",
            "com.microsoft.VSCode",
            "org.sokki.app",
        ] {
            assert!(terminal_or_code(app), "{app}");
        }
        for app in [
            "com.apple.TextEdit",
            "com.apple.mail",
            "com.tinyspeck.slackmacgap",
        ] {
            assert!(!terminal_or_code(app), "{app}");
        }
    }

    fn gate() -> Shared {
        (Mutex::new(State::Waiting), Condvar::new())
    }

    #[test]
    fn a_draft_after_the_x_is_never_pasted_too() {
        // The X skipped the processing before the cleanup handed its draft over: the
        // transcript is pasted, and the draft that comes late must not follow it.
        let g = gate();
        assert!(matches!(
            take_for_finish(&g, Duration::ZERO),
            Taken::PasteYourself
        ));
        assert!(!claim_for_draft(&g), "the late draft is turned away");
    }

    #[test]
    fn a_draft_in_time_is_pasted_once_and_its_end_edited() {
        let g = gate();
        assert!(claim_for_draft(&g));
        *g.0.lock().unwrap() = State::Pasted(Pasted {
            text: "raw".into(),
            at: Instant::now(),
            trailing_space: false,
            front: None,
            keys: 0,
        });
        assert!(matches!(
            take_for_finish(&g, Duration::from_millis(10)),
            Taken::Pasted(_)
        ));
        assert!(!claim_for_draft(&g));
    }
}
