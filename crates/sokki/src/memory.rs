//! `sokki search`, `get`, `meetings`, `tasks`, `decisions`, `people`,
//! `index`, `db`, `sql`, `note append` and `item add`: everything Sokki
//! recorded, for scripts, hooks and agents, transcripts and dictations
//! included. They read `index.sqlite` directly (brought up to date first),
//! so they work while Sokki is closed; `sokki sql` and any `sqlite3` read it
//! with plain SQL. Whatever a cloud agent reads leaves the computer. Every
//! read through these commands is logged locally (time, caller, command,
//! ids returned; no content).

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use sokki_index::query::{self, GetOpts, ListOpts, Mode, SearchOpts};
use sokki_index::{Index, Paths};
use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;

use crate::args::Args;

/// What the platform provides.
pub struct Env {
    pub paths: Paths,
    /// `agent-access.log`.
    pub audit_log: PathBuf,
}

pub const HELP: &str = "\
Searching what Sokki recorded (everything, transcripts and dictations included):
  sokki search QUERY [--person P] [--tag TAG] [--since 14d|DATE] [--until DATE] [--kind meeting|notes|dictation]
                     [--app APP] [--section transcript|summary|decisions|tasks|notes|NAME]
                     [--mode both|words|trigram] [-n 10] [--max-tokens 4000] [--cursor C] [--json]
  sokki get ID[@mm:ss] [--window 2m] [--max-tokens 4000] [--cursor C] [--json]
                     ID: m:<meeting>, n:<meeting> (own notes), d:<dictation>
  sokki meetings [--person P] [--tag TAG] [--since …] [--until …] [--app APP] [-n 20] [--json]
  sokki tasks [--owner me|NAME] [--status open|done|all] [--due-by DATE|today|7d] [--person P] [--tag TAG] [--since …] [--json]
  sokki decisions [--since …] [--query TEXT] [--person P] [--tag TAG] [--json]
  sokki people [--tag TAG] [--json]
  sokki tag PERSON TAG [TAG…] [--json]                        add tag(s) to a person
  sokki untag PERSON TAG [TAG…] [--json]                      remove manual tag(s) from a person
  sokki index status|rebuild [--json]
  sokki db path|schema [--json]                               the SQLite file, its tables and views
  sokki sql \"SELECT …\" [--max-rows 500] [--json]            read-only SQL on it
Writing back (for hooks):
  sokki note append ID --section NAME [--replace]          the text comes from stdin
  sokki item add ID --kind custom:NAME --text T --quote \"…\" --at mm:ss [--owner NAME] [--json]
";

const LIST_FLAGS: [&str; 8] = [
    "--person",
    "--tag",
    "--since",
    "--until",
    "--app",
    "-n",
    "--cursor",
    "--max-tokens",
];

pub(crate) fn open(env: &Env) -> Result<Index> {
    let ix = Index::open(&env.paths.index)?;
    match sokki_index::sync(&ix, &env.paths) {
        Ok(r) => {
            for e in &r.errors {
                eprintln!("sokki: not indexed: {e}");
            }
        }
        Err(e) => eprintln!("sokki: the index may be behind: {e:#}"),
    }
    Ok(ix)
}

fn list_opts(a: &Args, n: usize) -> Result<ListOpts> {
    let now = sokki_index::time::now_ms();
    Ok(ListOpts {
        person: a.get("--person").map(str::to_string),
        tag: a.get("--tag").map(str::to_string),
        since_ms: a
            .get("--since")
            .map(|s| sokki_index::time::parse_since(s, now))
            .transpose()?,
        until_ms: a
            .get("--until")
            .map(|s| sokki_index::time::parse_until(s, now))
            .transpose()?,
        app: a.get("--app").map(str::to_string),
        n: a.number("-n", n)?,
        cursor: a.number("--cursor", 0)?,
        max_tokens: a.number("--max-tokens", 4000)?,
        shown: a.shown(&["-n", "--cursor", "--max-tokens"]),
    })
}

/// The program that ran us (`claude`, `node`, `zsh` …), for the audit log.
#[cfg(windows)]
fn caller() -> String {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let me = std::process::id();
    let mut names = std::collections::HashMap::new();
    let mut parent = None;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return String::new();
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            if e.th32ProcessID == me {
                parent = Some(e.th32ParentProcessID);
            }
            names.insert(e.th32ProcessID, name);
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    let Some(ppid) = parent else {
        return String::new();
    };
    names
        .get(&ppid)
        .map(|n| n.trim_end_matches(".exe").to_string())
        .unwrap_or_else(|| ppid.to_string())
}

