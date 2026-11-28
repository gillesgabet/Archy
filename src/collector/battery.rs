use std::fs;
use std::path::Path;

use super::{Metric, Probe, Sample};

pub struct BatteryProbe;

impl BatteryProbe {
    pub fn new() -> Self {
        BatteryProbe
    }
}

impl Default for BatteryProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "windows"))]
fn read_battery() -> Option<(f64, f64)> {
    let dir = Path::new("/sys/class/power_supply");
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let base = entry.path();
        let capacity: f64 = fs::read_to_string(base.join("capacity"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let status = fs::read_to_string(base.join("status")).unwrap_or_default();
        let charging = if status.trim().eq_ignore_ascii_case("charging") {
            1.0
        } else {
            0.0
        };
        return Some((capacity, charging));
    }
    None
}

#[cfg(target_os = "windows")]
fn read_battery() -> Option<(f64, f64)> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_Battery | Select-Object EstimatedChargeRemaining,BatteryStatus | ConvertTo-Json",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let percent = json.get("EstimatedChargeRemaining")?.as_f64()?;
    let status = json.get("BatteryStatus")?.as_f64()?;
    let charging = if status == 2.0 { 1.0 } else { 0.0 };
    Some((percent, charging))
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn read_battery() -> Option<(f64, f64)> {
    None
}

impl Probe for BatteryProbe {
    fn name(&self) -> &'static str {
        "battery"
    }

    fn poll(&self) -> Metric {
        let samples = match read_battery() {
            Some((percent, charging)) => vec![
                Sample {
                    label: "charge".to_string(),
                    value: percent,
                    unit: "%".to_string(),
                },
                Sample {
                    label: "charging".to_string(),
                    value: charging,
                    unit: "bool".to_string(),
                },
            ],
            None => Vec::new(),
        };
        Metric::new(self.name(), samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_poll_ne_panique_pas() {
        let probe = BatteryProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "battery");
        if let Some(p) = m.primary_value() {
            assert!((0.0..=100.0).contains(&p));
        }
    }
}
