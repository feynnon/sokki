// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::Parser;
use sokki_app_lib::CliArgs;

fn main() {
    // Let users pick GTK's display backend even inside the AppImage, whose
    // launch hook forces GDK_BACKEND=x11 over the user's own value (#1729,
    // #2034; hook workaround for tauri-apps/tauri#8541). Runs first so GTK
    // never sees the forced value.
    #[cfg(target_os = "linux")]
    sokki_app_lib::apply_sokki_gdk_backend();

    sokki_app_lib::webkit_renderer::apply();

    #[cfg(target_os = "windows")]
    {
        // Avoid overlay/capture layer crashes (#2049). Set before backend
        // initialization, preserving user overrides.
        if std::env::var_os("VK_LOADER_LAYERS_DISABLE").is_none()
            && !sokki_app_lib::env_flag_enabled("SOKKI_KEEP_VULKAN_IMPLICIT_LAYERS")
        {
            std::env::set_var("VK_LOADER_LAYERS_DISABLE", "~implicit~");
        }
    }

    #[cfg(target_os = "linux")]
    sokki_app_lib::disable_gamescope_wsi_layer();

    // Transcription worker: runs transcribe.cpp in isolation and never touches
    // Tauri, the CLI, or single-instance handling. Checked after the env setup
    // above so the worker inherits it (e.g. the Vulkan layer opt-out).
    if sokki_app_lib::engine_supervisor::is_worker_invocation() {
        std::process::exit(sokki_app_lib::engine_supervisor::run_worker());
    }
    // Speaker detection worker (meeting processing, on the GPU).
    if sokki_app_lib::meeting::diarize_worker::is_invocation() {
        std::process::exit(sokki_app_lib::meeting::diarize_worker::run());
    }
    // Live speakers during a meeting (Sortformer's stream, on the GPU).
    if sokki_app_lib::meeting::stream_worker::is_invocation() {
        std::process::exit(sokki_app_lib::meeting::stream_worker::run());
    }

    #[cfg(target_os = "windows")]
    attach_parent_console();

    let cli_args = CliArgs::parse();
    if cli_args.print_default_settings {
        println!("{}", sokki_app_lib::default_settings_json());
        return;
    }
    sokki_app_lib::run(cli_args)
}

/// sokki.exe is a GUI app with no console of its own, so what the command
/// line prints (--help, --transcribe-file, --list-devices, …) went nowhere in
/// a terminal (KNOWN_ISSUES W2). For those flags, write to the terminal that
/// started it. Output that is already redirected stays where it goes.
#[cfg(target_os = "windows")]
fn attach_parent_console() {
    use windows::Win32::System::Console::{
        AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
    };
    const PRINTS: &[&str] = &[
        "-h",
        "--help",
        "-V",
        "--version",
        "--transcribe-file",
        "--list-devices",
        "--list-models",
        "--print-default-settings",
    ];
    let prints = std::env::args().skip(1).any(|a| {
        PRINTS
            .iter()
            .any(|p| a == *p || a.starts_with(&format!("{p}=")))
    });
    if !prints {
        return;
    }
    // SAFETY: plain Win32 calls without pointers.
    unsafe {
        let redirected =
            GetStdHandle(STD_OUTPUT_HANDLE).is_ok_and(|h| !h.is_invalid() && !h.0.is_null());
        if !redirected {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}
