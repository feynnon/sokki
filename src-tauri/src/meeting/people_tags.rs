//! People's tags in the app (design B, Robin 2026-12-02): tags on a person,
//! `internal`/`external` from the email domain, tags on a whole domain
//! ("everyone @acme.com is a customer"), and the tags a meeting inherits
//! from its participants (hooks, the note's frontmatter, the index).

use super::process;
use super::store::{MeetingRecord, MeetingStore};
use super::voice_types::{DomainAsk, KnownTag, PersonTagInfo, TagChange};
use anyhow::{Context, Result};
use meeting_core::tags::{self, PersonTag, TagRules};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

/// What turns names into tags, read once.
pub struct Ctx {
    user_name: String,
    profiles: Option<diarize::VoiceProfiles>,
    rules: TagRules,
}

pub fn ctx(app: &AppHandle) -> Ctx {
    let meetings = crate::settings::get_settings(app).meetings;
    let user_name = if meetings.user_name.trim().is_empty() {
        "Ich".to_string()
    } else {
        meetings.user_name.clone()
    };
    let profiles = process::voice_profiles(app);
    let user_emails = profiles
        .as_ref()
        .and_then(|p| p.person(&user_name).map(|u| u.emails.clone()))
        .unwrap_or_default();
    Ctx {
        rules: meetings.tag_rules(&user_emails),
        user_name,
        profiles,
    }
}

impl Ctx {
    fn is_user(&self, name: &str) -> bool {
        let canonical = |n: &str| match &self.profiles {
            Some(p) => p.canonical(n),
            None => n.trim().to_string(),
        };
        canonical(name).eq_ignore_ascii_case(&canonical(&self.user_name))
    }

    fn emails_and_manual(&self, name: &str) -> (Vec<String>, Vec<String>) {
        self.profiles
            .as_ref()
            .and_then(|p| p.person(name))
            .map(|p| (p.emails.clone(), p.tags.clone()))
            .unwrap_or_default()
    }

    /// A person's tags with where each comes from.
    pub fn person(&self, name: &str) -> Vec<PersonTag> {
        let (emails, manual) = self.emails_and_manual(name);
        self.rules.person_tags(&emails, &manual, self.is_user(name))
    }

    /// A calendar attendee with their tags: the address from the invitation
    /// next to the ones Sokki knows for the name. `is_me`: the calendar
    /// marks them as the person using Sokki, who is named as in the notes.
    pub fn attendee(
        &self,
        name: &str,
        email: Option<&str>,
        is_me: bool,
    ) -> sokki_engine::hooks::PersonMeta {
        let name = if is_me { self.user_name.as_str() } else { name };
        let (mut emails, manual) = self.emails_and_manual(name);
        if let Some(e) = email.filter(|e| !e.trim().is_empty()) {
            if !emails.iter().any(|x| x.eq_ignore_ascii_case(e)) {
                emails.push(e.to_string());
            }
        }
        let tags = self
            .rules
            .person_tags(&emails, &manual, is_me || self.is_user(name))
            .into_iter()
            .map(|t| t.tag)
            .collect();
        sokki_engine::hooks::PersonMeta {
            name: name.to_string(),
            emails,
            tags,
        }
    }

    /// A meeting's tags (every participant's) and its people with theirs.
    pub fn meeting(
        &self,
        r: &MeetingRecord,
    ) -> (Vec<String>, Vec<sokki_engine::hooks::PersonMeta>) {
        let mut seen: Vec<&String> = Vec::new();
        let mut people = Vec::new();
        let all = r.people();
        for sp in &all {
            if seen.contains(&sp) {
                continue;
            }
            seen.push(sp);
            let (emails, _) = self.emails_and_manual(sp);
            people.push(sokki_engine::hooks::PersonMeta {
                name: sp.clone(),
                emails,
                tags: self.person(sp).into_iter().map(|t| t.tag).collect(),
            });
        }
        let tags = tags::meeting_tags(people.iter().map(|p| p.tags.as_slice()));
        (tags, people)
    }
}

/// The meeting's tags from its people's.
pub fn meeting_tags(people: &[sokki_engine::hooks::PersonMeta]) -> Vec<String> {
    tags::meeting_tags(people.iter().map(|p| p.tags.as_slice()))
}

pub fn info(t: PersonTag) -> PersonTagInfo {
    PersonTagInfo {
        tag: t.tag,
        source: t.source.as_str().to_string(),
        domain: t.domain,
    }
}

/// Writes the meeting's tags into its note's frontmatter
/// (`tags: [meeting, internal, customer]`) when they changed.
pub fn sync_note(r: &MeetingRecord, meeting_tags: &[String]) {
    let Some(path) = r.note_path.as_deref() else {
        return;
    };
    let Ok(md) = std::fs::read_to_string(path) else {
        return;
    };
    let updated = meeting_core::note::set_frontmatter_tags(&md, meeting_tags);
    if updated != md {
        if let Err(e) = std::fs::write(path, updated) {
            log::warn!("Writing the note's tags failed: {e}");
        }
    }
}

/// Brings every note's tags up to date, in the background (after a person's
/// or a domain's tags changed).
pub fn retag_notes(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let store = app.state::<Arc<MeetingStore>>().inner().clone();
        let ctx = ctx(&app);
        for r in store.list() {
            if r.sample {
                continue;
            }
            let (tags, _) = ctx.meeting(&r);
            sync_note(&r, &tags);
        }
        crate::local_index::refresh(&app);
    });
}

