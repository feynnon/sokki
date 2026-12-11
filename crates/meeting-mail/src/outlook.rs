//! Classic Outlook on Windows, through its object model (COM automation,
//! `Outlook.Application`): the calendar's events, and mail sent from the
//! person's own account. The Windows counterpart of the Mac's calendar
//! (EventKit) and of [`crate::apple_mail`].
//!
//! - Only classic Outlook has an object model; the new Outlook (olk.exe)
//!   has none (docs/research/windows-outlook-2026-12.md). Without classic
//!   Outlook and a profile in it, [`presence`] says so and every call
//!   answers [`SendError::Unsupported`].
//! - The calendar is read only while Outlook runs. Sokki never starts
//!   Outlook for it, as the calendar is read every few seconds; the events
//!   of the last read stay, so a closed Outlook still has the week's.
//! - Sending starts Outlook when it is closed (Apple Mail does the same on
//!   the Mac), waits for the outbox to empty, and quits Outlook again
//!   unless the person opened a window of it meanwhile.
//! - Outlook's object model guard protects addresses, bodies and sending.
//!   With an up-to-date virus scanner (Defender counts) it lets Sokki
//!   through without asking; otherwise Outlook asks the person, and a call
//!   waiting for that answer times out here.
//! - Each call runs on its own thread (a single-threaded apartment), so a
//!   call stuck behind Outlook's question never blocks Sokki; while one is
//!   stuck, the next ones answer at once.
//!
//! Test: `scripts/windows/fake-outlook.wsc`, a made-up Outlook registered
//! as `Outlook.Application` on the GitHub runner (`e2e-meetings.ps1`).

use crate::calendar::{Attendee, CalendarEvent, Kind, Status};
use crate::files::AttachmentFiles;
use crate::{Mail, MailSender, SendError};
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{BSTR, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    ERROR_SUCCESS, FILETIME, SYSTEMTIME, VARIANT_FALSE, VARIANT_TRUE,
};
use windows::Win32::System::Com::{
    CLSIDFromProgID, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IDispatch,
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, DISPATCH_FLAGS,
    DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPATCH_PROPERTYPUTREF,
    DISPPARAMS, EXCEPINFO,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::{
    VariantClear, VariantToStringAlloc, VARIANT, VT_BOOL, VT_BSTR, VT_DATE, VT_DISPATCH, VT_EMPTY,
    VT_I4, VT_NULL,
};

/// The user's default locale, for `IDispatch::Invoke`.
const LOCALE_USER_DEFAULT: u32 = 0x0400;

// Outlook's constants (OlDefaultFolders, OlItemType, ...).
const FOLDER_OUTBOX: i32 = 4;
const FOLDER_INBOX: i32 = 6;
const FOLDER_CALENDAR: i32 = 9;
const MAIL_ITEM: i32 = 0;
const RECIPIENT_TO: i32 = 1;
/// MeetingStatus: olMeetingCanceled, olMeetingReceivedAndCanceled.
const CANCELED: [i32; 2] = [5, 7];

/// How long one calendar read may take, and one send (which waits for the
/// outbox).
const READ_TIMEOUT: Duration = Duration::from_secs(20);
const SEND_TIMEOUT: Duration = Duration::from_secs(90);
/// The most events one read takes: a guard against a calendar whose
/// repeating events Outlook expands without end.
const MAX_EVENTS: usize = 400;
/// The most characters of an event's body kept (the agenda, the call link).
const MAX_NOTES: usize = 4000;

/// Whether classic Outlook is there to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// Installed with a profile (an account set up in it).
    Ready,
    /// Installed, but never set up: starting it would show its setup.
    NoProfile,
    /// Not installed, or only the new Outlook.
    Missing,
}

/// Classic Outlook as a [`MailSender`], and its calendar.
#[derive(Debug, Default, Clone, Copy)]
pub struct Outlook;

/// One of Outlook's sending addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Lower case.
    pub email: String,
    pub full_name: String,
}

/// Whether classic Outlook is installed and set up.
pub fn presence() -> Presence {
    if clsid().is_none() {
        return Presence::Missing;
    }
    if has_profile() {
        Presence::Ready
    } else {
        Presence::NoProfile
    }
}

