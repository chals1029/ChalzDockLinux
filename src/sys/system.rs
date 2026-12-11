#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuTimes {
    pub idle: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BatteryStatus {
    #[default]
    Unknown,
    Charging,
    Discharging,
    Full,
    NotCharging,
}

impl BatteryStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Charging => "Charging",
            Self::Discharging => "Discharging",
            Self::Full => "Full",
            Self::NotCharging => "Not Charging",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SystemSnapshot {
    pub cpu_pct: u32,
    pub ram_pct: u32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_used_gib: f32,
    pub ram_total_gib: f32,
    pub battery_pct: Option<u8>,
    pub battery_status: BatteryStatus,
    pub clock_text: String,
    pub kernel_version: String,
}

pub fn parse_kernel_osrelease(content: &str) -> String {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        "Linux".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Parses the aggregate `cpu` line from `/proc/stat`.
/// Format: `cpu  user nice system idle iowait irq softirq steal [guest guest_nice]`
pub fn parse_proc_stat_cpu(content: &str) -> Option<CpuTimes> {
    let cpu_line = content.lines().find(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("cpu ") || trimmed.starts_with("cpu\t")
    })?;

    let mut nums = cpu_line
        .split_whitespace()
        .skip(1)
        .filter_map(|tok| tok.parse::<u64>().ok());

    let user = nums.next()?;
    let nice = nums.next()?;
    let system = nums.next()?;
    let idle = nums.next()?;
    let iowait = nums.next().unwrap_or(0);
    let irq = nums.next().unwrap_or(0);
    let softirq = nums.next().unwrap_or(0);
    let steal = nums.next().unwrap_or(0);

    let idle_total = idle.saturating_add(iowait);
    let non_idle = user
        .saturating_add(nice)
        .saturating_add(system)
        .saturating_add(irq)
        .saturating_add(softirq)
        .saturating_add(steal);
    let total = idle_total.saturating_add(non_idle);

    Some(CpuTimes {
        idle: idle_total,
        total,
    })
}

/// Computes aggregate CPU usage percentage (0..=100) between two `/proc/stat` samples.
pub fn compute_cpu_percent(prev: CpuTimes, curr: CpuTimes) -> u32 {
    let delta_total = curr.total.saturating_sub(prev.total);
    if delta_total == 0 {
        return 0;
    }
    let delta_idle = curr.idle.saturating_sub(prev.idle).min(delta_total);
    let active = delta_total.saturating_sub(delta_idle);
    (((active as f64 / delta_total as f64) * 100.0).round() as u32).clamp(0, 100)
}

/// Parses `/proc/meminfo` and returns `(ram_pct, used_gb, total_gb)`.
pub fn parse_proc_meminfo(content: &str) -> Option<(u32, f32, f32)> {
    let mut mem_total_kb: Option<u64> = None;
    let mut mem_available_kb: Option<u64> = None;
    let mut mem_free_kb: u64 = 0;
    let mut buffers_kb: u64 = 0;
    let mut cached_kb: u64 = 0;

    for line in content.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        match key.trim() {
            "MemTotal" => mem_total_kb = Some(kb),
            "MemAvailable" => mem_available_kb = Some(kb),
            "MemFree" => mem_free_kb = kb,
            "Buffers" => buffers_kb = kb,
            "Cached" => cached_kb = kb,
            _ => {}
        }
    }

    let total_kb = mem_total_kb.filter(|&k| k > 0)?;
    let avail_kb = mem_available_kb
        .unwrap_or_else(|| mem_free_kb.saturating_add(buffers_kb).saturating_add(cached_kb))
        .min(total_kb);
    let used_kb = total_kb.saturating_sub(avail_kb);

    let pct = (((used_kb as f64 / total_kb as f64) * 100.0).round() as u32).clamp(0, 100);
    let kb_per_gib = 1024.0 * 1024.0;
    let used_gb = (used_kb as f64 / kb_per_gib) as f32;
    let total_gb = (total_kb as f64 / kb_per_gib) as f32;
    Some((pct, used_gb, total_gb))
}

/// Parses a `/sys/class/power_supply/BAT*/uevent` file into `(capacity_pct, BatteryStatus)`.
pub fn parse_power_supply_uevent(content: &str) -> Option<(u8, BatteryStatus)> {
    let mut supply_type: Option<&str> = None;
    let mut capacity: Option<u8> = None;
    let mut status = BatteryStatus::Unknown;

    for line in content.lines() {
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let val = val.trim();
        match key.trim() {
            "POWER_SUPPLY_TYPE" => supply_type = Some(val),
            "POWER_SUPPLY_CAPACITY" => {
                if let Ok(c) = val.parse::<u16>() {
                    capacity = Some(c.min(100) as u8);
                }
            }
            "POWER_SUPPLY_STATUS" => {
                status = match val.to_ascii_lowercase().as_str() {
                    "charging" => BatteryStatus::Charging,
                    "discharging" => BatteryStatus::Discharging,
                    "full" => BatteryStatus::Full,
                    "not charging" => BatteryStatus::NotCharging,
                    _ => BatteryStatus::Unknown,
                };
            }
            _ => {}
        }
    }

    if let Some(ty) = supply_type {
        if !ty.eq_ignore_ascii_case("Battery") {
            return None;
        }
    }

    capacity.map(|cap| (cap, status))
}

