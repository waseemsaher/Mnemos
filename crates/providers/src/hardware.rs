//! On-demand resource estimates. Never run a discovered executable.
use serde::Serialize;
use std::path::Path;
use sysinfo::{Gpus, MemoryRefreshKind, System};

#[derive(Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Recommendation {
    Lightweight,
    Hybrid,
    LocalGeneration,
}

#[derive(Serialize)]
pub struct Graphics {
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub dedicated_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
}

#[derive(Serialize)]
pub struct Hardware {
    pub os: &'static str,
    pub architecture: &'static str,
    pub cpu_threads: Option<usize>,
    pub total_ram_bytes: Option<u64>,
    pub available_ram_bytes: Option<u64>,
    pub available_disk_bytes: Option<u64>,
    pub graphics: Option<Vec<Graphics>>,
    pub runtime_names_on_path: Option<Vec<&'static str>>,
    pub recommendation: Recommendation,
}

fn recommendation(total: u64, available: u64, vram: u64) -> Recommendation {
    const GIB: u64 = 1 << 30;
    if total < 12 * GIB || available < 4 * GIB {
        Recommendation::Lightweight
    } else if (total >= 24 * GIB && available >= 12 * GIB)
        || (available >= 6 * GIB && vram >= 3 * GIB)
    {
        Recommendation::LocalGeneration
    } else {
        Recommendation::Hybrid
    }
}

fn runtime_names() -> Vec<&'static str> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<_> = std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute() && !dir.to_string_lossy().starts_with(r"\\"))
        .take(128)
        .collect();
    ["ollama", "llama-server", "local-ai", "lms"]
        .into_iter()
        .filter(|name| {
            let filename = format!("{name}{}", std::env::consts::EXE_SUFFIX);
            dirs.iter().any(|dir| dir.join(&filename).is_file())
        })
        .collect()
}

fn graphics() -> Option<Vec<Graphics>> {
    let devices = Gpus::new_with_refreshed_list().ok()?;
    Some(
        devices
            .iter()
            .map(|gpu| {
                let total = gpu.total_memory();
                Graphics {
                    vendor: gpu.vendor().map(str::to_owned),
                    model: gpu.model().map(str::to_owned),
                    dedicated_bytes: total,
                    available_bytes: total
                        .zip(gpu.used_memory())
                        .map(|(max, used)| max.saturating_sub(used)),
                }
            })
            .collect(),
    )
}

/// Probe memory and storage without reading a vault or contacting a runtime.
/// GPU driver discovery and PATH metadata checks each require a separate opt-in.
pub fn detect(storage: &Path, gpu: bool, runtimes: bool) -> Hardware {
    let ram = System::new().ok().and_then(|mut system| {
        system.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let total = system.total_memory();
        let available = system.available_memory();
        if total == 0 {
            return None;
        }
        Some(match system.cgroup_limits() {
            Some(c) if c.total_memory > 0 && c.total_memory < total => {
                (total.min(c.total_memory), available.min(c.free_memory))
            }
            _ => (total, available),
        })
    });
    let graphics = if gpu { graphics() } else { None };
    let vram = graphics
        .iter()
        .flatten()
        .filter_map(|device| device.available_bytes)
        .max()
        .unwrap_or(0);
    let total = ram.map(|r| r.0);
    let available = ram.map(|r| r.1);
    Hardware {
        os: std::env::consts::OS,
        architecture: std::env::consts::ARCH,
        cpu_threads: std::thread::available_parallelism().ok().map(usize::from),
        total_ram_bytes: total,
        available_ram_bytes: available,
        available_disk_bytes: storage
            .ancestors()
            .find_map(|p| fs4::available_space(p).ok()),
        graphics,
        runtime_names_on_path: runtimes.then(runtime_names),
        recommendation: recommendation(total.unwrap_or(0), available.unwrap_or(0), vram),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conservative_under_memory_pressure() {
        const GIB: u64 = 1 << 30;
        assert_eq!(
            recommendation(4 * GIB, 3 * GIB, 0),
            Recommendation::Lightweight
        );
        assert_eq!(
            recommendation(32 * GIB, GIB, 10 * GIB),
            Recommendation::Lightweight
        );
        assert_eq!(recommendation(16 * GIB, 7 * GIB, 0), Recommendation::Hybrid);
        assert_eq!(
            recommendation(16 * GIB, 7 * GIB, 4 * GIB),
            Recommendation::LocalGeneration
        );
        assert_eq!(
            recommendation(32 * GIB, 16 * GIB, 0),
            Recommendation::LocalGeneration
        );
    }

    #[test]
    fn no_paths_or_optional_probes_by_default() {
        let tmp = tempfile::tempdir().unwrap();
        let report = detect(&tmp.path().join("private-example"), false, false);
        assert!(report.graphics.is_none() && report.runtime_names_on_path.is_none());
        let text = serde_json::to_string(&report).unwrap();
        assert!(!text.contains("private-example"));
        assert!(!text.contains(tmp.path().to_str().unwrap()));
    }
}
