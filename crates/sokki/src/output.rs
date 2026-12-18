//! Getting text and questions to the person: typing dictated text into the
//! focused window, and notifications when no shell plugin is listening.

use anyhow::{bail, Context, Result};
use std::io::Write;
use std::process::{Command, Stdio};

fn have(cmd: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
}

/// Puts text into the focused window. `mode`: "paste" (clipboard, then
/// paste), "type" (wtype, letter by letter) or "clipboard" (copy only).
pub fn deliver_text(text: &str, mode: &str) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    match mode {
        "clipboard" => copy(text),
        "type" if have("wtype") => run("wtype", &["--", text]),
        "type" => copy_and_tell(text),
        _ => paste(text),
    }
}

/// Without wtype nothing can press keys: the text waits on the clipboard
/// and a notification says so.
fn copy_and_tell(text: &str) -> Result<()> {
    copy(text)?;
    notify(
        "Dictation copied",
        "wtype is not installed, so the text is on the clipboard.",
        &[],
    );
    Ok(())
}

/// Copies, then pastes the way Omarchy's own Super + V does: Ctrl+V, in a
/// terminal Ctrl+Shift+V, sent by Hyprland so it reaches every window and
/// Omarchy's panels (`omarchy-clipboard-paste-text --universal`, Omarchy
/// 4.6). Elsewhere Shift+Insert, which GTK, Qt and most terminals take as
/// paste; terminals (Alacritty, Ghostty, kitty) paste the primary selection
/// on it, so that gets the text too. The text stays on the clipboard (and
/// in Omarchy's clipboard history), as with Omarchy's paste.
fn paste(text: &str) -> Result<()> {
    // The helper reads its flags up to the first other word and knows no
    // `--`: a dictation that starts like a flag ("-5 degrees") goes the
    // other way.
    if let Some(helper) = omarchy_paste_helper().filter(|_| !text.starts_with('-')) {
        return match Command::new(&helper).args(["--universal", text]).status() {
            Ok(s) if s.success() => Ok(()),
            // It may have pasted before it failed: never paste a second
            // time, only make sure the text is on the clipboard.
            Ok(s) => {
                copy(text)?;
                bail!("omarchy-clipboard-paste-text failed ({s}); the text is on the clipboard")
            }
            Err(_) => shift_insert(text),
        };
    }
    shift_insert(text)
}

fn shift_insert(text: &str) -> Result<()> {
    if !have("wtype") {
        return copy_and_tell(text);
    }
    copy(text)?;
    // Some terminals paste the primary selection on Shift+Insert.
    let _ = copy_primary(text);
    std::thread::sleep(std::time::Duration::from_millis(150));
    run("wtype", &["-M", "shift", "-k", "Insert", "-m", "shift"])
}

/// Whether dictated text needs wtype to arrive: typing, and pasting where
/// Omarchy's helper can't (no Hyprland, or an Omarchy before 4.6).
/// Without it the text only lands on the clipboard.
pub fn needs_wtype(mode: &str) -> bool {
    match mode {
        "clipboard" => false,
        "type" => true,
        _ => omarchy_paste_helper().is_none(),
    }
}

/// Omarchy's paste helper, when it knows `--universal` and Hyprland runs.
fn omarchy_paste_helper() -> Option<String> {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let path = find("omarchy-clipboard-paste-text")?;
    let script = std::fs::read_to_string(&path).ok()?;
    helper_knows_universal(&script).then(|| path.to_string_lossy().into_owned())
}

fn helper_knows_universal(script: &str) -> bool {
    script.contains("--universal") && script.contains("o.universal_paste")
}

fn find(cmd: &str) -> Option<std::path::PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(cmd))
        .find(|f| f.is_file())
}

fn copy_primary(text: &str) -> Result<()> {
    let mut child = Command::new("wl-copy")
        .arg("--primary")
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .context("wl-copy stdin")?
        .write_all(text.as_bytes())?;
    child.wait()?;
    Ok(())
}

// ------------------------------------------------------- Escape cancels

/// The Lua global holding Sokki's Escape bind while a dictation runs.
const ESCAPE_HANDLE: &str = "SOKKI_DICTATION_ESCAPE";
/// How Sokki's own bind is told apart from the person's.
const ESCAPE_DESCRIPTION: &str = "Cancel dictation (Sokki)";

/// While a dictation runs, Escape cancels it (Superwhisper does the same on
/// Omarchy). Bound in Hyprland only for that time, non-consuming: the key
/// still reaches the window, so a stale bind after a crash costs nothing
/// but a `sokki dictation cancel` that finds nothing to cancel. Skipped
/// when the person bound a bare Escape themselves. Never blocks: one worker
/// thread runs the requests in order, so an "off" never overtakes the "on"
/// before it.
pub fn escape_cancels(on: bool) {
    escape_request(on, None);
}

/// Removes the bind and waits until it is gone (at most two seconds): for
/// a process about to exit, which would take a waiting request with it.
pub fn escape_cancels_off_now() {
    let (done, wait) = std::sync::mpsc::channel();
    if escape_request(false, Some(done)) {
        let _ = wait.recv_timeout(std::time::Duration::from_secs(2));
    }
}

