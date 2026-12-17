use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

static CONFIG_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LauncherConfig {
    pub game_directory: String,
    pub engine_directory: String,
    pub adaptive_workers: bool,
    pub diagnostics: bool,
    pub async_compute: Option<bool>,
    pub submit_ahead: Option<bool>,
}

fn config_path() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    Ok(PathBuf::from(local)
        .join("Goldkuste")
        .join("launcher")
        .join("config.json"))
}

#[tauri::command]
pub fn load_launcher_config() -> Result<LauncherConfig, String> {
    let _guard = CONFIG_LOCK.lock()
        .map_err(|e| e.to_string())?;

    read_config()
}

fn read_config() -> Result<LauncherConfig, String> {
    let path = config_path()?;

    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(
            text.trim_start_matches('\u{feff}')
        ).map_err(|e| e.to_string()),

        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(LauncherConfig::default())
        }

        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn save_launcher_config(config: LauncherConfig) -> Result<(), String> {
    let _guard = CONFIG_LOCK.lock()
        .map_err(|e| e.to_string())?;

    write_config(config)
}

fn write_config(config: LauncherConfig) -> Result<(), String> {
    let path = config_path()?;
    let parent = path.parent()
        .ok_or("Invalid configuration path")?;

    std::fs::create_dir_all(parent)
        .map_err(|e| e.to_string())?;

    let text = serde_json::to_string_pretty(&config)
        .map_err(|e| e.to_string())?;

    let temporary = parent.join("config.json.tmp");

    std::fs::write(&temporary, text)
        .map_err(|e| e.to_string())?;

    std::fs::rename(&temporary, &path)
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_roundtrip() {
        let config = LauncherConfig {
            game_directory: r"E:\Game".into(),
            engine_directory: r"E:\Goldkuste".into(),
            adaptive_workers: true,
            diagnostics: false,
            async_compute: Some(false),
            submit_ahead: Some(true),
        };

        let json = serde_json::to_string(&config).unwrap();
        let restored: LauncherConfig =
            serde_json::from_str(&json).unwrap();

        assert_eq!(
            restored.game_directory,
            config.game_directory
        );

        assert_eq!(
            restored.engine_directory,
            config.engine_directory
        );

        assert!(restored.adaptive_workers);
        assert!(!restored.diagnostics);
        assert_eq!(restored.async_compute, Some(false));
        assert_eq!(restored.submit_ahead, Some(true));
    }

    #[test]
    fn missing_fields_use_defaults() {
        let config: LauncherConfig =
            serde_json::from_str("{}").unwrap();

        assert!(config.game_directory.is_empty());
        assert!(config.engine_directory.is_empty());
        assert!(!config.adaptive_workers);
        assert!(!config.diagnostics);
        assert!(config.async_compute.unwrap_or(true));
        assert!(config.submit_ahead.unwrap_or(true));
    }

    #[test]
    fn invalid_json_is_rejected() {
        assert!(
            serde_json::from_str::<LauncherConfig>(
                "{invalid}"
            ).is_err()
        );
    }
}


#[tauri::command]
pub fn set_launch_preferences(
    adaptive_workers: Option<bool>,
    diagnostics: Option<bool>,
    async_compute: Option<bool>,
    submit_ahead: Option<bool>,
) -> Result<LauncherConfig, String> {
    let operation = crate::scan_controller::begin("preferences")?;
    operation.begin_commit()?;

    crate::user_profiles::ensure_idle()?;

    let _guard = CONFIG_LOCK.lock()
        .map_err(|e| e.to_string())?;

    let mut config = read_config()?;

    if let Some(value) = adaptive_workers {
        config.adaptive_workers = value;
    }

    if let Some(value) = diagnostics {
        config.diagnostics = value;
    }

    if let Some(value) = async_compute {
        config.async_compute = Some(value);
    }

    if let Some(value) = submit_ahead {
        config.submit_ahead = Some(value);
    }

    write_config(config.clone())?;

    Ok(config)
}


pub(crate) fn runtime_controls_supported(text: &str) -> bool {
    text.contains("GOLDKUSTE_RUNTIME_CONTROLS_V1")
        && text.contains("[switch]$DisableAsyncCompute")
        && text.contains("[switch]$DisableSubmitAhead")
}

#[tauri::command]
pub fn supports_runtime_controls() -> Result<bool, String> {
    let config = load_launcher_config()?;

    if config.engine_directory.trim().is_empty() {
        return Ok(false);
    }

    let script = PathBuf::from(config.engine_directory)
        .join("scripts")
        .join("Start-Goldkuste.ps1");

    Ok(std::fs::read_to_string(script)
        .map(|text| runtime_controls_supported(&text))
        .unwrap_or(false))
}

pub(crate) fn runtime_control_args(
    config: &LauncherConfig,
    script: &str,
) -> Result<Vec<&'static str>, String> {
    let mut args = Vec::new();

    if config.async_compute == Some(false) {
        args.push("-DisableAsyncCompute");
    }

    if config.submit_ahead == Some(false) {
        args.push("-DisableSubmitAhead");
    }

    if !args.is_empty() && !runtime_controls_supported(script) {
        return Err(
            "Selected engine does not support runtime controls. \
             Enable the default performance options or update the engine."
                .into()
        );
    }

    Ok(args)
}

#[cfg(test)]
mod runtime_control_tests {
    use super::*;

    const SUPPORTED: &str = "
        GOLDKUSTE_RUNTIME_CONTROLS_V1
        [switch]$DisableAsyncCompute
        [switch]$DisableSubmitAhead
    ";

    #[test]
    fn legacy_defaults_remain_unchanged() {
        let config = LauncherConfig::default();

        assert!(runtime_control_args(&config, "")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn controls_are_independent() {
        let mut config = LauncherConfig::default();

        config.async_compute = Some(false);

        assert_eq!(
            runtime_control_args(&config, SUPPORTED).unwrap(),
            vec!["-DisableAsyncCompute"]
        );

        config.async_compute = Some(true);
        config.submit_ahead = Some(false);

        assert_eq!(
            runtime_control_args(&config, SUPPORTED).unwrap(),
            vec!["-DisableSubmitAhead"]
        );

        config.async_compute = Some(false);

        assert_eq!(
            runtime_control_args(&config, SUPPORTED).unwrap(),
            vec!["-DisableAsyncCompute", "-DisableSubmitAhead"]
        );
    }

    #[test]
    fn unsupported_engines_are_rejected() {
        let mut config = LauncherConfig::default();
        config.async_compute = Some(false);

        assert!(runtime_control_args(&config, "").is_err());
    }
}