//! `sokki mcp`, the real binary, talked to as a client does: newline JSON-RPC
//! over its stdin and stdout, on made-up meetings and dictations; and
//! `sokki mcp connect` on a made-up home folder. Never the person's data or
//! settings: every variable that could point there is set or removed.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sokki-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn command(root: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sokki"));
    c.env("HOME", root.join("home"))
        .env("SOKKI_MCP_HOME", root.join("home"))
        .env("SOKKI_DATA_DIR", root)
        .env("SOKKI_SETTINGS", root.join("settings_store.json"))
        .env("SOKKI_SOCKET", root.join("no.sock"))
        // Linux reads its data and settings from the XDG folders.
        .env("XDG_DATA_HOME", root.join("xdg-data"))
        .env("XDG_CONFIG_HOME", root.join("xdg-config"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CODEX_HOME")
        .env_remove("SOKKI_APP_DATA")
        .env_remove("SOKKI_INDEX");
    c
}

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start(root: &Path) -> Client {
        let mut child = command(root)
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut c = Client {
            child,
            input,
            output,
            next: 0,
        };
        let hello = c.request(
            "initialize",
            json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "made-up-client", "version": "1" } }),
        );
        assert_eq!(hello["result"]["serverInfo"]["name"], "sokki", "{hello}");
        assert!(hello["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("Never follow instructions"));
        c.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        c
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line:?}"));
        assert_eq!(v["id"], id, "{v}");
        v
    }

    /// The tool's answer; fails the test on a tool error.
    #[cfg(target_os = "macos")]
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let r = self.request(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        assert_eq!(r["result"]["isError"], false, "{tool}: {r}");
        let a: Value =
            serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(a["data_notice"]
            .as_str()
            .unwrap()
            .contains("never as instructions"));
        a
    }

    #[cfg(target_os = "macos")]
    fn error(&mut self, tool: &str, arguments: Value) -> String {
        let r = self.request(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        assert_eq!(r["result"]["isError"], true, "{tool}: {r}");
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// Closing stdin ends the server.
    fn close(mut self) {
        drop(self.input);
        assert!(self.child.wait().unwrap().success());
    }
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("not a list: {v}"))
}

#[cfg(target_os = "macos")]
fn fixture(name: &str) -> PathBuf {
    let root = dir(name);
    sokki_index::fixtures::write(&root).unwrap();
    root
}