#[cfg(unix)]
fn caller() -> String {
    let ppid = unsafe { libc::getppid() };
    std::process::Command::new("ps")
        .args(["-o", "comm=", "-p", &ppid.to_string()])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| s.rsplit('/').next().unwrap_or(&s).to_string())
        .unwrap_or_else(|| ppid.to_string())
}

/// One line per read: when, who asked, what, which ids came back.
fn audit(env: &Env, cmd: &str, out: &Value) {
    let mut ids: Vec<String> = Vec::new();
    if let Some(r) = out["results"].as_array() {
        for v in r {
            if let Some(c) = v["cite"].as_str() {
                ids.push(c.to_string());
            }
        }
    }
    if let Some(c) = out["source"]["cite"].as_str() {
        ids.insert(0, c.to_string());
    }
    log_access(
        env,
        &caller(),
        cmd,
        &out["query"],
        &out["filters_applied"],
        ids,
    );
}

/// One line in `agent-access.log`. No content: the ids only.
pub(crate) fn log_access(
    env: &Env,
    caller: &str,
    cmd: &str,
    query: &Value,
    filters: &Value,
    ids: Vec<String>,
) {
    let line = json!({
        "at": sokki_index::time::local_rfc3339(sokki_index::time::now_ms()),
        "caller": caller,
        "cmd": cmd,
        "query": query,
        "filters": filters,
        "ids": ids,
    });
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&env.audit_log)
    {
        let _ = writeln!(f, "{line}");
    }
}

fn print_json(v: &Value) -> Result<()> {
    println!("{}", serde_json::to_string(v)?);
    Ok(())
}

fn one_line(s: &str, max: usize) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > max {
        format!("{}…", s.chars().take(max).collect::<String>())
    } else {
        s
    }
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn footer(out: &Value) {
    if let Some(c) = out["next_cursor"].as_str() {
        println!("… more: add --cursor {c}");
    }
    if let Some(h) = out["hint"].as_str() {
        println!("{h}");
    }
}

/// Runs one index command. `words` starts with the command name.
pub fn run(env: &Env, words: &[&str]) -> Result<()> {
    let cmd = words.first().copied().unwrap_or("");
    let rest = &words[1..];
    match cmd {
        "search" => search(env, rest),
        "get" => get(env, rest),
        "meetings" => meetings(env, rest),
        "tasks" => items(env, rest, "task"),
        "decisions" => items(env, rest, "decision"),
        "people" => people(env, rest),
        "tag" => edit_tags(env, rest, true),
        "untag" => edit_tags(env, rest, false),
        "index" => index(env, rest),
        "db" => db(env, rest),
        "sql" => sql(env, rest),
        "note" => note(env, rest),
        "item" => item(env, rest),
        _ => bail!("unknown command {cmd}"),
    }
}

fn search(env: &Env, words: &[&str]) -> Result<()> {
    let mut values: Vec<&str> = LIST_FLAGS.to_vec();
    values.extend(["--kind", "--section", "--mode"]);
    let a = Args::parse("search", words, &values, &["--json"])?;
    let query = a.pos.join(" ");
    if query.trim().is_empty() {
        bail!("usage: sokki search QUERY [flags]   (sokki help)");
    }
    let kind = a.get("--kind").map(str::to_string);
    if let Some(k) = &kind {
        if !matches!(k.as_str(), "meeting" | "notes" | "dictation") {
            bail!("--kind is meeting, notes or dictation, not {k:?}");
        }
    }
    let o = SearchOpts {
        query,
        kind,
        section: a.get("--section").map(str::to_string),
        mode: a
            .get("--mode")
            .map(Mode::parse)
            .transpose()?
            .unwrap_or(Mode::Both),
        list: list_opts(&a, 10)?,
    };
    let ix = open(env)?;
    let out = query::search(&ix, &o)?;
    audit(env, "search", &out);
    if a.on("--json") {
        return print_json(&out);
    }
    for r in out["results"].as_array().into_iter().flatten() {
        let who = match r["speaker"].as_str() {
            Some(s) => format!("{s}: "),
            None => format!("[{}] ", str_of(&r["section"])),
        };
        println!(
            "{}  {who}{}",
            str_of(&r["cite"]),
            one_line(str_of(&r["text"]), 220)
        );
    }
    footer(&out);
    Ok(())
}

