use std::sync::Mutex;
use std::thread::sleep;

use sysinfo::System;

use super::{Metric, Probe, Sample};

pub struct CpuProbe {
    sys: Mutex<Option<System>>,
}

impl CpuProbe {
    pub fn new() -> Self {
        CpuProbe {
            sys: Mutex::new(System::new().ok()),
        }
    }
}

impl Default for CpuProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl Probe for CpuProbe {
    fn name(&self) -> &'static str {
        "cpu"
    }

    fn poll(&self) -> Metric {
        let mut guard = match self.sys.lock() {
            Ok(guard) => guard,
            Err(_) => return Metric::new(self.name(), Vec::new()),
        };
        let Some(sys) = guard.as_mut() else {
            return Metric::new(self.name(), Vec::new());
        };
        sys.refresh_cpu_all();
        sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        sys.refresh_cpu_all();
        let mut samples = vec![Sample {
            label: "global".to_string(),
            value: f64::from(sys.global_cpu_usage()),
            unit: "%".to_string(),
        }];
        for (i, cpu) in sys.cpus().iter().enumerate() {
            samples.push(Sample {
                label: format!("cpu{i}"),
                value: f64::from(cpu.usage()),
                unit: "%".to_string(),
            });
        }
        Metric::new(self.name(), samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn cpu_poll_retourne_une_metrique() {
        let probe = CpuProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "cpu");
        assert!(!m.samples.is_empty());
        assert!(m.primary_value().is_some());
        sleep(Duration::from_millis(10));
    }
}