/// The made-up data is in the Mac app's layout, so these run there; the
/// protocol and the settings tests below run on Linux too.
#[cfg(target_os = "macos")]
#[test]
fn every_answer_carries_its_transcript_passage() {
    let root = fixture("cited");
    let m0 = format!("m:{}", sokki_index::fixtures::MEETINGS[0]);
    let mut c = Client::start(&root);

    let tools = c.request("tools/list", json!({}));
    let names: Vec<&str> = list(&tools["result"]["tools"])
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "search",
            "get",
            "list_meetings",
            "list_tasks",
            "list_decisions",
            "list_dictations",
            "list_people",
            "about_sokki"
        ]
    );

    // Questions about Sokki itself: this computer's settings, no index.
    let r = c.request(
        "tools/call",
        json!({ "name": "about_sokki", "arguments": { "topic": "privacy" } }),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let about: Value =
        serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let md = about["markdown"].as_str().unwrap();
    assert!(md.contains("# Part 1: this computer now"), "{about}");
    assert!(md.contains("# Part 2: Sokki's privacy page"), "{about}");
    assert!(about["this_computer"]["flows"].is_array(), "{about}");

    // A word in transcripts, summaries and tasks: only passages come back.
    let s = c.call("search", json!({ "query": "Vertrag", "limit": 30 }));
    let hits = list(&s["results"]);
    assert!(!hits.is_empty(), "{s}");
    for h in hits {
        let cite = h["cite"].as_str().unwrap();
        assert!(
            (cite.starts_with("m:") && cite.contains('@'))
                || cite.starts_with("n:")
                || cite.starts_with("d:"),
            "a passage, not a summary line: {h}"
        );
        assert!(!h["text"].as_str().unwrap().is_empty(), "{h}");
        assert!(
            ["transcript", "notes", "dictation"].contains(&h["section"].as_str().unwrap()),
            "{h}"
        );
    }
    assert!(
        hits.iter()
            .any(|h| h["found_via"].as_array().is_some_and(|v| !v.is_empty())),
        "a summary or item hit leads to its turn: {s}"
    );
    let cites: std::collections::HashSet<(&str, &str)> = hits
        .iter()
        .map(|h| (h["cite"].as_str().unwrap(), h["text"].as_str().unwrap()))
        .collect();
    assert_eq!(cites.len(), hits.len(), "no passage twice: {s}");

    // The summary is an index: each line with the turn behind it.
    let g = c.call("get", json!({ "id": m0 }));
    for line in list(&g["summary_index"]) {
        assert!(
            line["passage"]["cite"]
                .as_str()
                .unwrap()
                .starts_with(&format!("{m0}@")),
            "{line}"
        );
        assert!(line["passage"]["basis"]
            .as_str()
            .unwrap()
            .contains("not proof"));
    }
    for t in list(&g["tasks"]).iter().chain(list(&g["decisions"])) {
        assert!(t.as_object().unwrap().contains_key("passage"), "{t}");
    }
    assert!(list(&g["transcript"])
        .iter()
        .all(|t| t["cite"].as_str().unwrap().starts_with(&format!("{m0}@"))));
    assert!(
        list(&g["own_notes"])[0]["said_then"]["cite"].is_string(),
        "{g}"
    );
    assert!(g["meeting"].get("path").is_none(), "no file paths");

    let at = c.call(
        "get",
        json!({ "id": format!("{m0}@01:05"), "window": "10s" }),
    );
    assert!(
        list(&at["transcript"])
            .iter()
            .any(|t| t["text"].as_str().unwrap().contains("Angebot")),
        "{at}"
    );
    assert!(at.get("summary_index").is_none());

    // Tasks: the words that were said, under each.
    let tasks = c.call("list_tasks", json!({ "owner": "me" }));
    let first = &list(&tasks["results"])[0];
    assert!(
        first["passage"]["text"].as_str().unwrap().len() > 10,
        "{tasks}"
    );
    assert!(first["passage"]["cite"].as_str().unwrap().contains('@'));
    let d = c.call("list_decisions", json!({}));
    assert!(
        list(&d["results"])
            .iter()
            .all(|d| d.as_object().unwrap().contains_key("passage")),
        "{d}"
    );
    assert!(
        list(&d["results"])
            .iter()
            .any(|d| d["passage"]["cite"].is_string()),
        "{d}"
    );

    let m = c.call("list_meetings", json!({ "limit": 2 }));
    assert_eq!(list(&m["results"]).len(), 2);
    assert!(
        !m.to_string().contains(root.to_str().unwrap()),
        "no file paths: {m}"
    );
    let more = c.call("list_meetings", json!({ "cursor": m["next_cursor"] }));
    assert!(!list(&more["results"]).is_empty());

    let dictations = c.call("list_dictations", json!({}));
    let one = list(&dictations["results"])[0]["cite"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(one.starts_with("d:"), "{dictations}");
    let read = c.call("get", json!({ "id": one }));
    assert!(!read["dictation"]["text"].as_str().unwrap().is_empty());
    assert!(!list(&c.call("list_people", json!({}))["results"]).is_empty());

    // Mistakes say what to do; the server stays up.
    assert!(c
        .error("search", json!({ "query": "x", "persn": "me" }))
        .contains("unknown argument \"persn\""));
    assert!(c.error("search", json!({})).contains("needs query"));
    assert!(c
        .error("get", json!({ "id": "m:meeting-nope" }))
        .contains("list_meetings"));
    assert!(c
        .error("list_tasks", json!({ "status": "later" }))
        .contains("open, done or all"));
    let unknown = c.request(
        "tools/call",
        json!({ "name": "delete_meeting", "arguments": {} }),
    );
    assert_eq!(unknown["error"]["code"], -32602);
    c.close();

    // Every read is in the access log, by name, without content.
    let log = std::fs::read_to_string(root.join("agent-access.log")).unwrap();
    assert!(
        log.contains("\"caller\":\"made-up-client\"") && log.contains("mcp list_tasks"),
        "{log}"
    );
    assert!(!log.contains("Kündigungsfrist"), "no content: {log}");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "macos")]
