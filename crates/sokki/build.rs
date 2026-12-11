//! `cfg(app_host)`: the platforms where the Sokki app owns the models and
//! the data and this binary is its command line (macOS, Windows), as
//! opposed to Linux, where this binary is the service itself.
fn main() {
    println!("cargo::rustc-check-cfg=cfg(app_host)");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "macos" || os == "windows" {
        println!("cargo::rustc-cfg=app_host");
    }
    // The release's version, so `sokki version` and the update check say
    // what was shipped: the release builds set it from the tag
    // (`linux-release.yml`); the crate's own version otherwise.
    println!("cargo::rerun-if-env-changed=SOKKI_VERSION");
    let version = std::env::var("SOKKI_VERSION")
        .ok()
        .map(|v| v.trim().trim_start_matches('v').to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| std::env::var("CARGO_PKG_VERSION").unwrap_or_default());
    println!("cargo::rustc-env=SOKKI_VERSION={version}");
}
