use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;

const MAX_DIRECTORIES: usize = 10_000;
const KNOWN_FOLDER_DEPTH: usize = 3;
const DRIVE_ROOT_DEPTH: usize = 2;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanCandidate {
    pub directory: String,
    pub source: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickScanReport {
    pub candidates: Vec<ScanCandidate>,
    pub scanned_directories: usize,
    pub skipped_directories: usize,
    pub elapsed_ms: u64,
    pub limit_reached: bool,
    pub cancelled: bool,
}

struct ScanRoot {
    directory: PathBuf,
    source: String,
    max_depth: usize,
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }

    #[cfg(windows)]
    {
        metadata.file_attributes() & 0x400 != 0
    }

    #[cfg(not(windows))]
    {
        false
    }
}

fn is_candidate(path: &Path) -> bool {
    path.join("victory-amd.exe").is_file()
        && path.join("build-info.json").is_file()
        && path.join("SHA256SUMS.txt").is_file()
}

fn excluded_directory(path: &Path) -> bool {
    let name = path.file_name()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    matches!(
        name.as_str(),
        "$recycle.bin"
            | "system volume information"
            | "windows"
            | "winsxs"
            | "node_modules"
            | ".git"
            | ".cargo"
            | ".rustup"
    )
}

fn scan_roots_with_cancel(
    roots: Vec<ScanRoot>,
    limit: usize,
    cancel: &AtomicBool,
) -> QuickScanReport {
    let started = Instant::now();

    let mut report = QuickScanReport {
        candidates: Vec::new(),
        scanned_directories: 0,
        skipped_directories: 0,
        elapsed_ms: 0,
        limit_reached: false,
        cancelled: false,
    };

    let mut visited = HashSet::new();
    let mut candidates = HashSet::new();
    let mut queue = VecDeque::new();

    for root in roots {
        queue.push_back((
            root.directory,
            root.source,
            root.max_depth,
        ));
    }

    while let Some((directory, source, remaining)) =
        queue.pop_front()
    {
        if cancel.load(Ordering::Acquire) {
            report.cancelled = true;
            break;
        }

        if report.scanned_directories >= limit {
            report.limit_reached = true;
            break;
        }

        let metadata = match fs::symlink_metadata(&directory) {
            Ok(value) => value,
            Err(_) => {
                report.skipped_directories += 1;
                continue;
            }
        };

        if !metadata.is_dir() || is_reparse_point(&metadata) {
            report.skipped_directories += 1;
            continue;
        }

        let canonical = match fs::canonicalize(&directory) {
            Ok(value) => value,
            Err(_) => {
                report.skipped_directories += 1;
                continue;
            }
        };

        let key = path_key(&canonical);

        if !visited.insert((key.clone(), remaining)) {
            continue;
        }

        report.scanned_directories += 1;

        if is_candidate(&canonical) {
            if candidates.insert(key) {
                report.candidates.push(ScanCandidate {
                    directory: canonical
                        .to_string_lossy()
                        .into_owned(),
                    source: source.clone(),
                });
            }

            continue;
        }

        if remaining == 0 {
            continue;
        }

        let entries = match fs::read_dir(&canonical) {
            Ok(value) => value,
            Err(_) => {
                report.skipped_directories += 1;
                continue;
            }
        };

        for entry in entries {
            if cancel.load(Ordering::Acquire) {
                report.cancelled = true;
                break;
            }
            let entry = match entry {
                Ok(value) => value,
                Err(_) => {
                    report.skipped_directories += 1;
                    continue;
                }
            };

            let path = entry.path();

            if excluded_directory(&path) {
                continue;
            }

            let file_type = match entry.file_type() {
                Ok(value) => value,
                Err(_) => continue,
            };

            if file_type.is_dir() && !file_type.is_symlink() {
                queue.push_back((
                    path,
                    source.clone(),
                    remaining - 1,
                ));
            }
        }
    }

    report.candidates.sort_by(|a, b| {
        a.directory.to_lowercase()
            .cmp(&b.directory.to_lowercase())
    });

    report.elapsed_ms = started.elapsed().as_millis() as u64;

    report
}

#[cfg(test)]
fn scan_roots(
    roots: Vec<ScanRoot>,
    limit: usize,
) -> QuickScanReport {
    scan_roots_with_cancel(
        roots,
        limit,
        &AtomicBool::new(false),
    )
}

