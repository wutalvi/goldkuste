use serde::Serialize;
use semver::Version;
use std::path::Path;
use std::fs;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledEngine {
    pub state: String,
    pub version: Option<String>,
    pub edition: Option<String>,
    pub cpu_target: Option<String>,
    pub commit: Option<String>,
    pub directory: String,
    pub verified_files: usize,
    pub message: String,
}

pub(crate) fn detect_version(text: &str) -> Option<Version> {
    for line in text.lines() {
        let line = line.trim();

        if let Some(value) = line.strip_prefix("## [") {
            if let Some((version, _)) = value.split_once(']') {
                if let Ok(version) = Version::parse(version) {
                    return Some(version);
                }
            }
        }
    }

    None
}

fn version_from_metadata(
    metadata: &serde_json::Value,
) -> Option<Version> {
    if let Some(value) = metadata["version"].as_str() {
        return Version::parse(value.trim_start_matches('v')).ok();
    }

    let commit = metadata["commit"]
        .as_str()?
        .to_ascii_lowercase();

    let version = match commit.as_str() {
        "943f0b42" => "2.6.2",
        _ => return None,
    };

    Version::parse(version).ok()
}

pub(crate) fn resolve_version(
    root: &Path,
    metadata: &serde_json::Value,
) -> Option<Version> {
    version_from_metadata(metadata).or_else(|| {
        fs::read_to_string(root.join("CHANGELOG.md"))
            .ok()
            .and_then(|text| detect_version(&text))
    })
}

pub(crate) fn inspect_directory(
    directory: String,
) -> Result<InstalledEngine, String> {

    let mut report = InstalledEngine {
        state: "missing".into(),
        version: None,
        edition: None,
        cpu_target: None,
        commit: None,
        directory: directory.clone(),
        verified_files: 0,
        message: "No engine configured".into(),
    };

    let root = Path::new(&directory);

    if !root.is_absolute() || !root.is_dir() {
        if !directory.trim().is_empty() {
            report.message =
                "The selected engine directory no longer exists".into();
        }

        return Ok(report);
    }

    report.state = "damaged".into();

    let result = (|| -> Result<(), String> {
        let installation =
            crate::installation::validate_installation(
                String::new(),
                directory.clone(),
            );

        let installation = serde_json::to_value(installation)
            .map_err(|e| e.to_string())?;

        if installation["engineValid"].as_bool() != Some(true) {
            return Err("Engine files are incomplete".into());
        }

        let metadata = fs::read_to_string(
            root.join("build-info.json")
        ).map_err(|e| e.to_string())?;

        let metadata: serde_json::Value =
            serde_json::from_str(
                metadata.trim_start_matches('\u{feff}')
            ).map_err(|e| e.to_string())?;

        report.commit = metadata["commit"]
            .as_str()
            .map(str::to_owned);

        let target = metadata["cpuTarget"]
            .as_str()
            .ok_or("Missing compiler target")?;

        report.cpu_target = Some(target.into());

        report.edition = Some(match target {
            "znver5" => "Zen5 Optimized",
            "x86-64-v3" => "Universal",
            _ => "Unknown",
        }.into());

        let integrity = crate::integrity::verify_with_mode(
            root,
            crate::integrity::IntegrityMode::Installed,
        )?;

        report.verified_files = integrity.verified;

        if !integrity.valid {
            return Err("Engine manifest verification failed".into());
        }

        let actual = crate::integrity::sha256_file(
            &root.join("victory-amd.exe")
        )?;

        let expected = metadata["sha256"]
            .as_str()
            .ok_or("Missing executable checksum")?;

        if !actual.eq_ignore_ascii_case(expected) {
            return Err("Executable checksum mismatch".into());
        }

        report.version = resolve_version(root, &metadata)
            .map(|version| version.to_string());

        let compatibility =
            crate::compatibility::check_build_compatibility(
                directory.clone(),
            )?;

        if !compatibility.compatible {
            report.state = "incompatible".into();
            return Err(compatibility.reason);
        }

        report.state = if report.version.is_some() {
            "installed".into()
        } else {
            "unknown".into()
        };

        report.message = if report.version.is_some() {
            "Existing engine verified".into()
        } else {
            "Engine integrity verified, but version could not be identified".into()
        };

        Ok(())
    })();

    if let Err(error) = result {
        report.message = error;
    }

    Ok(report)
}

fn inspect() -> Result<InstalledEngine, String> {
    let config =
        crate::configuration::load_launcher_config()?;

    inspect_directory(config.engine_directory)
}

#[tauri::command]
pub async fn get_installed_engine()
    -> Result<InstalledEngine, String>
{
    tauri::async_runtime::spawn_blocking(inspect)
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_current_version() {
        let text = "# Changelog\n\n## [2.6.3] - 2026-12-17";

        assert_eq!(
            detect_version(text).unwrap(),
            Version::new(2, 6, 3)
        );
    }

    #[test]
    fn selects_first_release() {
        let text = "## [2.6.3]\n## [2.6.2]";

        assert_eq!(
            detect_version(text).unwrap(),
            Version::new(2, 6, 3)
        );
    }

    #[test]
    fn unknown_version_is_not_guessed() {
        assert!(detect_version("# Changelog").is_none());
    }
}


#[cfg(test)]
mod metadata_version_tests {
    use super::*;

    #[test]
    fn legacy_262_without_changelog() {
        let metadata = serde_json::json!({
            "commit": "943f0b42",
            "cpuTarget": "znver5"
        });

        assert_eq!(
            version_from_metadata(&metadata)
                .unwrap()
                .to_string(),
            "2.6.2"
        );
    }

    #[test]
    fn explicit_version_takes_priority() {
        let metadata = serde_json::json!({
            "version": "2.7.0",
            "commit": "943f0b42"
        });

        assert_eq!(
            version_from_metadata(&metadata)
                .unwrap()
                .to_string(),
            "2.7.0"
        );
    }

    #[test]
    fn unknown_commit_does_not_invent_version() {
        let metadata = serde_json::json!({
            "commit": "unknown"
        });

        assert!(version_from_metadata(&metadata).is_none());
    }
}
