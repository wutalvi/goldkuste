use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{Read, Seek, SeekFrom, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    id: String,
    name: String,
    settings_path: String,
    #[serde(skip)]
    settings: PathBuf,
    #[serde(skip)]
    home: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsSettings {
    revision: String,
    values: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeDiagnostics {
    filename: Option<String>,
    directory: String,
    content: String,
}

pub(crate) fn ensure_idle() -> Result<(), String> {
    let status = crate::process_manager::get_engine_status()?;

    if crate::engine_detection::detect_engine(true).is_some()
        || crate::installation_manager::is_engine_installing()
        || status.pid.is_some()
        || matches!(
            status.state.as_str(),
            "running" | "launching" | "validating"
        )
    {
        return Err("Close the engine before modifying settings".into());
    }

    Ok(())
}

fn local_root() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    Ok(PathBuf::from(local).join("Goldkuste"))
}

fn ordinary_path(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_attributes() & 0x400 == 0)
        .unwrap_or(false)
}

fn profiles() -> Result<Vec<UserProfile>, String> {
    let root = local_root()?;

    if !root.exists() {
        return Ok(Vec::new());
    }

    if !ordinary_path(&root) {
        return Err("Unsupported profile directory".into());
    }

    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let mut result = Vec::new();

    for entry in fs::read_dir(&root)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let home = entry.path();

        if !home.is_dir() || !ordinary_path(&home) {
            continue;
        }

        let data = home.join("data");

        if !data.is_dir() || !ordinary_path(&data) {
            continue;
        }

        let Ok(entries) = fs::read_dir(&data) else {
            continue;
        };

        for title in entries.flatten() {
            let directory = title.path();
            let settings = directory.join("settings.ini");

            if !directory.is_dir()
                || !ordinary_path(&directory)
                || !settings.is_file()
                || !ordinary_path(&settings)
            {
                continue;
            }

            let Ok(settings) = settings.canonicalize() else {
                continue;
            };

            if !settings.starts_with(&root) {
                continue;
            }

            let profile_name = entry.file_name()
                .to_string_lossy()
                .into_owned();

            let title_name = title.file_name()
                .to_string_lossy()
                .into_owned();

            result.push(UserProfile {
                id: settings.to_string_lossy().into_owned(),
                name: format!("{profile_name} / {title_name}"),
                settings_path: settings.to_string_lossy().into_owned(),
                settings,
                home: home.clone(),
            });
        }
    }

    result.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(result)
}

fn find_profile(id: &str) -> Result<UserProfile, String> {
    profiles()?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "Profile is no longer available".into())
}

fn allowed(key: &str) -> Option<&'static [&'static str]> {
    match key {
        "picture_mode" => Some(&[
            "default", "series-s", "series-x"
        ]),
        "resolution" => Some(&[
            "default", "5120x1440", "3840x2400",
            "3840x2160", "3840x1600", "3440x1440",
            "2560x1600", "2560x1440", "2560x1080",
            "1920x1200", "1920x1080", "1680x1050",
            "1664x936", "1280x800", "1280x720"
        ]),
        "display_mode" => Some(&[
            "default", "windowed", "borderless", "fullscreen"
        ]),
        "frame_rate" => Some(&[
            "default", "20", "30", "40", "60",
            "100", "110", "120", "unlimited"
        ]),
        "upscaler" => Some(&["default", "off", "fsr"]),
        "fsr_version" => Some(&["default", "3.1", "4"]),
        "upscaler_mode" => Some(&[
            "default", "native", "ultra quality", "quality",
            "balanced", "performance", "ultra performance"
        ]),
        "frame_generation" => Some(&["default", "off", "2x"]),
        "texture_detail" => Some(&[
            "default", "full", "1 level down", "2 levels down"
        ]),
        "anisotropy" => Some(&["default", "16x", "title"]),
        "motion_blur" => Some(&["default", "off", "on"]),
        "vsync" => Some(&["default", "off", "on"]),
        _ => None,
    }
}

fn snapshot(text: &str) -> Result<GraphicsSettings, String> {
    let mut values = BTreeMap::new();

    for line in text.lines() {
        let line = line.trim_start_matches('\u{feff}').trim();

        if line.starts_with(';') || line.starts_with('#') {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            continue;
        };

        let key = key.trim();

        if allowed(key).is_none() {
            continue;
        }

        let value = value.split(';').next()
            .unwrap_or("")
            .trim();

        if values.insert(key.into(), value.into()).is_some() {
            return Err(format!("Duplicate setting: {key}"));
        }
    }

    let mut hash = DefaultHasher::new();
    text.hash(&mut hash);

    Ok(GraphicsSettings {
        revision: format!("{:016x}", hash.finish()),
        values,
    })
}

