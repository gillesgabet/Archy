use super::{Metric, Probe, Sample};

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

impl Probe for TemperatureProbe {
    fn name(&self) -> &'static str {
        "temperature"
    }

    fn poll(&self) -> Metric {
        let mut samples = Vec::new();
        if let Ok(components) = sysinfo::Components::new_with_refreshed_list() {
            for c in &components {
                samples.push(Sample {
                    label: c.label().to_string(),
                    value: f64::from(c.temperature().unwrap_or(0.0)),
                    unit: "°C".to_string(),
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
    fn temperature_poll_ne_panique_pas() {
        let probe = TemperatureProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "temperature");
    }
}
