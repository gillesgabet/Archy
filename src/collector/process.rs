use std::sync::Mutex;

use sysinfo::{ProcessesToUpdate, System};

use super::{Metric, Probe, Sample};

const TOP_N: usize = 5;

pub struct ProcessProbe {
    sys: Mutex<Option<System>>,
}

impl ProcessProbe {
    pub fn new() -> Self {
        ProcessProbe {
            sys: Mutex::new(System::new().ok()),
        }
    }
}

impl Default for ProcessProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl Probe for ProcessProbe {
    fn name(&self) -> &'static str {
        "process"
    }

    fn poll(&self) -> Metric {
        let mut guard = match self.sys.lock() {
            Ok(guard) => guard,
            Err(_) => return Metric::new(self.name(), Vec::new()),
        };
        let Some(sys) = guard.as_mut() else {
            return Metric::new(self.name(), Vec::new());
        };
        sys.refresh_processes(ProcessesToUpdate::All, true);
        let mut procs: Vec<(String, f32)> = sys
            .processes()
            .values()
            .map(|p| (p.name().to_string_lossy().to_string(), p.cpu_usage()))
            .collect();
        procs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        procs.truncate(TOP_N);
        let samples = procs
            .into_iter()
            .map(|(name, cpu)| Sample {
                label: name,
                value: f64::from(cpu),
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
    }
}
