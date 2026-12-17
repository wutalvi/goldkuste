use serde::Serialize;
use std::path::Path;

use crate::integrity::sha256_file;

const PINNED_LIBRARIES: &[(&str, &str)] = &[
    (
        "D3D12/D3D12Core.dll",
        "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0",
    ),
    (
        "fsr/amd_fidelityfx_loader_dx12.dll",
        "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
    ),
    (
        "fsr/amd_fidelityfx_upscaler_dx12.dll",
        "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
    ),
    (
        "fsr/amd_fidelityfx_framegeneration_dx12.dll",
        "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
    ),
    (
        "SDL3.dll",
        "6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1",
    ),
];

const VC_RUNTIME: &[&str] = &[
    "msvcp140.dll",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyCheck {
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeReport {
    pub ready: bool,
    pub checks: Vec<DependencyCheck>,
    pub errors: usize,
    pub warnings: usize,
}

fn present(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

fn entry(
    name: &str,
    status: &str,
    detail: &str,
) -> DependencyCheck {
    DependencyCheck {
        name: name.into(),
        status: status.into(),
        detail: detail.into(),
    }
}

pub(crate) fn inspect(root: &Path) -> Result<RuntimeReport, String> {
    if !root.is_absolute() || !root.is_dir() {
        return Err("Invalid engine directory".into());
    }

    let mut checks = Vec::new();

    checks.push(if present(&root.join("victory-amd.exe")) {
        entry("Engine executable", "pass", "Present")
    } else {
        entry("Engine executable", "error", "Missing or empty")
    });

    for &(name, expected) in PINNED_LIBRARIES {
        let path = root.join(name);

        let check = if !present(&path) {
            entry(name, "error", "Missing or empty")
        } else {
            match sha256_file(&path) {
                Ok(hash) if hash.eq_ignore_ascii_case(expected) => {
                    entry(name, "pass", "Reference SHA-256 verified")
                }
                Ok(_) => {
                    entry(name, "warning", "Different reference hash")
                }
                Err(_) => {
                    entry(name, "error", "Unable to read library")
                }
            }
        };

        checks.push(check);
    }

    let system_root = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from);

    for &name in VC_RUNTIME {
        let local = present(&root.join(name));

        let system = system_root.as_ref()
            .map(|p| present(&p.join("System32").join(name)))
            .unwrap_or(false);

        let check = if local {
            entry(name, "pass", "Application-local runtime")
        } else if system {
            entry(name, "pass", "Windows System32 runtime")
        } else {
            entry(name, "error", "Visual C++ x64 runtime missing")
        };

        checks.push(check);
    }

    let errors = checks.iter()
        .filter(|c| c.status == "error")
        .count();

    let warnings = checks.iter()
        .filter(|c| c.status == "warning")
        .count();

    Ok(RuntimeReport {
        ready: errors == 0,
        checks,
        errors,
        warnings,
    })
}

#[tauri::command]
pub async fn check_runtime_dependencies(
    engine_directory: String,
) -> Result<RuntimeReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        inspect(Path::new(&engine_directory))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_directory_rejected() {
        assert!(inspect(Path::new("relative")).is_err());
    }

    #[test]
    fn reference_hashes_are_valid() {
        for &(name, hash) in PINNED_LIBRARIES {
            assert_eq!(hash.len(), 64, "{name}");
            assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
        }
    }

    #[test]
    fn missing_file_is_not_present() {
        assert!(!present(Path::new("")));
    }
}