fn read_text(path: &Path) -> Result<String, String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len()
        > 1024 * 1024
    {
        return Err("Settings file is unexpectedly large".into());
    }

    let text = fs::read_to_string(path)
        .map_err(|e| e.to_string())?;

    if text.contains('\0') {
        return Err("Settings file is not valid UTF-8 text".into());
    }

    Ok(text)
}

fn update_text(
    text: &str,
    changes: &BTreeMap<String, String>,
) -> Result<String, String> {
    let current = snapshot(text)?;

    for (key, value) in changes {
        let options = allowed(key)
            .ok_or_else(|| format!("Unsupported setting: {key:?}"))?;

        if !current.values.contains_key(key) {
            return Err(format!("Setting not present in profile: {key:?}"));
        }

        if !options.contains(&value.as_str()) {
            return Err(format!(
                "Invalid value for {key}: {value:?}. Allowed: {}",
                options.join(", ")
            ));
        }
    }

    let mut result = String::new();

    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let ending = &line[body.len()..];

        if let Some((key, old_value)) = body.split_once('=') {
            let name = key.trim_start_matches('\u{feff}').trim();

            if let Some(value) = changes.get(name) {
                result.push_str(key);
                result.push_str("= ");
                result.push_str(value);

                if let Some((_, comment)) = old_value.split_once(';') {
                    result.push_str(" ;");
                    result.push_str(comment);
                }

                result.push_str(ending);
                continue;
            }
        }

        result.push_str(line);
    }

    Ok(result)
}

#[tauri::command]
pub fn list_user_profiles() -> Result<Vec<UserProfile>, String> {
    profiles()
}

#[tauri::command]
pub fn read_graphics_settings(
    profile_id: String,
) -> Result<GraphicsSettings, String> {
    let profile = find_profile(&profile_id)?;
    snapshot(&read_text(&profile.settings)?)
}

