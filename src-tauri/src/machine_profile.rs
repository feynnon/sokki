//! What this computer is: chip, cores, memory and GPUs. Setup and the Models
//! page choose the speech model a computer gets by default from it
//! (`src/lib/models/machine.ts`, `docs/research/machine-model-choice-2026-12.md`).
//! Cheap: no model is loaded; listing the GPUs may start the engine's short
//! device probe once.

use std::sync::Arc;
use tauri::{AppHandle, Manager};

use crate::managers::transcription::TranscriptionManager;

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct MachineGpu {
    pub name: String,
    /// Shares the computer's memory (Apple Silicon, Intel/AMD graphics in
    /// the processor), as opposed to a graphics card with its own.
    pub integrated: bool,
    /// The card's own memory in MB; 0 when the backend doesn't say.
    pub vram_mb: u64,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct MachineProfile {
    /// "macos", "windows" or "linux".
    pub os: String,
    /// "aarch64" or "x86_64".
    pub arch: String,
    pub apple_silicon: bool,
    /// The processor as the system names it ("Apple M1 Pro", "Intel(R)
    /// Core(TM) i5-8500 CPU @ 3.00GHz"); empty when unknown.
    pub chip: String,
    /// Threads the processor runs at once.
    pub logical_cores: u32,
    /// Memory in bytes; 0 when unknown.
    pub memory_bytes: u64,
    pub gpus: Vec<MachineGpu>,
}

#[tauri::command]
#[specta::specta]
pub async fn machine_profile(app: AppHandle) -> Result<MachineProfile, String> {
    let tm = app.state::<Arc<TranscriptionManager>>().inner().clone();
    let gpus = tauri::async_runtime::spawn_blocking(move || {
        crate::managers::transcription::gpu_details(&tm)
    })
    .await
    .map_err(|e| e.to_string())?;
    let profile = MachineProfile {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        apple_silicon: cfg!(all(target_os = "macos", target_arch = "aarch64")),
        chip: chip(),
        logical_cores: std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(0),
        memory_bytes: crate::test_mic::first_run_memory_bytes().unwrap_or_else(memory_bytes),
        gpus: gpus
            .into_iter()
            .map(|(name, integrated, vram_mb)| MachineGpu {
                name,
                integrated,
                vram_mb,
            })
            .collect(),
    };
    log::info!("Machine: {profile:?}");
    Ok(profile)
}

#[cfg(target_os = "macos")]
fn sysctl_string(name: &std::ffi::CStr) -> String {
    let mut len: usize = 0;
    // SAFETY: a size query with a null buffer, then a read into a buffer of
    // that size; `name` is NUL-terminated.
    unsafe {
        if libc::sysctlbyname(
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut len,
            std::ptr::null_mut(),
            0,
        ) != 0
            || len == 0
        {
            return String::new();
        }
        let mut buf = vec![0u8; len];
        if libc::sysctlbyname(
            name.as_ptr(),
            buf.as_mut_ptr() as *mut libc::c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        ) != 0
        {
            return String::new();
        }
        buf.truncate(len);
        String::from_utf8_lossy(&buf)
            .trim_end_matches('\0')
            .trim()
            .to_string()
    }
}

#[cfg(target_os = "macos")]
fn chip() -> String {
    sysctl_string(c"machdep.cpu.brand_string")
}

#[cfg(target_os = "macos")]
pub(crate) fn memory_bytes() -> u64 {
    let mut bytes: u64 = 0;
    let mut len = std::mem::size_of::<u64>();
    // SAFETY: hw.memsize is a u64; `len` holds its size.
    let r = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            &mut bytes as *mut u64 as *mut libc::c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if r == 0 {
        bytes
    } else {
        0
    }
}

#[cfg(windows)]
fn chip() -> String {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .and_then(|k| k.get_value::<String, _>("ProcessorNameString"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

#[cfg(windows)]
pub(crate) fn memory_bytes() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is a MEMORYSTATUSEX with its length set, as the call requires.
    match unsafe { GlobalMemoryStatusEx(&mut status) } {
        Ok(()) => status.ullTotalPhys,
        Err(_) => 0,
    }
}

#[cfg(target_os = "linux")]
fn chip() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split_once(':'))
                .map(|(_, v)| v.trim().to_string())
        })
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
pub(crate) fn memory_bytes() -> u64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("MemTotal:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|kb| kb.parse::<u64>().ok())
        })
        .map(|kb| kb * 1024)
        .unwrap_or(0)
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
fn chip() -> String {
    String::new()
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub(crate) fn memory_bytes() -> u64 {
    0
}
