use crate::installed_engine::{
    inspect_directory,
    InstalledEngine,
};

use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationError {
    pub directory: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationReport {
    pub installations: Vec<InstalledEngine>,
    pub errors: Vec<VerificationError>,
    pub installed: usize,
    pub damaged: usize,
    pub incompatible: usize,
    pub unknown: usize,
    pub missing: usize,
    pub duplicates: usize,
    pub cancelled: bool,
    pub elapsed_ms: u64,
}

pub(crate) fn verify_directories(
    directories: Vec<String>,
    cancel: &AtomicBool,
) -> VerificationReport {
    let started = Instant::now();

    let mut report = VerificationReport {
        installations: Vec::new(),
        errors: Vec::new(),
        installed: 0,
        damaged: 0,
        incompatible: 0,
        unknown: 0,
        missing: 0,
        duplicates: 0,
        cancelled: false,
        elapsed_ms: 0,
    };

    let mut seen = HashSet::new();

    for directory in directories {
        if cancel.load(Ordering::Acquire) {
            report.cancelled = true;
            break;
        }

        let path = PathBuf::from(&directory);

        if !path.is_absolute() {
            report.errors.push(VerificationError {
                directory,
                message: "Absolute directory required".into(),
            });

            continue;
        }

        let canonical = match fs::canonicalize(&path) {
            Ok(value) => value,

            Err(error) => {
                if error.kind() == std::io::ErrorKind::NotFound {
                    report.missing += 1;
                }

                report.errors.push(VerificationError {
                    directory,
                    message: error.to_string(),
                });

                continue;
            }
        };

        if !canonical.is_dir() {
            report.errors.push(VerificationError {
                directory,
                message: "Not a directory".into(),
            });

            continue;
        }

        let Some(canonical_text) = canonical.to_str() else {
            report.errors.push(VerificationError {
                directory,
                message: "Unsupported directory encoding".into(),
            });

            continue;
        };

        let canonical_text = canonical_text.to_owned();
        let key = canonical_text.to_lowercase();

        if !seen.insert(key) {
            report.duplicates += 1;
            continue;
        }

        match inspect_directory(canonical_text.clone()) {
            Ok(engine) => {
                match engine.state.as_str() {
                    "installed" => report.installed += 1,
                    "damaged" => report.damaged += 1,
                    "incompatible" => report.incompatible += 1,
                    "missing" => report.missing += 1,
                    _ => report.unknown += 1,
                }

                report.installations.push(engine);
            }

            Err(message) => {
                report.errors.push(VerificationError {
                    directory: canonical_text,
                    message,
                });
            }
        }
    }

    report.installations.sort_by(|a, b| {
        let version_a = a.version.as_deref()
            .and_then(|value| semver::Version::parse(value).ok());

        let version_b = b.version.as_deref()
            .and_then(|value| semver::Version::parse(value).ok());

        version_b.cmp(&version_a)
            .then_with(|| a.directory.cmp(&b.directory))
    });

    report.cancelled |= cancel.load(Ordering::Acquire);

    report.elapsed_ms = started.elapsed().as_millis() as u64;

    report
}

pub(crate) fn verify_candidates(
    directories: Vec<String>,
) -> Result<VerificationReport, String> {
    let guard = crate::scan_controller::begin("verification")?;

    Ok(verify_directories(
        directories,
        guard.token(),
    ))
}

fn verify_discovered_engines()
    -> Result<VerificationReport, String>
{
    let scan = crate::quick_scan::quick_scan()?;

    if scan.cancelled {
        return Err("Engine discovery cancelled".into());
    }

    let directories = scan.candidates
        .into_iter()
        .map(|candidate| candidate.directory)
        .collect();

    verify_candidates(directories)
}

#[tauri::command]
pub async fn verify_discovered_installations()
    -> Result<VerificationReport, String>
{
    tauri::async_runtime::spawn_blocking(
        verify_discovered_engines
    )
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(
                1,
                Ordering::Relaxed,
            );

            let path = std::env::temp_dir().join(format!(
                "goldkuste-verification-{}-{}-{}",
                std::process::id(),
                id,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));

            fs::create_dir(&path).unwrap();

            Self(path)
        }

        fn directory(&self) -> String {
            self.0.to_string_lossy().into_owned()
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn empty_candidate_list() {
        let report = verify_directories(
            Vec::new(),
            &AtomicBool::new(false),
        );

        assert!(report.installations.is_empty());
        assert!(report.errors.is_empty());
        assert_eq!(report.installed, 0);
    }

    #[test]
    fn rejects_relative_directories() {
        let report = verify_directories(
            vec!["./Engine".into()],
            &AtomicBool::new(false),
        );

        assert_eq!(report.errors.len(), 1);
        assert!(report.installations.is_empty());
    }

    #[test]
    fn detects_missing_installations() {
        let temp = TestDirectory::new();

        let missing = temp.0.join("missing");

        let report = verify_directories(
            vec![missing.to_string_lossy().into_owned()],
            &AtomicBool::new(false),
        );

        assert_eq!(report.missing, 1);
        assert_eq!(report.errors.len(), 1);
    }

    #[test]
    fn detects_damaged_installations() {
        let temp = TestDirectory::new();

        let report = verify_directories(
            vec![temp.directory()],
            &AtomicBool::new(false),
        );

        assert_eq!(report.damaged, 1);
        assert_eq!(report.installed, 0);
        assert_eq!(report.installations.len(), 1);
    }

    #[test]
    fn removes_duplicate_candidates() {
        let temp = TestDirectory::new();

        let report = verify_directories(
            vec![
                temp.directory(),
                temp.directory(),
                temp.directory(),
            ],
            &AtomicBool::new(false),
        );

        assert_eq!(report.duplicates, 2);
        assert_eq!(report.installations.len(), 1);
    }

    #[test]
    fn respects_verification_cancellation() {
        let temp = TestDirectory::new();

        let report = verify_directories(
            vec![temp.directory()],
            &AtomicBool::new(true),
        );

        assert!(report.cancelled);
        assert!(report.installations.is_empty());
    }

    #[test]
    #[ignore]
    fn live_installation_verification() {
        let report = verify_discovered_engines().unwrap();

        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap()
        );

        assert!(!report.cancelled);

        assert!(
            report.installed > 0,
            "No verified Goldkuste installation detected"
        );
    }
}