/// Whether Outlook is running now.
pub fn running() -> bool {
    process_running("outlook.exe")
}

fn clsid() -> Option<GUID> {
    unsafe { CLSIDFromProgID(&HSTRING::from("Outlook.Application")) }.ok()
}

/// Outlook keeps its profiles under the Office version's key; one with a
/// subkey has been set up.
fn has_profile() -> bool {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };
    ["16.0", "15.0"].iter().any(|v| {
        let path = HSTRING::from(format!(r"Software\Microsoft\Office\{v}\Outlook\Profiles"));
        let mut key = HKEY::default();
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &path, None, KEY_READ, &mut key) }
            != ERROR_SUCCESS
        {
            return false;
        }
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        let found = unsafe {
            RegEnumKeyExW(
                key,
                0,
                Some(windows::core::PWSTR(name.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        } == ERROR_SUCCESS;
        unsafe {
            let _ = RegCloseKey(key);
        }
        found
    })
}

fn process_running(exe: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return false;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = false;
    let mut ok = unsafe { Process32FirstW(snap, &mut entry) }.is_ok();
    while ok {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case(exe) {
            found = true;
            break;
        }
        ok = unsafe { Process32NextW(snap, &mut entry) }.is_ok();
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
    found
}

// ---------- One call on its own thread ----------

/// When the call now talking to Outlook began; `None` when none is.
static BUSY: Mutex<Option<Instant>> = Mutex::new(None);

/// Runs `f` with Outlook on a fresh STA thread, at most `timeout`.
/// `start`: start Outlook when it isn't running (and quit it after, unless
/// the person opened a window of it meanwhile). One call at a time; a call
/// stuck behind Outlook's question longer than any call may take makes the
/// next ones answer at once.
fn with_outlook<T: Send + 'static>(
    start: bool,
    timeout: Duration,
    f: impl FnOnce(&Obj) -> Result<T, String> + Send + 'static,
) -> Result<T, SendError> {
    if presence() != Presence::Ready {
        return Err(SendError::Unsupported);
    }
    let was_running = running();
    if !was_running && !start {
        return Err(SendError::Failed("Outlook is not open".into()));
    }
    let waited = Instant::now();
    loop {
        let mut busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
        match *busy {
            None => {
                *busy = Some(Instant::now());
                break;
            }
            Some(t) if t.elapsed() > SEND_TIMEOUT || waited.elapsed() > timeout => {
                return Err(SendError::Timeout);
            }
            Some(_) => {}
        }
        drop(busy);
        std::thread::sleep(Duration::from_millis(100));
    }
    let done = || *BUSY.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("outlook".into())
        .spawn(move || {
            let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .ok()
                .map_err(|e| format!("COM: {e}"))
                .and_then(|()| {
                    let r = connect().and_then(|app| {
                        let r = f(&app);
                        if !was_running {
                            quit_unless_shown(&app);
                        }
                        r
                    });
                    unsafe { CoUninitialize() };
                    r
                });
            *BUSY.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let _ = tx.send(result);
        });
    if let Err(e) = spawned {
        done();
        return Err(SendError::Failed(format!("thread: {e}")));
    }
    match rx.recv_timeout(timeout) {
        Ok(r) => r.map_err(classify),
        Err(_) => {
            log::warn!("Outlook: no answer within {}s", timeout.as_secs());
            Err(SendError::Timeout)
        }
    }
}

/// Outlook's object: the running one, or a new one Outlook starts without
/// a window.
fn connect() -> Result<Obj, String> {
    let clsid = clsid().ok_or("Outlook is not installed")?;
    let app: IDispatch =
        unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER | CLSCTX_INPROC_SERVER) }
            .map_err(|e| format!("Outlook: {e}"))?;
    Ok(Obj(app))
}

/// Quits an Outlook Sokki started, unless the person opened a window of it
/// meanwhile (it is then theirs).
fn quit_unless_shown(app: &Obj) {
    let shown = app
        .get("Explorers")
        .ok()
        .and_then(|v| v.obj())
        .and_then(|e| e.get("Count").ok())
        .and_then(|v| v.i32())
        .unwrap_or(0);
    if shown == 0 {
        let _ = app.call("Quit", &[]);
    }
}

