//! Model downloads go through sokki.org, so we know which models people
//! fetch (and so which features they use) without asking anything of the Mac.
//!
//! `sokki.org/dl?u=<url>` adds one to a count for the file (its name only,
//! nothing about who asked; see website-counter/README.md) and redirects to
//! the file's real host. Only files on hosts the Worker knows are sent there;
//! when sokki.org fails or refuses, the caller downloads from `url` directly.

use std::time::Duration;

const VIA: &str = "https://sokki.org/dl?u=";
/// How long the sokki.org link may take to answer (connect, redirect, the
/// host's first response) before the caller gives up on it and downloads
/// directly. Measured 3.12.2026: the link adds about 0.08 s to the first
/// byte, so 5 s only cuts off a sokki.org that is down or unreachable.
pub const VIA_TIMEOUT: Duration = Duration::from_secs(5);
/// The hosts sokki.org redirects to; any other URL is downloaded directly.
const HOSTS: [&str; 2] = ["https://huggingface.co/", "https://blob.handy.computer/"];

/// The sokki.org link for `url`, or `None` when `url` isn't one it serves.
pub fn via_sokki(url: &str) -> Option<String> {
    if !HOSTS.iter().any(|h| url.starts_with(h)) {
        return None;
    }
    Some(format!("{VIA}{}", encode(url)))
}

/// The Hugging Face URL of one file at a revision, for counting a download
/// that hf-hub makes itself (see `via_sokki`).
pub fn hf_file_url(repo: &str, revision: &str, filename: &str) -> String {
    format!("https://huggingface.co/{repo}/resolve/{revision}/{filename}")
}

/// Whether an answer from the sokki.org link means "download directly
/// instead": 403 (host refused), 5xx (sokki.org or the redirect failed).
pub fn fall_back(status: u16) -> bool {
    status == 403 || status >= 500
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3 / 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hf_downloads_are_counted_by_repo_and_file() {
        let url = hf_file_url(
            "handy-computer/cohere-transcribe-2.0-gguf",
            "c5ee",
            "cohere-transcribe-2.0-Q8_0.gguf",
        );
        assert_eq!(
            url,
            "https://huggingface.co/handy-computer/cohere-transcribe-2.0-gguf/resolve/c5ee/cohere-transcribe-2.0-Q8_0.gguf"
        );
        assert!(via_sokki(&url).is_some());
    }

    #[test]
    fn known_hosts_go_through_sokki_org() {
        assert_eq!(
            via_sokki("https://huggingface.co/unsloth/Qwen3-GGUF/resolve/main/q.gguf?download=true")
                .as_deref(),
            Some("https://sokki.org/dl?u=https%3A%2F%2Fhuggingface.co%2Funsloth%2FQwen3-GGUF%2Fresolve%2Fmain%2Fq.gguf%3Fdownload%3Dtrue")
        );
        assert!(via_sokki("https://blob.handy.computer/ggml-small.bin").is_some());
    }

    #[test]
    fn other_urls_stay_direct() {
        assert_eq!(via_sokki("http://127.0.0.1:8080/model.bin"), None);
        assert_eq!(via_sokki("https://huggingface.co.evil.test/x"), None);
        assert_eq!(via_sokki("https://example.com/huggingface.co/x"), None);
    }

    #[test]
    fn refusals_and_server_errors_fall_back() {
        assert!(fall_back(403));
        assert!(fall_back(502));
        assert!(!fall_back(200));
        assert!(!fall_back(206));
        assert!(!fall_back(416));
    }
}
