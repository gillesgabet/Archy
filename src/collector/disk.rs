use std::collections::HashSet;

use super::{Metric, Probe, Sample};

/// Sondes disques : points de montage de `/proc/mounts` + `df -Pk` (Linux),
/// `Win32_LogicalDisk` (Windows). Lecture seule.
pub struct DiskProbe;

impl DiskProbe {
    pub fn new() -> Self {
        DiskProbe
    }
}

impl Default for DiskProbe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "windows"))]
fn mount_points() -> Vec<String> {
    let content = match std::fs::read_to_string("/proc/mounts") {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in content.lines() {
        let mut fields = line.split_whitespace();
        let _dev = fields.next();
        let Some(mount) = fields.next() else { continue };
        let Some(fs) = fields.next() else { continue };
        if matches!(
            fs,
            "proc"
                | "sysfs"
                | "devtmpfs"
                | "devpts"
                | "tmpfs"
                | "cgroup"
                | "cgroup2"
                | "overlay"
                | "squashfs"
                | "ramfs"
                | "fusectl"
                | "mqueue"
                | "hugetlbfs"
                | "configfs"
                | "debugfs"
                | "tracefs"
                | "securityfs"
                | "pstore"
                | "bpf"
                | "autofs"
                | "binfmt_misc"
                | "nsfs"
        ) {
            continue;
        }
        let mount = mount.replace("\\040", " ");
        if seen.insert(mount.clone()) {
            out.push(mount);
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn mount_points() -> Vec<String> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_LogicalDisk -Filter \"DriveType=3\" | Select-Object -ExpandProperty DeviceID",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(|l| format!("{}:\\", l.trim()))
            .filter(|s| s != ":\\")
            .collect(),
        _ => Vec::new(),
    }
}

/// `df -Pk <mount>` → (total_kb, used_kb), unité 1K POSIX.
#[cfg(not(target_os = "windows"))]
fn df_kb(mount: &str) -> Option<(u64, u64)> {
    let out = std::process::Command::new("df")
        .args(["-Pk", mount])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().nth(1)?;
    let fields: Vec<&str> = line.split_whitespace().collect();
    if fields.len() < 3 {
        return None;
    }
    Some((fields[1].parse().ok()?, fields[2].parse().ok()?))
}

#[cfg(target_os = "windows")]
fn df_kb(mount: &str) -> Option<(u64, u64)> {
    let letter = mount.trim_end_matches('\\');
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "$d = Get-CimInstance Win32_LogicalDisk -Filter \"DeviceID='{letter}'\"; \"$([math]::Round($d.Size/1024)) $([math]::Round(($d.Size-$d.FreeSpace)/1024))\""
            ),
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut it = text.split_whitespace();
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

impl Probe for DiskProbe {
    fn name(&self) -> &'static str {
        "disk"
    }

    fn poll(&self) -> Metric {
        let mut samples = Vec::new();
        for mount in mount_points() {
            if let Some((total_kb, used_kb)) = df_kb(&mount) {
                let total = total_kb as f64 * 1024.0;
                let used = used_kb as f64 * 1024.0;
                let percent = if total > 0.0 {
                    used / total * 100.0
                } else {
                    0.0
                };
                let gb = 1_073_741_824.0;
                samples.push(Sample {
                    label: format!("{mount} used_percent"),
                    value: percent,
                    unit: "%".to_string(),
                });
                samples.push(Sample {
                    label: format!("{mount} used"),
                    value: used / gb,
                    unit: "Gio".to_string(),
                });
            }
        }
        Metric::new(self.name(), samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_poll_retourne_une_metrique() {
        let probe = DiskProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "disk");
        assert!(!m.samples.is_empty(), "au moins un disque attendu");
    }
}
