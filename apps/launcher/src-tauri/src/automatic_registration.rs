use crate::engine_registry::{
    register_batch,
    EngineEntry,
};

use crate::installed_engine::InstalledEngine;

use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationReport {
    pub discovered: usize,
    pub verified: usize,
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub rejected: usize,
    pub verification_errors: usize,
    pub scan_incomplete: bool,
    pub elapsed_ms: u64,
}

fn managed_root() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    Ok(PathBuf::from(local)
        .join("Goldkuste")
        .join("engines"))
}

fn is_managed(
    directory: &Path,
    root: &Path,
) -> bool {
    fs::canonicalize(root)
        .map(|canonical| directory.starts_with(canonical))
        .unwrap_or(false)
}

fn create_entry(
    engine: InstalledEngine,
    root: &Path,
) -> Result<EngineEntry, String> {
    if engine.state != "installed" {
        return Err("Engine is not verified".into());
    }

    let version = engine.version
        .ok_or("Missing engine version")?;

    semver::Version::parse(&version)
        .map_err(|e| e.to_string())?;

    let edition = engine.edition
        .ok_or("Missing edition")?;

    let cpu_target = engine.cpu_target
        .ok_or("Missing CPU target")?;

    match (cpu_target.as_str(), edition.as_str()) {
        ("znver5", "Zen5 Optimized") => {}
        ("x86-64-v3", "Universal") => {}
        _ => return Err("Unsupported engine edition".into()),
    }

    let directory = fs::canonicalize(&engine.directory)
        .map_err(|e| e.to_string())?;

    if !directory.is_dir() {
        return Err("Engine directory unavailable".into());
    }

    let managed = is_managed(&directory, root);

    let directory = directory.to_str()
        .ok_or("Unsupported directory encoding")?
        .to_owned();

    Ok(EngineEntry {
        version,
        edition,
        cpu_target,
        directory,
        commit: engine.commit,
        managed,
    })
}

fn collect_entries(
    installations: Vec<InstalledEngine>,
    root: &Path,
) -> (Vec<EngineEntry>, usize) {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut rejected = 0usize;

    for engine in installations {
        match create_entry(engine, root) {
            Ok(entry) => {
                let key = entry.directory.to_lowercase();

                if seen.insert(key) {
                    entries.push(entry);
                } else {
                    rejected += 1;
                }
            }

            Err(_) => rejected += 1,
        }
    }

    (entries, rejected)
}

pub(crate) fn discover_and_register(
    deep: bool,
) -> Result<RegistrationReport, String> {
    let started = std::time::Instant::now();

    let guard = crate::scan_controller::begin(
        if deep { "deep" } else { "quick" }
    )?;

    let (directories, scan_incomplete): (Vec<String>, bool) =
        if deep {
            let scan = crate::deep_scan::deep_scan_with_cancel(guard.token())?;

            if scan.cancelled {
                return Err("Deep scan cancelled".into());
            }

            (
                scan.candidates.into_iter()
                    .map(|candidate| candidate.directory)
                    .collect(),
                scan.errors > 0,
            )
        } else {
            let scan = crate::quick_scan::quick_scan_with_cancel(guard.token())?;

            if scan.cancelled {
                return Err("Quick scan cancelled".into());
            }

            (
                scan.candidates.into_iter()
                    .map(|candidate| candidate.directory)
                    .collect(),
                scan.limit_reached,
            )
        };

    let discovered = directories.len();

    let verification =
        crate::installation_verification::verify_directories(
            directories,
            guard.token(),
        );

    if verification.cancelled {
        return Err("Verification cancelled".into());
    }

    let verification_errors = verification.errors.len();

    let root = managed_root()?;

    let (entries, rejected) = collect_entries(
        verification.installations,
        &root,
    );

    let verified = entries.len();

    guard.begin_commit()?;

    let (added, updated, unchanged) =
        if entries.is_empty() {
            (0, 0, 0)
        } else {
            register_batch(entries)?
        };

    Ok(RegistrationReport {
        discovered,
        verified,
        added,
        updated,
        unchanged,
        rejected,
        verification_errors,
        scan_incomplete,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

#[tauri::command]
pub async fn auto_register_engines(
    deep: bool,
) -> Result<RegistrationReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        discover_and_register(deep)
    })
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(state: &str) -> InstalledEngine {
        InstalledEngine {
            state: state.into(),
            version: Some("2.6.3".into()),
            edition: Some("Universal".into()),
            cpu_target: Some("x86-64-v3".into()),
            commit: Some("ff935814".into()),
            directory: std::env::temp_dir()
                .to_string_lossy()
                .into_owned(),
            verified_files: 17,
            message: "Test fixture".into(),
        }
    }

    #[test]
    fn accepts_verified_engine() {
        let root = std::env::temp_dir()
            .join("Goldkuste-Test-Managed");

        let entry = create_entry(
            engine("installed"),
            &root,
        ).unwrap();

        assert_eq!(entry.version, "2.6.3");
        assert_eq!(entry.edition, "Universal");
        assert!(!entry.managed);
    }

    #[test]
    fn rejects_damaged_engine() {
        assert!(
            create_entry(
                engine("damaged"),
                Path::new("unused"),
            ).is_err()
        );
    }

    #[test]
    fn rejects_incompatible_engine() {
        assert!(
            create_entry(
                engine("incompatible"),
                Path::new("unused"),
            ).is_err()
        );
    }

    #[test]
    fn rejects_unknown_engine() {
        assert!(
            create_entry(
                engine("unknown"),
                Path::new("unused"),
            ).is_err()
        );
    }

    #[test]
    fn rejects_invalid_version() {
        let mut item = engine("installed");

        item.version = Some("invalid".into());

        assert!(
            create_entry(
                item,
                Path::new("unused"),
            ).is_err()
        );
    }

    #[test]
    fn rejects_unknown_cpu_target() {
        let mut item = engine("installed");

        item.cpu_target = Some("unsupported".into());

        assert!(
            create_entry(
                item,
                Path::new("unused"),
            ).is_err()
        );
    }

    #[test]
    fn deduplicates_verified_entries() {
        let (entries, rejected) = collect_entries(
            vec![
                engine("installed"),
                engine("installed"),
                engine("installed"),
            ],
            Path::new("unused"),
        );

        assert_eq!(entries.len(), 1);
        assert_eq!(rejected, 2);
    }

    #[test]
    fn recognizes_managed_directory() {
        let root = std::env::temp_dir();

        let entry = create_entry(
            engine("installed"),
            &root,
        ).unwrap();

        assert!(entry.managed);
    }

    #[test]
    #[ignore]
    fn live_automatic_registration() {
        let report = discover_and_register(false).unwrap();

        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap()
        );

        assert!(report.verified > 0);

        assert_eq!(
            report.verified,
            report.added + report.updated + report.unchanged,
        );
    }
}
