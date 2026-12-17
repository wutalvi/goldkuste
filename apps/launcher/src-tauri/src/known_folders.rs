use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;

use windows::core::GUID;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    SHGetKnownFolderPath,
    FOLDERID_Desktop,
    FOLDERID_Downloads,
    FOLDERID_Documents,
    FOLDERID_Profile,
    FOLDERID_LocalAppData,
    KF_FLAG_DEFAULT,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanLocation {
    pub name: String,
    pub directory: String,
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let pointer = SHGetKnownFolderPath(
            id,
            KF_FLAG_DEFAULT,
            None,
        ).ok()?;

        let value = pointer.to_string().ok();

        CoTaskMemFree(Some(pointer.0.cast()));

        value.map(PathBuf::from)
    }
}

pub(crate) fn quick_scan_locations() -> Vec<ScanLocation> {
    let mut locations = Vec::new();
    let mut seen = HashSet::new();

    let mut add = |name: &str, path: PathBuf| {
        if !path.is_dir() {
            return;
        }

        let canonical = match std::fs::canonicalize(&path) {
            Ok(path) => path,
            Err(_) => return,
        };

        let key = canonical
            .to_string_lossy()
            .to_lowercase();

        if seen.insert(key) {
            locations.push(ScanLocation {
                name: name.into(),
                directory: canonical
                    .to_string_lossy()
                    .into_owned(),
            });
        }
    };

    for (name, id) in [
        ("Desktop", FOLDERID_Desktop),
        ("Downloads", FOLDERID_Downloads),
        ("Documents", FOLDERID_Documents),
    ] {
        if let Some(path) = known_folder(&id) {
            add(name, path);
        }
    }

    if let Some(profile) = known_folder(&FOLDERID_Profile) {
        for name in [
            "Games",
            "Gaming",
            "Goldkuste",
            "Goldküste",
            "Desktop",
            "Downloads",
            "Documents",
        ] {
            add(name, profile.join(name));
        }

        add("User profile", profile);
    }

    if let Some(local) = known_folder(&FOLDERID_LocalAppData) {
        add("Managed engines", local.join("Goldkuste").join("engines"));
    }

    for variable in [
        "OneDrive",
        "OneDriveConsumer",
        "OneDriveCommercial",
    ] {
        if let Some(value) = std::env::var_os(variable) {
            let root = PathBuf::from(value);

            for name in ["Desktop", "Documents", "Downloads"] {
                add(name, root.join(name));
            }

            add("OneDrive", root);
        }
    }

    for drive in crate::drive_discovery::local_drives() {
        let root = PathBuf::from(&drive.root);

        for name in [
            "Games",
            "Gaming",
            "Juegos",
            "Goldkuste",
            "Goldküste",
            "Downloads",
            "Descargas",
        ] {
            add(name, root.join(name));
        }
    }

    locations
}

#[tauri::command]
pub async fn get_scan_locations()
    -> Result<Vec<ScanLocation>, String>
{
    tauri::async_runtime::spawn_blocking(quick_scan_locations)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_folders_are_valid() {
        let locations = quick_scan_locations();
        let mut seen = HashSet::new();

        for location in locations {
            println!(
                "{} -> {}",
                location.name,
                location.directory
            );

            assert!(
                PathBuf::from(&location.directory).is_dir()
            );

            assert!(
                seen.insert(location.directory.to_lowercase())
            );
        }
    }
}
