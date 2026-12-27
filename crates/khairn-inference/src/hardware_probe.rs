use std::path::Path;
use std::process::Command;

use khairn_domain::{HardwareProfile, HardwareProfileProbe};

/// Parses Linux `/proc/meminfo` and returns total RAM in MiB (`0` if absent/invalid).
pub fn parse_proc_meminfo_mb(raw: &str) -> u64 {
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            if let Some(kb_str) = rest.split_whitespace().next() {
                if let Ok(kb) = kb_str.parse::<u64>() {
                    return kb / 1024;
                }
            }
        }
    }
    0
}

/// Identifies GPU vendor and best available local acceleration backend.
pub fn detect_gpu_acceleration(
    gpu_hint: &str,
    has_cuda: bool,
    has_rocm: bool,
    has_vulkan: bool,
) -> (Option<String>, &'static str) {
    let lower = gpu_hint.to_ascii_lowercase();
    let is_apple_silicon = lower.contains("apple silicon") || lower.contains("metal");
    let vendor = if lower.contains("nvidia") || has_cuda {
        Some("NVIDIA".to_owned())
    } else if lower.contains("amd") || lower.contains("radeon") || has_rocm {
        Some("AMD".to_owned())
    } else if lower.contains("intel") {
        Some("Intel".to_owned())
    } else if lower.contains("apple") {
        Some("Apple".to_owned())
    } else {
        None
    };

    let acceleration = if has_cuda {
        "cuda"
    } else if has_rocm {
        "rocm"
    } else if is_apple_silicon {
        "metal"
    } else if has_vulkan {
        "vulkan"
    } else {
        "cpu"
    };

    (vendor, acceleration)
}

/// Recommends a local hardware profile from logical CPU count, RAM MiB, and GPU backend.
pub fn recommend_hardware_profile(
    logical_cpus: usize,
    total_memory_mb: u64,
    acceleration: &str,
) -> HardwareProfile {
    let has_gpu = matches!(acceleration, "cuda" | "rocm" | "vulkan" | "metal");
    if (total_memory_mb >= 24_576 && has_gpu)
        || (logical_cpus >= 12 && (total_memory_mb == 0 || total_memory_mb >= 16_384))
    {
        HardwareProfile::Pro
    } else if (acceleration == "metal" && total_memory_mb >= 16_384)
        || (logical_cpus >= 6 && (total_memory_mb == 0 || total_memory_mb >= 12_288))
    {
        HardwareProfile::Balanced
    } else {
        HardwareProfile::Lite
    }
}

fn read_total_memory_mb() -> u64 {
    if cfg!(target_os = "linux") {
        return std::fs::read_to_string("/proc/meminfo")
            .map(|raw| parse_proc_meminfo_mb(&raw))
            .unwrap_or(0);
    }
    if cfg!(target_os = "macos") {
        if let Ok(out) = Command::new("sysctl").args(["-n", "hw.memsize"]).output() {
            if out.status.success() {
                if let Ok(raw) = String::from_utf8(out.stdout) {
                    if let Ok(bytes) = raw.trim().parse::<u64>() {
                        return bytes / (1024 * 1024);
                    }
                }
            }
        }
    }
    0
}

fn has_vulkan_icd() -> bool {
    let icd_dir = Path::new("/usr/share/vulkan/icd.d");
    std::fs::read_dir(icd_dir)
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}

/// Safely probes host CPU/RAM/GPU attributes to suggest a local hardware tier profile.
pub fn probe_hardware() -> HardwareProfileProbe {
    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let total_memory_mb = read_total_memory_mb();
    let has_cuda = Path::new("/dev/nvidia0").exists();
    let has_rocm = Path::new("/dev/kfd").exists();
    let has_vulkan = has_vulkan_icd();
    let gpu_hint = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "Apple Silicon Metal"
    } else if cfg!(target_os = "macos") {
        "Apple"
    } else {
        ""
    };
    let (gpu_vendor, acceleration) =
        detect_gpu_acceleration(gpu_hint, has_cuda, has_rocm, has_vulkan);
    let recommended_profile =
        recommend_hardware_profile(logical_cpus, total_memory_mb, acceleration);

    HardwareProfileProbe {
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        logical_cpus,
        total_memory_mb,
        gpu_vendor,
        acceleration: acceleration.to_owned(),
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
        assert!(!probe.acceleration.is_empty());
    }

    #[test]
    fn given_proc_meminfo_when_parsed_then_returns_total_mib() {
        let sample = "MemTotal:       32768000 kB\nMemFree:        12000000 kB\n";
        assert_eq!(parse_proc_meminfo_mb(sample), 32_000);
        assert_eq!(parse_proc_meminfo_mb("invalid"), 0);
    }

    #[test]
    fn given_gpu_flags_when_detected_then_prioritizes_cuda_rocm_metal_vulkan_cpu() {
        assert_eq!(
            detect_gpu_acceleration("", true, false, true),
            (Some("NVIDIA".to_owned()), "cuda")
        );
        assert_eq!(
            detect_gpu_acceleration("", false, true, true),
            (Some("AMD".to_owned()), "rocm")
        );
        assert_eq!(
            detect_gpu_acceleration("Apple Silicon Metal", false, false, false),
            (Some("Apple".to_owned()), "metal")
        );
        assert_eq!(
            detect_gpu_acceleration("Intel Arc", false, false, true),
            (Some("Intel".to_owned()), "vulkan")
        );
        assert_eq!(
            detect_gpu_acceleration("", false, false, false),
            (None, "cpu")
        );
    }

    #[test]
    fn given_hardware_specs_when_recommended_then_assigns_lite_balanced_or_pro() {
        assert_eq!(
            recommend_hardware_profile(4, 8_192, "cpu"),
            HardwareProfile::Lite
        );
        assert_eq!(
            recommend_hardware_profile(8, 8_192, "metal"),
            HardwareProfile::Lite
        );
        assert_eq!(
            recommend_hardware_profile(8, 16_384, "metal"),
            HardwareProfile::Balanced
        );
        assert_eq!(
            recommend_hardware_profile(10, 32_768, "metal"),
            HardwareProfile::Pro
        );
        assert_eq!(
            recommend_hardware_profile(8, 16_384, "vulkan"),
            HardwareProfile::Balanced
        );
        assert_eq!(
            recommend_hardware_profile(16, 16_384, "cpu"),
            HardwareProfile::Pro
        );
        assert_eq!(
            recommend_hardware_profile(8, 32_768, "cuda"),
            HardwareProfile::Pro
        );
    }
}
