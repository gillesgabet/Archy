//! Sondes système (lecture passive uniquement, std uniquement). Une sonde = un fichier.
//! Linux : `/proc` + `/sys`. Windows : commandes PowerShell `Get-CimInstance` (lecture seule).

pub mod battery;
pub mod cpu;
pub mod disk;
pub mod gpu;
pub mod network;
pub mod process;
pub mod ram;
pub mod temperature;

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use crate::config::ModulesConfig;
use crate::json::{arr, n, obj, s, Value};
use crate::timeutil::now_unix;

#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub label: String,
    pub value: f64,
    pub unit: String,
}

impl Sample {
    pub fn to_json(&self) -> Value {
        obj(vec![
            ("label", s(&self.label)),
            ("value", n(self.value)),
            ("unit", s(&self.unit)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Metric {
    pub probe: String,
    pub timestamp: u64,
    pub samples: Vec<Sample>,
}

impl Metric {
    pub fn new(probe: &str, samples: Vec<Sample>) -> Metric {
        Metric {
            probe: probe.to_string(),
            timestamp: now_unix(),
            samples,
        }
    }

    pub fn primary_value(&self) -> Option<f64> {
        self.samples.first().map(|s| s.value)
    }

    pub fn to_json(&self) -> Value {
        obj(vec![
            ("probe", s(&self.probe)),
            ("timestamp", n(self.timestamp as f64)),
            (
                "samples",
                arr(self.samples.iter().map(Sample::to_json).collect()),
            ),
        ])
    }
}

pub trait Probe: Send + Sync {
    fn name(&self) -> &'static str;
    fn poll(&self) -> Metric;
}

pub fn build_probes(modules: &ModulesConfig) -> Vec<Arc<dyn Probe>> {
    let mut probes: Vec<Arc<dyn Probe>> = Vec::new();
    if modules.cpu {
        probes.push(Arc::new(cpu::CpuProbe::new()));
    }
    if modules.ram {
        probes.push(Arc::new(ram::RamProbe::new()));
    }
    if modules.gpu {
        probes.push(Arc::new(gpu::GpuProbe::new()));
    }
    if modules.disk {
        probes.push(Arc::new(disk::DiskProbe::new()));
    }
    if modules.temperature {
        probes.push(Arc::new(temperature::TemperatureProbe::new()));
    }
    if modules.network {
        probes.push(Arc::new(network::NetworkProbe::new()));
    }
    if modules.battery {
        probes.push(Arc::new(battery::BatteryProbe::new()));
    }
    if modules.process {
        probes.push(Arc::new(process::ProcessProbe::new()));
    }
    probes
}

/// Ring buffer borné (~24 h) : une file par sonde, ordre chronologique.
#[derive(Debug, Clone)]
pub struct HistoryBuffer {
    cap: usize,
    map: HashMap<String, VecDeque<Metric>>,
}

impl HistoryBuffer {
    pub fn new(cap: usize) -> Self {
        HistoryBuffer {
            cap: cap.max(1),
            map: HashMap::new(),
        }
    }

    pub fn cap(&self) -> usize {
        self.cap
    }

    pub fn push(&mut self, metric: Metric) {
        let entry = self.map.entry(metric.probe.clone()).or_default();
        entry.push_back(metric);
        while entry.len() > self.cap {
            entry.pop_front();
        }
    }

    pub fn get(&self, probe: &str) -> Vec<Metric> {
        self.map
            .get(probe)
            .map(|d| d.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn probes(&self) -> Vec<String> {
        let mut names: Vec<String> = self.map.keys().cloned().collect();
        names.sort();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metric(probe: &str, ts: u64, value: f64) -> Metric {
        Metric {
            probe: probe.to_string(),
            timestamp: ts,
            samples: vec![Sample {
                label: "x".to_string(),
                value,
                unit: "%".to_string(),
            }],
        }
    }

    #[test]
    fn ring_buffer_est_borne() {
        let mut buf = HistoryBuffer::new(3);
        for ts in 0..10 {
            buf.push(metric("cpu", ts, ts as f64));
        }
        let points = buf.get("cpu");
        assert_eq!(points.len(), 3);
        assert_eq!(points[0].timestamp, 7);
        assert_eq!(points[2].timestamp, 9);
    }

    #[test]
    fn ring_buffer_preserve_l_ordre_chronologique() {
        let mut buf = HistoryBuffer::new(100);
        buf.push(metric("cpu", 5, 50.0));
        buf.push(metric("cpu", 3, 30.0));
        buf.push(metric("cpu", 4, 40.0));
        let ts: Vec<u64> = buf.get("cpu").iter().map(|m| m.timestamp).collect();
        assert_eq!(ts, vec![5, 3, 4]);
    }

    #[test]
    fn ring_buffer_probe_inconnu_est_vide() {
        let buf = HistoryBuffer::new(10);
        assert!(buf.get("gpu").is_empty());
        assert!(buf.probes().is_empty());
    }

    #[test]
    fn build_probes_respecte_la_section_modules() {
        let modules = ModulesConfig {
            cpu: true,
            ram: true,
            gpu: false,
            disk: false,
            temperature: false,
            network: false,
            battery: false,
            process: false,
        };
        let probes = build_probes(&modules);
        let names: Vec<&str> = probes.iter().map(|p| p.name()).collect();
        assert_eq!(names, vec!["cpu", "ram"]);
    }

    #[test]
    fn metric_to_json_roundtrip() {
        let m = metric("cpu", 42, 12.5);
        let v = m.to_json();
        let parsed = crate::json::parse(&v.to_string()).unwrap();
        assert_eq!(parsed.get("probe").and_then(Value::as_str), Some("cpu"));
        assert_eq!(
            parsed
                .get("samples")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|s| s.get("value"))
                .and_then(Value::as_f64),
            Some(12.5)
        );
    }
}
