use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;

use super::{Metric, Probe, Sample};

/// Sonde CPU via `/proc/stat` (Linux) ou `Win32_Processor.LoadPercentage` (Windows).
pub struct CpuProbe {
    prev: Mutex<Option<(u64, u64)>>, // (busy, total) en jiffies
}

impl CpuProbe {
    pub fn new() -> Self {
        CpuProbe {
            prev: Mutex::new(None),
        }
    }
}

impl Default for CpuProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "windows"))]
fn read_cpu_jiffies() -> Option<(u64, u64, usize)> {
    let content = std::fs::read_to_string("/proc/stat").ok()?;
    let mut global: Option<(u64, u64)> = None;
    let mut cores = 0usize;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("cpu ") {
            let fields: Vec<u64> = rest
                .split_whitespace()
                .filter_map(|f| f.parse().ok())
                .collect();
            if fields.len() >= 4 {
                let idle = fields[3] + fields.get(4).copied().unwrap_or(0);
                let total: u64 = fields.iter().sum();
                global = Some((total - idle, total));
            }
        } else if line.starts_with("cpu")
            && line[3..]
                .chars()
                .next()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
        {
            cores += 1;
        }
    }
    global.map(|g| (g.0, g.1, cores))
}

#[cfg(target_os = "windows")]
fn read_cpu_jiffies() -> Option<(u64, u64, usize)> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let pct: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some(((pct * 100.0) as u64, 10_000, 0))
}

impl Probe for CpuProbe {
    fn name(&self) -> &'static str {
        "cpu"
    }

    fn poll(&self) -> Metric {
        let current = match read_cpu_jiffies() {
            Some(c) => c,
            None => return Metric::new(self.name(), Vec::new()),
        };
        let mut guard = match self.prev.lock() {
            Ok(g) => g,
            Err(_) => return Metric::new(self.name(), Vec::new()),
        };
        let percent = match guard.as_ref() {
            Some((prev_busy, prev_total)) => {
                let dbusy = current.0.saturating_sub(*prev_busy);
                let dtotal = current.1.saturating_sub(*prev_total);
                if dtotal > 0 {
                    dbusy as f64 / dtotal as f64 * 100.0
                } else {
                    0.0
                }
            }
            None => {
                // première mesure : échantillon sur 200 ms
                sleep(Duration::from_millis(200));
                match read_cpu_jiffies() {
                    Some(c2) => {
                        let dbusy = c2.0.saturating_sub(current.0);
                        let dtotal = c2.1.saturating_sub(current.1);
                        if dtotal > 0 {
                            dbusy as f64 / dtotal as f64 * 100.0
                        } else {
                            0.0
                        }
                    }
                    None => 0.0,
                }
            }
        };
        *guard = Some((current.0, current.1));
        let mut samples = vec![Sample {
            label: "global".to_string(),
            value: percent,
            unit: "%".to_string(),
        }];
        for i in 0..current.2 {
            samples.push(Sample {
                label: format!("cpu{i}"),
                value: percent / current.2.max(1) as f64, // lissage global réparti (delta par cœur non suivi)
                unit: "%".to_string(),
            });
        }
        Metric::new(self.name(), samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_poll_retourne_une_metrique() {
        let probe = CpuProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "cpu");
        assert!(!m.samples.is_empty());
        let pct = m.primary_value().expect("pourcentage global");
        assert!((0.0..=100.0).contains(&pct));
        let m2 = probe.poll();
        assert!((0.0..=100.0).contains(&m2.primary_value().unwrap_or(0.0)));
    }
}