fn get(env: &Env, words: &[&str]) -> Result<()> {
    let a = Args::parse(
        "get",
        words,
        &["--window", "--max-tokens", "--cursor"],
        &["--json"],
    )?;
    let [id] = a.pos.as_slice() else {
        bail!(
            "usage: sokki get ID[@mm:ss] [--window 2m]   (ID from sokki search or sokki meetings)"
        );
    };
    let o = GetOpts {
        at_ms: None,
        window_ms: a
            .get("--window")
            .map(sokki_index::time::parse_span)
            .transpose()?
            .unwrap_or(120_000),
        max_tokens: a.number("--max-tokens", 4000)?,
        cursor: a.number("--cursor", 0)?,
    };
    let ix = open(env)?;
    let out = query::get(&ix, id, &o)?;
    audit(env, "get", &out);
    if a.on("--json") {
        return print_json(&out);
    }
    let s = &out["source"];
    println!(
        "{}  {}  {}",
        str_of(&s["cite"]),
        str_of(&s["date"]),
        s["title"].as_str().unwrap_or("(no title)")
    );
    if let Some(p) = out["people"].as_array().filter(|p| !p.is_empty()) {
        let names: Vec<&str> = p.iter().map(|p| str_of(&p["speaker"])).collect();
        println!("People: {}", names.join(", "));
    }
    if let Some(secs) = out["sections"].as_object() {
        for (name, lines) in secs {
            println!("\n## {name}");
            for l in lines.as_array().into_iter().flatten() {
                println!("- {}", str_of(&l["text"]));
            }
        }
    }
    for (title, key) in [
        ("Decisions", "decisions"),
        ("Tasks", "tasks"),
        ("Items", "items"),
    ] {
        if let Some(list) = out[key].as_array().filter(|l| !l.is_empty()) {
            println!("\n## {title}");
            for i in list {
                let owner = i["owner"]
                    .as_str()
                    .map(|o| format!("{o}: "))
                    .unwrap_or_default();
                let cite = i["evidence"]["cite"]
                    .as_str()
                    .map(|c| format!("  ({c})"))
                    .unwrap_or_default();
                println!("- {owner}{}{cite}", str_of(&i["text"]));
            }
        }
    }
    if let Some(d) = out["results"].as_array().filter(|r| !r.is_empty()) {
        if out["source"]["kind"] == "dictation" {
            let r = &d[0];
            println!("{}", r["cleaned"].as_str().unwrap_or(str_of(&r["raw"])));
        } else {
            println!("\n## Transcript");
            for t in d {
                println!(
                    "[{}] {}: {}",
                    str_of(&t["at"]),
                    str_of(&t["speaker"]),
                    str_of(&t["text"])
                );
            }
        }
    }
    if let Some(h) = out["transcript_hidden"].as_str() {
        println!("\n({h})");
    }
    footer(&out);
    Ok(())
}

fn meetings(env: &Env, words: &[&str]) -> Result<()> {
    let a = Args::parse("meetings", words, &LIST_FLAGS, &["--json"])?;
    if !a.pos.is_empty() {
        bail!(
            "sokki meetings takes no words; to search: sokki search {}",
            a.pos.join(" ")
        );
    }
    let ix = open(env)?;
    let out = query::meetings(&ix, &list_opts(&a, 20)?)?;
    audit(env, "meetings", &out);
    if a.on("--json") {
        return print_json(&out);
    }
    for m in out["results"].as_array().into_iter().flatten() {
        let mins = (m["duration_s"].as_f64().unwrap_or(0.0) / 60.0).round();
        let people: Vec<&str> = m["people"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| str_of(&p["name"]))
            .collect();
        println!(
            "{}  {}  {:>3} min  {}  ({})",
            str_of(&m["id"]),
            str_of(&m["date"]).get(..16).unwrap_or(""),
            mins,
            m["title"].as_str().unwrap_or("(no title)"),
            people.join(", ")
        );
    }
    footer(&out);
    Ok(())
}

