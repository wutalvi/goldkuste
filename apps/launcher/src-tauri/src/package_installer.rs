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

    // Determine one consistent package layout before extraction.
    let mut flat_layout = false;
    let mut wrapped_layout = false;

    for index in 0..archive.len() {
        let entry = archive.by_index(index)
            .map_err(|e| e.to_string())?;

        let name = entry.name()
            .map_err(|e| e.to_string())?;

        let normalized = name.trim_end_matches('/');

        if normalized == expected_root
            || normalized.starts_with(&format!("{expected_root}/"))
        {
            wrapped_layout = true;
        } else {
            flat_layout = true;
        }

        if flat_layout && wrapped_layout {
            return Err("Mixed package layout".into());
        }
    }

    let mut total = 0u64;
    let mut seen = HashSet::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)
            .map_err(|e| e.to_string())?;

        let raw_name = entry.name().map_err(|e| e.to_string())?.into_owned();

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

        let relative = if wrapped_layout {
            path.strip_prefix(expected_root)
                .map_err(|_| "Unexpected package root")?
        } else {
            path.as_path()
        };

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
    validate_engine_with_mode(
        root,
        expected_target,
        crate::integrity::IntegrityMode::Pristine,
    )
}

fn validate_engine_with_mode(
    root: &Path,
    expected_target: &str,
    mode: crate::integrity::IntegrityMode,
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

    let integrity = match mode {
        crate::integrity::IntegrityMode::Pristine =>
            crate::integrity::verify(root)?,
        crate::integrity::IntegrityMode::Installed =>
            crate::integrity::verify_with_mode(root, mode)?,
    };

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
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    let base = PathBuf::from(local).join("Goldkuste");

    install_verified_package_at_base(package, &base)
}

