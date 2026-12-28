//! "Neuer Workflow": the person describes what Sokki should do, their own
//! Claude Code or Codex writes it as a hook in hooks.toml (switched off),
//! tries it with `sokki hooks test`, and answers with a card. The person
//! switches it on (design E2, Robin 2026-12-02; like Make's Maia, the
//! builder never switches anything on itself).
//!
//! Stateless: each turn sends the whole conversation again, so nothing is
//! kept in the CLI's sessions.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

use meeting_core::cli_llm::{self, Agent, CliKind, CliRequest};

use super::{set_enabled, TASKS_HOOK};
use crate::hooks::{config, writes};

/// The guide the agent follows: HOOKS.md, as shipped with this build.
const HOOKS_GUIDE: &str = include_str!("../../../../HOOKS.md");

/// Commands the builder may run in the hooks folder.
pub const COMMANDS: [&str; 6] = [
    "sokki hooks",
    "sokki search",
    "sokki meetings",
    "sokki tasks",
    "chmod +x",
    "ls",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Msg {
    /// "user" or "agent".
    pub role: String,
    pub text: String,
}

/// The workflow the agent wrote, as the card shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// The hook's name in hooks.toml.
    pub name: String,
    pub title: String,
    pub when: String,
    pub then: String,
    /// Where data goes: "Anthropic", "HubSpot"; empty: stays on the Mac.
    pub data_to: Vec<String>,
    pub tested: bool,
    pub test_summary: String,
    /// The hook's event, from hooks.toml (filled in by Sokki).
    #[serde(default)]
    pub on: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub text: String,
    pub card: Option<Card>,
    pub agent: String,
    pub seconds: f64,
}

fn schema() -> Value {
    let s = json!({"type": "string"});
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["reply", "workflow"],
        "properties": {
            "reply": s,
            "workflow": {
                "type": "object",
                "additionalProperties": false,
                "required": ["name", "title", "when", "then", "data_to", "tested", "test_summary"],
                "properties": {
                    "name": s, "title": s, "when": s, "then": s, "test_summary": s,
                    "data_to": {"type": "array", "items": s},
                    "tested": {"type": "boolean"}
                }
            }
        }
    })
}

fn system(language: &str, agent: &str) -> String {
    let mac = format!(
        "You set up workflows for Sokki, a meeting recorder and dictation app on this Mac. \
A workflow is a hook: a [[hook]] in hooks.toml in the current folder, with its script or prompt file next to it. The guide follows below.\n\n\
Rules:\n\
- Add exactly one new hook per request, or change the one you added earlier in this conversation. Never change or remove other hooks, and never the hook named {TASKS_HOOK}.\n\
- Write the new hook with `enabled = false`. The person switches it on in Sokki.\n\
- Files only in the current folder. Scripts honour SOKKI_HOOK_TEST=1: do everything except the real step (no mail, no post, no upload), and print what they would do.\n\
- A step that needs a language model: `claude -p` or `codex exec` (the person's {agent}, data goes to its maker) or `sokki ask --local` (the built-in model, nothing leaves the Mac; plain `sokki ask` goes wherever Sokki's summaries go, which can be a CLI or cloud API). Say which in data_to.\n\
- Logins and keys: never ask for them in the chat and never write them into files. If a service needs one, read it from an environment variable or the macOS keychain (`security find-generic-password`) and say in the reply which one the person has to set.\n\
- Test it with `sokki hooks test NAME` and fix what fails. Run nothing else that sends data.\n\
- If the request is unclear, ask one short question instead (workflow.name empty).\n\
- reply: two or three short sentences in {language}, what you built and how you tested it. workflow: the card, in {language}; when/then are one short sentence each; data_to lists who gets data besides the Mac (empty: nobody). When you asked a question, every workflow field is empty.\n\
- A hook on meeting.note_ready runs once Sokki has written the meeting's summary and tasks: its `when` says \"As soon as summary and tasks are ready\" in {language} (German: \"Sobald Zusammenfassung und Aufgaben fertig sind\"), never \"when the note is ready\".\n\
- Answer with the JSON object only.\n\n\
--- HOOKS.md ---\n{HOOKS_GUIDE}"
    );
    if cfg!(windows) {
        windows_words(&mac)
    } else {
        mac
    }
}

/// The same rules for a Windows PC: hooks run in Git Bash (`exec::shell`),
/// and there is no `security` command for keys. Only the rules change; the
/// guide after them stays as written.
fn windows_words(mac: &str) -> String {
    let (rules, guide) = mac.split_at(mac.find("--- HOOKS.md ---").unwrap_or(mac.len()));
    let rules = rules
        .replace(
            "on this Mac.",
            "on this Windows PC. Hooks run in Git Bash (sh), so scripts are POSIX shell scripts.",
        )
        .replace(
            " or the macOS keychain (`security find-generic-password`)",
            "",
        )
        .replace("the Mac", "the PC");
    rules + guide
}

