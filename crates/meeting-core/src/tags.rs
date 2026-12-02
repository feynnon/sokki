//! People tags and automatic internal/external classification by email domain.
//!
//! One flat primitive (`tags`) covers both groups (`customer`, `partner`) and
//! qualifiers (`vip`). `internal` and `external` are derived automatically from
//! a person's email domain against the user's own work domain(s), with a
//! freemail safeguard so connecting a personal mailbox never marks everyone
//! else on that provider as internal. A manual `internal` or `external` tag
//! always overrides the automatic classification.

pub const TAG_INTERNAL: &str = "internal";
pub const TAG_EXTERNAL: &str = "external";

/// Public/freemail providers that are never auto-derived as internal company
/// domains from connected accounts. Users can still add any domain explicitly
/// via `meetings.internal_domains`.
const FREEMAIL_DOMAINS: &[&str] = &[
    "aol.com",
    "arcor.de",
    "fastmail.com",
    "fastmail.fm",
    "freenet.de",
    "gmail.com",
    "gmx.at",
    "gmx.ch",
    "gmx.com",
    "gmx.de",
    "gmx.net",
    "googlemail.com",
    "hey.com",
    "hotmail.co.uk",
    "hotmail.com",
    "hotmail.de",
    "icloud.com",
    "live.com",
    "live.de",
    "mac.com",
    "mail.com",
    "mailbox.org",
    "me.com",
    "msn.com",
    "outlook.com",
    "outlook.de",
    "pm.me",
    "posteo.de",
    "posteo.net",
    "proton.me",
    "protonmail.com",
    "t-online.de",
    "web.de",
    "yahoo.co.uk",
    "yahoo.com",
    "yahoo.de",
    "ymail.com",
    "zoho.com",
];

