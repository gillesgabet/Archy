use std::process::Command;

use super::{Metric, Probe, Sample};

/// Sonde GPU (lecture seule) : `lspci` (Linux) / `Win32_VideoController` (Windows),
/// utilisation via `nvidia-smi` si présent.
pub struct GpuProbe;

impl GpuProbe {
    pub fn new() -> Self {
        GpuProbe
    }
}

impl Default for GpuProbe {
    fn default() -> Self {
        Self::new()
    }
}

fn run_command(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn adapter_names() -> Vec<String> {
    run_command(
        "powershell",
        &[
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name",
        ],
    )
    .map(|out| {
        out.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect()
    })
    .unwrap_or_default()
}

#[cfg(not(target_os = "windows"))]
fn adapter_names() -> Vec<String> {
    run_command("lspci", &[])
        .map(|out| {
            out.lines()
                .filter(|l| l.contains("VGA compatible controller") || l.contains("3D controller"))
                .filter_map(|l| l.split(": ").nth(1).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn utilization_percent() -> Vec<f64> {
    run_command(
        "nvidia-smi",
        &[
            "--query-gpu=utilization.gpu",
            "--format=csv,noheader,nounits",
        ],
    )
    .map(|out| {
        out.lines()
            .filter_map(|l| l.trim().parse::<f64>().ok())
            .collect()
    })
    .unwrap_or_default()
}

impl Probe for GpuProbe {
    fn name(&self) -> &'static str {
        "gpu"
    }

    fn poll(&self) -> Metric {
        let names = adapter_names();
        let utils = utilization_percent();
        let samples = names
            .iter()
            .enumerate()
            .map(|(i, name)| Sample {
                label: name.clone(),
                value: utils.get(i).copied().unwrap_or(0.0),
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
    fn gpu_poll_ne_panique_pas() {
        let probe = GpuProbe::new();
        let m = probe.poll();
        assert_eq!(m.probe, "gpu");
        for s in &m.samples {
            assert!((0.0..=100.0).contains(&s.value));
        }
    }
}
