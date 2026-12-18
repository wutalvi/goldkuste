use serde::Serialize;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use crate::{
    configuration,
    installation,
    runtime,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub state: String,
    pub message: String,
    pub pid: Option<u32>,
    pub exit_code: Option<i32>,
}

struct ProcessManager {
    child: Option<Child>,
    status: EngineStatus,
}

static MANAGER: Mutex<ProcessManager> = Mutex::new(
    ProcessManager {
        child: None,
        status: EngineStatus {
            state: String::new(),
            message: String::new(),
            pid: None,
            exit_code: None,
        },
    }
);

fn status(
    state: &str,
    message: &str,
    pid: Option<u32>,
    exit_code: Option<i32>,
) -> EngineStatus {
    EngineStatus {
        state: state.into(),
        message: message.into(),
        pid,
        exit_code,
    }
}

fn refresh(manager: &mut ProcessManager) {
    if manager.status.state.is_empty() {
        manager.status = status(
            "idle",
            "Engine is not running",
            None,
            None,
        );
    }

    let result = match manager.child.as_mut() {
        Some(child) => child.try_wait(),
        None => return,
    };

    match result {
        Ok(Some(exit)) => {
            manager.child = None;

            manager.status = status(
                if exit.success() { "exited" } else { "failed" },
                if exit.success() {
                    "Engine session completed"
                } else {
                    "Engine session returned an error"
                },
                None,
                exit.code(),
            );
        }

        Ok(None) => {}

        Err(error) => {
            manager.status = status(
                "failed",
                &error.to_string(),
                manager.child.as_ref().map(Child::id),
                None,
            );
        }
    }
}

fn local_launch_path(path: &str) -> &str {
    if let Some(value) = path.strip_prefix(r"\\?\") {
        let bytes = value.as_bytes();

        if bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\'
            && value.encode_utf16().count() < 260
        {
            if let (Ok(original), Ok(normalized)) = (
                std::fs::canonicalize(path),
                std::fs::canonicalize(value),
            ) {
                if original == normalized {
                    return value;
                }
            }
        }
    }

    path
}


fn startup_log_path() -> Result<std::path::PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    Ok(std::path::PathBuf::from(local)
        .join("Goldkuste")
        .join("launcher")
        .join("logs")
        .join("last-start.log"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherStartupLog {
    path: String,
    content: String,
}

#[tauri::command]
pub fn read_launcher_startup_log() -> Result<LauncherStartupLog, String> {
    use std::io::{Read, Seek, SeekFrom};

    let path = startup_log_path()?;

    let mut result = LauncherStartupLog {
        path: path.to_string_lossy().into_owned(),
        content: String::new(),
    };

    let mut file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(result);
        }
        Err(error) => return Err(error.to_string()),
    };

    let size = file.metadata()
        .map_err(|e| e.to_string())?
        .len();

    file.seek(SeekFrom::Start(size.saturating_sub(32768)))
        .map_err(|e| e.to_string())?;

    let mut bytes = Vec::new();

    file.take(32768)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;

    result.content = String::from_utf8_lossy(&bytes).into_owned();

    Ok(result)
}

