use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCheck {
    name: String,
    present: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallationStatus {
    game_valid: bool,
    engine_valid: bool,
    engine_state: String,
    engine_message: String,
    engine_version: Option<String>,
    files: Vec<FileCheck>,
    build_info: Option<serde_json::Value>,
}

fn check(root: &Path, name: &str) -> FileCheck {
    FileCheck {
        name: name.to_owned(),
        present: root.is_absolute() && root.join(name).is_file(),
    }
}

#[tauri::command]
pub fn validate_installation(
    game_directory: String,
    engine_directory: String,
) -> InstallationStatus {
    let game = Path::new(&game_directory);
    let engine = Path::new(&engine_directory);

    let game_valid = game.is_absolute()
        && game.is_dir()
        && game.join("game_scarlett_master.exe").is_file();

    let required = [
        "victory-amd.exe",
        "build-info.json",
        "scripts/Start-Goldkuste.ps1",
        "scripts/PLAY_AMD.ps1",
        "scripts/ENV_AMD.ps1",
        "scripts/CHECK_DEPS_AMD.ps1",
        "scripts/default-settings.ini",
        "scripts/engine-switches.txt",
        "SDL3.dll",
        "D3D12/D3D12Core.dll",
        "SHA256SUMS.txt",
        "fsr/amd_fidelityfx_loader_dx12.dll",
        "fsr/amd_fidelityfx_framegeneration_dx12.dll",
        "fsr/amd_fidelityfx_upscaler_dx12.dll",
        "xess/libxell.dll",
        "xess/libxess_fg.dll",
        "xess/libxess.dll",
    ];

    let files: Vec<FileCheck> = required
        .iter()
        .map(|name| check(engine, name))
        .collect();

    let build_info = if engine.is_absolute() {
        std::fs::read_to_string(engine.join("build-info.json"))
            .ok()
            .and_then(|text| serde_json::from_str(
                text.trim_start_matches('\u{feff}')
            ).ok())
    } else {
        None
    };

    let engine_valid =
        engine.is_absolute() &&
        engine.is_dir() &&
        files.iter().all(|file| file.present) &&
        build_info.is_some();

    let engine_version = build_info
        .as_ref()
        .and_then(|metadata| {
            crate::installed_engine::resolve_version(engine, metadata)
        })
        .map(|version| version.to_string());

    let (engine_state, engine_message) =
        if engine_directory.trim().is_empty() {
            (
                "unconfigured",
                "Select or install a Goldkuste engine",
            )
        } else if !engine.is_absolute() || !engine.is_dir() {
            (
                "missing",
                "The selected engine directory no longer exists",
            )
        } else if !engine_valid {
            (
                "incomplete",
                "Required engine files are missing or invalid",
            )
        } else if engine_version.is_none() {
            (
                "unknown_version",
                "Unable to identify the installed engine version",
            )
        } else if engine_version.as_deref()
            .is_some_and(crate::release_manager::is_withdrawn_version)
        {
            (
                "withdrawn",
                "This engine version has been withdrawn",
            )
        } else {
            (
                "present",
                "Engine files detected. Integrity verification runs before launch",
            )
        };

    InstallationStatus {
        game_valid,
        engine_valid,
        engine_state: engine_state.into(),
        engine_message: engine_message.into(),
        engine_version,
        files,
        build_info,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_installation_is_invalid() {
        let result = validate_installation(
            String::new(),
            String::new(),
        );

        assert!(!result.game_valid);
        assert!(!result.engine_valid);
    }

    #[test]
    fn relative_installation_is_invalid() {
        let result = validate_installation(
            ".".into(),
            ".".into(),
        );

        assert!(!result.game_valid);
        assert!(!result.engine_valid);
    }
}