type EscapeJob = (bool, Option<std::sync::mpsc::Sender<()>>);

/// Queues one request; false where there is no Hyprland to ask.
fn escape_request(on: bool, done: Option<std::sync::mpsc::Sender<()>>) -> bool {
    use std::sync::{mpsc, Mutex, OnceLock};
    static WORKER: OnceLock<Mutex<mpsc::Sender<EscapeJob>>> = OnceLock::new();
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() || !have("hyprctl") {
        return false;
    }
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<EscapeJob>();
        let sokki = crate::paths::own_exe().to_string_lossy().into_owned();
        std::thread::spawn(move || {
            for (on, done) in rx {
                set_escape(on, &sokki);
                if let Some(d) = done {
                    let _ = d.send(());
                }
            }
        });
        Mutex::new(tx)
    });
    worker
        .lock()
        .map(|tx| tx.send((on, done)).is_ok())
        .unwrap_or(false)
}

fn set_escape(on: bool, sokki: &str) {
    if on && escape_taken() {
        log::info!("Escape doesn't cancel dictations: a bind of your own has it");
        return;
    }
    let lua = escape_lua(on, sokki);
    let out = Command::new("hyprctl")
        .args(["eval", &lua])
        .stdin(Stdio::null())
        .output();
    if let Ok(o) = out {
        let said = String::from_utf8_lossy(&o.stdout);
        if !o.status.success() || said.to_lowercase().contains("error") {
            log::warn!("Escape for dictation: hyprctl said {}", said.trim());
        }
    }
}

fn escape_lua(on: bool, sokki: &str) -> String {
    if on {
        // Hyprland runs the command through the shell: the path is quoted
        // for it, then the whole command for Lua.
        format!(
            "if not {h} then {h} = hl.bind(\"Escape\", hl.dsp.exec_cmd({cmd}), \
             {{ non_consuming = true, description = \"{d}\" }}) end",
            h = ESCAPE_HANDLE,
            d = ESCAPE_DESCRIPTION,
            cmd = lua_string(&format!("{} dictation cancel", shell_quote(sokki))),
        )
    } else {
        format!("if {h} then {h}:remove() {h} = nil end", h = ESCAPE_HANDLE)
    }
}

/// A bare Escape someone else bound (Sokki's own bind has its description).
fn escape_taken() -> bool {
    let Ok(out) = Command::new("hyprctl").args(["binds", "-j"]).output() else {
        return false;
    };
    escape_taken_in(&serde_json::from_slice(&out.stdout).unwrap_or_default())
}

/// Only binds of the global map count: an Escape inside a submap (say, to
/// leave a resize mode) works only there and leaves dictation alone.
fn escape_taken_in(binds: &serde_json::Value) -> bool {
    binds.as_array().is_some_and(|all| {
        all.iter().any(|b| {
            b["modmask"].as_u64() == Some(0)
                && b["key"]
                    .as_str()
                    .is_some_and(|k| k.eq_ignore_ascii_case("escape"))
                && b["submap"].as_str().unwrap_or("").is_empty()
                && b["description"].as_str() != Some(ESCAPE_DESCRIPTION)
        })
    })
}

fn lua_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn shell_quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Puts `text` on the clipboard (`wl-copy`).
pub(crate) fn copy(text: &str) -> Result<()> {
    let mut child = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .spawn()
        .context("wl-copy (wl-clipboard) is not installed")?;
    child
        .stdin
        .take()
        .context("wl-copy stdin")?
        .write_all(text.as_bytes())?;
    child.wait()?;
    Ok(())
}

/// Opens a web page in the default browser; never blocks.
pub(crate) fn open_url(url: &str) {
    spawn_detached("xdg-open", &[url]);
}

/// Starts a program and lets it run on its own (no output, not waited for).
pub(crate) fn spawn_detached(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn run(cmd: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(cmd)
        .args(args)
        .status()
        .with_context(|| format!("{cmd} is not installed"))?;
    if !status.success() {
        bail!("{cmd} failed ({status})");
    }
    Ok(())
}

/// A notification; each action is (label, sokki subcommand words), run
/// when clicked. Uses Omarchy's notifier when present, else `notify-send`.
/// Never blocks.
pub fn notify(title: &str, body: &str, actions: &[(&str, &[&str])]) {
    let sokki = crate::paths::own_exe().to_string_lossy().into_owned();
    let mut cmd;
    if have("omarchy-notification-send") {
        cmd = Command::new("omarchy-notification-send");
        cmd.args(omarchy_sender_args());
        cmd.args(["-g", "󰍬", title, body]);
        for (label, words) in actions {
            cmd.args(["--action", label, &sokki]).args(*words);
        }
    } else {
        cmd = Command::new("notify-send");
        cmd.args(["--app-name", "Sokki", title, body]);
        if !actions.is_empty() {
            // notify-send prints the chosen action; run it ourselves.
            cmd.arg("--wait");
            for (i, (label, _)) in actions.iter().enumerate() {
                cmd.arg(format!("--action={i}={label}"));
            }
        }
    }
    let actions: Vec<Vec<String>> = actions
        .iter()
        .map(|(_, w)| w.iter().map(|s| s.to_string()).collect())
        .collect();
    let omarchy = have("omarchy-notification-send");
    std::thread::spawn(move || {
        let out = cmd.stdin(Stdio::null()).stderr(Stdio::null()).output();
        if omarchy || actions.is_empty() {
            return;
        }
        let Ok(out) = out else { return };
        let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if let Some(words) = chosen.parse::<usize>().ok().and_then(|i| actions.get(i)) {
            let _ = Command::new(&sokki).args(words).status();
        }
    });
}

/// Sokki's name and icon for Omarchy's notifier. Without a name the card is
/// filed as `omarchy-action`, Omarchy's own confirmations: it breaks through
/// Do Not Disturb and, if silenced, is dropped instead of kept in the history
/// (docs/notifications.md, Omarchy 4.6.1). Unknown flags are a hard error
/// there, so only what this Omarchy's sender lists.
fn omarchy_sender_args() -> Vec<&'static str> {
    let script = std::env::var_os("PATH")
        .and_then(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join("omarchy-notification-send"))
                .find(|f| f.is_file())
        })
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default();
    sender_args_for(&script)
}

