use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatibilityReport {
    pub cpu_target: String,
    pub compatible: bool,
    pub missing_features: Vec<String>,
    pub reason: String,
}

#[tauri::command]
pub fn check_build_compatibility(
    engine_directory: String,
) -> Result<CompatibilityReport, String> {

    let root = Path::new(&engine_directory);

    if !root.is_absolute() || !root.is_dir() {
        return Err("Invalid engine directory".into());
    }

    let text = std::fs::read_to_string(
        root.join("build-info.json")
    ).map_err(|e| e.to_string())?;

    let metadata: serde_json::Value =
        serde_json::from_str(
            text.trim_start_matches('\u{feff}')
        ).map_err(|e| e.to_string())?;

    let target = metadata["cpuTarget"]
        .as_str()
        .ok_or("Missing CPU target")?
        .to_owned();

    check_target_compatibility(&target)
}

pub fn check_target_compatibility(
    target: &str,
) -> Result<CompatibilityReport, String> {
    let target = target.to_owned();
    let cpu = crate::cpu_profile::detect();

    let missing = match target.as_str() {
        "x86-64-v3" => check_x86_64_v3(),
        "znver5" => check_znver5(),
        _ => {
            return Ok(CompatibilityReport {
                cpu_target: target,
                compatible: false,
                missing_features: Vec::new(),
                reason: "Unsupported compiler target".into(),
            });
        }
    };

    let architecture_ok = match target.as_str() {
        "znver5" => {
            cpu.vendor == "AuthenticAMD"
                && cpu.family == 0x1a
                && cpu.model == 0x44
        }
        _ => true,
    };

    let compatible =
        architecture_ok
        && cpu.x86_64_v3
        && missing.is_empty();

    let reason = if !architecture_ok {
        "CPU architecture not validated for this build"
    } else if !cpu.x86_64_v3 || !missing.is_empty() {
        "Required CPU instructions unavailable"
    } else {
        "CPU compatibility checks passed"
    };

    Ok(CompatibilityReport {
        cpu_target: target,
        compatible,
        missing_features: missing,
        reason: reason.into(),
    })
}

fn check_x86_64_v3() -> Vec<String> {
    let mut missing = Vec::new();
    if !is_x86_feature_detected!("avx") { missing.push("avx".into()); }
    if !is_x86_feature_detected!("avx2") { missing.push("avx2".into()); }
    if !is_x86_feature_detected!("bmi1") { missing.push("bmi1".into()); }
    if !is_x86_feature_detected!("bmi2") { missing.push("bmi2".into()); }
    if !is_x86_feature_detected!("cmpxchg16b") { missing.push("cmpxchg16b".into()); }
    if !is_x86_feature_detected!("f16c") { missing.push("f16c".into()); }
    if !is_x86_feature_detected!("fma") { missing.push("fma".into()); }
    if !is_x86_feature_detected!("fxsr") { missing.push("fxsr".into()); }
    if !is_x86_feature_detected!("lzcnt") { missing.push("lzcnt".into()); }
    if !is_x86_feature_detected!("movbe") { missing.push("movbe".into()); }
    if !is_x86_feature_detected!("popcnt") { missing.push("popcnt".into()); }
    if !is_x86_feature_detected!("sse") { missing.push("sse".into()); }
    if !is_x86_feature_detected!("sse2") { missing.push("sse2".into()); }
    if !is_x86_feature_detected!("sse3") { missing.push("sse3".into()); }
    if !is_x86_feature_detected!("sse4.1") { missing.push("sse4.1".into()); }
    if !is_x86_feature_detected!("sse4.2") { missing.push("sse4.2".into()); }
    if !is_x86_feature_detected!("ssse3") { missing.push("ssse3".into()); }
    if !is_x86_feature_detected!("xsave") { missing.push("xsave".into()); }
    missing
}

