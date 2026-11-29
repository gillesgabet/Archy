use super::{Metric, Probe, Sample};

/// Sonde RAM via `/proc/meminfo` (Linux) ou `Win32_OperatingSystem` (Windows), en Ko.
pub struct RamProbe;

impl RamProbe {
    pub fn new() -> Self {
        RamProbe
    }
}

impl Default for RamProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "windows"))]
fn read_mem_kb() -> Option<(u64, u64)> {
    let content = std::fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = 0u64;
    let mut available = 0u64;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total = rest.split_whitespace().next()?.parse().ok()?;
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            available = rest.split_whitespace().next()?.parse().ok()?;
        }
    }
    Some((total, available))
}

#[cfg(target_os = "windows")]
fn read_mem_kb() -> Option<(u64, u64)> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "$os = Get-CimInstance Win32_OperatingSystem; \"$([math]::Round($os.TotalVisibleMemorySize/1024)) $([math]::Round($os.FreePhysicalMemory/1024))\"",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut it = text.split_whitespace();
    let total: u64 = it.next()?.parse().ok()?;
    let free: u64 = it.next()?.parse().ok()?;
    Some((total, total - free.min(total)))
}

impl Probe for RamProbe {
    fn name(&self) -> &'static str {
        "ram"
    }

    fn poll(&self) -> Metric {
        let Some((total_kb, available_kb)) = read_mem_kb() else {
            return Metric::new(self.name(), Vec::new());
        };
        let total = total_kb as f64 * 1024.0;
        let used = (total_kb - available_kb.min(total_kb)) as f64 * 1024.0;
        let percent = if total > 0.0 {
            used / total * 100.0
        } else {
            0.0
        };
        let gb = 1_073_741_824.0;
        Metric::new(
            self.name(),
            vec![
                Sample {
                    label: "used_percent".to_string(),
                    value: percent,
                    unit: "%".to_string(),
                },
                Sample {
                    label: "used".to_string(),
                    value: used / gb,
                    unit: "Gio".to_string(),
                },
                Sample {
                    label: "total".to_string(),
                    value: total / gb,
                    unit: "Gio".to_string(),
                },
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ram_poll_retourne_une_metrique() {
        let probe = RamProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "ram");
        assert_eq!(m.samples.len(), 3);
        let pct = m.primary_value().expect("pourcentage RAM");
        assert!((0.0..=100.0).contains(&pct));
    }
}