fn sender_args_for(script: &str) -> Vec<&'static str> {
    let mut args = Vec::new();
    if script.contains("--app-name") {
        args.extend(["--app-name", "Sokki"]);
    }
    if script.contains("--icon") {
        args.extend(["-i", "sokki"]);
    }
    args
}

/// Takes a notification away by its title (the question once it was
/// answered another way: a key, the bar, the CLI). Omarchy only; elsewhere
/// it times out.
pub fn dismiss(title: &str) {
    if !have("omarchy-notification-dismiss") {
        return;
    }
    let title = title.to_string();
    std::thread::spawn(move || {
        let _ = Command::new("omarchy-notification-dismiss")
            .arg(&title)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

#[cfg(test)]
mod tests {
    use super::{escape_lua, escape_taken_in, helper_knows_universal, sender_args_for};

    #[test]
    fn pastes_through_omarchy_only_where_it_can() {
        // Omarchy 4.6.1's helper.
        assert!(helper_knows_universal(
            "    --universal)\n      use_universal=true\n  hyprctl dispatch 'o.universal_paste'"
        ));
        // An older helper without the universal paste.
        assert!(!helper_knows_universal(
            "    --shift-insert)\n  wtype -M shift -k Insert"
        ));
    }

    #[test]
    fn escape_is_bound_once_and_removed_by_its_handle() {
        let on = escape_lua(true, "/usr/bin/sokki");
        assert!(on.starts_with(
            "if not SOKKI_DICTATION_ESCAPE then SOKKI_DICTATION_ESCAPE = hl.bind(\"Escape\""
        ));
        assert!(on.contains("hl.dsp.exec_cmd(\"/usr/bin/sokki dictation cancel\")"));
        assert!(on.contains("non_consuming = true"));
        assert_eq!(
            escape_lua(false, "/usr/bin/sokki"),
            "if SOKKI_DICTATION_ESCAPE then SOKKI_DICTATION_ESCAPE:remove() SOKKI_DICTATION_ESCAPE = nil end"
        );
        // A path with a quote stays one shell word inside one Lua string.
        let odd = escape_lua(true, "/opt/it's/sokki");
        assert!(
            odd.contains(r#"exec_cmd("'/opt/it'\\''s/sokki' dictation cancel")"#),
            "{odd}"
        );
    }

    #[test]
    fn only_a_global_escape_of_someone_else_takes_the_key() {
        let binds = |b: serde_json::Value| escape_taken_in(&serde_json::json!([b]));
        let own = serde_json::json!({"modmask": 0, "key": "Escape", "submap": "", "description": "Cancel dictation (Sokki)"});
        assert!(!binds(own));
        // The person's own Escape that merely names Sokki is theirs.
        assert!(binds(
            serde_json::json!({"modmask": 0, "key": "Escape", "submap": "", "description": "Close Sokki panel"})
        ));
        assert!(binds(
            serde_json::json!({"modmask": 0, "key": "escape", "submap": "", "description": ""})
        ));
        // An Escape inside a mode (here: resize) works only there.
        assert!(!binds(
            serde_json::json!({"modmask": 0, "key": "Escape", "submap": "resize", "description": ""})
        ));
        // Super + Escape is another key.
        assert!(!binds(
            serde_json::json!({"modmask": 64, "key": "Escape", "submap": ""})
        ));
    }

    #[test]
    fn names_itself_only_where_the_sender_knows_the_flags() {
        // Omarchy 4.6: both flags.
        assert_eq!(
            sender_args_for("  --app-name) app_name=$val ;;\n  -i | --icon) app_icon=$val ;;"),
            ["--app-name", "Sokki", "-i", "sokki"]
        );
        // Omarchy 4.0: the name only.
        assert_eq!(sender_args_for("  --app-name)\n"), ["--app-name", "Sokki"]);
        // An older sender errors on unknown flags: none.
        assert!(sender_args_for("usage: omarchy-notification-send <headline>").is_empty());
    }
}