/// A failed read, in words about reading (SendError's own speak of sending).
fn read_error(e: SendError) -> String {
    match e {
        SendError::Failed(m) => m,
        SendError::Timeout => "Outlook did not answer in time".into(),
        SendError::NotAllowed => "Outlook refused Sokki's access".into(),
        other => other.to_string(),
    }
}

/// An error text → [`SendError`]. Outlook's guard, when the person says
/// no or a policy refuses, answers "access denied" (E_ACCESSDENIED) or
/// "operation aborted" (E_ABORT).
fn classify(e: String) -> SendError {
    let l = e.to_lowercase();
    if l.contains("0x80070005") || l.contains("0x80004004") || l.contains("access is denied") {
        SendError::NotAllowed
    } else if l.contains("not installed") {
        SendError::Unsupported
    } else {
        SendError::Failed(e)
    }
}

// ---------- The calendar ----------

/// The last read: when, which span, its events.
struct Cache {
    at: Instant,
    from: f64,
    to: f64,
    events: Vec<CalendarEvent>,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// How long a read stays fresh.
const FRESH: Duration = Duration::from_secs(120);

impl Outlook {
    /// The default calendar's events from `from` to `to` (unix seconds),
    /// cancelled ones left out. Reads a day back and a week ahead at once
    /// and keeps that for two minutes, or, while Outlook is closed, until
    /// it opens again.
    pub fn events(&self, from: f64, to: f64) -> Result<Vec<CalendarEvent>, String> {
        let pick = |c: &Cache| -> Vec<CalendarEvent> {
            c.events
                .iter()
                .filter(|e| e.end > from && e.start < to)
                .cloned()
                .collect()
        };
        {
            let cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = cache.as_ref() {
                let covers = c.from <= from && c.to >= to;
                if covers && (c.at.elapsed() < FRESH || !running()) {
                    return Ok(pick(c));
                }
            }
        }
        let now = now_unix();
        let (wide_from, wide_to) = (from.min(now - 86_400.0), to.max(now + 8.0 * 86_400.0));
        match with_outlook(false, READ_TIMEOUT, move |app| {
            read_events(app, wide_from, wide_to)
        }) {
            Ok(events) => {
                let c = Cache {
                    at: Instant::now(),
                    from: wide_from,
                    to: wide_to,
                    events,
                };
                let out = pick(&c);
                *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
                Ok(out)
            }
            Err(e) => {
                // Outlook closed or busy: the last read, when it covers this.
                let cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
                match cache.as_ref() {
                    Some(c) if c.from <= from && c.to >= to => Ok(pick(c)),
                    _ => Err(read_error(e)),
                }
            }
        }
    }
}

fn now_unix() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn read_events(app: &Obj, from: f64, to: f64) -> Result<Vec<CalendarEvent>, String> {
    let ns = app
        .call("GetNamespace", &[Arg::Str("MAPI".into())])?
        .need("Namespace")?;
    let own = own_addresses(&ns);
    let folder = ns
        .call("GetDefaultFolder", &[Arg::Int(FOLDER_CALENDAR)])?
        .need("Calendar")?;
    let calendar = folder.get("Name").ok().and_then(|v| v.string());
    let items = folder.get("Items")?.need("Items")?;
    // Microsoft's order: sort, then include repeating events, then restrict.
    items.call("Sort", &[Arg::Str("[Start]".into())])?;
    items.put("IncludeRecurrences", Arg::Bool(true))?;
    let filter = format!(
        "[Start] < '{}' AND [End] > '{}'",
        jet_date(to)?,
        jet_date(from)?
    );
    let found = items
        .call("Restrict", &[Arg::Str(filter)])?
        .need("Restrict")?;
    let mut out = Vec::new();
    let mut item = found.call("GetFirst", &[])?.obj();
    while let Some(it) = item {
        if out.len() >= MAX_EVENTS {
            log::warn!("Outlook: more than {MAX_EVENTS} events, the rest left out");
            break;
        }
        match read_event(&it, &own, calendar.as_deref()) {
            Ok(Some(e)) => out.push(e),
            Ok(None) => {}
            Err(e) => log::warn!("Outlook: an event unreadable: {e}"),
        }
        item = found.call("GetNext", &[])?.obj();
    }
    Ok(out)
}

fn read_event(
    it: &Obj,
    own: &[String],
    calendar: Option<&str>,
) -> Result<Option<CalendarEvent>, String> {
    let status = it
        .get("MeetingStatus")
        .ok()
        .and_then(|v| v.i32())
        .unwrap_or(0);
    if CANCELED.contains(&status) {
        return Ok(None);
    }
    let start = it.get("StartUTC")?.date().ok_or("no start")?;
    let end = it.get("EndUTC")?.date().ok_or("no end")?;
    let text = |name: &str| {
        it.get(name)
            .ok()
            .and_then(|v| v.string())
            .filter(|s| !s.trim().is_empty())
    };
    let notes = text("Body").map(|b| b.chars().take(MAX_NOTES).collect());
    let recurring = it
        .get("IsRecurring")
        .ok()
        .and_then(|v| v.bool())
        .unwrap_or(false);
    let mut attendees = Vec::new();
    let mut organizer = None;
    if let Some(recipients) = it.get("Recipients").ok().and_then(|v| v.obj()) {
        let n = recipients
            .get("Count")
            .ok()
            .and_then(|v| v.i32())
            .unwrap_or(0);
        for i in 1..=n.min(200) {
            let Some(r) = recipients
                .call("Item", &[Arg::Int(i)])
                .ok()
                .and_then(|v| v.obj())
            else {
                continue;
            };
            let a = read_recipient(&r, own);
            if r.get("MeetingResponseStatus").ok().and_then(|v| v.i32()) == Some(1) {
                organizer = Some(a.clone());
            }
            attendees.push(a);
        }
    }
    let account = own.first().cloned();
    Ok(Some(CalendarEvent {
        title: text("Subject").unwrap_or_default(),
        start: ole_to_unix(start),
        end: ole_to_unix(end),
        all_day: it
            .get("AllDayEvent")
            .ok()
            .and_then(|v| v.bool())
            .unwrap_or(false),
        url: None,
        location: text("Location"),
        notes,
        organizer,
        attendees,
        account: account.clone(),
        series_id: if recurring {
            text("GlobalAppointmentID")
        } else {
            None
        },
        // The default calendar is the person's own.
        calendar_owner: account.clone(),
        calendar_self: account,
        calendar: calendar.map(str::to_string),
    }))
}

fn read_recipient(r: &Obj, own: &[String]) -> Attendee {
    let name = r.get("Name").ok().and_then(|v| v.string());
    let email = smtp_address(r);
    let kind = match r.get("Type").ok().and_then(|v| v.i32()) {
        Some(3) => Kind::Resource,
        Some(1) | Some(2) => Kind::Person,
        _ => Kind::Unknown,
    };
    // OlResponseStatus.
    let status = match r.get("MeetingResponseStatus").ok().and_then(|v| v.i32()) {
        Some(1) | Some(3) => Status::Accepted,
        Some(2) => Status::Tentative,
        Some(4) => Status::Declined,
        Some(5) => Status::Pending,
        _ => Status::Unknown,
    };
    let is_me = email.as_ref().is_some_and(|e| own.contains(e));
    Attendee {
        name: name.filter(|n| !n.trim().is_empty() && Some(n) != email.as_ref()),
        email,
        is_me,
        status,
        kind,
    }
}

/// A recipient's SMTP address. Exchange gives its own kind of address
/// ("/o=ExchangeLabs/..."); its user then has the SMTP one.
fn smtp_address(r: &Obj) -> Option<String> {
    if let Some(a) = r.get("Address").ok().and_then(|v| v.string()) {
        if let Some(e) = crate::normalize_email(&a) {
            return Some(e);
        }
    }
    let entry = r.get("AddressEntry").ok()?.obj()?;
    let user = entry.call("GetExchangeUser", &[]).ok()?.obj()?;
    let smtp = user.get("PrimarySmtpAddress").ok()?.string()?;
    crate::normalize_email(&smtp)
}

/// The person's own addresses: every account's in Outlook.
fn own_addresses(ns: &Obj) -> Vec<String> {
    accounts_of(ns).into_iter().map(|a| a.email).collect()
}

fn accounts_of(ns: &Obj) -> Vec<Account> {
    let Some(list) = ns.get("Accounts").ok().and_then(|v| v.obj()) else {
        return Vec::new();
    };
    let n = list.get("Count").ok().and_then(|v| v.i32()).unwrap_or(0);
    let mut out: Vec<Account> = Vec::new();
    for i in 1..=n.min(50) {
        let Some(a) = list.call("Item", &[Arg::Int(i)]).ok().and_then(|v| v.obj()) else {
            continue;
        };
        let Some(email) = a
            .get("SmtpAddress")
            .ok()
            .and_then(|v| v.string())
            .and_then(|s| crate::normalize_email(&s))
        else {
            continue;
        };
        if out.iter().any(|o| o.email == email) {
            continue;
        }
        let full_name = a
            .get("CurrentUser")
            .ok()
            .and_then(|v| v.obj())
            .and_then(|u| u.get("Name").ok())
            .and_then(|v| v.string())
            .filter(|n| crate::normalize_email(n).is_none())
            .unwrap_or_default();
        out.push(Account { email, full_name });
    }
    out
}

/// OLE automation date (days since 1899-12-30) in UTC → unix seconds.
pub fn ole_to_unix(days: f64) -> f64 {
    ((days - 25_569.0) * 86_400.0).round()
}

/// A time as Outlook's Restrict wants it: the person's short date and
/// time, in local time ("12/10/2026 9:00 AM", "10.12.2026 09:00").
fn jet_date(unix: f64) -> Result<String, String> {
    use windows::Win32::Globalization::{
        GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE, TIME_NOSECONDS,
    };
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    // FILETIME: 100 ns since 1601.
    let ticks = ((unix + 11_644_473_600.0) * 10_000_000.0) as u64;
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).map_err(|e| e.to_string())?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).map_err(|e| e.to_string())?;
    }
    let mut d = [0u16; 80];
    let mut t = [0u16; 80];
    let dn = unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            DATE_SHORTDATE,
            Some(&local),
            PCWSTR::null(),
            Some(&mut d),
            PCWSTR::null(),
        )
    };
    let tn = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(&local),
            PCWSTR::null(),
            Some(&mut t),
        )
    };
    if dn <= 1 || tn <= 1 {
        return Err("date format".into());
    }
    Ok(format!(
        "{} {}",
        String::from_utf16_lossy(&d[..dn as usize - 1]),
        String::from_utf16_lossy(&t[..tn as usize - 1])
    ))
}

