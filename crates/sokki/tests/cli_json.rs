//! The `sokki` binary's index commands on made-up data (macOS layout),
//! checked by their JSON. Runs the real binary (macOS and Windows, which
//! share the app layout).
#![cfg(any(target_os = "macos", windows))]

use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sokki-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Run {
    code: i32,
    out: String,
    err: String,
}

fn sokki(root: &Path, args: &[&str], stdin: Option<&str>) -> Run {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sokki"));
    c.args(args)
        .env("SOKKI_DATA_DIR", root)
        .env("SOKKI_SETTINGS", root.join("settings_store.json"))
        .env("SOKKI_SOCKET", root.join("no.sock"))
        .env_remove("SOKKI_SCOPE")
        .env_remove("SOKKI_HOOK")
        .env_remove("SOKKI_APP_DATA")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    if let Some(text) = stdin {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    let o = child.wait_with_output().unwrap();
    Run {
        code: o.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&o.stdout).into(),
        err: String::from_utf8_lossy(&o.stderr).into(),
    }
}

fn json(r: &Run) -> Value {
    assert_eq!(r.code, 0, "stderr: {}", r.err);
    serde_json::from_str(r.out.trim()).unwrap_or_else(|e| panic!("{e}: {}", r.out))
}

#[test]
fn the_index_commands_answer_in_json() {
    let root = dir("json");
    sokki_index::fixtures::write(&root).unwrap();
    let m0 = sokki_index::fixtures::MEETINGS[0];

    let s = json(&sokki(&root, &["search", "Vertrag", "--json"], None));
    for k in [
        "query",
        "filters_applied",
        "results",
        "next_cursor",
        "truncated",
        "est_tokens",
    ] {
        assert!(s.get(k).is_some(), "missing {k}: {s}");
    }
    assert_eq!(s["query"], "Vertrag");
    let first = &s["results"][0];
    assert!(
        first["cite"]
            .as_str()
            .unwrap()
            .starts_with(&format!("m:{m0}")),
        "{s}"
    );
    for k in ["cite", "speaker", "person_id", "name_confirmed", "text"] {
        assert!(first.get(k).is_some(), "result without {k}");
    }

    // Filters show up in filters_applied; unknown flags fail loudly.
    let f = json(&sokki(
        &root,
        &[
            "search",
            "Druckerei",
            "--person",
            "me",
            "--since",
            "2026-11-01",
            "--json",
        ],
        None,
    ));
    assert_eq!(f["filters_applied"]["person"], "me");
    assert_eq!(f["filters_applied"]["since"], "2026-11-01");
    let bad = sokki(&root, &["search", "Druckerei", "--persn", "me"], None);
    assert_ne!(bad.code, 0);
    assert!(bad.err.contains("unknown flag --persn"), "{}", bad.err);
    let bad = sokki(&root, &["tasks", "--since", "soon"], None);
    assert_ne!(bad.code, 0);

    // Zero results name the filter to relax.
    let z = json(&sokki(
        &root,
        &["search", "Landingpage", "--app", "Zoom", "--json"],
        None,
    ));
    assert!(z["results"].as_array().unwrap().is_empty());
    assert!(z["hint"].as_str().unwrap().contains("--app"), "{z}");

    // get, around a moment.
    let g = json(&sokki(
        &root,
        &["get", &format!("m:{m0}@01:05"), "--window", "20s", "--json"],
        None,
    ));
    assert_eq!(g["results"].as_array().unwrap().len(), 3, "{g}");
    let whole = json(&sokki(&root, &["get", m0, "--json"], None));
    assert_eq!(whole["source"]["title"], "Rahmenvertrag Druckerei");
    assert_eq!(whole["tasks"].as_array().unwrap().len(), 2);

    // Lists.
    let m = json(&sokki(&root, &["meetings", "--json"], None));
    assert_eq!(m["results"].as_array().unwrap().len(), 3);
    let t = json(&sokki(&root, &["tasks", "--owner", "me", "--json"], None));
    assert_eq!(t["results"][0]["text"], "Angebot der Druckerei prüfen");
    assert_eq!(t["results"][0]["evidence"]["verified"], true);
    let d = json(&sokki(
        &root,
        &["decisions", "--query", "Landingpage", "--json"],
        None,
    ));
    assert_eq!(d["results"].as_array().unwrap().len(), 1);
    let p = json(&sokki(&root, &["people", "--json"], None));
    assert_eq!(p["results"][0]["person_id"], "me");
    let st = json(&sokki(&root, &["index", "status", "--json"], None));
    assert_eq!(st["meetings"], 3);
    assert_eq!(st["dictations"], 2);
    assert!(st.get("agent_access").is_none(), "no gate any more");

    // Everything is readable: dictations and transcripts too.
    let d = json(&sokki(
        &root,
        &["search", "Steuererklärung", "--json"],
        None,
    ));
    assert_eq!(d["results"][0]["cite"], "d:1");
    let g = json(&sokki(&root, &["get", "d:1", "--json"], None));
    assert_eq!(g["results"][0]["target_app"], "Notes");
    let k = json(&sokki(
        &root,
        &[
            "search",
            "Kündigungsfrist",
            "--section",
            "transcript",
            "--json",
        ],
        None,
    ));
    assert_eq!(k["results"].as_array().unwrap().len(), 1);

    // Plain SQL, read-only, on the stable views.
    let path = sokki(&root, &["db", "path"], None);
    assert_eq!(path.code, 0, "{}", path.err);
    assert_eq!(path.out.trim(), root.join("index.sqlite").to_string_lossy());
    let q = json(&sokki(
        &root,
        &["sql", "SELECT t.cite, t.speaker FROM segments_tri JOIN turns t ON t.segment_id = segments_tri.rowid WHERE segments_tri MATCH 'vertrag'", "--json"],
        None,
    ));
    assert_eq!(q["rows"][0]["cite"], format!("m:{m0}@00:05"));
    assert_eq!(q["rows"][0]["speaker"], "Jana Beispiel");
    let views = json(&sokki(&root, &["sql", "SELECT (SELECT count(*) FROM meetings) AS m, (SELECT count(*) FROM tasks WHERE status = 'open') AS t, (SELECT count(*) FROM dictations) AS d", "--json"], None));
    assert_eq!(
        (
            views["rows"][0]["m"].as_i64(),
            views["rows"][0]["t"].as_i64(),
            views["rows"][0]["d"].as_i64()
        ),
        (Some(3), Some(4), Some(2))
    );
    // Speakers join on meetings.id, like every other view.
    let who = json(&sokki(
        &root,
        &["sql", "SELECT p.speaker, p.person_id, p.is_me, p.channel, p.talk_ms FROM meetings m JOIN meeting_people p ON p.meeting_id = m.id WHERE m.title = 'Rahmenvertrag Druckerei' ORDER BY p.talk_ms DESC", "--json"],
        None,
    ));
    let speakers: Vec<(&str, Option<&str>, i64, &str)> = who["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["speaker"].as_str().unwrap(),
                r["person_id"].as_str(),
                r["is_me"].as_i64().unwrap(),
                r["channel"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        speakers,
        vec![
            ("Jana Beispiel", Some("jana-beispiel"), 0, "system"),
            ("Ich", Some("me"), 1, "mic"),
            ("Speaker 3", None, 0, "system"),
        ],
        "{who}"
    );
    // The calendar event: title, series, agenda on the meeting; its guests with who spoke.
    let ev = json(&sokki(&root, &["sql", "SELECT calendar_title, series_id, agenda FROM meetings WHERE title = 'Rahmenvertrag Druckerei'", "--json"], None));
    assert_eq!(
        ev["rows"][0]["calendar_title"], "Jour fixe Druckerei",
        "{ev}"
    );
    assert_eq!(ev["rows"][0]["series_id"], "fixture-series-druckerei");
    assert!(ev["rows"][0]["agenda"]
        .as_str()
        .unwrap()
        .contains("Kündigungsfrist"));
    let inv = json(&sokki(
        &root,
        &["sql", "SELECT i.name, i.email, i.person_id, i.is_me, i.is_organizer, i.status, i.spoke FROM meetings m JOIN meeting_invitees i ON i.meeting_id = m.id WHERE m.title = 'Rahmenvertrag Druckerei' ORDER BY i.name", "--json"],
        None,
    ));
    let guests: Vec<(String, String, Option<String>, i64, i64, String, i64)> = inv["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["name"].as_str().unwrap().to_string(),
                r["email"].as_str().unwrap().to_string(),
                r["person_id"].as_str().map(str::to_string),
                r["is_me"].as_i64().unwrap(),
                r["is_organizer"].as_i64().unwrap(),
                r["status"].as_str().unwrap().to_string(),
                r["spoke"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        guests,
        vec![
            (
                "Ich".into(),
                "ich@example.com".into(),
                Some("me".into()),
                1,
                1,
                "accepted".into(),
                1
            ),
            (
                "Jana Beispiel".into(),
                "jana@example.com".into(),
                Some("jana-beispiel".into()),
                0,
                0,
                "accepted".into(),
                1
            ),
            (
                "Uwe Absage".into(),
                "uwe@example.net".into(),
                Some("uwe-absage".into()),
                0,
                0,
                "declined".into(),
                0
            ),
        ],
        "the room is no guest; {inv}"
    );
    // A saved guest list without its event: guests, no calendar title.
    let saved = json(&sokki(&root, &["sql", "SELECT m.calendar_title, i.name, i.email, i.spoke FROM meetings m JOIN meeting_invitees i ON i.meeting_id = m.id WHERE m.title = 'Herbstaktion' ORDER BY i.name", "--json"], None));
    assert_eq!(saved["rows"].as_array().unwrap().len(), 2, "{saved}");
    assert!(saved["rows"][0]["calendar_title"].is_null());
    assert_eq!(saved["rows"][1]["name"], "Tom Muster");
    assert_eq!(saved["rows"][1]["email"], "tom@example.org");
    assert_eq!(saved["rows"][1]["spoke"], 1);
    // An address from the voice profiles on the person.
    let jana = json(&sokki(
        &root,
        &[
            "sql",
            "SELECT email FROM people WHERE person_id = 'jana-beispiel'",
            "--json",
        ],
        None,
    ));
    assert_eq!(jana["rows"][0]["email"], "jana@example.com");
    // A due date from the task's words, from the meeting's day (Tuesday 3 Nov 2026).
    let due = json(&sokki(
        &root,
        &[
            "sql",
            "SELECT text, due_date, due_text FROM tasks WHERE due_date IS NOT NULL",
            "--json",
        ],
        None,
    ));
    assert_eq!(due["rows"].as_array().unwrap().len(), 1, "{due}");
    assert_eq!(due["rows"][0]["due_date"], "2026-11-06");
    assert_eq!(due["rows"][0]["due_text"], "bis Freitag");
    let by = json(&sokki(
        &root,
        &[
            "tasks",
            "--due-by",
            "2026-11-30",
            "--status",
            "all",
            "--json",
        ],
        None,
    ));
    assert_eq!(by["results"].as_array().unwrap().len(), 1, "{by}");
    assert_eq!(by["results"][0]["due"], "2026-11-06");
    let bad = sokki(&root, &["tasks", "--due-by", "soon"], None);
    assert_ne!(bad.code, 0);
    assert!(bad.err.contains("--due-by"), "{}", bad.err);
    let write = sokki(&root, &["sql", "DELETE FROM sources"], None);
    assert_ne!(write.code, 0, "read-only");
    let limited = json(&sokki(
        &root,
        &["sql", "SELECT * FROM turns", "--max-rows", "2", "--json"],
        None,
    ));
    assert_eq!(limited["rows"].as_array().unwrap().len(), 2);
    assert_eq!(limited["truncated"], true);
    let schema = json(&sokki(&root, &["db", "schema", "--json"], None));
    assert_eq!(schema["schema"], sokki_index::db::SCHEMA.to_string());

    // Write-back.
    let a = json(&sokki(
        &root,
        &["note", "append", m0, "--section", "CRM", "--json"],
        Some("Kunde: Druckerei Muster\n"),
    ));
    assert_eq!(a["ok"], true);
    let crm = json(&sokki(
        &root,
        &["search", "Druckerei Muster", "--section", "crm", "--json"],
        None,
    ));
    assert_eq!(crm["results"].as_array().unwrap().len(), 1, "{crm}");
    let i = json(&sokki(
        &root,
        &[
            "item",
            "add",
            m0,
            "--kind",
            "custom:risk",
            "--text",
            "Vertrag läuft aus",
            "--quote",
            "läuft im März aus",
            "--at",
            "00:10",
            "--json",
        ],
        None,
    ));
    assert_eq!(i["cite"], format!("m:{m0}@00:05"));
    let no_text = sokki(
        &root,
        &[
            "item",
            "add",
            m0,
            "--kind",
            "custom:risk",
            "--quote",
            "läuft im März aus",
            "--at",
            "00:10",
        ],
        None,
    );
    assert!(no_text.err.contains("--text is needed"), "{}", no_text.err);
    let wrong = sokki(
        &root,
        &[
            "item",
            "add",
            m0,
            "--kind",
            "custom:risk",
            "--text",
            "x",
            "--quote",
            "nie gesagt",
            "--at",
            "00:10",
        ],
        None,
    );
    assert_ne!(wrong.code, 0);
    assert!(wrong.err.contains("not in the transcript"), "{}", wrong.err);

    // Every read was logged, without content.
    let log = std::fs::read_to_string(root.join("agent-access.log")).unwrap();
    assert!(log.lines().count() >= 8);
    assert!(
        !log.contains("Kündigungsfrist beträgt"),
        "the log holds no transcript text"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn config_keeps_types_and_hides_secrets() {
    let root = dir("config");
    sokki_index::fixtures::write(&root).unwrap();
    let path = root.join("settings_store.json");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    v["settings"]["meetings"]["keep_audio_days"] = Value::from(7);
    v["settings"]["meetings"]["gmail_token"] = Value::from("abc");
    std::fs::write(&path, serde_json::to_string(&v).unwrap()).unwrap();
    assert!(sokki(&root, &["config", "agent_access"], None)
        .err
        .contains("no setting agent_access"));
    let all = sokki(&root, &["config"], None);
    assert!(
        all.out.contains("meetings.gmail_token = \"(hidden)\""),
        "{}",
        all.out
    );
    assert!(!all.out.contains("abc"));
    assert_eq!(
        sokki(&root, &["config", "meetings.keep_audio_days", "30"], None).code,
        0
    );
    assert_ne!(
        sokki(&root, &["config", "meetings.keep_audio_days", "soon"], None).code,
        0
    );
    assert_ne!(
        sokki(&root, &["config", "meetings.keep_audio_days", "2.5"], None).code,
        0
    );
    let typo = sokki(&root, &["config", "meetings.keep_audio_dayz", "3"], None);
    assert!(typo.err.contains("did you mean"), "{}", typo.err);
    assert_eq!(
        sokki(&root, &["config", "meetings.keep_audio_days"], None)
            .out
            .trim(),
        "30"
    );
    // Screen video retention: default 90 days, configurable via CLI (including 0 = forever).
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    v["settings"]["meetings"]["keep_video_days"] = Value::from(90);
    std::fs::write(&path, serde_json::to_string(&v).unwrap()).unwrap();
    assert_eq!(
        sokki(&root, &["config", "meetings.keep_video_days"], None)
            .out
            .trim(),
        "90"
    );
    assert_eq!(
        sokki(&root, &["config", "meetings.keep_video_days", "30"], None).code,
        0
    );
    assert_eq!(
        sokki(&root, &["config", "meetings.keep_video_days"], None)
            .out
            .trim(),
        "30"
    );
    assert_eq!(
        sokki(&root, &["config", "meetings.keep_video_days", "0"], None).code,
        0
    );
    assert_eq!(
        sokki(&root, &["config", "meetings.keep_video_days"], None)
            .out
            .trim(),
        "0"
    );
    assert_ne!(
        sokki(&root, &["config", "meetings.keep_video_days", "-5"], None).code,
        0
    );
    assert_ne!(
        sokki(
            &root,
            &["config", "meetings.keep_video_days", "never"],
            None
        )
        .code,
        0
    );
    assert_ne!(
        sokki(&root, &["config", "meetings.keep_video_days", "1.5"], None).code,
        0
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cleanup_says_what_is_missing() {
    let root = dir("cleanup");
    let r = sokki(&root, &["cleanup"], Some("  \n"));
    assert_eq!(r.code, 1);
    assert!(r.err.contains("usage: sokki cleanup"), "{}", r.err);

    // No model in this data folder: the text must not come back as if clean.
    let r = sokki(&root, &["cleanup"], Some("also ähm hallo"));
    assert_eq!(r.code, 1);
    assert!(r.err.contains("isn't downloaded yet"), "{}", r.err);
    assert_eq!(r.out, "");

    // A misspelled --local must not pass as "send it where dictations go".
    let r = sokki(&root, &["cleanup", "--lokal"], Some("also ähm hallo"));
    assert_eq!(r.code, 1);
    assert!(r.err.contains("unknown flag --lokal"), "{}", r.err);
    let r = sokki(
        &root,
        &["cleanup", "--local", "--web"],
        Some("also ähm hallo"),
    );
    assert_eq!(r.code, 1);
    assert!(r.err.contains("pick one"), "{}", r.err);
    let r = sokki(&root, &["cleanup", "--help"], None);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("--web"), "{}", r.out);

    // Dictations go to Claude Code; --local must not, not even as a fallback.
    std::fs::write(
        root.join("settings_store.json"),
        r#"{"settings":{"dictation_cleanup_cli":true}}"#,
    )
    .unwrap();
    let r = sokki(&root, &["cleanup", "--local"], Some("also ähm hallo"));
    assert_eq!(r.code, 1);
    assert!(r.err.contains("isn't downloaded yet"), "{}", r.err);
    let _ = std::fs::remove_dir_all(&root);
}

/// A stand-in `claude` (scripts/fake-llm-cli, a shell script) in
/// `root/bin`, its calls logged to `root/bin/calls.log`.
#[cfg(unix)]
fn fake_claude(root: &Path, mode: &str) -> PathBuf {
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-llm-cli");
    std::fs::copy(script, bin.join("claude")).unwrap();
    std::fs::write(bin.join("fake-cli-mode"), mode).unwrap();
    bin.join("claude")
}

#[cfg(unix)]
fn ask_with(root: &Path, args: &[&str], cli: &Path) -> Run {
    with_cli(root, args, cli, None)
}

/// Runs `sokki` with the stand-in as its only CLI; `input`: a file in
/// `root` for stdin.
#[cfg(unix)]
fn with_cli(root: &Path, args: &[&str], cli: &Path, input: Option<&str>) -> Run {
    let settings = serde_json::json!({"settings": {"meetings": {
        "llm_provider": "claude_cli",
        "cli_path": cli.to_string_lossy(),
        // An Ollama that isn't there: asking it must not happen.
        "llm_base_url": "http://127.0.0.1:9",
    }}});
    std::fs::write(root.join("settings_store.json"), settings.to_string()).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_sokki"));
    c.args(args)
        .env("SOKKI_DATA_DIR", root)
        .env("SOKKI_SETTINGS", root.join("settings_store.json"))
        .env("SOKKI_SOCKET", root.join("no.sock"))
        .env("SOKKI_CLI_DIRS", cli.parent().unwrap())
        // No real `claude` anywhere this test looks.
        .env("HOME", root)
        .env("PATH", "/usr/bin:/bin")
        .env("SOKKI_APP_BIN", root.join("no-app/Contents/MacOS/sokki"))
        .env_remove("SOKKI_MODEL")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("SOKKI_APP_DATA")
        .stdin(match input {
            Some(f) => std::fs::File::open(root.join(f)).unwrap().into(),
            None => Stdio::null(),
        });
    let o = c.output().unwrap();
    Run {
        code: o.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&o.stdout).into(),
        err: String::from_utf8_lossy(&o.stderr).into(),
    }
}

#[cfg(unix)]
#[test]
fn cleanup_goes_on_when_the_search_for_misheard_words_fails() {
    // The stand-in answers the search with a summary, not a list of fixes.
    let root = dir("cleanup-web");
    let cli = fake_claude(&root, "ok");
    std::fs::write(root.join("in.txt"), "also ähm hallo Jonas").unwrap();
    let r = with_cli(&root, &["cleanup", "--web", "--json"], &cli, Some("in.txt"));
    assert_eq!(r.code, 0, "stderr: {}", r.err);
    assert!(r.err.contains("stay as heard"), "{}", r.err);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert!(v["web_error"]
        .as_str()
        .unwrap()
        .contains("no list of fixes"));
    assert_eq!(v["text"], "[cleaned] also ähm hallo Jonas");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn ask_uses_the_model_set_for_summaries() {
    // Sokki writes summaries with Claude Code: `sokki ask` asks it too,
    // not Ollama (it said "model 'qwen3.5:9b' not found" before).
    let root = dir("ask-cli");
    let cli = fake_claude(&root, "ok");
    let r = ask_with(&root, &["ask", "Wie", "heißt", "das", "Testprojekt?"], &cli);
    assert_eq!(r.code, 0, "stderr: {}", r.err);
    assert_eq!(r.out.trim(), "Fake meeting about the test");
    let calls = std::fs::read_to_string(cli.with_file_name("calls.log")).unwrap();
    assert!(calls.starts_with("claude "), "{calls}");

    // --local: the built-in model only, never the CLI, not even as a
    // fallback (here it isn't downloaded, so that is the error).
    std::fs::remove_file(cli.with_file_name("calls.log")).unwrap();
    let r = ask_with(&root, &["ask", "--local", "Hallo"], &cli);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("isn't downloaded yet"), "{}", r.err);
    assert_eq!(r.out, "");
    assert!(!cli.with_file_name("calls.log").exists());

    // Signed out, no built-in model to stand in: a plain fix, non-zero exit.
    std::fs::write(cli.with_file_name("fake-cli-mode"), "logged_out").unwrap();
    let r = ask_with(&root, &["ask", "Hallo"], &cli);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains("Claude Code isn't signed in: run `claude` and type /login"),
        "{}",
        r.err
    );
    assert_eq!(r.out, "");

    // The built-in model is there to stand in, but its server isn't (no
    // app here): the error names both, the CLI's fix first.
    let llm_dir = root.join("meeting-models/llm");
    std::fs::create_dir_all(&llm_dir).unwrap();
    for f in sokki_engine::llm::BUILTIN_MODEL.files() {
        std::fs::File::create(llm_dir.join(f.file))
            .unwrap()
            .set_len(f.size)
            .unwrap();
    }
    let r = ask_with(&root, &["ask", "Hallo"], &cli);
    assert_eq!(r.code, 1);
    assert!(
        r.err.contains("Claude Code isn't signed in: run `claude` and type /login; the built-in model couldn't answer instead"),
        "{}",
        r.err
    );
    std::fs::remove_dir_all(root.join("meeting-models")).unwrap();

    // Not installed at the saved path, none elsewhere.
    let r = ask_with(&root, &["ask", "Hallo"], &root.join("nowhere/claude"));
    assert_eq!(r.code, 1);
    assert!(r.err.contains("Claude Code isn't installed"), "{}", r.err);
    let _ = std::fs::remove_dir_all(&root);
}
