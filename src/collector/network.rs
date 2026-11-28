use super::{Metric, Probe, Sample};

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

impl Probe for NetworkProbe {
    fn name(&self) -> &'static str {
        "network"
    }

    fn poll(&self) -> Metric {
        let mut samples = Vec::new();
        if let Ok(networks) = sysinfo::Networks::new_with_refreshed_list() {
            for (name, data) in &networks {
                let name = name.to_string_lossy().to_string();
                samples.push(Sample {
                    label: format!("{name} rx_total"),
                    value: data.total_received() as f64,
                    unit: "o".to_string(),
                });
                samples.push(Sample {
                    label: format!("{name} tx_total"),
                    value: data.total_transmitted() as f64,
                    unit: "o".to_string(),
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
    fn network_poll_retourne_une_metrique() {
        let probe = NetworkProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "network");
        assert!(!m.samples.is_empty(), "au moins une interface attendue");
    }
}