// ---------- Mail ----------

impl Outlook {
    /// Outlook's accounts with their addresses. Starts Outlook when it is
    /// closed, and quits it again.
    pub fn accounts(&self) -> Result<Vec<Account>, SendError> {
        with_outlook(true, READ_TIMEOUT, |app| {
            let ns = app
                .call("GetNamespace", &[Arg::Str("MAPI".into())])?
                .need("Namespace")?;
            Ok(accounts_of(&ns))
        })
    }

    /// Senders of replies to Sokki's notes mails, received in the last
    /// `since`, whose first line says "stop"
    /// ([`crate::objections::is_stop_reply`]).
    pub fn stop_replies(&self, since: Duration) -> Result<Vec<String>, SendError> {
        let prefixes: Vec<String> = crate::compose::SUBJECT_PREFIXES
            .iter()
            .map(|p| p.trim().to_string())
            .collect();
        let after = jet_date(now_unix() - since.as_secs_f64()).map_err(SendError::Failed)?;
        with_outlook(true, READ_TIMEOUT, move |app| {
            let ns = app
                .call("GetNamespace", &[Arg::Str("MAPI".into())])?
                .need("Namespace")?;
            let inbox = ns
                .call("GetDefaultFolder", &[Arg::Int(FOLDER_INBOX)])?
                .need("Inbox")?;
            let items = inbox.get("Items")?.need("Items")?;
            let found = items
                .call(
                    "Restrict",
                    &[Arg::Str(format!("[ReceivedTime] > '{after}'"))],
                )?
                .need("Restrict")?;
            let mut senders: Vec<String> = Vec::new();
            let mut item = found.call("GetFirst", &[])?.obj();
            let mut seen = 0;
            while let Some(m) = item {
                seen += 1;
                if seen > 2000 {
                    break;
                }
                let subject = m
                    .get("Subject")
                    .ok()
                    .and_then(|v| v.string())
                    .unwrap_or_default();
                if prefixes.iter().any(|p| subject.contains(p.as_str())) {
                    let first = m
                        .get("Body")
                        .ok()
                        .and_then(|v| v.string())
                        .and_then(|b| {
                            b.lines()
                                .map(str::trim)
                                .find(|l| !l.is_empty())
                                .map(str::to_string)
                        })
                        .unwrap_or_default();
                    if crate::objections::is_stop_reply(&first) {
                        if let Some(e) = sender_address(&m) {
                            if !senders.contains(&e) {
                                senders.push(e);
                            }
                        }
                    }
                }
                item = found.call("GetNext", &[])?.obj();
            }
            Ok(senders)
        })
    }
}