fn items(env: &Env, words: &[&str], kind: &str) -> Result<()> {
    let mut values: Vec<&str> = LIST_FLAGS.to_vec();
    if kind == "task" {
        values.extend(["--owner", "--status", "--due-by"]);
    } else {
        values.push("--query");
    }
    let cmd = if kind == "task" { "tasks" } else { "decisions" };
    let a = Args::parse(cmd, words, &values, &["--json"])?;
    if !a.pos.is_empty() {
        bail!("sokki {cmd} takes flags only (sokki help)");
    }
    let status = match a.get("--status") {
        None | Some("open") if kind == "task" => Some("open"),
        Some("done") => Some("done"),
        Some("all") | None => None,
        Some(s) => bail!("--status is open, done or all, not {s:?}"),
    };
    let due_by = a.get("--due-by").map(due_day).transpose()?;
    let ix = open(env)?;
    let out = query::items(
        &ix,
        kind,
        a.get("--owner"),
        status,
        a.get("--query"),
        due_by.as_deref(),
        &list_opts(&a, 50)?,
    )?;
    audit(env, cmd, &out);
    if a.on("--json") {
        return print_json(&out);
    }
    for i in out["results"].as_array().into_iter().flatten() {
        let mark = match i["status"].as_str() {
            Some("done") => "[x] ",
            Some(_) => "[ ] ",
            None => "- ",
        };
        let owner = i["owner"]
            .as_str()
            .map(|o| format!("{o}: "))
            .unwrap_or_default();
        let cite = i["evidence"]["cite"].as_str().unwrap_or(str_of(&i["cite"]));
        let due = i["due"]
            .as_str()
            .map(|d| format!("due {d}, "))
            .unwrap_or_default();
        println!(
            "{mark}{owner}{}  ({due}{cite}, {})",
            str_of(&i["text"]),
            str_of(&i["date"]).get(..10).unwrap_or("")
        );
    }
    footer(&out);
    Ok(())
}

/// `--due-by`: YYYY-MM-DD, today, tomorrow, or a number of days ahead
/// ("7d"), as the day it means.
pub(crate) fn due_day(s: &str) -> Result<String> {
    let today = chrono::Local::now().date_naive();
    let day = match s {
        "today" => today,
        "tomorrow" => today + chrono::Duration::days(1),
        d if d.ends_with('d') && d[..d.len() - 1].parse::<i64>().is_ok() => {
            today + chrono::Duration::days(d[..d.len() - 1].parse::<i64>()?)
        }
        d => chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| {
            anyhow::anyhow!(
                "--due-by is YYYY-MM-DD, today, tomorrow or a number of days (7d), not {d:?}"
            )
        })?,
    };
    Ok(day.to_string())
}

fn people(env: &Env, words: &[&str]) -> Result<()> {
    let a = Args::parse(
        "people",
        words,
        &["--tag", "-n", "--cursor", "--max-tokens"],
        &["--json"],
    )?;
    let ix = open(env)?;
    let out = query::people(&ix, &list_opts(&a, 200)?)?;
    audit(env, "people", &out);
    if a.on("--json") {
        return print_json(&out);
    }
    for p in out["results"].as_array().into_iter().flatten() {
        let tags: Vec<&str> = p["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let tag_str = if tags.is_empty() {
            String::new()
        } else {
            format!("  [{}]", tags.join(", "))
        };
        println!(
            "{:<24} {:<24} {:>3} meetings  {:>6} min{tag_str}",
            str_of(&p["person_id"]),
            str_of(&p["name"]),
            p["meetings"],
            p["talk_min"]
        );
    }
    footer(&out);
    Ok(())
}

