use super::{Metric, Probe, Sample};

/// Sonde réseau via `/proc/net/dev` (Linux) ou `Get-NetAdapterStatistics` (Windows). Octets totaux.
pub struct NetworkProbe;

impl NetworkProbe {
    pub fn new() -> Self {
        NetworkProbe
    }
}

impl Default for NetworkProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "windows"))]
fn read_interfaces() -> Vec<(String, u64, u64)> {
    let content = match std::fs::read_to_string("/proc/net/dev") {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    for line in content.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let fields: Vec<&str> = rest.split_whitespace().collect();
        if fields.len() < 9 {
            continue;
        }
        let rx: u64 = fields[0].parse().unwrap_or(0);
        let tx: u64 = fields[8].parse().unwrap_or(0);
        out.push((name.trim().to_string(), rx, tx));
    }
    out
}

#[cfg(target_os = "windows")]
fn read_interfaces() -> Vec<(String, u64, u64)> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-NetAdapterStatistics | Select-Object Name,ReceivedBytes,SentBytes | ConvertTo-Csv -NoTypeInformation",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .skip(1)
            .filter_map(|l| {
                let f: Vec<&str> = l.split(',').map(|s| s.trim_matches('"')).collect();
                if f.len() < 3 {
                    return None;
                }
                Some((
                    f[0].to_string(),
                    f[1].parse().unwrap_or(0),
                    f[2].parse().unwrap_or(0),
                ))
            })
            .collect(),
        _ => Vec::new(),
    }
}

impl Probe for NetworkProbe {
    fn name(&self) -> &'static str {
        "network"
    }

    fn poll(&self) -> Metric {
        let mut samples = Vec::new();
        for (name, rx, tx) in read_interfaces() {
            samples.push(Sample {
                label: format!("{name} rx_total"),
                value: rx as f64,
                unit: "o".to_string(),
            });
            samples.push(Sample {
                label: format!("{name} tx_total"),
                value: tx as f64,
                unit: "o".to_string(),
            });
        }
        Metric::new(self.name(), samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_poll_retourne_une_metrique() {
        let probe = NetworkProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "network");
        assert!(!m.samples.is_empty(), "au moins une interface attendue");
    }
}