fn conversation(msgs: &[Msg]) -> String {
    let mut p = String::new();
    for m in msgs {
        let who = if m.role == "user" { "Person" } else { "You" };
        p.push_str(&format!("{who}: {}\n\n", m.text.trim()));
    }
    p.push_str("Your turn.");
    p
}

#[derive(Deserialize)]
struct Answer {
    reply: String,
    workflow: Card,
}

/// The rules that come first when the chat is about a workflow that
/// exists (its panel, Robin 17.12.2026 2A): `about` is a hook's name, or
/// [`TASKS_HOOK`] for "Aufgaben abarbeiten lassen".
fn about_rules(about: &str) -> String {
    if about == TASKS_HOOK {
        format!(
            "This conversation is about Sokki's own workflow that prepares the person's open meeting tasks after each meeting (hook {TASKS_HOOK}). \
These rules come before the ones below. Never touch its entry in hooks.toml and add no hook. It changes only through its prompt: `sokki prompt get tasks --full` shows it, \
`sokki prompt set tasks < {TASKS_PROMPT_FILE}` replaces it (write {TASKS_PROMPT_FILE} in the current folder first; Sokki removes it), `sokki prompt reset tasks` goes back to Sokki's. \
Answer questions about it from that prompt. Every workflow field of your answer stays empty.\n\n"
        )
    } else {
        format!(
            "This conversation is about the person's existing hook \"{about}\". Read its entry in hooks.toml and its files first. \
These rules come before the ones below: here you never add a new hook, you only answer about this one or change it. \
Answer questions about it; when the person asks for a change, change only this hook (keep its name) and test it again; \
the card then describes it as changed. When you only answer, change nothing and leave every workflow field empty. Never add another hook. A question about why it failed: `sokki hooks log {about}` shows its last runs.\n\n"
        )
    }
}

/// Where the tasks chat writes a new prompt before `sokki prompt set
/// tasks` reads it: hidden, so it never counts as a change to the hooks
/// ([`writes::snapshot`]), and removed after the turn.
const TASKS_PROMPT_FILE: &str = ".sokki-prompt.txt";

/// What the chat about "Aufgaben abarbeiten lassen" may run besides
/// [`COMMANDS`]: its own prompt, no other of Sokki's.
const TASKS_PROMPT_COMMANDS: [&str; 3] = [
    "sokki prompt get tasks",
    "sokki prompt set tasks",
    "sokki prompt reset tasks",
];

pub struct Builder<'a> {
    /// The workflow the chat is about ([`about_rules`]); None: a new one.
    pub about: Option<&'a str>,
    pub kind: CliKind,
    pub binary: &'a Path,
    pub model: &'a str,
    pub sokki_dir: Option<&'a Path>,
    /// "German", "English", …
    pub language: &'a str,
    pub timeout: Duration,
}

/// One turn: the agent reads the conversation, edits hooks.toml in
/// `hooks_dir`, tests, answers. The card is checked against the file: a
/// hook that isn't there gives no card, one left switched on is switched
/// off.
pub fn turn(hooks_dir: &Path, msgs: &[Msg], b: &Builder) -> Result<Reply> {
    std::fs::create_dir_all(hooks_dir)?;
    let schema = schema();
    let mut system = system(b.language, b.kind.label());
    if let Some(about) = b.about {
        system = about_rules(about) + &system;
    }
    // Sokki's own tasks workflow changes only through its prompt, and
    // only that prompt.
    let mut commands: Vec<&str> = COMMANDS.to_vec();
    if b.about == Some(TASKS_HOOK) {
        commands.extend(TASKS_PROMPT_COMMANDS);
    }
    // A chat about an existing hook that only answered leaves it as it
    // was, switched on or not: it is checked only when hooks.toml changed.
    let before = b.about.map(|_| writes::before(hooks_dir));
    let prompt = conversation(msgs);
    let answer = cli_llm::run(&CliRequest {
        session: None,
        kind: b.kind,
        binary: b.binary,
        model: b.model,
        system: &system,
        prompt: &prompt,
        schema: Some(&schema),
        timeout: b.timeout,
        background: false,
        agent: Some(Agent {
            dir: hooks_dir,
            commands: &commands,
            path_first: b.sokki_dir,
            flags: None,
        }),
        web_search: false,
    });
    if b.about == Some(TASKS_HOOK) {
        let _ = std::fs::remove_file(hooks_dir.join(TASKS_PROMPT_FILE));
    }
    let answer = answer?;
    let a: Answer = serde_json::from_str(answer.text.trim())
        .context("the agent's answer is not the JSON Sokki asked for")?;
    let card = card_after(hooks_dir, a.workflow, before.as_ref())?;
    Ok(Reply {
        text: a.reply.trim().to_string(),
        card,
        agent: b.kind.label().to_string(),
        seconds: (answer.elapsed.as_secs_f64() * 10.0).round() / 10.0,
    })
}