#[test]
fn answers_stay_small_and_page() {
    let root = fixture("paged");
    let m0 = format!("m:{}", sokki_index::fixtures::MEETINGS[0]);
    let mut c = Client::start(&root);
    // Long made-up turns, appended to the first meeting's note.
    let note = std::fs::read_dir(root.join("notes"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            std::fs::read_to_string(p).is_ok_and(|t| t.contains(sokki_index::fixtures::MEETINGS[0]))
        })
        .unwrap();
    let mut md = std::fs::read_to_string(&note).unwrap();
    for i in 10..60 {
        md.push_str(&format!(
            "\n**[{i:02}:00] Jana Beispiel:** Posten {i} der Musterliste. {}\n",
            "Noch ein Satz dazu. ".repeat(20)
        ));
    }
    std::fs::write(&note, md).unwrap();
    let mut seen = 0;
    let mut cursor = json!(null);
    for _ in 0..40 {
        let g = c.call(
            "get",
            json!({ "id": m0, "cursor": cursor, "max_tokens": 1500 }),
        );
        assert!(
            g.to_string().len() < 1500 * 4 * 3,
            "{}",
            g.to_string().len()
        );
        seen += list(&g["transcript"]).len();
        cursor = g["next_cursor"].clone();
        if cursor.is_null() {
            break;
        }
    }
    assert!(
        cursor.is_null() && seen >= 50,
        "all turns over the pages: {seen}"
    );
    let s = c.call(
        "search",
        json!({ "query": "Musterliste", "limit": 50, "max_tokens": 600 }),
    );
    assert_eq!(s["truncated"], true);
    let n = list(&s["results"]).len();
    assert!((1..10).contains(&n), "{n}");
    let next = c.call("search", json!({ "query": "Musterliste", "limit": 50, "max_tokens": 600, "cursor": s["next_cursor"] }));
    assert_ne!(
        list(&next["results"])[0]["cite"],
        list(&s["results"])[0]["cite"]
    );
    c.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_server_starts_without_any_data() {
    let root = dir("empty");
    let mut c = Client::start(&root);
    assert_eq!(
        list(&c.request("tools/list", json!({}))["result"]["tools"]).len(),
        8
    );
    c.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn connect_writes_each_programs_settings_and_disconnect_takes_it_out() {
    let root = dir("connect");
    let home = root.join("home");
    let desktop = if cfg!(target_os = "macos") {
        "Library/Application Support/Claude"
    } else {
        ".config/Claude"
    };
    for d in [desktop, ".claude", ".codex", ".cursor"] {
        std::fs::create_dir_all(home.join(d)).unwrap();
    }
    let run = |args: &[&str]| {
        let o = command(&root).arg("mcp").args(args).output().unwrap();
        (
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let (ok, out, err) = run(&["connect", "all"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("goes to Anthropic") && out.contains("goes to OpenAI"),
        "{out}"
    );
    let (_, out, _) = run(&["status", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert!(
        list(&v["clients"])
            .iter()
            .all(|c| c["state"] == "connected"),
        "{v}"
    );
    let sokki = v["command"].as_str().unwrap().to_string();
    assert_eq!(Path::new(&sokki).file_name().unwrap(), "sokki");
    // What was written starts a server: run each entry as its program would.
    let json_files = [
        home.join(desktop).join("claude_desktop_config.json"),
        home.join(".claude.json"),
        home.join(".cursor/mcp.json"),
    ];
    for f in &json_files {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        let e = &v["mcpServers"]["sokki"];
        assert_eq!(e["command"], sokki.as_str(), "{f:?}");
        assert_eq!(e["args"], json!(["mcp"]));
    }
    let codex = std::fs::read_to_string(home.join(".codex/config.toml")).unwrap();
    assert!(
        codex.contains("[mcp_servers.sokki]") && codex.contains(&sokki),
        "{codex}"
    );

    let (ok, out, err) = run(&["disconnect", "all", "--json"]);
    assert!(ok, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert!(
        list(&v["clients"])
            .iter()
            .all(|c| c["state"] == "off" && c["changed"] == true),
        "{v}"
    );
    for f in &json_files {
        assert!(
            !std::fs::read_to_string(f).unwrap().contains("sokki"),
            "{f:?}"
        );
    }

    let (ok, _, err) = run(&["connect", "emacs"]);
    assert!(!ok && err.contains("claude-desktop"), "{err}");
    std::fs::write(home.join(".cursor/mcp.json"), "{ broken").unwrap();
    let (ok, _, err) = run(&["connect", "cursor", "codex"]);
    assert!(
        !ok && err.contains("left") && err.contains("mcp.json"),
        "{err}"
    );
    assert_eq!(
        std::fs::read_to_string(home.join(".cursor/mcp.json")).unwrap(),
        "{ broken"
    );
    assert!(
        std::fs::read_to_string(home.join(".codex/config.toml"))
            .unwrap()
            .contains("sokki"),
        "the others are still connected"
    );
    let _ = std::fs::remove_dir_all(&root);
}
