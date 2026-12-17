use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityReport {
    pub verified: usize,
    pub failed: Vec<String>,
    pub valid: bool,
}

pub(crate) fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|e| e.to_string())?;

    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];

    loop {
        let count = file.read(&mut buffer)
            .map_err(|e| e.to_string())?;

        if count == 0 {
            break;
        }

        hasher.update(&buffer[..count]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}

fn safe_relative_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path.components().all(|component| {
            matches!(
                component,
                Component::Normal(_) | Component::CurDir
            )
        })
}

pub(crate) fn verify(root: &Path) -> Result<IntegrityReport, String> {
    if !root.is_absolute() || !root.is_dir() {
        return Err("Invalid engine directory".into());
    }

    let root = root.canonicalize()
        .map_err(|e| e.to_string())?;

    let manifest = std::fs::read_to_string(
        root.join("SHA256SUMS.txt")
    ).map_err(|e| format!("Manifest unavailable: {e}"))?;

    let mut verified = 0;
    let mut failed = Vec::new();

    for line in manifest.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();

        if line.is_empty() {
            continue;
        }

        let (expected, name) = line
            .split_once(char::is_whitespace)
            .ok_or("Invalid manifest entry")?;

        if expected.len() != 64
            || !expected.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Invalid SHA-256 entry".into());
        }

        let name = name.trim_start().trim_start_matches('*');
        let relative = Path::new(name);

        if !safe_relative_path(relative) {
            return Err("Invalid manifest path".into());
        }

        let path = match root.join(relative).canonicalize() {
            Ok(path) if path.starts_with(&root) => path,
            _ => {
                failed.push(name.to_owned());
                continue;
            }
        };

        match sha256_file(&path) {
            Ok(actual) if actual.eq_ignore_ascii_case(expected) => {
                verified += 1;
            }
            _ => failed.push(name.to_owned()),
        }
    }

    Ok(IntegrityReport {
        verified,
        valid: verified > 0 && failed.is_empty(),
        failed,
    })
}

#[tauri::command]
pub async fn verify_engine_integrity(
    engine_directory: String,
) -> Result<IntegrityReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        verify(Path::new(&engine_directory))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_are_validated() {
        assert!(safe_relative_path(
            Path::new("scripts/PLAY_AMD.ps1")
        ));

        assert!(!safe_relative_path(
            Path::new("../outside.exe")
        ));

        assert!(!safe_relative_path(
            Path::new(r"C:\outside.exe")
        ));
    }

    #[test]
    fn sha256_reference_vector() {
        let actual = format!(
            "{:x}",
            Sha256::digest(b"abc")
        );

        assert_eq!(
            actual,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
