use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf, Component};
use std::collections::HashSet;
use serde::Serialize;

const MAX_FILES: usize = 10000;
const MAX_EXTRACTED: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallationResult {
    pub version: String,
    pub edition: String,
    pub engine_directory: String,
    pub verified_files: usize,
}

fn safe_component(name: &str) -> bool {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.ends_with('.')
        || name.ends_with(' ')
        || name.chars().any(|c| {
            c.is_control() || "<>:\"/\\|?*".contains(c)
        })
    {
        return false;
    }

    let stem = name.split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();

    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" |
        "CONIN$" | "CONOUT$"
    ) {
        return false;
    }

    for prefix in ["COM", "LPT"] {
        if let Some(suffix) = stem.strip_prefix(prefix) {
            if matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" |
                "6" | "7" | "8" | "9" |
                "¹" | "²" | "³"
            ) {
                return false;
            }
        }
    }

    true
}

fn safe_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path.components().all(|component| {
            match component {
                Component::Normal(name) => {
                    name.to_str()
                        .map(safe_component)
                        .unwrap_or(false)
                }
                _ => false,
            }
        })
}

fn extract_package(
    archive_path: &Path,
    destination: &Path,
    expected_root: &str,
) -> Result<(), String> {
    let file = File::open(archive_path)
        .map_err(|e| e.to_string())?;

    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| e.to_string())?;

    if archive.is_empty() || archive.len() > MAX_FILES {
        return Err("Invalid archive entry count".into());
    }

    let mut total = 0u64;
    let mut seen = HashSet::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)
            .map_err(|e| e.to_string())?;

        let raw_name = entry.name().to_owned();

        if raw_name.contains('\\') {
            return Err("Invalid archive path separator".into());
        }

        let normalized = raw_name.trim_end_matches('/');

        if normalized.split('/').any(|part| {
            !safe_component(part)
        }) {
            return Err("Unsafe archive entry".into());
        }

        let path = entry.enclosed_name()
            .ok_or("Archive path escapes installation")?
            .to_path_buf();

        if !safe_path(&path) {
            return Err("Unsafe archive path".into());
        }

        let relative = path.strip_prefix(expected_root)
            .map_err(|_| "Unexpected package root")?;

        if let Some(mode) = entry.unix_mode() {
            let kind = mode & 0o170000;

            if kind != 0
                && kind != 0o100000
                && kind != 0o040000
            {
                return Err("Unsupported archive entry type".into());
            }
        }

        if relative.as_os_str().is_empty() {
            if entry.is_dir() {
                continue;
            }

            return Err("Invalid package root entry".into());
        }

        let key = relative
            .to_string_lossy()
            .to_lowercase();

        if !seen.insert(key) {
            return Err("Duplicate archive entry".into());
        }

        let output = destination.join(relative);

        if entry.is_dir() {
            fs::create_dir_all(&output)
                .map_err(|e| e.to_string())?;

            continue;
        }

        let declared = entry.size();

        total = total.checked_add(declared)
            .ok_or("Archive size overflow")?;

        if total > MAX_EXTRACTED {
            return Err("Archive exceeds extraction limit".into());
        }

        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| e.to_string())?;
        }

        let mut target = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)
            .map_err(|e| e.to_string())?;

        let written = io::copy(
            &mut (&mut entry).take(declared + 1),
            &mut target,
        ).map_err(|e| e.to_string())?;

        if written != declared {
            return Err("Extracted file size mismatch".into());
        }
    }

    Ok(())
}