/// Normalizes a single tag: trims whitespace, strips leading `#`, lowercases,
/// and collapses internal whitespace to `-`. Returns `None` if empty.
pub fn normalize_tag(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches('#').trim();
    if trimmed.is_empty() {
        return None;
    }
    let out: String = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase();
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Normalizes and deduplicates tags while preserving order.
pub fn normalize_tags<I, S>(tags: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = Vec::new();
    for raw in tags {
        if let Some(tag) = normalize_tag(raw.as_ref()) {
            if !out.contains(&tag) {
                out.push(tag);
            }
        }
    }
    out
}

/// Extracts the lowercased domain from an email address (`mara@acme.com` -> `acme.com`).
pub fn domain_of_email(email: &str) -> Option<String> {
    let (_, domain) = email.trim().rsplit_once('@')?;
    normalize_domain(domain)
}

/// Normalizes a domain string (`@Acme.com` or `mara@acme.com` -> `acme.com`).
pub fn normalize_domain(raw: &str) -> Option<String> {
    let s = raw.trim();
    let s = s.rsplit_once('@').map_or(s, |(_, d)| d);
    let d = s.trim().trim_start_matches('.').to_lowercase();
    if d.is_empty() || !d.contains('.') || d.contains(char::is_whitespace) {
        None
    } else {
        Some(d)
    }
}

/// Whether `domain` is a well-known public/freemail provider.
pub fn is_freemail_domain(domain: &str) -> bool {
    let d = domain.trim().to_lowercase();
    FREEMAIL_DOMAINS.binary_search(&d.as_str()).is_ok()
}

/// Combines auto-derived non-freemail domains from connected account emails
/// with explicitly configured internal domains.
pub fn derive_internal_domains(
    account_emails: &[String],
    configured_domains: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    for email in account_emails {
        if let Some(d) = domain_of_email(email) {
            if !is_freemail_domain(&d) && !out.contains(&d) {
                out.push(d);
            }
        }
    }
    for raw in configured_domains {
        if let Some(d) = normalize_domain(raw) {
            if !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

/// Returns the automatically derived scope tag (`internal` or `external`) for
/// a person, or `None` if overridden manually or not determinable.
pub fn auto_scope_tag(
    emails: &[String],
    manual_tags: &[String],
    is_user: bool,
    internal_domains: &[String],
) -> Option<&'static str> {
    let manual = normalize_tags(manual_tags);
    if manual
        .iter()
        .any(|t| t == TAG_INTERNAL || t == TAG_EXTERNAL)
    {
        return None;
    }
    if is_user {
        return Some(TAG_INTERNAL);
    }
    if internal_domains.is_empty() || emails.is_empty() {
        return None;
    }
    let domains: Vec<String> = internal_domains
        .iter()
        .filter_map(|d| normalize_domain(d))
        .collect();
    if domains.is_empty() {
        return None;
    }
    let has_valid_email = emails.iter().any(|e| domain_of_email(e).is_some());
    if !has_valid_email {
        return None;
    }
    let is_internal = emails
        .iter()
        .filter_map(|e| domain_of_email(e))
        .any(|d| domains.contains(&d));
    if is_internal {
        Some(TAG_INTERNAL)
    } else {
        Some(TAG_EXTERNAL)
    }
}

/// Effective tags for a person: auto scope tag (if any) + normalized manual
/// tags, deduplicated.
pub fn effective_tags(
    emails: &[String],
    manual_tags: &[String],
    is_user: bool,
    internal_domains: &[String],
) -> Vec<String> {
    let manual = normalize_tags(manual_tags);
    let mut out = Vec::new();
    if let Some(auto) = auto_scope_tag(emails, &manual, is_user, internal_domains) {
        out.push(auto.to_string());
    }
    for t in manual {
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// Where a person's tag comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TagSource {
    /// `internal` / `external` from the email domain.
    Auto,
    /// Set on this person.
    Manual,
    /// Set on the person's whole email domain.
    Domain,
}

impl TagSource {
    pub fn as_str(self) -> &'static str {
        match self {
            TagSource::Auto => "auto",
            TagSource::Manual => "manual",
            TagSource::Domain => "domain",
        }
    }
}

/// One tag of a person, with where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PersonTag {
    pub tag: String,
    pub source: TagSource,
    /// The email domain behind an `auto` or `domain` tag.
    pub domain: Option<String>,
}

/// Everything that turns a person's emails into tags besides their own
/// tags: the user's own domains (`internal`) and tags set on whole domains
/// ("everyone @acme.com is a customer").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagRules {
    pub internal_domains: Vec<String>,
    /// Domain -> tags every person with an address there gets.
    pub domain_tags: std::collections::BTreeMap<String, Vec<String>>,
}

impl TagRules {
    /// A stable text for cache keys (the index rebuilds tags when it changes).
    pub fn key(&self) -> String {
        let mut s = self.internal_domains.join(",");
        for (d, t) in &self.domain_tags {
            s.push('|');
            s.push_str(d);
            s.push('=');
            s.push_str(&t.join(","));
        }
        s
    }

    /// A person's tags in order: the automatic scope tag, their own tags,
    /// then tags of their email domains. No tag twice.
    pub fn person_tags(
        &self,
        emails: &[String],
        manual: &[String],
        is_user: bool,
    ) -> Vec<PersonTag> {
        let manual = normalize_tags(manual);
        let mut out: Vec<PersonTag> = Vec::new();
        if let Some(auto) = auto_scope_tag(emails, &manual, is_user, &self.internal_domains) {
            let own: Vec<String> = self
                .internal_domains
                .iter()
                .filter_map(|d| normalize_domain(d))
                .collect();
            let domains: Vec<String> = emails.iter().filter_map(|e| domain_of_email(e)).collect();
            let domain = if auto == TAG_INTERNAL {
                domains.iter().find(|d| own.contains(d)).cloned()
            } else {
                domains.first().cloned()
            };
            out.push(PersonTag {
                tag: auto.to_string(),
                source: TagSource::Auto,
                domain: if is_user { None } else { domain },
            });
        }
        for t in manual {
            if !out.iter().any(|p| p.tag == t) {
                out.push(PersonTag {
                    tag: t,
                    source: TagSource::Manual,
                    domain: None,
                });
            }
        }
        for d in emails.iter().filter_map(|e| domain_of_email(e)) {
            for t in self
                .domain_tags
                .get(&d)
                .map(|v| normalize_tags(v))
                .unwrap_or_default()
            {
                if t == TAG_INTERNAL || t == TAG_EXTERNAL {
                    continue;
                }
                if !out.iter().any(|p| p.tag == t) {
                    out.push(PersonTag {
                        tag: t,
                        source: TagSource::Domain,
                        domain: Some(d.clone()),
                    });
                }
            }
        }
        out
    }

    /// Just the tag names of [`TagRules::person_tags`].
    pub fn effective(&self, emails: &[String], manual: &[String], is_user: bool) -> Vec<String> {
        self.person_tags(emails, manual, is_user)
            .into_iter()
            .map(|p| p.tag)
            .collect()
    }

    /// After `tag` was set on a person by hand: the email domain Sokki should
    /// ask about ("for everyone @acme.com?"), if any. Never a freemail
    /// domain, never one that already has the tag, never one the user
    /// already said no to (`declined` holds `"<domain> <tag>"`).
    pub fn domain_to_ask(
        &self,
        emails: &[String],
        tag: &str,
        declined: &[String],
    ) -> Option<String> {
        let tag = normalize_tag(tag)?;
        if tag == TAG_EXTERNAL {
            return None;
        }
        let own: Vec<String> = self
            .internal_domains
            .iter()
            .filter_map(|d| normalize_domain(d))
            .collect();
        emails
            .iter()
            .filter_map(|e| domain_of_email(e))
            .filter(|d| !is_freemail_domain(d))
            .find(|d| {
                // A colleague's tag ("design team") isn't for the whole
                // company, so own domains are only asked about for `internal`.
                let has = own.contains(d)
                    || (tag != TAG_INTERNAL
                        && self
                            .domain_tags
                            .get(d)
                            .is_some_and(|v| normalize_tags(v).contains(&tag)));
                !has && !declined.iter().any(|x| x == &declined_key(d, &tag))
            })
    }
}

/// How a "no" to the domain question is remembered.
pub fn declined_key(domain: &str, tag: &str) -> String {
    format!("{domain} {tag}")
}

/// A meeting's tags: every tag of every participant, in order, no tag twice.
pub fn meeting_tags<'a, I>(people: I) -> Vec<String>
where
    I: IntoIterator<Item = &'a [String]>,
{
    let mut out: Vec<String> = Vec::new();
    for tags in people {
        for t in tags {
            if !out.contains(t) {
                out.push(t.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> TagRules {
        let mut r = TagRules {
            internal_domains: vec!["acme.com".into()],
            ..Default::default()
        };
        r.domain_tags
            .insert("nordwind.example".into(), vec!["customer".into()]);
        r
    }

    #[test]
    fn domain_tags_reach_everyone_at_that_domain() {
        let r = rules();
        let tags = r.person_tags(&["tom@nordwind.example".into()], &["vip".into()], false);
        assert_eq!(
            tags,
            vec![
                PersonTag {
                    tag: "external".into(),
                    source: TagSource::Auto,
                    domain: Some("nordwind.example".into())
                },
                PersonTag {
                    tag: "vip".into(),
                    source: TagSource::Manual,
                    domain: None
                },
                PersonTag {
                    tag: "customer".into(),
                    source: TagSource::Domain,
                    domain: Some("nordwind.example".into())
                },
            ]
        );
        // A manual tag of the same name wins; it isn't listed twice.
        assert_eq!(
            r.effective(
                &["tom@nordwind.example".into()],
                &["customer".into()],
                false
            ),
            vec!["external", "customer"]
        );
        assert_eq!(
            r.effective(&["jonas@acme.com".into()], &[], false),
            vec!["internal"]
        );
    }

    #[test]
    fn asks_about_the_domain_once_and_never_for_freemail() {
        let r = rules();
        let mara = vec!["mara@harbor.example".to_string()];
        assert_eq!(
            r.domain_to_ask(&mara, "Customer", &[]).as_deref(),
            Some("harbor.example")
        );
        // Already set on the domain.
        assert_eq!(
            r.domain_to_ask(&["tom@nordwind.example".into()], "customer", &[]),
            None
        );
        // Said no before.
        assert_eq!(
            r.domain_to_ask(
                &mara,
                "customer",
                &[declined_key("harbor.example", "customer")]
            ),
            None
        );
        // Freemail: never.
        assert_eq!(
            r.domain_to_ask(&["lea@gmail.com".into()], "partner", &[]),
            None
        );
        // Internal: asks to add the domain to the own ones, unless it is one.
        assert_eq!(
            r.domain_to_ask(&["ben@acme-labs.example".into()], "internal", &[])
                .as_deref(),
            Some("acme-labs.example")
        );
        assert_eq!(
            r.domain_to_ask(&["jonas@acme.com".into()], "internal", &[]),
            None
        );
        assert_eq!(r.domain_to_ask(&mara, "external", &[]), None);
    }

    #[test]
    fn meeting_inherits_every_participants_tags() {
        let a = vec!["internal".to_string()];
        let b = vec!["external".to_string(), "customer".to_string()];
        let c = vec!["external".to_string(), "vip".to_string()];
        assert_eq!(
            meeting_tags([a.as_slice(), b.as_slice(), c.as_slice()]),
            vec!["internal", "external", "customer", "vip"]
        );
    }

    #[test]
    fn freemail_list_is_sorted_for_binary_search() {
        assert!(FREEMAIL_DOMAINS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn normalizes_and_deduplicates_tags() {
        assert_eq!(
            normalize_tags([" #Customer ", "VIP", "key   account", "customer", "", "#"]),
            vec!["customer", "vip", "key-account"]
        );
    }

    #[test]
    fn derives_internal_domains_and_skips_freemail() {
        let accounts = vec![
            "mara@acme.com".to_string(),
            "mara.private@gmail.com".to_string(),
            "mara@gmx.de".to_string(),
        ];
        let configured = vec!["@Acme.de".to_string(), "acme.com".to_string()];
        assert_eq!(
            derive_internal_domains(&accounts, &configured),
            vec!["acme.com", "acme.de"]
        );
    }

    #[test]
    fn classifies_internal_external_and_respects_manual_override() {
        let domains = vec!["acme.com".to_string()];
        assert_eq!(
            effective_tags(&["lea@acme.com".into()], &[], false, &domains),
            vec!["internal"]
        );
        assert_eq!(
            effective_tags(
                &["jonas@client.io".into()],
                &["Customer".into()],
                false,
                &domains
            ),
            vec!["external", "customer"]
        );
        // Manual override beats auto-derivation (e.g. contractor on personal mail).
        assert_eq!(
            effective_tags(
                &["contractor@gmail.com".into()],
                &["internal".into(), "freelancer".into()],
                false,
                &domains
            ),
            vec!["internal", "freelancer"]
        );
        // No email -> no auto tag guessed.
        assert_eq!(
            effective_tags(&[], &["vip".into()], false, &domains),
            vec!["vip"]
        );
        // User is always internal.
        assert_eq!(effective_tags(&[], &[], true, &[]), vec!["internal"]);
    }
}