fn validate_and_spawn() -> Result<Child, String> {
    let guard = crate::scan_controller::begin("launch")?;

    guard.begin_commit()?;
    if crate::installation_manager::is_engine_installing() {
        return Err("Engine installation is in progress".into());
    }
    if crate::engine_detection::detect_engine(true).is_some() {
        return Err("Goldkuste engine is already running".into());
    }

    let config = configuration::load_launcher_config()?;

    let engine = Path::new(&config.engine_directory);
    let game = Path::new(&config.game_directory);

    let installation = installation::validate_installation(
        config.game_directory.clone(),
        config.engine_directory.clone(),
    );

    let installation = serde_json::to_value(installation)
        .map_err(|e| e.to_string())?;

    if installation["gameValid"].as_bool() != Some(true)
        || installation["engineValid"].as_bool() != Some(true)
    {
        return Err(
            "Installation validation failed. Open Game files.".into()
        );
    }

    let verified = crate::installed_engine::inspect_directory(
        config.engine_directory.clone()
    )?;

    if verified.state != "installed" {
        return Err(verified.message);
    }

    if verified.version.as_deref()
        .is_some_and(crate::release_manager::is_withdrawn_version)
    {
        return Err(
            "This engine version has been withdrawn. Open Updates.".into()
        );
    }

    let dependencies = runtime::inspect(engine)?;

    if !dependencies.ready {
        return Err("Required runtime dependencies missing".into());
    }

    let engine = Path::new(
        local_launch_path(&config.engine_directory)
    );

    let script = engine.join("scripts")
        .join("Start-Goldkuste.ps1");

    if !script.is_file() {
        return Err("Goldkuste startup script missing".into());
    }

    let mut command = Command::new("pwsh.exe");

    command
        .current_dir(engine)
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-File")
        .arg(&script)
        .arg("-GameDirectory")
        .arg(game)
        .env("VICTORY_NO_AUTO_DEPS", "1")
        .stdin(Stdio::null());

    if config.adaptive_workers {
        command.arg("-AdaptiveWorkers");
    }

    if config.diagnostics {
        command.arg("-Diagnostics");
    }

    let startup_source = std::fs::read_to_string(&script)
        .map_err(|e| e.to_string())?;

    command.args(
        crate::configuration::runtime_control_args(
            &config,
            &startup_source,
        )?
    );

    // GOLDKUSTE_PROFILE_ARGUMENTS_V1
    command.args(
        crate::configuration::optimization_profile_args(
            &config,
            &startup_source,
        )?
    );

    // GOLDKUSTE_VENDOR_CONTROLS_V1
    command.args(
        configuration::vendor_experiment_args(
            &config,
            &startup_source,
        )
    );

    let log_path = startup_log_path()?;

    let log_parent = log_path.parent()
        .ok_or("Invalid startup log path")?;

    std::fs::create_dir_all(log_parent)
        .map_err(|e| e.to_string())?;

    let output = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
        .map_err(|e| e.to_string())?;

    command.stdout(Stdio::from(
        output.try_clone().map_err(|e| e.to_string())?
    ));

    command.stderr(Stdio::from(output));

    command.spawn()
        .map_err(|e| format!("Unable to start Goldkuste: {e}"))
}


fn refresh_lifecycle(manager: &mut ProcessManager) {
    refresh(manager);

    let pid = crate::engine_detection::detect_engine(false);

    if let Some(pid) = pid {
        manager.status = status(
            "running",
            if manager.child.is_some() {
                "Goldkuste engine process detected"
            } else {
                "Existing engine session detected"
            },
            Some(pid),
            None,
        );
    } else if manager.child.is_some() {
        manager.status = status(
            "launching",
            "Waiting for Goldkuste engine",
            None,
            None,
        );
    } else if manager.status.state == "running" {
        manager.status = status(
            "exited",
            "Engine process no longer detected",
            None,
            None,
        );
    }
}

#[tauri::command]
pub fn get_engine_status() -> Result<EngineStatus, String> {
    let mut manager = MANAGER.lock()
        .map_err(|e| e.to_string())?;

    refresh_lifecycle(&mut manager);

    Ok(manager.status.clone())
}

#[tauri::command]
pub async fn launch_engine() -> Result<EngineStatus, String> {
    {
        let mut manager = MANAGER.lock()
            .map_err(|e| e.to_string())?;

        refresh_lifecycle(&mut manager);

        if manager.child.is_some()
            || manager.status.state == "validating"
            || manager.status.state == "launching"
            || manager.status.state == "running"
        {
            return Err(
                "An engine session is already active".into()
            );
        }

        manager.status = status(
            "validating",
            "Checking engine installation",
            None,
            None,
        );
    }

    let result = tauri::async_runtime::spawn_blocking(|| {
        validate_and_spawn()
    }).await;

    let mut manager = MANAGER.lock()
        .map_err(|e| e.to_string())?;

    match result {
        Ok(Ok(child)) => {
            manager.child = Some(child);

            manager.status = status(
                "launching",
                "Waiting for Goldkuste engine",
                None,
                None,
            );
        }

        Ok(Err(error)) => {
            manager.status = status(
                "failed",
                &error,
                None,
                None,
            );
        }

        Err(error) => {
            manager.status = status(
                "failed",
                &error.to_string(),
                None,
                None,
            );
        }
    }

    Ok(manager.status.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_status_has_no_process() {
        let state = status(
            "idle",
            "Engine is not running",
            None,
            None,
        );

        assert_eq!(state.state, "idle");
        assert!(state.pid.is_none());
        assert!(state.exit_code.is_none());
    }

    #[test]
    fn status_serialization() {
        let state = status(
            "running",
            "Startup process active",
            Some(1234),
            None,
        );

        let json = serde_json::to_value(state).unwrap();

        assert_eq!(json["state"], "running");
        assert_eq!(json["pid"], 1234);
        assert!(json["exitCode"].is_null());
    }
}
