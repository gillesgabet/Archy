use super::{Metric, Probe, Sample};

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

impl Probe for DiskProbe {
    fn name(&self) -> &'static str {
        "disk"
    }

    fn poll(&self) -> Metric {
        let mut samples = Vec::new();
        if let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() {
            for disk in &disks {
                let total = disk.total_space() as f64;
                let available = disk.available_space() as f64;
                let used = total - available;
                let percent = if total > 0.0 {
                    used / total * 100.0
                } else {
                    0.0
                };
                let mount = disk.mount_point().to_string_lossy().to_string();
                samples.push(Sample {
                    label: format!("{mount} used_percent"),
                    value: percent,
                    unit: "%".to_string(),
                });
                samples.push(Sample {
                    label: format!("{mount} used"),
                    value: used / 1_073_741_824.0,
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