#[tauri::command]
pub fn save_graphics_settings(
    profile_id: String,
    revision: String,
    changes: BTreeMap<String, String>,
) -> Result<GraphicsSettings, String> {
    let operation = crate::scan_controller::begin("settings")?;
    operation.begin_commit()?;

    ensure_idle()?;

    let profile = find_profile(&profile_id)?;
    let original = read_text(&profile.settings)?;

    if snapshot(&original)?.revision != revision {
        return Err("Settings changed. Reload before saving.".into());
    }

    let updated = update_text(&original, &changes)?;

    if original == updated {
        return snapshot(&original);
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();

    let backup = profile.settings.with_file_name(
        format!("settings.ini.launcher-{stamp}.bak")
    );

    let temporary = profile.settings.with_file_name(
        format!("settings.ini.launcher-{stamp}.tmp")
    );

    let write = |path: &Path, content: &str| -> Result<(), String> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;

        file.write_all(content.as_bytes())
            .map_err(|e| e.to_string())?;

        file.sync_all().map_err(|e| e.to_string())
    };

    write(&backup, &original)?;
    write(&temporary, &updated)?;

    let result = (|| {
        ensure_idle()?;

        if read_text(&profile.settings)? != original {
            return Err("Settings changed during save".into());
        }

        fs::rename(&temporary, &profile.settings)
            .map_err(|e| e.to_string())?;

        snapshot(&updated)
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    result
}

// GOLDKUSTE_TELEMETRY_BACKEND_V1

fn telemetry_mode_allowed(mode: &str) -> bool {
    matches!(
        mode,
        "RuntimeEvidence" | "FrameTime" | "VRAM" | "DirectStorage"
    )
}

fn analyze_telemetry(
    profile_id: &str,
    mode: &str,
) -> Result<serde_json::Value, String> {
    use std::process::{Command, Stdio};
    use std::os::windows::process::CommandExt;

    if !telemetry_mode_allowed(mode) {
        return Err("Unsupported telemetry mode".into());
    }

    // GOLDKUSTE_TELEMETRY_EXECUTION_LIMITS_V1
    let operation = crate::scan_controller::begin("telemetry")?;
    operation.begin_commit()?;

    ensure_idle()?;

    let profile = find_profile(profile_id)?;
    let logs = profile.home.join("logs");

    if !logs.is_dir() || !ordinary_path(&logs) {
        return Err("No runtime logs available".into());
    }

    let latest = fs::read_dir(&logs)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name()
                .to_string_lossy()
                .into_owned();

            if !name.ends_with("-runtime.log")
                || !path.is_file()
                || !ordinary_path(&path)
            {
                return None;
            }

            let modified = entry.metadata().ok()?.modified().ok()?;

            Some((modified, path, name))
        })
        .max_by_key(|entry| entry.0)
        .ok_or("No runtime logs available")?;

    let (_, log, filename) = latest;

    let metadata = fs::metadata(&log)
        .map_err(|e| e.to_string())?;

    if metadata.len() == 0 || metadata.len() > 64 * 1024 * 1024 {
        return Err("Unsupported runtime log size".into());
    }

    let config = crate::configuration::load_launcher_config()?;

    if config.engine_directory.trim().is_empty() {
        return Err("No engine installation selected".into());
    }

    let engine = PathBuf::from(&config.engine_directory);
    let scripts = engine.join("scripts");
    let adapter = scripts.join("Get-GoldkusteTelemetry.ps1");

    if !scripts.is_dir()
        || !ordinary_path(&scripts)
        || !adapter.is_file()
        || !ordinary_path(&adapter)
    {
        return Err(
            "Structured telemetry is unavailable in this engine installation"
                .into()
        );
    }

    use std::time::{Duration, Instant};

    const MAX_STDOUT: u64 = 1024 * 1024;
    const MAX_STDERR: u64 = 64 * 1024;

    let mut stdout_file = tempfile::tempfile()
        .map_err(|e| e.to_string())?;

    let mut stderr_file = tempfile::tempfile()
        .map_err(|e| e.to_string())?;

    let mut child = Command::new("pwsh.exe")
        .current_dir(&engine)
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-File")
        .arg(&adapter)
        .arg("-Log")
        .arg(&log)
        .arg("-Mode")
        .arg(mode)
        .stdin(Stdio::null())
        .stdout(Stdio::from(
            stdout_file.try_clone().map_err(|e| e.to_string())?
        ))
        .stderr(Stdio::from(
            stderr_file.try_clone().map_err(|e| e.to_string())?
        ))
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| format!("Unable to start telemetry analyzer: {e}"))?;

    let started = Instant::now();

    let completion = (|| -> Result<std::process::ExitStatus, String> {
        loop {
            let stdout_size = stdout_file.metadata()
                .map_err(|e| e.to_string())?
                .len();

            let stderr_size = stderr_file.metadata()
                .map_err(|e| e.to_string())?
                .len();

            if stdout_size > MAX_STDOUT || stderr_size > MAX_STDERR {
                return Err("Telemetry response exceeds size limit".into());
            }

            if let Some(status) = child.try_wait()
                .map_err(|e| e.to_string())?
            {
                return Ok(status);
            }

            if started.elapsed() >= Duration::from_secs(120) {
                return Err("Telemetry analysis timed out".into());
            }

            std::thread::sleep(Duration::from_millis(50));
        }
    })();

    let status = match completion {
        Ok(status) => status,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    };

    stdout_file.seek(SeekFrom::Start(0))
        .map_err(|e| e.to_string())?;

    stderr_file.seek(SeekFrom::Start(0))
        .map_err(|e| e.to_string())?;

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    stdout_file.take(MAX_STDOUT + 1)
        .read_to_end(&mut stdout)
        .map_err(|e| e.to_string())?;

    stderr_file.take(MAX_STDERR + 1)
        .read_to_end(&mut stderr)
        .map_err(|e| e.to_string())?;

    if stdout.len() as u64 > MAX_STDOUT
        || stderr.len() as u64 > MAX_STDERR
    {
        return Err("Telemetry response exceeds size limit".into());
    }

    if !status.success() {
        let message = String::from_utf8_lossy(&stderr);
        let detail: String = message.chars().take(2048).collect();

        return Err(format!("Telemetry analysis failed: {detail}"));
    }

    let result: serde_json::Value =
        serde_json::from_slice(&stdout)
            .map_err(|e| format!("Invalid telemetry JSON: {e}"))?;

    if result["SchemaVersion"].as_u64() != Some(1)
        || result["Mode"].as_str() != Some(mode)
        || result["Filename"].as_str() != Some(filename.as_str())
        || !result["Data"].is_object()
    {
        return Err("Unsupported telemetry response contract".into());
    }

    if mode == "RuntimeEvidence" {
        if !result["Data"]["Components"].is_array() {
            return Err("Missing runtime evidence components".into());
        }
    } else if !result["Data"]["Summary"].is_object() {
        return Err("Missing diagnostic summary".into());
    }

    Ok(result)
}

