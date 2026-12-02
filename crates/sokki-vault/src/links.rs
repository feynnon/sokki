//! `[[links]]` as Obsidian writes them: `[[Note]]`, `[[Note|shown text]]`,
//! `[[Folder/Note]]`, `[[Note#Heading]]`.

use serde::Serialize;

/// One `[[…]]` in a note.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LinkTarget {
    /// The note it names, without `#heading` and `|text`.
    pub target: String,
    /// The heading after `#`, if any.
    pub heading: Option<String>,
}

/// Splits the inside of `[[…]]`.
pub fn parse_link(inner: &str) -> LinkTarget {
    let before_alias = inner.split('|').next().unwrap_or("");
    let mut parts = before_alias.splitn(2, '#');
    let target = parts.next().unwrap_or("").trim().to_string();
    let heading = parts
        .next()
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty());
    LinkTarget { target, heading }
}

/// Every `[[…]]` in `text`, in order.
pub fn link_targets(text: &str) -> Vec<LinkTarget> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else { break };
        let inner = &after[..end];
        if !inner.contains('\n') && !inner.trim().is_empty() {
            out.push(parse_link(inner));
        }
        rest = &after[end + 2..];
    }
    out
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map(|(f, _)| f).unwrap_or("")
}

/// The note a link points to, the way Obsidian finds it: an exact path
/// first; else a note with that name, the one in `from`'s folder first, then
/// the one with the shortest path. Case doesn't matter. `None` when no note
/// has that name.
pub fn resolve_link<'a>(
    target: &str,
    from: &str,
    notes: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    let t = target.trim().trim_start_matches('/');
    let t = t.strip_suffix(".md").unwrap_or(t).to_lowercase();
    if t.is_empty() {
        return None;
    }
    let here = folder(from).to_lowercase();
    let mut best: Option<(u8, usize, &str)> = None;
    for p in notes {
        let lower = p.to_lowercase();
        let no_ext = lower.strip_suffix(".md").unwrap_or(&lower);
        let rank = if t.contains('/') && no_ext == t {
            0
        } else if t.contains('/') && no_ext.ends_with(&format!("/{t}")) {
            1
        } else if !t.contains('/') && stem(&lower) == t {
            if folder(&lower) == here {
                0
            } else {
                2
            }
        } else {
            continue;
        };
        let key = (rank, p.len(), p);
        if best.is_none_or(|b| key < b) {
            best = Some(key);
        }
    }
    best.map(|(_, _, p)| p.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_alias_and_heading() {
        assert_eq!(
            link_targets("Siehe [[Angebote Holz]] und [[Projekte/Skizze#Maße|die Skizze]]."),
            vec![
                LinkTarget {
                    target: "Angebote Holz".into(),
                    heading: None
                },
                LinkTarget {
                    target: "Projekte/Skizze".into(),
                    heading: Some("Maße".into())
                },
            ]
        );
        assert!(link_targets("[[]] [[offen").is_empty());
    }

    #[test]
    fn resolves_like_obsidian() {
        let notes = [
            "Ideen/Planung.md",
            "Projekte/Gartenhaus/Planung.md",
            "Projekte/Gartenhaus/Angebote Holz.md",
            "Planung.md",
        ];
        let it = || notes.iter().copied();
        // Same folder wins over a shorter path elsewhere.
        assert_eq!(
            resolve_link("Planung", "Projekte/Gartenhaus/X.md", it()).as_deref(),
            Some("Projekte/Gartenhaus/Planung.md")
        );
        // Else the shortest path.
        assert_eq!(
            resolve_link("planung", "Reisen/X.md", it()).as_deref(),
            Some("Planung.md")
        );
        assert_eq!(
            resolve_link("Ideen/Planung", "X.md", it()).as_deref(),
            Some("Ideen/Planung.md")
        );
        assert_eq!(
            resolve_link("Gartenhaus/Planung", "X.md", it()).as_deref(),
            Some("Projekte/Gartenhaus/Planung.md")
        );
        assert_eq!(
            resolve_link("Angebote Holz.md", "X.md", it()).as_deref(),
            Some("Projekte/Gartenhaus/Angebote Holz.md")
        );
        assert_eq!(resolve_link("Fehlt", "X.md", it()), None);
    }
}
