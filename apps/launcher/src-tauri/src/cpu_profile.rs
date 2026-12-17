use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuCapabilities {
    pub vendor: String,
    pub family: u32,
    pub model: u32,
    pub avx2: bool,
    pub avx512f: bool,
    pub x86_64_v3: bool,
}

#[cfg(target_arch = "x86_64")]
pub fn detect() -> CpuCapabilities {
    use std::arch::x86_64::__cpuid;

    let root = unsafe { __cpuid(0) };
    let leaf = unsafe { __cpuid(1) };

    let mut vendor = Vec::with_capacity(12);
    vendor.extend_from_slice(&root.ebx.to_le_bytes());
    vendor.extend_from_slice(&root.edx.to_le_bytes());
    vendor.extend_from_slice(&root.ecx.to_le_bytes());

    let base_family = (leaf.eax >> 8) & 0xf;
    let base_model = (leaf.eax >> 4) & 0xf;
    let ext_family = (leaf.eax >> 20) & 0xff;
    let ext_model = (leaf.eax >> 16) & 0xf;

    let family = if base_family == 0xf {
        base_family + ext_family
    } else {
        base_family
    };

    let model = if base_family == 0x6 || base_family == 0xf {
        base_model | (ext_model << 4)
    } else {
        base_model
    };

    let v3 =
        is_x86_feature_detected!("sse3") &&
        is_x86_feature_detected!("ssse3") &&
        is_x86_feature_detected!("sse4.1") &&
        is_x86_feature_detected!("sse4.2") &&
        is_x86_feature_detected!("popcnt") &&
        is_x86_feature_detected!("avx") &&
        is_x86_feature_detected!("avx2") &&
        is_x86_feature_detected!("bmi1") &&
        is_x86_feature_detected!("bmi2") &&
        is_x86_feature_detected!("f16c") &&
        is_x86_feature_detected!("fma") &&
        is_x86_feature_detected!("lzcnt") &&
        is_x86_feature_detected!("cmpxchg16b") &&
        {
            let ext = unsafe { __cpuid(0x80000000) };
            ext.eax >= 0x80000001 &&
            (unsafe { __cpuid(0x80000001) }.ecx & 1 != 0)
        };

    CpuCapabilities {
        vendor: String::from_utf8_lossy(&vendor).into_owned(),
        family,
        model,
        avx2: is_x86_feature_detected!("avx2"),
        avx512f: is_x86_feature_detected!("avx512f"),
        x86_64_v3: v3,
    }
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detect() -> CpuCapabilities {
    CpuCapabilities {
        vendor: "Unknown".into(),
        family: 0,
        model: 0,
        avx2: false,
        avx512f: false,
        x86_64_v3: false,
    }
}

#[tauri::command]
pub fn get_cpu_capabilities() -> CpuCapabilities {
    detect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_capabilities_are_consistent() {
        let cpu = detect();

        println!("{cpu:#?}");

        if cpu.x86_64_v3 {
            assert!(cpu.avx2);
        }
    }
}