fn validate_engine(
    root: &Path,
    expected_target: &str,
) -> Result<usize, String> {
    let directory = root.to_string_lossy().into_owned();

    let installation =
        crate::installation::validate_installation(
            String::new(),
            directory.clone(),
        );

    let installation = serde_json::to_value(installation)
        .map_err(|e| e.to_string())?;

    if installation["engineValid"].as_bool() != Some(true) {
        return Err("Engine installation is incomplete".into());
    }

    let integrity = crate::integrity::verify(root)?;

    if !integrity.valid {
        return Err(format!(
            "Engine integrity verification failed: {:?}",
            integrity.failed
        ));
    }

    let compatibility =
        crate::compatibility::check_build_compatibility(
            directory,
        )?;

    if !compatibility.compatible {
        return Err(compatibility.reason);
    }

    if compatibility.cpu_target != expected_target {
        return Err("Unexpected compiler target".into());
    }

    let metadata = fs::read_to_string(
        root.join("build-info.json")
    ).map_err(|e| e.to_string())?;

    let metadata: serde_json::Value =
        serde_json::from_str(
            metadata.trim_start_matches('\u{feff}')
        ).map_err(|e| e.to_string())?;

    let expected_hash = metadata["sha256"]
        .as_str()
        .ok_or("Missing executable checksum")?;

    let actual_hash = crate::integrity::sha256_file(
        &root.join("victory-amd.exe")
    )?;

    if !actual_hash.eq_ignore_ascii_case(expected_hash) {
        return Err("Engine executable checksum mismatch".into());
    }

    let runtime = crate::runtime::inspect(root)?;

    if !runtime.ready {
        return Err("Required runtime dependencies missing".into());
    }

    Ok(integrity.verified)
}

pub(crate) fn install_verified_package(
    package: crate::download_manager::DownloadResult,
) -> Result<InstallationResult, String> {
    let version = semver::Version::parse(&package.version)
        .map_err(|e| e.to_string())?;

    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err("Unsupported installation version".into());
    }

    let (edition, target) = match package.edition.as_str() {
        "Zen5" => ("zen5", "znver5"),
        "Universal" => ("universal", "x86-64-v3"),
        _ => return Err("Unsupported package edition".into()),
    };

    let filename = format!(
        "Goldkuste-{version}-Stable-Windows-{}.zip",
        package.edition
    );

    if package.filename != filename {
        return Err("Unexpected package filename".into());
    }

    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    let base = PathBuf::from(local).join("Goldkuste");

    let archive = base.join("downloads").join(filename);

    if archive != PathBuf::from(&package.path) {
        return Err("Unexpected package location".into());
    }

    let hash = crate::integrity::sha256_file(&archive)?;

    if !hash.eq_ignore_ascii_case(&package.sha256) {
        return Err("Package changed after download".into());
    }

    let parent = base
        .join("engines")
        .join(version.to_string());

    fs::create_dir_all(&parent)
        .map_err(|e| e.to_string())?;

    let destination = parent.join(edition);

    if destination.exists() {
        let verified = validate_engine(
            &destination,
            target,
        )?;

        return Ok(InstallationResult {
            version: version.to_string(),
            edition: package.edition,
            engine_directory:
                destination.to_string_lossy().into_owned(),
            verified_files: verified,
        });
    }

    let staging = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&parent)
        .map_err(|e| e.to_string())?;

    let extracted = staging.path().join("engine");

    fs::create_dir(&extracted)
        .map_err(|e| e.to_string())?;

    let expected_root = format!(
        "Goldkuste-{version}-Stable"
    );

    extract_package(
        &archive,
        &extracted,
        &expected_root,
    )?;

    let verified = validate_engine(
        &extracted,
        target,
    )?;

    fs::rename(&extracted, &destination)
        .map_err(|e| e.to_string())?;

    Ok(InstallationResult {
        version: version.to_string(),
        edition: package.edition,
        engine_directory:
            destination.to_string_lossy().into_owned(),
        verified_files: verified,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_package_paths() {
        assert!(safe_path(
            Path::new("scripts/PLAY_AMD.ps1")
        ));

        assert!(safe_path(
            Path::new("D3D12/D3D12Core.dll")
        ));
    }

    #[test]
    fn unsafe_paths_are_rejected() {
        for name in [
            "../outside.exe",
            "C:/outside.exe",
            "/outside.exe",
            "CON.txt",
            "NUL",
            "file.exe:stream",
            "file.exe.",
            "file.exe ",
            "COM1.dll",
        ] {
            assert!(
                !safe_path(Path::new(name)),
                "Accepted unsafe path: {name}"
            );
        }
    }
}
