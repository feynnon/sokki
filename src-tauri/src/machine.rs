//! What the computer is and how busy it is, for the reports the user opted
//! into ("Send error reports", "Share usage"; `voice_data`, `usage`).
//! macOS, Windows and Linux. Only numbers and the maker's names for the
//! model and chip: never the computer's name, a serial number or a user name.

use serde_json::{json, Map, Value};

/// Model, chip, cores, memory, disk, OS version and region.
pub fn device() -> Value {
    let info = platform::info();
    json!({
        "os": std::env::consts::OS,
        "os_version": info.os_version,
        "arch": std::env::consts::ARCH,
        "model": info.model,
        "chip": info.chip,
        "cores": std::thread::available_parallelism().map(|n| n.get()).ok(),
        "disk_gb": info.disk_gb.map(|(size, free)| json!({ "size": size, "free": free })),
        "region": info.region,
        "ram_gb": info.ram_bytes.map(|b| (b as f64 / 1_073_741_824.0).round()),
    })
}

/// How busy the computer is now: 1-minute load average (macOS, Linux),
/// cores, free memory in percent, thermal state 0–3 (macOS).
pub fn load() -> Map<String, Value> {
    let mut m = Map::new();
    if let Some(l) = platform::load1() {
        m.insert("load1".into(), ((l * 100.0).round() / 100.0).into());
    }
    if let Ok(n) = std::thread::available_parallelism() {
        m.insert("cores".into(), n.get().into());
    }
    if let Some(p) = platform::mem_free_pct() {
        m.insert("mem_free_pct".into(), p.into());
    }
    if let Some(t) = platform::thermal() {
        m.insert("thermal".into(), t.into());
    }
    m
}

#[derive(Default)]
struct Info {
    os_version: Option<String>,
    model: Option<String>,
    chip: Option<String>,
    ram_bytes: Option<u64>,
    /// (size, free) of the system disk in GB.
    disk_gb: Option<(f64, f64)>,
    region: Option<String>,
}

fn gb(bytes: u64) -> f64 {
    (bytes as f64 / 1_073_741_824.0).round()
}