#[tauri::command]
pub async fn analyze_runtime_telemetry(
    profile_id: String,
    mode: String,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        analyze_telemetry(&profile_id, &mode)
    })
    .await
    .map_err(|e| format!("Telemetry task failed: {e}"))?
}

#[cfg(test)]
mod telemetry_backend_tests {
    use super::*;

    #[test]
    fn supported_telemetry_modes() {
        for mode in [
            "RuntimeEvidence",
            "FrameTime",
            "VRAM",
            "DirectStorage",
        ] {
            assert!(telemetry_mode_allowed(mode));
        }
    }

    #[test]
    fn unsupported_telemetry_modes() {
        for mode in ["", "Unknown", "runtimeevidence", "../script"] {
            assert!(!telemetry_mode_allowed(mode));
        }
    }
}

#[tauri::command]
pub fn read_runtime_diagnostics(
    profile_id: String,
) -> Result<RuntimeDiagnostics, String> {
    let profile = find_profile(&profile_id)?;
    let logs = profile.home.join("logs");

    let mut result = RuntimeDiagnostics {
        filename: None,
        directory: logs.to_string_lossy().into_owned(),
        content: String::new(),
    };

    if !logs.is_dir() || !ordinary_path(&logs) {
        return Ok(result);
    }

    let latest = fs::read_dir(&logs)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name()
                .to_string_lossy()
                .into_owned();

            if !name.ends_with("-runtime.log")
                || !path.is_file()
                || !ordinary_path(&path)
            {
                return None;
            }

            let modified = entry.metadata().ok()?.modified().ok()?;

            Some((modified, path, name))
        })
        .max_by_key(|entry| entry.0);

    if let Some((_, path, name)) = latest {
        let mut file = fs::File::open(path)
            .map_err(|e| e.to_string())?;

        let length = file.metadata()
            .map_err(|e| e.to_string())?
            .len();

        file.seek(SeekFrom::Start(length.saturating_sub(32768)))
            .map_err(|e| e.to_string())?;

        let mut bytes = Vec::new();

        file.take(32768)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;

        result.filename = Some(name);
        result.content = String::from_utf8_lossy(&bytes).into_owned();
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_modes_are_saved_correctly() {
        let original = "resolution = 1920x1080\r\ndisplay_mode = fullscreen ; display\r\nunknown = keep\r\n";

        for mode in ["default", "windowed", "borderless", "fullscreen"] {
            let changes = BTreeMap::from([
                ("display_mode".into(), mode.into())
            ]);

            let updated = update_text(original, &changes).unwrap();
            let settings = snapshot(&updated).unwrap();

            assert_eq!(settings.values["display_mode"], mode);
            assert!(updated.contains("resolution = 1920x1080\r\n"));
            assert!(updated.contains("unknown = keep\r\n"));
            assert!(updated.contains(" ; display\r\n"));
        }
    }

    #[test]
    fn invalid_display_mode_is_reported() {
        let changes = BTreeMap::from([
            ("display_mode".into(), "invalid".into())
        ]);

        let error = update_text(
            "display_mode = fullscreen\n",
            &changes
        ).unwrap_err();

        assert!(error.contains("Invalid value for display_mode"));
    }

    #[test]
    fn missing_display_mode_is_reported() {
        let changes = BTreeMap::from([
            ("display_mode".into(), "borderless".into())
        ]);

        let error = update_text(
            "resolution = 1920x1080\n",
            &changes
        ).unwrap_err();

        assert!(error.contains("Setting not present in profile"));
    }

    #[test]
    fn updates_preserve_unrelated_settings() {
        let original = "[picture]\r\nresolution = 1920x1080\r\nunknown = keep\r\n";

        let changes = BTreeMap::from([
            ("resolution".into(), "2560x1440".into())
        ]);

        let result = update_text(original, &changes).unwrap();

        assert!(result.contains("resolution = 2560x1440\r\n"));
        assert!(result.contains("unknown = keep\r\n"));
    }

    #[test]
    fn invalid_value_is_rejected() {
        let changes = BTreeMap::from([
            ("resolution".into(), "invalid".into())
        ]);

        assert!(
            update_text("resolution = default\n", &changes).is_err()
        );
    }

    #[test]
    fn duplicate_settings_are_rejected() {
        assert!(
            snapshot(
                "resolution = default\nresolution = 1920x1080\n"
            ).is_err()
        );
    }

    #[test]
    fn unrelated_keys_cannot_be_modified() {
        let changes = BTreeMap::from([
            ("unknown".into(), "changed".into())
        ]);

        assert!(
            update_text("unknown = keep\n", &changes).is_err()
        );
    }
}
