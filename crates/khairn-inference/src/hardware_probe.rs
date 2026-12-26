use khairn_domain::{HardwareProfile, HardwareProfileProbe};

/// Safely probes basic host CPU/OS attributes to suggest a local hardware tier profile.
pub fn probe_hardware() -> HardwareProfileProbe {
    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let recommended_profile = if logical_cpus >= 12 {
        HardwareProfile::Pro
    } else if logical_cpus >= 6 {
        HardwareProfile::Balanced
    } else {
        HardwareProfile::Lite
    };

    HardwareProfileProbe {
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        logical_cpus,
        recommended_profile,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_host_machine_when_probed_then_returns_non_zero_cpu_count() {
        let probe = probe_hardware();
        assert!(probe.logical_cpus >= 1);
        assert!(!probe.os.is_empty());
        assert!(!probe.arch.is_empty());
    }
}