#[cfg(target_os = "linux")]
pub struct StatsMonitor {
    prev_cpu: Option<CpuTimes>,
    kernel_version: String,
}

#[cfg(target_os = "linux")]
impl Default for StatsMonitor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
impl StatsMonitor {
    pub fn new() -> Self {
        let prev_cpu = std::fs::read_to_string("/proc/stat")
            .ok()
            .and_then(|s| parse_proc_stat_cpu(&s));
        let kernel_version = std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .ok()
            .map(|s| parse_kernel_osrelease(&s))
            .unwrap_or_else(|| "Linux".to_string());
        Self {
            prev_cpu,
            kernel_version,
        }
    }

    pub fn sample(&mut self) -> SystemSnapshot {
        let mut snap = SystemSnapshot {
            kernel_version: self.kernel_version.clone(),
            ..Default::default()
        };

        if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
            if let Some(curr) = parse_proc_stat_cpu(&stat) {
                if let Some(prev) = self.prev_cpu {
                    snap.cpu_pct = compute_cpu_percent(prev, curr);
                }
                self.prev_cpu = Some(curr);
            }
        }

        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            if let Some((pct, used_gib, total_gib)) = parse_proc_meminfo(&meminfo) {
                snap.ram_pct = pct;
                snap.ram_used_gb = used_gib;
                snap.ram_total_gb = total_gib;
                snap.ram_used_gib = used_gib;
                snap.ram_total_gib = total_gib;
            }
        }

        if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
            for entry in entries.flatten() {
                let uevent_path = entry.path().join("uevent");
                if let Ok(uevent) = std::fs::read_to_string(uevent_path) {
                    if let Some((cap, status)) = parse_power_supply_uevent(&uevent) {
                        snap.battery_pct = Some(cap);
                        snap.battery_status = status;
                        break;
                    }
                }
            }
        }

        snap.clock_text = read_local_clock();
        snap
    }
}

#[cfg(target_os = "linux")]
fn read_local_clock() -> String {
    use std::process::Command;

    if let Ok(out) = Command::new("date").arg("+%H:%M").output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    "--:--".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_stat_cpu_delta_calculates_expected_percentage() {
        let s1 = "cpu  1000 100 300 8000 200 50 50 0 0 0\ncpu0 500 50 150 4000 100 25 25 0\n";
        let s2 = "cpu  1200 100 400 8700 200 50 50 0 0 0\ncpu0 600 50 200 4350 100 25 25 0\n";

        let t1 = parse_proc_stat_cpu(s1).expect("sample 1");
        let t2 = parse_proc_stat_cpu(s2).expect("sample 2");
        // active delta = (200 + 100) = 300, idle delta = 700, total delta = 1000 -> 30%
        assert_eq!(compute_cpu_percent(t1, t2), 30);
    }

    #[test]
    fn proc_meminfo_parses_available_memory_and_fallback() {
        let meminfo = "\
MemTotal:       16777216 kB
MemFree:         2097152 kB
MemAvailable:    8388608 kB
Buffers:          524288 kB
Cached:          4194304 kB
";
        let (pct, used_gb, total_gb) = parse_proc_meminfo(meminfo).expect("meminfo");
        assert_eq!(pct, 50);
        assert!((used_gb - 8.0).abs() < 0.01);
        assert!((total_gb - 16.0).abs() < 0.01);

        let no_avail = "\
MemTotal:       10485760 kB
MemFree:         2097152 kB
Buffers:         1048576 kB
Cached:          2097152 kB
";
        let (pct2, _, _) = parse_proc_meminfo(no_avail).expect("fallback meminfo");
        assert_eq!(pct2, 50);
    }

    #[test]
    fn power_supply_uevent_parses_battery_and_skips_ac_adapter() {
        let ac_uevent = "POWER_SUPPLY_NAME=AC\nPOWER_SUPPLY_TYPE=Mains\nPOWER_SUPPLY_ONLINE=1\n";
        assert!(parse_power_supply_uevent(ac_uevent).is_none());

        let bat_uevent = "\
POWER_SUPPLY_NAME=BAT0
POWER_SUPPLY_TYPE=Battery
POWER_SUPPLY_STATUS=Charging
POWER_SUPPLY_CAPACITY=84
";
        let (cap, status) = parse_power_supply_uevent(bat_uevent).expect("battery");
        assert_eq!(cap, 84);
        assert_eq!(status, BatteryStatus::Charging);
    }

    #[test]
    fn kernel_osrelease_trims_and_falls_back() {
        assert_eq!(
            parse_kernel_osrelease("6.8.0-45-generic\n"),
            "6.8.0-45-generic"
        );
        assert_eq!(parse_kernel_osrelease("  \n"), "Linux");
    }
}