fn norm_person_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn edit_tags(env: &Env, words: &[&str], add: bool) -> Result<()> {
    let cmd = if add { "tag" } else { "untag" };
    let a = Args::parse(cmd, words, &[], &["--json"])?;
    if a.pos.len() < 2 {
        bail!("usage: sokki {cmd} PERSON TAG [TAG…] [--json]");
    }
    let person = a.pos[0].trim();
    if person.is_empty() {
        bail!("person name is empty");
    }
    let delta = meeting_core::tags::normalize_tags(&a.pos[1..]);
    if delta.is_empty() {
        bail!("at least one non-empty tag is required");
    }
    let path = env
        .paths
        .voice_profiles
        .as_ref()
        .context("voice-profiles.json path is not configured")?;
    let mut doc: Value = match std::fs::read_to_string(path) {
        Ok(text) => {
            serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            json!({ "version": 1, "profiles": [] })
        }
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
    };
    let profiles = doc["profiles"]
        .as_array_mut()
        .context("voice-profiles.json has no profiles array")?;
    let want = norm_person_name(person);
    let idx = profiles.iter().position(|p| {
        let name_hit = p["name"]
            .as_str()
            .is_some_and(|n| norm_person_name(n) == want);
        let alias_hit = p["aliases"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|al| norm_person_name(al) == want);
        name_hit || alias_hit
    });
    let idx = match idx {
        Some(i) => i,
        None if add => {
            profiles.push(json!({ "name": person, "embeddings": [], "tags": [] }));
            profiles.len() - 1
        }
        None => bail!("unknown person {person:?}"),
    };
    let prof = &mut profiles[idx];
    let canonical = prof["name"].as_str().unwrap_or(person).to_string();
    let mut tags: Vec<String> = prof["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    if add {
        tags.extend(delta);
        tags = meeting_core::tags::normalize_tags(&tags);
    } else {
        tags = meeting_core::tags::normalize_tags(&tags);
        tags.retain(|t| !delta.contains(t));
    }
    let emails: Vec<String> = prof["emails"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    if let Some(obj) = prof.as_object_mut() {
        if tags.is_empty() {
            obj.remove("tags");
        } else {
            obj.insert("tags".into(), json!(tags));
        }
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&doc)?)?;
    std::fs::rename(&tmp, path)?;

    let is_user = norm_person_name(&canonical) == norm_person_name(&env.paths.user_name);
    let effective = env.paths.tag_rules.effective(&emails, &tags, is_user);
    let out = json!({
        "person": canonical,
        "manual_tags": tags,
        "tags": effective,
    });
    if a.on("--json") {
        return print_json(&out);
    }
    println!(
        "{}: {}",
        canonical,
        if effective.is_empty() {
            "(no tags)".to_string()
        } else {
            effective.join(", ")
        }
    );
    Ok(())
}

fn index(env: &Env, words: &[&str]) -> Result<()> {
    let a = Args::parse("index", words, &[], &["--json"])?;
    let what = a.pos.first().map(String::as_str).unwrap_or("status");
    let ix = Index::open(&env.paths.index)?;
    let report = match what {
        "status" => sokki_index::sync(&ix, &env.paths)?,
        "rebuild" => sokki_index::rebuild(&ix, &env.paths)?,
        _ => bail!("usage: sokki index status|rebuild"),
    };
    let mut out = query::status(&ix)?;
    out["sync"] = serde_json::to_value(&report)?;
    if a.on("--json") {
        return print_json(&out);
    }
    if let Some(m) = out.as_object() {
        for (k, v) in m {
            if k == "sync" {
                continue;
            }
            println!(
                "{k}: {}",
                v.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| v.to_string())
            );
        }
    }
    println!(
        "{}: {} added, {} updated, {} removed, {} unchanged, {} private left out, in {} ms",
        if what == "rebuild" {
            "rebuilt"
        } else {
            "synced"
        },
        report.added,
        report.updated,
        report.removed,
        report.unchanged,
        report.private,
        report.ms
    );
    for e in &report.errors {
        println!("not indexed: {e}");
    }
    Ok(())
}