/// The person's tags, for the speaker card in a meeting.
pub fn person(app: &AppHandle, name: &str) -> Vec<PersonTagInfo> {
    let ctx = ctx(app);
    let canonical = ctx
        .profiles
        .as_ref()
        .map_or_else(|| name.trim().to_string(), |p| p.canonical(name));
    ctx.person(&canonical).into_iter().map(info).collect()
}

/// Sets the tags the user gave the person (`manual`). The automatic and
/// domain tags aren't theirs to set here; a manual `internal`/`external`
/// overrides the automatic one. Asks about the domain for a newly added tag.
pub fn set_person_tags(app: &AppHandle, name: &str, manual: Vec<String>) -> Result<TagChange> {
    let mut profiles = process::voice_profiles(app).context("Voice profiles unavailable")?;
    let canonical = profiles.canonical(name);
    let before = profiles
        .person(&canonical)
        .map(|p| p.tags.clone())
        .unwrap_or_default();
    let manual = tags::normalize_tags(&manual);
    profiles.update(&canonical, |p| p.tags = manual.clone())?;
    let ctx = ctx(app);
    let added: Vec<&String> = manual.iter().filter(|t| !before.contains(t)).collect();
    let declined = crate::settings::get_settings(app)
        .meetings
        .domain_tags_declined;
    let (emails, _) = ctx.emails_and_manual(&canonical);
    let ask = added.into_iter().find_map(|t| {
        let domain = ctx.rules.domain_to_ask(&emails, t, &declined)?;
        Some(DomainAsk {
            others: others_at(&ctx, &domain, &canonical),
            domain,
            tag: t.clone(),
        })
    });
    let out = TagChange {
        tags: ctx.person(&canonical).into_iter().map(info).collect(),
        ask,
    };
    super::emit_changed(app, "");
    retag_notes(app);
    Ok(out)
}

/// The other known people with an address at `domain`.
fn others_at(ctx: &Ctx, domain: &str, except: &str) -> Vec<String> {
    ctx.profiles
        .as_ref()
        .map(|p| {
            p.profiles()
                .iter()
                .filter(|v| v.name != except)
                .filter(|v| {
                    v.emails
                        .iter()
                        .any(|e| tags::domain_of_email(e).as_deref() == Some(domain))
                })
                .map(|v| v.name.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The answer to "`tag` for everyone @`domain`?". Yes: `internal` makes the
/// domain one of the user's own, any other tag holds for the domain. No:
/// Sokki doesn't ask again for this domain and tag.
pub fn answer_domain(app: &AppHandle, domain: &str, tag: &str, yes: bool) -> Result<()> {
    let domain = tags::normalize_domain(domain).context("Not a domain")?;
    let tag = tags::normalize_tag(tag).context("Empty tag")?;
    let mut s = crate::settings::get_settings(app);
    let m = &mut s.meetings;
    if !yes {
        let key = tags::declined_key(&domain, &tag);
        if !m.domain_tags_declined.contains(&key) {
            m.domain_tags_declined.push(key);
        }
    } else if tag == tags::TAG_INTERNAL {
        if !m
            .internal_domains
            .iter()
            .any(|d| tags::normalize_domain(d).as_deref() == Some(&domain))
        {
            m.internal_domains.push(domain.clone());
        }
    } else {
        let list = m.domain_tags.entry(domain.clone()).or_default();
        if !list.contains(&tag) {
            list.push(tag.clone());
        }
    }
    crate::settings::write_settings(app, s);
    if yes {
        super::emit_changed(app, "");
        retag_notes(app);
    }
    Ok(())
}

/// Takes a tag off a whole domain (the × on a domain tag).
pub fn remove_domain_tag(app: &AppHandle, domain: &str, tag: &str) -> Result<()> {
    let domain = tags::normalize_domain(domain).context("Not a domain")?;
    let tag = tags::normalize_tag(tag).context("Empty tag")?;
    let mut s = crate::settings::get_settings(app);
    let m = &mut s.meetings;
    if tag == tags::TAG_INTERNAL {
        m.internal_domains
            .retain(|d| tags::normalize_domain(d).as_deref() != Some(&domain));
    } else if let Some(list) = m.domain_tags.get_mut(&domain) {
        list.retain(|t| tags::normalize_tag(t).as_deref() != Some(&tag));
        if list.is_empty() {
            m.domain_tags.remove(&domain);
        }
    }
    crate::settings::write_settings(app, s);
    super::emit_changed(app, "");
    retag_notes(app);
    Ok(())
}

/// Every tag known people have, most used first (for "+ Tag" suggestions).
pub fn known(app: &AppHandle) -> Vec<KnownTag> {
    let ctx = ctx(app);
    let mut out: Vec<KnownTag> = Vec::new();
    let names: Vec<String> = ctx
        .profiles
        .as_ref()
        .map(|p| p.profiles().iter().map(|v| v.name.clone()).collect())
        .unwrap_or_default();
    for n in names {
        for t in ctx.person(&n) {
            match out.iter_mut().find(|k| k.tag == t.tag) {
                Some(k) => k.people += 1,
                None => out.push(KnownTag {
                    tag: t.tag,
                    people: 1,
                }),
            }
        }
    }
    for list in ctx.rules.domain_tags.values() {
        for t in list {
            if !out.iter().any(|k| &k.tag == t) {
                out.push(KnownTag {
                    tag: t.clone(),
                    people: 0,
                });
            }
        }
    }
    out.sort_by(|a, b| b.people.cmp(&a.people).then(a.tag.cmp(&b.tag)));
    out
}
