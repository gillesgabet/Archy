use std::sync::Mutex;

use sysinfo::System;

use super::{Metric, Probe, Sample};

pub struct RamProbe {
    sys: Mutex<Option<System>>,
}

impl RamProbe {
    pub fn new() -> Self {
        RamProbe {
            sys: Mutex::new(System::new().ok()),
        }
    }
}

impl Default for RamProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl Probe for RamProbe {
    fn name(&self) -> &'static str {
        "ram"
    }

    fn poll(&self) -> Metric {
        let mut guard = match self.sys.lock() {
            Ok(guard) => guard,
            Err(_) => return Metric::new(self.name(), Vec::new()),
        };
        let Some(sys) = guard.as_mut() else {
            return Metric::new(self.name(), Vec::new());
        };
        sys.refresh_memory();
        let total = sys.total_memory() as f64;
        let used = sys.used_memory() as f64;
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
