use std::collections::HashMap;
use std::sync::Mutex;

use super::{Metric, Probe, Sample};

const TOP_N: usize = 5;

/// Top processus consommateurs CPU (lecture seule) :
/// Linux : delta des jiffies /proc/<pid>/stat entre deux polls ;
/// Windows : `Get-Process` trié par CPU.
pub struct ProcessProbe {
    prev: Mutex<HashMap<u32, u64>>,
    prev_total: Mutex<u64>,
}

impl ProcessProbe {
    pub fn new() -> Self {
        ProcessProbe {
            prev: Mutex::new(HashMap::new()),
            prev_total: Mutex::new(0),
        }
    }
}

impl Default for ProcessProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "windows"))]
fn total_jiffies() -> u64 {
    std::fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|c| {
            c.lines()
                .next()
                .and_then(|l| l.strip_prefix("cpu "))
                .map(|rest| {
                    rest.split_whitespace()
                        .filter_map(|f| f.parse::<u64>().ok())
                        .sum::<u64>()
                })
        })
        .unwrap_or(0)
}

#[cfg(not(target_os = "windows"))]
fn read_processes() -> Vec<(u32, String, u64)> {
    let mut out = Vec::new();
    let entries = match std::fs::read_dir("/proc") {
        Ok(e) => e,
        Err(_) => return out,
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(pid) = name.parse::<u32>() else {
            continue;
        };
        let comm = std::fs::read_to_string(entry.path().join("comm"))
            .map(|c| c.trim().to_string())
            .unwrap_or_else(|_| name.clone());
        let stat = match std::fs::read_to_string(entry.path().join("stat")) {
            Ok(s) => s,
            Err(_) => continue,
        };
        // champs utime/stime après le comm entre parenthèses (champs 14/15 du stat)
        let Some(close) = stat.rfind(')') else {
            continue;
        };
        let fields: Vec<&str> = stat[close + 2..].split_whitespace().collect();
        if fields.len() < 13 {
            continue;
        }
        let utime: u64 = fields[11].parse().unwrap_or(0);
        let stime: u64 = fields[12].parse().unwrap_or(0);
        out.push((pid, comm, utime + stime));
    }
    out
}

#[cfg(target_os = "windows")]
fn total_jiffies() -> u64 {
    1
}

#[cfg(target_os = "windows")]
fn read_processes() -> Vec<(u32, String, u64)> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-Process | Where-Object {$_.CPU -ne $null} | Sort-Object CPU -Descending | Select-Object -First 10 Id,ProcessName,CPU | ConvertTo-Csv -NoTypeInformation",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .skip(1)
            .filter_map(|l| {
                let f: Vec<&str> = l.split(',').map(|s| s.trim_matches('"')).collect();
                if f.len() < 4 {
                    return None;
                }
                Some((
                    f[0].parse().unwrap_or(0),
                    f[1].to_string(),
                    (f[2].parse::<f64>().unwrap_or(0.0) * 100.0) as u64,
                ))
            })
            .collect(),
        _ => Vec::new(),
    }
}

impl Probe for ProcessProbe {
    fn name(&self) -> &'static str {
        "process"
    }

    fn poll(&self) -> Metric {
        let procs = read_processes();
        let total = total_jiffies();
        let mut prev = match self.prev.lock() {
            Ok(g) => g,
            Err(_) => return Metric::new(self.name(), Vec::new()),
        };
        let mut prev_total = match self.prev_total.lock() {
            Ok(g) => g,
            Err(_) => return Metric::new(self.name(), Vec::new()),
        };
        let dtotal = total.saturating_sub(*prev_total);
        let mut scored: Vec<(String, f64)> = Vec::new();
        let mut new_prev = HashMap::new();
        for (pid, name, jiffies) in procs {
            new_prev.insert(pid, jiffies);
            #[cfg(not(target_os = "windows"))]
            if dtotal > 0 {
                if let Some(p) = prev.get(&pid) {
                    let d = jiffies.saturating_sub(*p);
                    scored.push((name, d as f64 / dtotal as f64 * 100.0));
                }
            }
            #[cfg(target_os = "windows")]
            scored.push((name, jiffies as f64 / 100.0));
        }
        *prev = new_prev;
        *prev_total = total;
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(TOP_N);
        let samples = scored
            .into_iter()
            .map(|(name, cpu)| Sample {
                label: name,
                value: cpu,
                unit: "%".to_string(),
            })
            .collect();
        Metric::new(self.name(), samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_poll_retourne_une_metrique_lecture_seule() {
        let probe = ProcessProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "process");
        assert!(m.samples.len() <= TOP_N);
        let m2 = probe.poll();
        assert_eq!(m2.probe, "process");
    }
}