fn sender_address(m: &Obj) -> Option<String> {
    if let Some(a) = m.get("SenderEmailAddress").ok().and_then(|v| v.string()) {
        if let Some(e) = crate::normalize_email(&a) {
            return Some(e);
        }
    }
    let user = m
        .get("Sender")
        .ok()?
        .obj()?
        .call("GetExchangeUser", &[])
        .ok()?
        .obj()?;
    crate::normalize_email(&user.get("PrimarySmtpAddress").ok()?.string()?)
}

impl MailSender for Outlook {
    fn own_addresses(&self) -> Result<Vec<String>, SendError> {
        Ok(self.accounts()?.into_iter().map(|a| a.email).collect())
    }

    fn send(&self, mail: &Mail) -> Result<(), SendError> {
        if mail.to.is_empty() {
            return Err(SendError::Failed("no recipients".into()));
        }
        let files = AttachmentFiles::write(&mail.attachments)
            .map_err(|e| SendError::Failed(format!("attachment: {e}")))?;
        let paths = files.paths.clone();
        let mail = mail.clone();
        let started_by_us = !running();
        let sent = with_outlook(true, SEND_TIMEOUT, move |app| {
            send_one(app, &mail, &paths, started_by_us)
        });
        // Outlook copies an attachment into the message when it is added.
        drop(files);
        sent
    }
}

