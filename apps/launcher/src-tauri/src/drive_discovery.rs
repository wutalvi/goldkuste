use serde::Serialize;
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetLogicalDrives,
    GetDriveTypeW,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanDrive {
    pub root: String,
    pub drive_type: String,
}

pub(crate) fn local_drives() -> Vec<ScanDrive> {
    let mask = unsafe { GetLogicalDrives() };

    let mut drives = Vec::new();

    for index in 0..26u32 {
        if mask & (1u32 << index) == 0 {
            continue;
        }

        let letter = (b'A' + index as u8) as char;
        let root = format!("{letter}:\\");

        let wide: Vec<u16> = root.encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        let kind = unsafe {
            GetDriveTypeW(PCWSTR(wide.as_ptr()))
        };

        let drive_type = match kind {
            2 => "removable",
            3 => "fixed",
            _ => continue,
        };

        if PathBuf::from(&root).is_dir() {
            drives.push(ScanDrive {
                root,
                drive_type: drive_type.into(),
            });
        }
    }

    drives
}

#[tauri::command]
pub async fn get_scan_drives()
    -> Result<Vec<ScanDrive>, String>
{
    tauri::async_runtime::spawn_blocking(local_drives)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_local_drives() {
        let drives = local_drives();

        for drive in &drives {
            println!(
                "{} - {}",
                drive.root,
                drive.drive_type
            );

            assert!(
                drive.drive_type == "fixed" ||
                drive.drive_type == "removable"
            );
        }
    }
}