pub(crate) fn quick_scan() -> Result<QuickScanReport, String> {
    let guard = crate::scan_controller::begin("quick")?;
    quick_scan_with_cancel(guard.token())
}

pub(crate) fn quick_scan_with_cancel(
    cancel: &AtomicBool,
) -> Result<QuickScanReport, String> {
    let mut roots = Vec::new();

    for location in crate::known_folders::quick_scan_locations() {
        roots.push(ScanRoot {
            directory: PathBuf::from(location.directory),
            source: location.name,
            max_depth: KNOWN_FOLDER_DEPTH,
        });
    }

    for drive in crate::drive_discovery::local_drives() {
        roots.push(ScanRoot {
            directory: PathBuf::from(&drive.root),
            source: format!("Drive {}", drive.root),
            max_depth: DRIVE_ROOT_DEPTH,
        });
    }

    Ok(scan_roots_with_cancel(roots, MAX_DIRECTORIES, cancel))
}

#[tauri::command]
pub async fn scan_engines_quick()
    -> Result<QuickScanReport, String>
{
    tauri::async_runtime::spawn_blocking(quick_scan)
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
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);

            let path = std::env::temp_dir().join(format!(
                "goldkuste-quick-scan-{}-{}",
                std::process::id(),
                id
            ));

            fs::create_dir_all(&path).unwrap();

            Self(path)
        }

        fn candidate(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);

            fs::create_dir_all(&path).unwrap();

            for file in [
                "victory-amd.exe",
                "build-info.json",
                "SHA256SUMS.txt",
            ] {
                fs::write(path.join(file), b"test").unwrap();
            }

            path
        }

        fn root(&self, depth: usize) -> ScanRoot {
            ScanRoot {
                directory: self.0.clone(),
                source: "Test".into(),
                max_depth: depth,
            }
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn quick_scan_respects_cancellation() {
        let temp = TestDirectory::new();

        let report = scan_roots_with_cancel(
            vec![temp.root(3)],
            100,
            &AtomicBool::new(true),
        );

        assert!(report.cancelled);
        assert_eq!(report.scanned_directories, 0);
    }

    #[test]
    fn detects_multiple_installations() {
        let temp = TestDirectory::new();

        temp.candidate("Goldkuste-2.6.3");
        temp.candidate("Goldkuste-2.7.0");

        let report = scan_roots(vec![temp.root(3)], 100);

        assert_eq!(report.candidates.len(), 2);
    }

    #[test]
    fn deduplicates_overlapping_roots() {
        let temp = TestDirectory::new();
        let candidate = temp.candidate("Engine");

        let report = scan_roots(
            vec![
                temp.root(3),
                temp.root(2),
                ScanRoot {
                    directory: candidate,
                    source: "Duplicate".into(),
                    max_depth: 1,
                },
            ],
            100,
        );

        assert_eq!(report.candidates.len(), 1);
    }

    #[test]
    fn respects_scan_depth() {
        let temp = TestDirectory::new();

        temp.candidate("a/b/c/Engine");

        let report = scan_roots(vec![temp.root(2)], 100);

        assert!(report.candidates.is_empty());
    }

    #[test]
    fn respects_directory_limit() {
        let temp = TestDirectory::new();

        temp.candidate("Engine1");
        temp.candidate("Engine2");

        let report = scan_roots(vec![temp.root(3)], 1);

        assert_eq!(report.scanned_directories, 1);
        assert!(report.limit_reached);
    }

    #[test]
    fn ignores_incomplete_installations() {
        let temp = TestDirectory::new();

        fs::write(
            temp.0.join("victory-amd.exe"),
            b"test"
        ).unwrap();

        let report = scan_roots(vec![temp.root(3)], 100);

        assert!(report.candidates.is_empty());
    }

    #[test]
    fn handles_missing_directories() {
        let temp = TestDirectory::new();

        let report = scan_roots(
            vec![ScanRoot {
                directory: temp.0.join("missing"),
                source: "Test".into(),
                max_depth: 3,
            }],
            100,
        );

        assert!(report.candidates.is_empty());
        assert_eq!(report.skipped_directories, 1);
    }

    #[test]
    #[ignore]
    fn live_quick_scan() {
        let report = quick_scan().unwrap();

        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap()
        );
    }
}
