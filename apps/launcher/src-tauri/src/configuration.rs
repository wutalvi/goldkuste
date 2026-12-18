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

    // GOLDKUSTE_OPTIMIZATION_PROFILE_V1
    #[serde(default)]
    pub optimization_profile: OptimizationProfile,
    #[serde(default)]
    pub vendor_experiments: VendorExperiments,
}

// GOLDKUSTE_VENDOR_CONTROLS_V1

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VendorExperiments {
    pub amd_writer_queues: Option<bool>,
    pub nv_writer_queues: bool,
    pub nv_upload_prefill: bool,
    pub nv_window_wait: bool,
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
pub fn save_launcher_config(mut config: LauncherConfig) -> Result<(), String> {
    let _guard = CONFIG_LOCK.lock()
        .map_err(|e| e.to_string())?;

    config.vendor_experiments = read_config()?.vendor_experiments;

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
            optimization_profile: OptimizationProfile::B,
            vendor_experiments: VendorExperiments::default(),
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
        assert_eq!(restored.optimization_profile, config.optimization_profile);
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
        assert_eq!(config.optimization_profile, OptimizationProfile::B);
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
    optimization_profile: Option<OptimizationProfile>,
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

    // GOLDKUSTE_PROFILE_PERSISTENCE_V1
    if let Some(value) = optimization_profile {
        config.optimization_profile = value;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum OptimizationProfile {
    A,
    #[default]
    B,
}

impl OptimizationProfile {
    pub fn as_arg(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[cfg(test)]
mod optimization_profile_tests {
    use super::*;

    #[test]
    fn optimization_profile_defaults_to_b() {
        assert_eq!(
            OptimizationProfile::default(),
            OptimizationProfile::B
        );
    }

    #[test]
    fn optimization_profile_arguments_are_exact() {
        assert_eq!(OptimizationProfile::A.as_arg(), "A");
        assert_eq!(OptimizationProfile::B.as_arg(), "B");
    }

    #[test]
    fn optimization_profile_serialization_roundtrip() {
        for profile in [OptimizationProfile::A, OptimizationProfile::B] {
            let encoded = serde_json::to_string(&profile).unwrap();
            let decoded: OptimizationProfile =
                serde_json::from_str(&encoded).unwrap();

            assert_eq!(profile, decoded);
        }
    }

    #[test]
    fn invalid_optimization_profile_is_rejected() {
        assert!(
            serde_json::from_str::<OptimizationProfile>("\"C\"")
                .is_err()
        );
    }
}

#[cfg(test)]
mod profile_persistence_tests {
    use super::*;

    #[test]
    fn legacy_config_defaults_to_profile_b() {
        let config: LauncherConfig = serde_json::from_str(
            r#"{"adaptiveWorkers":true,"diagnostics":false}"#
        ).unwrap();

        assert_eq!(
            config.optimization_profile,
            OptimizationProfile::B
        );

        assert!(config.adaptive_workers);
        assert!(!config.diagnostics);
    }

    #[test]
    fn selected_profile_a_survives_serialization() {
        let mut config = LauncherConfig::default();

        config.optimization_profile = OptimizationProfile::A;
        config.async_compute = Some(false);
        config.submit_ahead = Some(true);

        let json = serde_json::to_value(&config).unwrap();

        assert_eq!(json["optimizationProfile"], "A");

        let restored: LauncherConfig =
            serde_json::from_value(json).unwrap();

        assert_eq!(
            restored.optimization_profile,
            OptimizationProfile::A
        );

        assert_eq!(restored.async_compute, Some(false));
        assert_eq!(restored.submit_ahead, Some(true));
    }

    #[test]
    fn invalid_persisted_profile_is_rejected() {
        let result = serde_json::from_str::<LauncherConfig>(
            r#"{"optimizationProfile":"C"}"#
        );

        assert!(result.is_err());
    }
}

// GOLDKUSTE_PROFILE_CAPABILITY_V1

pub(crate) fn optimization_profiles_supported(text: &str) -> bool {
    text.contains("GOLDKUSTE_ALPHA2_OPTIMIZATION_PROFILE_V1")
        && text.contains("[ValidateSet('A', 'B')]")
        && text.contains("[string]$OptimizationProfile = 'B'")
}

#[tauri::command]
pub fn supports_optimization_profiles() -> Result<bool, String> {
    let config = load_launcher_config()?;

    if config.engine_directory.trim().is_empty() {
        return Ok(false);
    }

    let script = PathBuf::from(config.engine_directory)
        .join("scripts")
        .join("Start-Goldkuste.ps1");

    Ok(std::fs::read_to_string(script)
        .map(|text| optimization_profiles_supported(&text))
        .unwrap_or(false))
}

#[cfg(test)]
mod optimization_capability_tests {
    use super::*;

    const SUPPORTED: &str = "
        GOLDKUSTE_ALPHA2_OPTIMIZATION_PROFILE_V1
        [ValidateSet('A', 'B')]
        [string]$OptimizationProfile = 'B'
    ";

    #[test]
    fn supported_engine_contract_is_detected() {
        assert!(optimization_profiles_supported(SUPPORTED));
    }

    #[test]
    fn legacy_engine_is_not_supported() {
        assert!(!optimization_profiles_supported(""));
    }

    #[test]
    fn marker_alone_is_insufficient() {
        assert!(!optimization_profiles_supported(
            "GOLDKUSTE_ALPHA2_OPTIMIZATION_PROFILE_V1"
        ));
    }

    #[test]
    fn incomplete_parameter_contract_is_rejected() {
        let incomplete = SUPPORTED.replace(
            "[ValidateSet('A', 'B')]",
            ""
        );

        assert!(!optimization_profiles_supported(&incomplete));
    }

    #[test]
    fn unexpected_default_profile_is_rejected() {
        let incompatible = SUPPORTED.replace(
            "$OptimizationProfile = 'B'",
            "$OptimizationProfile = 'A'"
        );

        assert!(!optimization_profiles_supported(&incompatible));
    }
}

// GOLDKUSTE_PROFILE_ARGUMENTS_V1

pub(crate) fn optimization_profile_args(
    config: &LauncherConfig,
    script: &str,
) -> Result<Vec<&'static str>, String> {
    if optimization_profiles_supported(script) {
        return Ok(vec![
            "-OptimizationProfile",
            config.optimization_profile.as_arg(),
        ]);
    }

    match config.optimization_profile {
        OptimizationProfile::B => Ok(Vec::new()),
        OptimizationProfile::A => Err(
            "Selected engine does not support optimization profiles. \
             Select Profile B or update the engine."
                .into()
        ),
    }
}

#[cfg(test)]
mod optimization_argument_tests {
    use super::*;

    const SUPPORTED: &str = "
        GOLDKUSTE_ALPHA2_OPTIMIZATION_PROFILE_V1
        [ValidateSet('A', 'B')]
        [string]$OptimizationProfile = 'B'
    ";

    #[test]
    fn supported_engine_receives_default_profile_b() {
        let config = LauncherConfig::default();

        assert_eq!(
            optimization_profile_args(&config, SUPPORTED).unwrap(),
            vec!["-OptimizationProfile", "B"]
        );
    }

    #[test]
    fn supported_engine_receives_selected_profile_a() {
        let mut config = LauncherConfig::default();
        config.optimization_profile = OptimizationProfile::A;

        assert_eq!(
            optimization_profile_args(&config, SUPPORTED).unwrap(),
            vec!["-OptimizationProfile", "A"]
        );
    }

    #[test]
    fn legacy_engine_receives_no_profile_arguments() {
        let config = LauncherConfig::default();

        assert!(
            optimization_profile_args(&config, "")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn legacy_engine_rejects_profile_a() {
        let mut config = LauncherConfig::default();
        config.optimization_profile = OptimizationProfile::A;

        assert!(
            optimization_profile_args(&config, "").is_err()
        );
    }

    #[test]
    fn profile_selection_is_independent_of_runtime_controls() {
        let mut config = LauncherConfig::default();

        config.optimization_profile = OptimizationProfile::A;
        config.async_compute = Some(false);
        config.submit_ahead = Some(false);

        assert_eq!(
            optimization_profile_args(&config, SUPPORTED).unwrap(),
            vec!["-OptimizationProfile", "A"]
        );
    }
}


pub(crate) fn vendor_experiments_supported(text: &str) -> bool {
    text.contains("GOLDKUSTE_VENDOR_CONTROLS_V1")
        && text.contains("[string]$VendorAmdWriterQueues")
        && text.contains("[switch]$NvWriterQueues")
        && text.contains("[switch]$NvUploadPrefill")
        && text.contains("[switch]$NvWindowWait")
}

fn configured_vendor_support(config: &LauncherConfig) -> bool {
    if config.engine_directory.trim().is_empty() {
        return false;
    }

    let script = PathBuf::from(&config.engine_directory)
        .join("scripts")
        .join("Start-Goldkuste.ps1");

    std::fs::read_to_string(script)
        .map(|text| vendor_experiments_supported(&text))
        .unwrap_or(false)
}

#[tauri::command]
pub fn supports_vendor_experiments() -> Result<bool, String> {
    Ok(configured_vendor_support(&load_launcher_config()?))
}

#[tauri::command]
pub fn set_vendor_experiments(
    experiments: VendorExperiments,
) -> Result<LauncherConfig, String> {
    let operation = crate::scan_controller::begin("preferences")?;
    operation.begin_commit()?;

    crate::user_profiles::ensure_idle()?;

    let _guard = CONFIG_LOCK.lock()
        .map_err(|e| e.to_string())?;

    let mut config = read_config()?;

    if experiments != VendorExperiments::default()
        && !configured_vendor_support(&config)
    {
        return Err(
            "Selected engine does not support vendor experiments.".into()
        );
    }

    config.vendor_experiments = experiments;

    write_config(config.clone())?;

    Ok(config)
}

pub(crate) fn vendor_experiment_args(
    config: &LauncherConfig,
    script: &str,
) -> Vec<&'static str> {
    if !vendor_experiments_supported(script) {
        return Vec::new();
    }

    let experiments = &config.vendor_experiments;

    let amd = match experiments.amd_writer_queues {
        None => "Default",
        Some(true) => "Enabled",
        Some(false) => "Disabled",
    };

    let mut args = vec!["-VendorAmdWriterQueues", amd];

    if experiments.nv_writer_queues {
        args.push("-NvWriterQueues");
    }

    if experiments.nv_upload_prefill {
        args.push("-NvUploadPrefill");
    }

    if experiments.nv_window_wait {
        args.push("-NvWindowWait");
    }

    args
}

#[cfg(test)]
mod vendor_control_tests {
    use super::*;

    const SUPPORTED: &str = "
        GOLDKUSTE_VENDOR_CONTROLS_V1
        [string]$VendorAmdWriterQueues
        [switch]$NvWriterQueues
        [switch]$NvUploadPrefill
        [switch]$NvWindowWait
    ";

    #[test]
    fn legacy_config_has_no_experimental_overrides() {
        let config: LauncherConfig =
            serde_json::from_str("{}").unwrap();

        assert_eq!(
            config.vendor_experiments,
            VendorExperiments::default()
        );

        assert_eq!(
            config.optimization_profile,
            OptimizationProfile::B
        );
    }

    #[test]
    fn defaults_preserve_amd_policy() {
        assert_eq!(
            vendor_experiment_args(
                &LauncherConfig::default(),
                SUPPORTED
            ),
            vec!["-VendorAmdWriterQueues", "Default"]
        );
    }

    #[test]
    fn manual_opt_in_generates_only_selected_arguments() {
        let mut config = LauncherConfig::default();

        config.vendor_experiments.amd_writer_queues = Some(false);
        config.vendor_experiments.nv_upload_prefill = true;

        assert_eq!(
            vendor_experiment_args(&config, SUPPORTED),
            vec![
                "-VendorAmdWriterQueues",
                "Disabled",
                "-NvUploadPrefill"
            ]
        );
    }

    #[test]
    fn legacy_engine_receives_no_vendor_arguments() {
        let mut config = LauncherConfig::default();

        config.vendor_experiments.nv_writer_queues = true;

        assert!(vendor_experiment_args(&config, "").is_empty());
    }

    #[test]
    fn marker_alone_is_insufficient() {
        assert!(!vendor_experiments_supported(
            "GOLDKUSTE_VENDOR_CONTROLS_V1"
        ));
    }
}

// GOLDKUSTE_INSTALLATION_PATH_PERSISTENCE_V1

#[tauri::command]
pub fn save_installation_paths(
    game_directory: String,
    engine_directory: String,
) -> Result<LauncherConfig, String> {
    let operation = crate::scan_controller::begin("selection")?;
    operation.begin_commit()?;

    crate::user_profiles::ensure_idle()?;

    let validation = crate::installation::validate_installation(
        game_directory.clone(),
        engine_directory.clone(),
    );

    let validation = serde_json::to_value(validation)
        .map_err(|e| e.to_string())?;

    if !game_directory.trim().is_empty()
        && validation["gameValid"].as_bool() != Some(true)
    {
        return Err("Invalid game directory".into());
    }

    if !engine_directory.trim().is_empty()
        && validation["engineValid"].as_bool() != Some(true)
    {
        return Err("Invalid engine directory".into());
    }

    let _guard = CONFIG_LOCK.lock()
        .map_err(|e| e.to_string())?;

    let mut config = read_config()?;

    config.game_directory = game_directory;
    config.engine_directory = engine_directory;

    write_config(config.clone())?;

    Ok(config)
}