/// `sokki db path|schema`: the index file (brought up to date), and its
/// tables and views.
fn db(env: &Env, words: &[&str]) -> Result<()> {
    let a = Args::parse("db", words, &[], &["--json"])?;
    let ix = open(env)?;
    drop(ix);
    match a.pos.first().map(String::as_str).unwrap_or("path") {
        "path" => {
            if a.on("--json") {
                return print_json(&json!({
                    "path": env.paths.index.to_string_lossy(),
                    "schema": sokki_index::db::SCHEMA,
                }));
            }
            println!("{}", env.paths.index.display());
            Ok(())
        }
        "schema" => {
            let out = sokki_index::sql::schema(&env.paths.index)?;
            if a.on("--json") {
                return print_json(&out);
            }
            println!(
                "{}  (schema {})",
                str_of(&out["path"]),
                str_of(&out["schema"])
            );
            for o in out["objects"].as_array().into_iter().flatten() {
                let cols: Vec<&str> = o["columns"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(str_of)
                    .collect();
                println!(
                    "{:<5} {:<14} {}",
                    str_of(&o["type"]),
                    str_of(&o["name"]),
                    cols.join(", ")
                );
            }
            Ok(())
        }
        other => bail!("usage: sokki db path|schema   (not {other:?})"),
    }
}

/// `sokki sql`: one read-only statement on the index.
fn sql(env: &Env, words: &[&str]) -> Result<()> {
    let a = Args::parse("sql", words, &["--max-rows"], &["--json"])?;
    let query = a.pos.join(" ");
    if query.trim().is_empty() {
        bail!(
            "usage: sokki sql \"SELECT …\" [--json]   (sokki db schema lists the tables and views)"
        );
    }
    drop(open(env)?);
    let out = sokki_index::sql::run(&env.paths.index, &query, a.number("--max-rows", 500)?)?;
    audit(
        env,
        "sql",
        &json!({ "query": query, "filters_applied": {}, "results": [] }),
    );
    if a.on("--json") {
        return print_json(&out);
    }
    let cols: Vec<&str> = out["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .map(str_of)
        .collect();
    println!("{}", cols.join("\t"));
    for r in out["rows"].as_array().into_iter().flatten() {
        let cells: Vec<String> = cols
            .iter()
            .map(|c| match &r[*c] {
                Value::String(s) => one_line(s, 10_000),
                Value::Null => String::new(),
                v => v.to_string(),
            })
            .collect();
        println!("{}", cells.join("\t"));
    }
    if out["truncated"] == true {
        println!("… more rows: add --max-rows N");
    }
    Ok(())
}

fn stdin_text() -> Result<String> {
    if std::io::stdin().is_terminal() {
        bail!("pipe the text in: echo \"…\" | sokki note append ID --section NAME");
    }
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s)?;
    Ok(s)
}

fn hook_name() -> String {
    std::env::var("SOKKI_HOOK")
        .ok()
        .filter(|h| !h.trim().is_empty())
        .unwrap_or_else(|| "cli".into())
}

fn note(env: &Env, words: &[&str]) -> Result<()> {
    let a = Args::parse(
        "note append",
        words,
        &["--section"],
        &["--replace", "--json"],
    )?;
    let pos: Vec<&str> = a.pos.iter().map(String::as_str).collect();
    let ["append", id] = pos.as_slice() else {
        bail!("usage: echo TEXT | sokki note append ID --section NAME [--replace]");
    };
    let section = a.get("--section").context("--section NAME is needed")?;
    let text = stdin_text()?;
    let ix = Index::open(&env.paths.index)?;
    let path =
        sokki_index::write::note_append(&ix, &env.paths, id, section, &text, a.on("--replace"))?;
    let out = json!({ "ok": true, "note": path.to_string_lossy(), "section": section, "by": hook_name() });
    if a.on("--json") {
        return print_json(&out);
    }
    println!("Added to {} (## {section})", path.display());
    Ok(())
}

fn item(env: &Env, words: &[&str]) -> Result<()> {
    let a = Args::parse(
        "item add",
        words,
        &["--kind", "--quote", "--at", "--text", "--owner"],
        &["--json"],
    )?;
    let pos: Vec<&str> = a.pos.iter().map(String::as_str).collect();
    let ["add", id] = pos.as_slice() else {
        bail!("usage: sokki item add ID --kind custom:NAME --text T --quote \"…\" --at mm:ss");
    };
    let kind = a.get("--kind").context("--kind custom:NAME is needed")?;
    let text = a
        .get("--text")
        .context("--text is needed: the item in your own words (the quote stays its evidence)")?;
    let quote = a
        .get("--quote")
        .context("--quote is needed: the words from the transcript that back the item")?;
    let at = sokki_index::time::parse_mmss(
        a.get("--at")
            .context("--at mm:ss is needed: where the quote is")?,
    )?;
    let ix = Index::open(&env.paths.index)?;
    let added = sokki_index::write::item_add(
        &ix,
        &env.paths,
        id,
        kind,
        text,
        quote,
        at,
        a.get("--owner"),
        &hook_name(),
    )?;
    if a.on("--json") {
        return print_json(&serde_json::to_value(&added)?);
    }
    println!(
        "Added {} at {} (quote checked)",
        added.item.kind, added.cite
    );
    Ok(())
}
