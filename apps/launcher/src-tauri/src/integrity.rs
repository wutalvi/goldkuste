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
    pub modified_configuration: Vec<String>,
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

fn regular_configuration_file(path: &Path) -> bool {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => return false,
    };

    if !metadata.is_file()
        || metadata.file_type().is_symlink()
    {
        return false;
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

        if metadata.file_attributes()
            & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            return false;
        }
    }

    true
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntegrityMode {
    Pristine,
    Installed,
}

pub(crate) fn verify(root: &Path) -> Result<IntegrityReport, String> {
    verify_with_mode(root, IntegrityMode::Pristine)
}

pub(crate) fn verify_with_mode(
    root: &Path,
    mode: IntegrityMode,
) -> Result<IntegrityReport, String> {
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
    let mut modified_configuration = Vec::new();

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

        let candidate = root.join(relative);

        if name == "bindings.ini"
            && !regular_configuration_file(&candidate)
        {
            failed.push(name.to_owned());
            continue;
        }

        let path = match candidate.canonicalize() {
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
            Ok(_) if mode == IntegrityMode::Installed
                && name == "bindings.ini"
                && path == root.join("bindings.ini")
                && regular_configuration_file(&candidate)
            => {
                modified_configuration.push(name.to_owned());
            }
            _ => failed.push(name.to_owned()),
        }
    }

    Ok(IntegrityReport {
        verified,
        valid: verified > 0 && failed.is_empty(),
        modified_configuration,
        failed,
    })
}

#[tauri::command]
pub async fn verify_engine_integrity(
    engine_directory: String,
) -> Result<IntegrityReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        verify_with_mode(
            Path::new(&engine_directory),
            IntegrityMode::Installed,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integrity_rejects_configuration_directory() {
        let directory = integrity_fixture();
        let path = directory.path().join("bindings.ini");

        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();

        for mode in [
            IntegrityMode::Pristine,
            IntegrityMode::Installed,
        ] {
            let report = verify_with_mode(
                directory.path(),
                mode,
            ).unwrap();

            assert!(!report.valid);
            assert_eq!(report.failed, vec!["bindings.ini"]);
            assert!(report.modified_configuration.is_empty());
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Requires Windows symbolic link permissions"]
    fn integrity_rejects_configuration_symlink() {
        use std::os::windows::fs::symlink_file;

        let directory = integrity_fixture();
        let root = directory.path();

        let original = root.join("bindings.ini");
        let target = root.join("configuration-test.ini");

        std::fs::rename(&original, &target).unwrap();

        symlink_file(&target, &original)
            .expect("Windows symbolic link permission required");

        assert!(!regular_configuration_file(&original));

        for mode in [
            IntegrityMode::Pristine,
            IntegrityMode::Installed,
        ] {
            let report = verify_with_mode(
                root,
                mode,
            ).unwrap();

            assert!(!report.valid);
            assert_eq!(report.failed, vec!["bindings.ini"]);
            assert!(report.modified_configuration.is_empty());
        }
    }


    fn integrity_fixture() -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();

        let files = [
            ("engine-test.bin", "original engine"),
            ("bindings.ini", "MoveUp = W\n"),
            ("runtime-test.bin", "original runtime"),
        ];

        let mut manifest = String::new();

        for (name, content) in files {
            let path = root.join(name);
            std::fs::write(&path, content).unwrap();

            let hash = sha256_file(&path).unwrap();

            manifest.push_str(
                &format!("{hash}  {name}\n")
            );
        }

        std::fs::write(
            root.join("SHA256SUMS.txt"),
            manifest,
        ).unwrap();

        directory
    }

    #[test]
    fn integrity_modes_accept_original_files() {
        let directory = integrity_fixture();

        for mode in [
            IntegrityMode::Pristine,
            IntegrityMode::Installed,
        ] {
            let report = verify_with_mode(
                directory.path(),
                mode,
            ).unwrap();

            assert!(report.valid);
            assert_eq!(report.verified, 3);
            assert!(report.failed.is_empty());
            assert!(report.modified_configuration.is_empty());
        }
    }

    #[test]
    fn integrity_pristine_rejects_modified_bindings() {
        let directory = integrity_fixture();

        std::fs::write(
            directory.path().join("bindings.ini"),
            "MoveUp = S\n",
        ).unwrap();

        let report = verify(directory.path()).unwrap();

        assert!(!report.valid);
        assert_eq!(report.verified, 2);
        assert_eq!(report.failed, vec!["bindings.ini"]);
    }

    #[test]
    fn integrity_installed_accepts_modified_bindings() {
        let directory = integrity_fixture();

        std::fs::write(
            directory.path().join("bindings.ini"),
            "MoveUp = S\n",
        ).unwrap();

        let report = verify_with_mode(
            directory.path(),
            IntegrityMode::Installed,
        ).unwrap();

        assert!(report.valid);
        assert_eq!(report.verified, 2);
        assert!(report.failed.is_empty());

        assert_eq!(
            report.modified_configuration,
            vec!["bindings.ini"]
        );
    }

    #[test]
    fn integrity_modes_reject_modified_immutable_files() {
        let directory = integrity_fixture();

        std::fs::write(
            directory.path().join("engine-test.bin"),
            "modified engine",
        ).unwrap();

        for mode in [
            IntegrityMode::Pristine,
            IntegrityMode::Installed,
        ] {
            let report = verify_with_mode(
                directory.path(),
                mode,
            ).unwrap();

            assert!(!report.valid);
            assert_eq!(
                report.failed,
                vec!["engine-test.bin"]
            );
        }
    }

    #[test]
    fn integrity_installed_rejects_missing_bindings() {
        let directory = integrity_fixture();

        std::fs::remove_file(
            directory.path().join("bindings.ini")
        ).unwrap();

        let report = verify_with_mode(
            directory.path(),
            IntegrityMode::Installed,
        ).unwrap();

        assert!(!report.valid);
        assert_eq!(report.failed, vec!["bindings.ini"]);
    }

    #[test]
    fn integrity_installed_rejects_missing_runtime() {
        let directory = integrity_fixture();

        std::fs::remove_file(
            directory.path().join("runtime-test.bin")
        ).unwrap();

        let report = verify_with_mode(
            directory.path(),
            IntegrityMode::Installed,
        ).unwrap();

        assert!(!report.valid);
        assert_eq!(
            report.failed,
            vec!["runtime-test.bin"]
        );
    }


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
