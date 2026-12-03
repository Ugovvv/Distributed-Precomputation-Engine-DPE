use std::{fs, thread};

#[derive(Debug, Clone)]
pub struct CapabilityManifest {
    pub node_name: String,
    pub architecture: String,
    pub os: String,
    pub cpu: String,
    pub logical_cpus: u32,
    pub simd: String,
    pub memory_bytes: u64,
    pub backends: Vec<String>,
    pub operations: Vec<String>,
    pub transports: Vec<String>,
    pub restrictions: Vec<String>,
}

impl CapabilityManifest {
    pub fn local() -> Self {
        let architecture = std::env::consts::ARCH.to_owned();
        let simd = if architecture == "aarch64" {
            "NEON (AArch64 baseline)"
        } else if architecture == "x86_64" {
            "native C++ backend; feature dispatch not yet profiled"
        } else {
            "not detected"
        }
        .to_owned();
        Self {
            node_name: fs::read_to_string("/etc/hostname")
                .unwrap_or_else(|_| "unknown".into())
                .trim()
                .to_owned(),
            architecture,
            os: std::env::consts::OS.to_owned(),
            cpu: crate::core::ffi::ffi::cpu_name(),
            logical_cpus: thread::available_parallelism()
                .map(|v| v.get() as u32)
                .unwrap_or(1),
            simd,
            memory_bytes: crate::core::telemetry::memory_total_bytes().unwrap_or(0),
            backends: vec!["cpu-cpp20-fma".into()],
            operations: vec!["vector-fma-v1".into()],
            transports: vec!["tcp".into(), "tls1.3-tcp (certificate required)".into()],
            restrictions: vec![
                "no GPU backend is advertised".into(),
                "typed benchmark operation only".into(),
            ],
        }
    }
    pub fn wire(&self) -> String {
        [
            ("name", self.node_name.as_str()),
            ("arch", self.architecture.as_str()),
            ("os", self.os.as_str()),
            ("cpu", self.cpu.as_str()),
            ("cpus", &self.logical_cpus.to_string()),
            ("simd", self.simd.as_str()),
            ("memory", &self.memory_bytes.to_string()),
            ("backends", &self.backends.join(",")),
            ("operations", &self.operations.join(",")),
            ("transports", &self.transports.join(",")),
            ("restrictions", &self.restrictions.join(",")),
        ]
        .iter()
        .map(|(k, v)| format!("{k}={}", v.replace(['\n', '\r', '|'], " ")))
        .collect::<Vec<_>>()
        .join("|")
    }
}