fn send_one(app: &Obj, mail: &Mail, paths: &[PathBuf], wait_outbox: bool) -> Result<(), String> {
    let ns = app
        .call("GetNamespace", &[Arg::Str("MAPI".into())])?
        .need("Namespace")?;
    let accounts = ns.get("Accounts")?.need("Accounts")?;
    if accounts.get("Count")?.i32().unwrap_or(0) == 0 {
        return Err("no account".into());
    }
    let item = app
        .call("CreateItem", &[Arg::Int(MAIL_ITEM)])?
        .need("Mail")?;
    item.put("Subject", Arg::Str(mail.subject.clone()))?;
    match &mail.html {
        Some(html) => item.put("HTMLBody", Arg::Str(html.clone()))?,
        None => item.put("Body", Arg::Str(mail.body.clone()))?,
    }
    let recipients = item.get("Recipients")?.need("Recipients")?;
    for r in &mail.to {
        let added = recipients
            .call("Add", &[Arg::Str(r.email.clone())])?
            .need("Recipient")?;
        added.put("Type", Arg::Int(RECIPIENT_TO))?;
    }
    recipients.call("ResolveAll", &[])?;
    // The account the calendar event belongs to, when Outlook has it.
    if let Some(from) = mail.from.as_deref().and_then(crate::parse_mailbox) {
        let n = accounts.get("Count")?.i32().unwrap_or(0);
        for i in 1..=n {
            let Some(a) = accounts.call("Item", &[Arg::Int(i)])?.obj() else {
                continue;
            };
            let smtp = a
                .get("SmtpAddress")
                .ok()
                .and_then(|v| v.string())
                .unwrap_or_default();
            if smtp.eq_ignore_ascii_case(&from.email) {
                if item
                    .put_ref("SendUsingAccount", Arg::Obj(a.0.clone()))
                    .is_err()
                {
                    item.put("SendUsingAccount", Arg::Obj(a.0.clone()))?;
                }
                break;
            }
        }
    }
    if !paths.is_empty() {
        let attachments = item.get("Attachments")?.need("Attachments")?;
        for p in paths {
            attachments.call("Add", &[Arg::Str(p.to_string_lossy().into_owned())])?;
        }
    }
    item.call("Send", &[])?;
    if wait_outbox {
        // Outlook started without a window sends when asked, and must not
        // quit before the outbox is empty.
        let _ = ns.call("SendAndReceive", &[Arg::Bool(false)]);
        let outbox = ns
            .call("GetDefaultFolder", &[Arg::Int(FOLDER_OUTBOX)])?
            .need("Outbox")?;
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(60) {
            let left = outbox
                .get("Items")
                .ok()
                .and_then(|v| v.obj())
                .and_then(|i| i.get("Count").ok())
                .and_then(|v| v.i32())
                .unwrap_or(0);
            if left == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    Ok(())
}

// ---------- IDispatch, late bound ----------

/// An argument to an Outlook call.
enum Arg {
    Str(String),
    Int(i32),
    Bool(bool),
    Obj(IDispatch),
}

impl Arg {
    fn variant(&self) -> VARIANT {
        let mut v = VARIANT::default();
        unsafe {
            let inner = &mut *v.Anonymous.Anonymous;
            match self {
                Arg::Str(s) => {
                    inner.vt = VT_BSTR;
                    inner.Anonymous.bstrVal = ManuallyDrop::new(BSTR::from(s.as_str()));
                }
                Arg::Int(i) => {
                    inner.vt = VT_I4;
                    inner.Anonymous.lVal = *i;
                }
                Arg::Bool(b) => {
                    inner.vt = VT_BOOL;
                    inner.Anonymous.boolVal = if *b { VARIANT_TRUE } else { VARIANT_FALSE };
                }
                Arg::Obj(d) => {
                    inner.vt = VT_DISPATCH;
                    inner.Anonymous.pdispVal = ManuallyDrop::new(Some(d.clone()));
                }
            }
        }
        v
    }
}

/// A value Outlook returned; cleared when dropped.
struct Var(VARIANT);

impl Drop for Var {
    fn drop(&mut self) {
        unsafe {
            let _ = VariantClear(&mut self.0);
        }
    }
}

impl Var {
    fn vt(&self) -> windows::Win32::System::Variant::VARENUM {
        unsafe { self.0.Anonymous.Anonymous.vt }
    }

    fn obj(&self) -> Option<Obj> {
        if self.vt() != VT_DISPATCH {
            return None;
        }
        unsafe { (*self.0.Anonymous.Anonymous.Anonymous.pdispVal).clone() }.map(Obj)
    }

    fn need(&self, what: &str) -> Result<Obj, String> {
        self.obj().ok_or_else(|| format!("{what}: no object"))
    }

    fn string(&self) -> Option<String> {
        let vt = self.vt();
        if vt == VT_EMPTY || vt == VT_NULL {
            return None;
        }
        if vt == VT_BSTR {
            return Some(unsafe { self.0.Anonymous.Anonymous.Anonymous.bstrVal.to_string() });
        }
        let p = unsafe { VariantToStringAlloc(&self.0) }.ok()?;
        let s = unsafe { p.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(p.0 as _)) };
        s
    }

    fn i32(&self) -> Option<i32> {
        let vt = self.vt();
        if vt == VT_EMPTY || vt == VT_NULL {
            return None;
        }
        unsafe { windows::Win32::System::Variant::VariantToInt32(&self.0) }.ok()
    }

    fn bool(&self) -> Option<bool> {
        let vt = self.vt();
        if vt == VT_EMPTY || vt == VT_NULL {
            return None;
        }
        unsafe { windows::Win32::System::Variant::VariantToBoolean(&self.0) }
            .ok()
            .map(|b| b.as_bool())
    }

    /// A date (VT_DATE): days since 1899-12-30.
    fn date(&self) -> Option<f64> {
        (self.vt() == VT_DATE).then(|| unsafe { self.0.Anonymous.Anonymous.Anonymous.date })
    }
}

/// An Outlook object.
struct Obj(IDispatch);

impl Obj {
    fn id(&self, name: &str) -> Result<i32, String> {
        let wide = HSTRING::from(name);
        let names = [PCWSTR(wide.as_ptr())];
        let mut id = 0i32;
        unsafe {
            self.0.GetIDsOfNames(
                &GUID::zeroed(),
                names.as_ptr(),
                1,
                LOCALE_USER_DEFAULT,
                &mut id,
            )
        }
        .map_err(|e| format!("{name}: {e}"))?;
        Ok(id)
    }

    fn invoke(&self, name: &str, flags: DISPATCH_FLAGS, args: &[Arg]) -> Result<Var, String> {
        let id = self.id(name)?;
        // IDispatch takes the arguments last to first.
        let mut vars: Vec<VARIANT> = args.iter().rev().map(Arg::variant).collect();
        let mut named = DISPID_PROPERTYPUT;
        let put = flags == DISPATCH_PROPERTYPUT || flags == DISPATCH_PROPERTYPUTREF;
        let params = DISPPARAMS {
            rgvarg: if vars.is_empty() {
                std::ptr::null_mut()
            } else {
                vars.as_mut_ptr()
            },
            rgdispidNamedArgs: if put {
                &mut named
            } else {
                std::ptr::null_mut()
            },
            cArgs: vars.len() as u32,
            cNamedArgs: u32::from(put),
        };
        let mut result = VARIANT::default();
        let mut excep = EXCEPINFO::default();
        let r = unsafe {
            self.0.Invoke(
                id,
                &GUID::zeroed(),
                LOCALE_USER_DEFAULT,
                flags,
                &params,
                Some(&mut result),
                Some(&mut excep),
                None,
            )
        };
        for v in &mut vars {
            unsafe {
                let _ = VariantClear(v);
            }
        }
        let description = unsafe { ManuallyDrop::take(&mut excep.bstrDescription) }.to_string();
        unsafe {
            drop(ManuallyDrop::take(&mut excep.bstrSource));
            drop(ManuallyDrop::take(&mut excep.bstrHelpFile));
        }
        match r {
            Ok(()) => Ok(Var(result)),
            Err(e) => {
                let scode = if excep.scode != 0 {
                    format!(" (0x{:08x})", excep.scode as u32)
                } else {
                    String::new()
                };
                Err(format!("{name}: {e}{scode} {description}")
                    .trim()
                    .to_string())
            }
        }
    }

    fn get(&self, name: &str) -> Result<Var, String> {
        self.invoke(name, DISPATCH_PROPERTYGET | DISPATCH_METHOD, &[])
    }

    fn call(&self, name: &str, args: &[Arg]) -> Result<Var, String> {
        self.invoke(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, args)
    }

    fn put(&self, name: &str, value: Arg) -> Result<(), String> {
        self.invoke(name, DISPATCH_PROPERTYPUT, &[value]).map(drop)
    }

    fn put_ref(&self, name: &str, value: Arg) -> Result<(), String> {
        self.invoke(name, DISPATCH_PROPERTYPUTREF, &[value])
            .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ole_dates_become_unix_seconds() {
        // 2026-12-10 09:30 UTC.
        assert_eq!(ole_to_unix(46_366.395_833_333_33), 1_796_895_000.0);
        assert_eq!(ole_to_unix(25_569.0), 0.0);
    }

    #[test]
    fn a_refusal_by_outlook_reads_as_not_allowed() {
        assert_eq!(
            classify("Send: Exception occurred. (0x80070005) Access denied".into()),
            SendError::NotAllowed
        );
        assert_eq!(
            classify("Outlook is not installed".into()),
            SendError::Unsupported
        );
        assert!(matches!(classify("other".into()), SendError::Failed(_)));
    }

    /// On a PC without classic Outlook (the GitHub runner before the
    /// made-up one is registered), nothing hangs and nothing starts.
    #[test]
    fn without_outlook_every_call_answers_at_once() {
        if presence() == Presence::Ready {
            return;
        }
        let t = Instant::now();
        assert_eq!(Outlook.accounts(), Err(SendError::Unsupported));
        assert!(Outlook.events(0.0, 1.0).is_err());
        assert!(t.elapsed() < Duration::from_secs(2));
    }
}