fn install_verified_package_at_base(
    package: crate::download_manager::DownloadResult,
    base: &Path,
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
        let verified = validate_engine_with_mode(
            &destination,
            target,
            crate::integrity::IntegrityMode::Installed,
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
    fn package_layout_mixed_is_rejected() {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join("mixed.zip");

        let mut writer = zip::ZipWriter::new(
            File::create(&archive).unwrap()
        );

        for name in [
            "engine-test.bin",
            "Goldkuste-2.7.0-Stable/configuration.txt",
        ] {
            writer.start_file(
                name,
                SimpleFileOptions::default(),
            ).unwrap();

            writer.write_all(b"layout fixture").unwrap();
        }

        writer.finish().unwrap();

        let destination = directory.path().join("engine");

        fs::create_dir(&destination).unwrap();

        let result = extract_package(
            &archive,
            &destination,
            "Goldkuste-2.7.0-Stable",
        );

        assert_eq!(
            result.unwrap_err(),
            "Mixed package layout"
        );

        assert_eq!(
            fs::read_dir(&destination).unwrap().count(),
            0
        );
    }


    fn assert_production_lifecycle(
        edition: &str,
        target: &str,
        expected_hash: &str,
    ) {
        let stage = PathBuf::from(
            std::env::var_os("GOLDKUSTE_TEST_STAGE")
                .expect("Production staging directory required")
        );

        let filename = format!(
            "Goldkuste-2.7.0-Stable-Windows-{edition}.zip"
        );

        let original = stage.join(edition).join(&filename);

        assert!(original.is_file());

        let directory = tempfile::tempdir().unwrap();
        let base = directory.path().join("Goldkuste");
        let downloads = base.join("downloads");

        fs::create_dir_all(&downloads).unwrap();

        let archive = downloads.join(&filename);

        fs::copy(&original, &archive).unwrap();

        let hash = crate::integrity::sha256_file(
            &archive
        ).unwrap();

        assert!(hash.eq_ignore_ascii_case(expected_hash));

        let make_package = || {
            crate::download_manager::DownloadResult {
                version: "2.7.0".into(),
                edition: edition.into(),
                filename: filename.clone(),
                path: archive.to_string_lossy().into_owned(),
                sha256: hash.clone(),
                size: fs::metadata(&archive).unwrap().len(),
            }
        };

        // Fresh installation.
        let first = install_verified_package_at_base(
            make_package(),
            &base,
        ).expect("Fresh production installation");

        assert_eq!(first.verified_files, 409);

        let engine = PathBuf::from(
            &first.engine_directory
        );

        assert!(engine.starts_with(&base));
        assert!(engine.join("victory-amd.exe").is_file());

        assert_eq!(
            validate_engine(&engine, target).unwrap(),
            409
        );

        let executable_hash =
            crate::integrity::sha256_file(
                &engine.join("victory-amd.exe")
            ).unwrap();

        println!("[PASS] {edition}: fresh installation, 409 hashes");

        // Customize controls inside the temporary installation.
        let bindings = engine.join("bindings.ini");
        let mut customized = fs::read(&bindings).unwrap();

        customized.extend_from_slice(
            b"\r\n; Goldkuste lifecycle test\r\n"
        );

        fs::write(&bindings, &customized).unwrap();

        // Strict validation must detect the change.
        assert!(validate_engine(&engine, target).is_err());

        let report = crate::integrity::verify_with_mode(
            &engine,
            crate::integrity::IntegrityMode::Installed,
        ).unwrap();

        assert!(report.valid);
        assert_eq!(report.verified, 408);
        assert!(report.failed.is_empty());

        assert_eq!(
            report.modified_configuration,
            vec!["bindings.ini"]
        );

        println!("[PASS] {edition}: customized configuration");

        // Existing installation must be reused.
        let second = install_verified_package_at_base(
            make_package(),
            &base,
        ).expect("Reuse existing production installation");

        assert_eq!(
            first.engine_directory,
            second.engine_directory
        );

        assert_eq!(second.verified_files, 408);

        assert_eq!(
            fs::read(&bindings).unwrap(),
            customized
        );

        assert_eq!(
            crate::integrity::sha256_file(
                &engine.join("victory-amd.exe")
            ).unwrap(),
            executable_hash
        );

        println!("[PASS] {edition}: installation reused");
        println!("[PASS] {edition}: configuration preserved");
        println!("[PASS] {edition}: executable unchanged");

        // Confirm that the original distribution remains intact.
        assert!(
            crate::integrity::sha256_file(&original)
                .unwrap()
                .eq_ignore_ascii_case(expected_hash)
        );

        println!("[PASS] {edition}: production ZIP unchanged");
    }

    #[test]
    #[ignore = "Requires production Universal ZIP"]
    fn lifecycle_production_universal() {
        assert_production_lifecycle(
            "Universal",
            "x86-64-v3",
            "3f80f572924776e2b61a710cea9ac446026b11e831773b8392dbc5a3cd0e5993",
        );
    }

    #[test]
    #[ignore = "Requires production Zen5 ZIP"]
    fn lifecycle_production_zen5() {
        assert_production_lifecycle(
            "Zen5",
            "znver5",
            "9f6b5a1946c95c766d4dccc97a68db54a7a2ba18909c129714a1a3b9c20c7bbb",
        );
    }


    fn layout_fixture(wrapped: bool) -> tempfile::TempDir {
        use std::io::Write;
        use zip::write::SimpleFileOptions;

        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join("package.zip");

        let file = File::create(&archive).unwrap();
        let mut writer = zip::ZipWriter::new(file);

        let prefix = if wrapped {
            "Goldkuste-2.7.0-Stable/"
        } else {
            ""
        };

        for (name, content) in [
            ("engine-test.bin", "engine fixture"),
            ("scripts/test.txt", "script fixture"),
            ("bindings.ini", "MoveUp = W\n"),
        ] {
            writer.start_file(
                format!("{prefix}{name}"),
                SimpleFileOptions::default(),
            ).unwrap();

            writer.write_all(content.as_bytes()).unwrap();
        }

        writer.finish().unwrap();

        directory
    }

    fn assert_package_layout(wrapped: bool) {
        let directory = layout_fixture(wrapped);

        let destination = directory.path().join("engine");
        fs::create_dir(&destination).unwrap();

        extract_package(
            &directory.path().join("package.zip"),
            &destination,
            "Goldkuste-2.7.0-Stable",
        ).unwrap();

        assert_eq!(
            fs::read_to_string(
                destination.join("engine-test.bin")
            ).unwrap(),
            "engine fixture"
        );

        assert_eq!(
            fs::read_to_string(
                destination.join("scripts/test.txt")
            ).unwrap(),
            "script fixture"
        );

        assert_eq!(
            fs::read_to_string(
                destination.join("bindings.ini")
            ).unwrap(),
            "MoveUp = W\n"
        );

        assert!(!destination.join(
            "Goldkuste-2.7.0-Stable"
        ).exists());
    }

    #[test]
    fn package_layout_flat() {
        assert_package_layout(false);
    }

    #[test]
    fn package_layout_wrapped() {
        assert_package_layout(true);
    }


    fn validate_production_package(
        edition: &str,
        target: &str,
    ) {
        let release = std::env::var_os(
            "GOLDKUSTE_TEST_RELEASE_DIR"
        ).expect("Production release directory required");

        let archive = PathBuf::from(release).join(
            format!(
                "Goldkuste-2.7.0-Stable-Windows-{edition}.zip"
            )
        );

        assert!(archive.is_file());

        let staging = tempfile::tempdir()
            .expect("Temporary directory");

        let destination = staging.path().join("engine");

        fs::create_dir(&destination)
            .expect("Extraction directory");

        extract_package(
            &archive,
            &destination,
            "Goldkuste-2.7.0-Stable",
        ).expect("Production archive extraction");

        let verified = validate_engine(
            &destination,
            target,
        ).expect("Production engine validation");

        assert!(verified > 0);
        assert!(destination.join("victory-amd.exe").is_file());
        assert!(destination.join("build-info.json").is_file());
        assert!(destination.join("SDL3.dll").is_file());

        println!(
            "[PASS] {edition}: {verified} integrity entries verified"
        );
    }

    #[test]
    #[ignore = "Requires local production release packages"]
    fn production_universal_package() {
        validate_production_package(
            "Universal",
            "x86-64-v3",
        );
    }

    #[test]
    #[ignore = "Requires local production release packages"]
    fn production_zen5_package() {
        validate_production_package(
            "Zen5",
            "znver5",
        );
    }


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
