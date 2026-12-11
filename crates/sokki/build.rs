//! `cfg(app_host)`: the platforms where the Sokki app owns the models and
//! the data and this binary is its command line (macOS, Windows), as
//! opposed to Linux, where this binary is the service itself.
fn main() {
    println!("cargo::rustc-check-cfg=cfg(app_host)");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "macos" || os == "windows" {
        println!("cargo::rustc-cfg=app_host");
    }
}
