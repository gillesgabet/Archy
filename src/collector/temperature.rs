use super::{Metric, Probe, Sample};

/// Températures via `/sys/class/thermal` (Linux) ou `MSAcpi_ThermalZoneTemperature` (Windows).
pub struct TemperatureProbe;

impl TemperatureProbe {
    pub fn new() -> Self {
        TemperatureProbe
    }
}

impl Default for TemperatureProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "windows"))]
fn read_temps() -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let dir = match std::fs::read_dir("/sys/class/thermal") {
        Ok(d) => d,
        Err(_) => return out,
    };
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let zone = entry.path().join(&name);
        let temp_millic = std::fs::read_to_string(zone.join("temp")).ok();
        let label = std::fs::read_to_string(zone.join("type"))
            .map(|t| t.trim().to_string())
            .unwrap_or_else(|_| name.clone());
        if let Some(t) = temp_millic {
            if let Ok(milli) = t.trim().parse::<f64>() {
                out.push((label, milli / 1000.0));
            }
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn read_temps() -> Vec<(String, f64)> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance MSAcpi_ThermalZoneTemperature -Namespace root/wmi | Select-Object InstanceName,CurrentTemperature | ConvertTo-Csv -NoTypeInformation",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .skip(1)
            .filter_map(|l| {
                let f: Vec<&str> = l.split(',').map(|s| s.trim_matches('"')).collect();
                if f.len() < 2 {
                    return None;
                }
                let kelvin_x10: f64 = f[1].parse().ok()?;
                Some((f[0].to_string(), kelvin_x10 / 10.0 - 273.15))
            })
            .collect(),
        _ => Vec::new(),
    }
}

impl Probe for TemperatureProbe {
    fn name(&self) -> &'static str {
        "temperature"
    }

    fn poll(&self) -> Metric {
        let samples = read_temps()
            .into_iter()
            .map(|(label, temp)| Sample {
                label,
                value: temp,
                unit: "°C".to_string(),
            })
            .collect();
        Metric::new(self.name(), samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperature_poll_ne_panique_pas() {
        let probe = TemperatureProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "temperature");
    }
}