/// The card of a turn. `before`: the hooks folder before a turn about an
/// existing hook; when the turn left it as it was (a question answered),
/// there is no card and nothing is switched off (second review
/// 17.12.2026: "explain it" switched a live hook off). Files a hook's run
/// wrote (its test, its state) don't count ([`writes`]); an edit to its
/// script, prompt or config does.
fn card_after(
    hooks_dir: &Path,
    card: Card,
    before: Option<&writes::Before>,
) -> Result<Option<Card>> {
    if before.is_some_and(|b| !writes::changed(hooks_dir, b)) {
        return Ok(None);
    }
    check(hooks_dir, card)
}

/// The card only if its hook is in hooks.toml; switched off if the agent
/// left it on.
pub fn check(hooks_dir: &Path, mut card: Card) -> Result<Option<Card>> {
    if card.name.trim().is_empty() || card.name == TASKS_HOOK {
        return Ok(None);
    }
    let cfg = config::load(hooks_dir)?;
    let Some(hook) = cfg.get(card.name.trim()) else {
        return Ok(None);
    };
    card.on = hook.on.clone();
    if hook.enabled {
        set_enabled(hooks_dir, &hook.name.clone(), false)?;
    }
    Ok(Some(card))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows' rules name the PC and Git Bash, never the Mac or its
    /// keychain; the guide after them is untouched.
    #[test]
    fn windows_rules_name_the_pc() {
        let mac = super::system("German", "Claude Code");
        let win = super::windows_words(&mac);
        let rules = &win[..win.find("--- HOOKS.md ---").unwrap()];
        assert!(rules.contains("Windows PC") && rules.contains("Git Bash"));
        assert!(!rules.contains("Mac") && !rules.contains("security find"));
        assert!(win.ends_with(&mac[mac.find("--- HOOKS.md ---").unwrap()..]));
    }

    /// The chat in a workflow's panel stays with that workflow; Sokki's
    /// own tasks workflow changes only through its prompt (17.12.2026, 2A).
    #[test]
    fn a_chat_about_a_workflow_stays_with_it() {
        let hook = about_rules("notes-to-git");
        assert!(hook.contains("\"notes-to-git\"") && hook.contains("Never add another hook"));
        let tasks = about_rules(TASKS_HOOK);
        assert!(
            tasks.contains("sokki prompt set tasks") && tasks.contains("Never touch its entry")
        );
        // 1A: the event in the person's words.
        assert!(system("German", "Claude Code")
            .contains("Sobald Zusammenfassung und Aufgaben fertig sind"));
    }

    fn card(name: &str) -> Card {
        Card {
            name: name.into(),
            title: "CRM".into(),
            when: "Nach Kundengesprächen".into(),
            then: "HubSpot".into(),
            data_to: vec!["HubSpot".into()],
            tested: true,
            test_summary: "ok".into(),
            on: String::new(),
        }
    }

    #[test]
    fn a_card_needs_its_hook_and_comes_back_switched_off() {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let d = std::env::temp_dir().join(format!("sokki-chat-{n}"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("hooks.toml"),
            "[[hook]]\nname = \"crm\"\non = \"meeting.note_ready\"\nrun = \"./crm.sh\"\n",
        )
        .unwrap();
        assert!(check(&d, card("gibts-nicht")).unwrap().is_none());
        assert!(check(&d, card(TASKS_HOOK)).unwrap().is_none());
        let c = check(&d, card("crm")).unwrap().unwrap();
        assert_eq!(c.on, "meeting.note_ready");
        assert!(!config::load(&d).unwrap().get("crm").unwrap().enabled);
        // A chat about the hook that only answered leaves it switched on.
        let on = "[[hook]]\nname = \"crm\"\non = \"meeting.note_ready\"\nrun = \"./crm.sh\"\nenabled = true\n";
        std::fs::write(d.join("hooks.toml"), on).unwrap();
        let before = writes::before(&d);
        assert!(card_after(&d, card("crm"), Some(&before))
            .unwrap()
            .is_none());
        assert!(config::load(&d).unwrap().get("crm").unwrap().enabled);
        // Nor when its run wrote its state next to it (`writes`).
        writes::around(&d, || std::fs::write(d.join("last.json"), "{}").unwrap());
        assert!(card_after(&d, card("crm"), Some(&before))
            .unwrap()
            .is_none());
        assert!(config::load(&d).unwrap().get("crm").unwrap().enabled);
        // One that changed only its script: the card, and the hook off
        // until switched on.
        std::fs::create_dir_all(d.join("lib")).unwrap();
        std::fs::write(d.join("lib/crm.py"), "print('neu')\n").unwrap();
        assert!(card_after(&d, card("crm"), Some(&before))
            .unwrap()
            .is_some());
        assert!(!config::load(&d).unwrap().get("crm").unwrap().enabled);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_guide_and_the_rules_go_along() {
        let s = system("German", "Claude Code");
        assert!(s.contains("enabled = false"));
        assert!(
            s.contains("meeting.note_ready"),
            "HOOKS.md is in the prompt"
        );
    }
}