fn check_znver5() -> Vec<String> {
    let mut missing = Vec::new();
    if !is_x86_feature_detected!("adx") { missing.push("adx".into()); }
    if !is_x86_feature_detected!("aes") { missing.push("aes".into()); }
    if !is_x86_feature_detected!("avx") { missing.push("avx".into()); }
    if !is_x86_feature_detected!("avx2") { missing.push("avx2".into()); }
    if !is_x86_feature_detected!("avx512bf16") { missing.push("avx512bf16".into()); }
    if !is_x86_feature_detected!("avx512bitalg") { missing.push("avx512bitalg".into()); }
    if !is_x86_feature_detected!("avx512bw") { missing.push("avx512bw".into()); }
    if !is_x86_feature_detected!("avx512cd") { missing.push("avx512cd".into()); }
    if !is_x86_feature_detected!("avx512dq") { missing.push("avx512dq".into()); }
    if !is_x86_feature_detected!("avx512f") { missing.push("avx512f".into()); }
    if !is_x86_feature_detected!("avx512ifma") { missing.push("avx512ifma".into()); }
    if !is_x86_feature_detected!("avx512vbmi") { missing.push("avx512vbmi".into()); }
    if !is_x86_feature_detected!("avx512vbmi2") { missing.push("avx512vbmi2".into()); }
    if !is_x86_feature_detected!("avx512vl") { missing.push("avx512vl".into()); }
    if !is_x86_feature_detected!("avx512vnni") { missing.push("avx512vnni".into()); }
    if !is_x86_feature_detected!("avx512vp2intersect") { missing.push("avx512vp2intersect".into()); }
    if !is_x86_feature_detected!("avx512vpopcntdq") { missing.push("avx512vpopcntdq".into()); }
    if !is_x86_feature_detected!("avxvnni") { missing.push("avxvnni".into()); }
    if !is_x86_feature_detected!("bmi1") { missing.push("bmi1".into()); }
    if !is_x86_feature_detected!("bmi2") { missing.push("bmi2".into()); }
    if !is_x86_feature_detected!("cmpxchg16b") { missing.push("cmpxchg16b".into()); }
    if !is_x86_feature_detected!("f16c") { missing.push("f16c".into()); }
    if !is_x86_feature_detected!("fma") { missing.push("fma".into()); }
    if !is_x86_feature_detected!("fxsr") { missing.push("fxsr".into()); }
    if !is_x86_feature_detected!("gfni") { missing.push("gfni".into()); }
    if !is_x86_feature_detected!("lzcnt") { missing.push("lzcnt".into()); }
    if !is_x86_feature_detected!("movbe") { missing.push("movbe".into()); }
    if !is_x86_feature_detected!("pclmulqdq") { missing.push("pclmulqdq".into()); }
    if !is_x86_feature_detected!("popcnt") { missing.push("popcnt".into()); }
    if !is_x86_feature_detected!("rdrand") { missing.push("rdrand".into()); }
    if !is_x86_feature_detected!("rdseed") { missing.push("rdseed".into()); }
    if !is_x86_feature_detected!("sha") { missing.push("sha".into()); }
    if !is_x86_feature_detected!("sse") { missing.push("sse".into()); }
    if !is_x86_feature_detected!("sse2") { missing.push("sse2".into()); }
    if !is_x86_feature_detected!("sse3") { missing.push("sse3".into()); }
    if !is_x86_feature_detected!("sse4.1") { missing.push("sse4.1".into()); }
    if !is_x86_feature_detected!("sse4.2") { missing.push("sse4.2".into()); }
    if !is_x86_feature_detected!("sse4a") { missing.push("sse4a".into()); }
    if !is_x86_feature_detected!("ssse3") { missing.push("ssse3".into()); }
    if !is_x86_feature_detected!("vaes") { missing.push("vaes".into()); }
    if !is_x86_feature_detected!("vpclmulqdq") { missing.push("vpclmulqdq".into()); }
    if !is_x86_feature_detected!("xsave") { missing.push("xsave".into()); }
    if !is_x86_feature_detected!("xsavec") { missing.push("xsavec".into()); }
    if !is_x86_feature_detected!("xsaveopt") { missing.push("xsaveopt".into()); }
    if !is_x86_feature_detected!("xsaves") { missing.push("xsaves".into()); }
    missing
}
