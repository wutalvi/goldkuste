use crate::quick_scan::ScanCandidate;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepScanReport {
    pub candidates: Vec<ScanCandidate>,
    pub scanned_directories: u64,
    pub errors: u64,
    pub skipped_links: u64,
    pub cancelled: bool,
    pub elapsed_ms: u64,
}

fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        metadata.file_attributes() & 0x400 != 0
    }

    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn scan_directories(
    roots: Vec<PathBuf>,
    cancel: &AtomicBool,
) -> DeepScanReport {
    let started = Instant::now();

    let mut report = DeepScanReport {
        candidates: Vec::new(),
        scanned_directories: 0,
        errors: 0,
        skipped_links: 0,
        cancelled: false,
        elapsed_ms: 0,
    };

    let mut stack = Vec::new();
    let mut seen_roots = HashSet::new();
    let mut found = HashSet::new();

    for root in roots {
        if seen_roots.insert(root.clone()) {
            stack.push(root);
        }
    }

    'scan: while let Some(directory) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }

        let metadata = match fs::symlink_metadata(&directory) {
            Ok(value) => value,
            Err(_) => {
                report.errors += 1;
                continue;
            }
        };

        if is_reparse_point(&metadata) {
            report.skipped_links += 1;
            continue;
        }

        if !metadata.is_dir() {
            continue;
        }

        let entries = match fs::read_dir(&directory) {
            Ok(value) => value,
            Err(_) => {
                report.errors += 1;
                continue;
            }
        };

        report.scanned_directories += 1;

        let mut markers = 0u8;

        for entry in entries {
            if cancel.load(Ordering::Relaxed) {
                report.cancelled = true;
                break 'scan;
            }

            let entry = match entry {
                Ok(value) => value,
                Err(_) => {
                    report.errors += 1;
                    continue;
                }
            };

            let kind = match entry.file_type() {
                Ok(value) => value,
                Err(_) => {
                    report.errors += 1;
                    continue;
                }
            };

            if kind.is_symlink() {
                report.skipped_links += 1;
                continue;
            }

            if kind.is_dir() {
                stack.push(entry.path());
                continue;
            }

            if !kind.is_file() {
                continue;
            }

            let name = entry.file_name();

            let Some(name) = name.to_str() else {
                continue;
            };

            let marker = if name.eq_ignore_ascii_case(
                "victory-amd.exe"
            ) {
                1
            } else if name.eq_ignore_ascii_case(
                "build-info.json"
            ) {
                2
            } else if name.eq_ignore_ascii_case(
                "SHA256SUMS.txt"
            ) {
                4
            } else {
                continue;
            };

            match entry.metadata() {
                Ok(value) if is_reparse_point(&value) => {
                    report.skipped_links += 1;
                }
                Ok(_) => markers |= marker,
                Err(_) => report.errors += 1,
            }
        }

        if markers == 7 {
            let canonical = match fs::canonicalize(&directory) {
                Ok(value) => value,
                Err(_) => {
                    report.errors += 1;
                    continue;
                }
            };

            let Some(path) = canonical.to_str() else {
                report.errors += 1;
                continue;
            };

            if found.insert(path.to_lowercase()) {
                report.candidates.push(ScanCandidate {
                    directory: path.to_owned(),
                    source: "Deep Scan".into(),
                });
            }
        }
    }

    report.candidates.sort_by(|a, b| {
        a.directory.cmp(&b.directory)
    });

    report.elapsed_ms = started.elapsed().as_millis() as u64;

    report
}

pub(crate) fn deep_scan() -> Result<DeepScanReport, String> {
    let guard = crate::scan_controller::begin("deep")?;
    deep_scan_with_cancel(guard.token())
}

pub(crate) fn deep_scan_with_cancel(
    cancel: &AtomicBool,
) -> Result<DeepScanReport, String> {

    let roots: Vec<PathBuf> =
        crate::drive_discovery::local_drives()
            .into_iter()
            .map(|drive| PathBuf::from(drive.root))
            .collect();

    if roots.is_empty() {
        return Err("No accessible drives".into());
    }



    Ok(scan_directories(roots, cancel))
}

#[tauri::command]
pub async fn scan_engines_deep()
    -> Result<DeepScanReport, String>
{
    tauri::async_runtime::spawn_blocking(deep_scan)
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::AtomicU64;

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);

            let path = std::env::temp_dir().join(format!(
                "goldkuste-deep-scan-{}-{}-{}",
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
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn create_candidate(path: &Path) {
        fs::create_dir_all(path).unwrap();

        for file in [
            "victory-amd.exe",
            "build-info.json",
            "SHA256SUMS.txt",
        ] {
            fs::write(path.join(file), b"test").unwrap();
        }
    }

    #[test]
    fn detects_deep_installations() {
        let temp = TestDirectory::new();

        create_candidate(
            &temp.0.join("a/b/c/d/e/f/g/h/Goldkuste")
        );

        let report = scan_directories(
            vec![temp.0.clone()],
            &AtomicBool::new(false),
        );

        assert_eq!(report.candidates.len(), 1);
        assert!(report.scanned_directories >= 10);
        assert!(!report.cancelled);
    }

    #[test]
    fn detects_multiple_versions() {
        let temp = TestDirectory::new();

        create_candidate(&temp.0.join("2.6.3"));
        create_candidate(&temp.0.join("2.7.0"));
        create_candidate(&temp.0.join("Backup/2.6.1"));

        let report = scan_directories(
            vec![temp.0.clone()],
            &AtomicBool::new(false),
        );

        assert_eq!(report.candidates.len(), 3);
    }

    #[test]
    fn ignores_duplicate_roots() {
        let temp = TestDirectory::new();

        create_candidate(&temp.0.join("Engine"));

        let report = scan_directories(
            vec![temp.0.clone(), temp.0.clone()],
            &AtomicBool::new(false),
        );

        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.scanned_directories, 2);
    }

    #[test]
    fn ignores_incomplete_engines() {
        let temp = TestDirectory::new();

        fs::write(
            temp.0.join("victory-amd.exe"),
            b"test"
        ).unwrap();

        let report = scan_directories(
            vec![temp.0.clone()],
            &AtomicBool::new(false),
        );

        assert!(report.candidates.is_empty());
    }

    #[test]
    fn handles_inaccessible_paths() {
        let temp = TestDirectory::new();

        let report = scan_directories(
            vec![temp.0.join("missing")],
            &AtomicBool::new(false),
        );

        assert_eq!(report.errors, 1);
        assert!(report.candidates.is_empty());
    }

    #[test]
    fn respects_cancellation_flag() {
        let temp = TestDirectory::new();

        let report = scan_directories(
            vec![temp.0.clone()],
            &AtomicBool::new(true),
        );

        assert!(report.cancelled);
        assert_eq!(report.scanned_directories, 0);
    }

    #[test]
    #[ignore]
    fn live_deep_scan() {
        let report = deep_scan().unwrap();

        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap()
        );

        assert!(report.scanned_directories > 0);
        assert!(!report.cancelled);
    }
}