fn non_empty(s: String) -> Option<String> {
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Size and free space of `/` from `df -k`, in GB.
#[cfg(unix)]
fn df_root() -> Option<(f64, f64)> {
    let out = std::process::Command::new("df")
        .args(["-k", "/"])
        .output()
        .ok()?;
    parse_df(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(any(unix, test))]
fn parse_df(text: &str) -> Option<(f64, f64)> {
    let cols: Vec<&str> = text.lines().nth(1)?.split_whitespace().collect();
    let kb = |s: &str| s.parse::<u64>().ok().map(|k| gb(k * 1024));
    Some((kb(cols.get(1)?)?, kb(cols.get(3)?)?))
}

#[cfg(unix)]
fn load_avg() -> Option<f64> {
    let mut avg = [0f64; 3];
    // SAFETY: getloadavg writes at most `avg.len()` values into `avg`.
    (unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) } >= 1).then_some(avg[0])
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    fn sysctl(name: &str) -> Option<String> {
        let out = std::process::Command::new("sysctl")
            .args(["-n", name])
            .output()
            .ok()?;
        non_empty(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn command(cmd: &str, args: &[&str]) -> Option<String> {
        let out = std::process::Command::new(cmd).args(args).output().ok()?;
        non_empty(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn info() -> Info {
        Info {
            os_version: command("sw_vers", &["-productVersion"]),
            model: sysctl("hw.model"),
            chip: sysctl("machdep.cpu.brand_string"),
            ram_bytes: sysctl("hw.memsize").and_then(|b| b.parse().ok()),
            disk_gb: df_root(),
            region: command("defaults", &["read", "-g", "AppleLocale"]),
        }
    }

    pub fn load1() -> Option<f64> {
        load_avg()
    }

    /// macOS's own measure of free memory (`kern.memorystatus_level`).
    pub fn mem_free_pct() -> Option<i64> {
        let mut level: libc::c_int = 0;
        let mut size = std::mem::size_of::<libc::c_int>();
        // SAFETY: a plain int sysctl read into a buffer of its size.
        let ok = unsafe {
            libc::sysctlbyname(
                c"kern.memorystatus_level".as_ptr(),
                (&mut level as *mut libc::c_int).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        } == 0;
        ok.then_some(level as i64)
    }

    pub fn thermal() -> Option<i64> {
        Some(
            objc2_foundation::NSProcessInfo::processInfo()
                .thermalState()
                .0 as i64,
        )
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    fn read(path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok().and_then(non_empty)
    }

    pub fn info() -> Info {
        // The maker's product name (DMI), never product_serial or the board's UUID.
        let model = match (
            read("/sys/devices/virtual/dmi/id/sys_vendor"),
            read("/sys/devices/virtual/dmi/id/product_name"),
        ) {
            (Some(v), Some(p)) => Some(format!("{v} {p}")),
            (v, p) => p.or(v),
        };
        Info {
            os_version: read("/etc/os-release").and_then(|s| os_release(&s)),
            model,
            chip: read("/proc/cpuinfo").and_then(|s| cpuinfo_model(&s)),
            ram_bytes: read("/proc/meminfo")
                .and_then(|s| meminfo_kb(&s, "MemTotal"))
                .map(|k| k * 1024),
            disk_gb: df_root(),
            region: std::env::var("LANG")
                .ok()
                .and_then(|l| non_empty(l.split('.').next().unwrap_or("").to_string())),
        }
    }

    pub fn load1() -> Option<f64> {
        load_avg()
    }

    pub fn mem_free_pct() -> Option<i64> {
        let s = read("/proc/meminfo")?;
        let total = meminfo_kb(&s, "MemTotal")?;
        let avail = meminfo_kb(&s, "MemAvailable")?;
        (total > 0).then(|| (avail * 100 / total) as i64)
    }

    pub fn thermal() -> Option<i64> {
        None
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    fn reg(path: &str, name: &str) -> Option<String> {
        let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path).ok()?;
        key.get_value::<String, _>(name).ok().and_then(non_empty)
    }

    fn memory() -> Option<windows::Win32::System::SystemInformation::MEMORYSTATUSEX> {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: `m` is a valid MEMORYSTATUSEX with its length set.
        unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
        Some(m)
    }

    fn disk() -> Option<(f64, f64)> {
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
        let wide: Vec<u16> = drive.encode_utf16().chain(Some(0)).collect();
        let (mut free, mut total) = (0u64, 0u64);
        // SAFETY: a NUL-terminated path and two out-pointers to u64s.
        unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free),
                Some(&mut total),
                None,
            )
        }
        .ok()?;
        Some((gb(total), gb(free)))
    }

    pub fn info() -> Info {
        let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let os_version = match (reg(nt, "DisplayVersion"), reg(nt, "CurrentBuild")) {
            (Some(v), Some(b)) => Some(format!("{v} ({b})")),
            (v, b) => v.or(b),
        };
        let bios = r"HARDWARE\DESCRIPTION\System\BIOS";
        let model = match (
            reg(bios, "SystemManufacturer"),
            reg(bios, "SystemProductName"),
        ) {
            (Some(v), Some(p)) => Some(format!("{v} {p}")),
            (v, p) => p.or(v),
        };
        Info {
            os_version,
            model,
            chip: reg(
                r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                "ProcessorNameString",
            ),
            ram_bytes: memory().map(|m| m.ullTotalPhys),
            disk_gb: disk(),
            region: None,
        }
    }

    /// Windows has no load average.
    pub fn load1() -> Option<f64> {
        None
    }

    pub fn mem_free_pct() -> Option<i64> {
        memory().map(|m| 100 - m.dwMemoryLoad as i64)
    }

    pub fn thermal() -> Option<i64> {
        None
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod platform {
    use super::*;
    pub fn info() -> Info {
        Info::default()
    }
    pub fn load1() -> Option<f64> {
        None
    }
    pub fn mem_free_pct() -> Option<i64> {
        None
    }
    pub fn thermal() -> Option<i64> {
        None
    }
}

/// `PRETTY_NAME` from /etc/os-release ("Arch Linux", "Ubuntu 24.04.1 LTS").
#[cfg(any(target_os = "linux", test))]
fn os_release(s: &str) -> Option<String> {
    let line = s.lines().find(|l| l.starts_with("PRETTY_NAME="))?;
    non_empty(line["PRETTY_NAME=".len()..].trim_matches('"').to_string())
}

/// The first "model name" in /proc/cpuinfo.
#[cfg(any(target_os = "linux", test))]
fn cpuinfo_model(s: &str) -> Option<String> {
    let line = s.lines().find(|l| l.starts_with("model name"))?;
    non_empty(line.split_once(':')?.1.to_string())
}

/// A "<Key>: <n> kB" line of /proc/meminfo, in kB.
#[cfg(any(target_os = "linux", test))]
fn meminfo_kb(s: &str, key: &str) -> Option<u64> {
    let line = s.lines().find(|l| l.split(':').next() == Some(key))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_linux_files() {
        let cpu = "processor\t: 0\nvendor_id\t: GenuineIntel\nmodel name\t: Intel(R) Core(TM) i7-8550U CPU @ 1.80GHz\n";
        assert_eq!(
            cpuinfo_model(cpu).as_deref(),
            Some("Intel(R) Core(TM) i7-8550U CPU @ 1.80GHz")
        );
        let mem = "MemTotal:       16301476 kB\nMemFree:         1000000 kB\nMemAvailable:    8150738 kB\n";
        assert_eq!(meminfo_kb(mem, "MemTotal"), Some(16301476));
        assert_eq!(meminfo_kb(mem, "MemAvailable"), Some(8150738));
        let os = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n";
        assert_eq!(os_release(os).as_deref(), Some("Arch Linux"));
        let df = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s1 971350180 500000000 471350180 52% /\n";
        assert_eq!(parse_df(df), Some((926.0, 450.0)));
    }

    #[test]
    fn this_computer_reports_its_figures() {
        let d = device();
        assert!(d["cores"].as_u64().unwrap_or(0) >= 1);
        assert!(load().contains_key("cores"));
    }
}
