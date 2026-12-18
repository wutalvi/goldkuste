use serde::Serialize;
use tauri::{AppHandle, Emitter};
use std::sync::atomic::{AtomicBool, Ordering};

static INSTALLING: AtomicBool = AtomicBool::new(false);

struct InstallationGuard;

impl Drop for InstallationGuard {
    fn drop(&mut self) {
        INSTALLING.store(false, Ordering::SeqCst);
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallationProgress {
    stage: String,
    message: String,
}

fn progress(app: &AppHandle, stage: &str, message: &str) {
    let _ = app.emit(
        "engine-installation-progress",
        InstallationProgress {
            stage: stage.into(),
            message: message.into(),
        },
    );
}

#[tauri::command]
pub fn is_engine_installing() -> bool {
    INSTALLING.load(Ordering::SeqCst)
}

#[tauri::command]
pub async fn install_latest_engine(
    app: AppHandle,
    expected_version: Option<String>,
) -> Result<crate::package_installer::InstallationResult, String> {
    if INSTALLING.compare_exchange(
        false,
        true,
        Ordering::SeqCst,
        Ordering::SeqCst,
    ).is_err() {
        return Err("An installation is already active".into());
    }

    let _guard = InstallationGuard;

    let result = install(&app, expected_version).await;

    if let Err(error) = &result {
        progress(&app, "failed", error);
    }

    result
}

async fn install(
    app: &AppHandle,
    expected_version: Option<String>,
) -> Result<crate::package_installer::InstallationResult, String> {
    if crate::engine_detection::detect_engine(true).is_some()
        || matches!(
            crate::process_manager::get_engine_status()?.state.as_str(),
            "running" | "launching" | "validating"
        )
    {
        return Err("Close the game before installing an engine".into());
    }

    progress(
        app,
        "downloading",
        "Preparing official engine package",
    );

    let original_directory =
        crate::configuration::load_launcher_config()?.engine_directory;

    crate::engine_registry::register_if_present().await?;

    let package =
        crate::download_manager::download_engine_package(
            app.clone(),
            expected_version,
        ).await?;

    progress(
        app,
        "installing",
        "Extracting and validating engine files",
    );

    let installed = tauri::async_runtime::spawn_blocking(move || {
        crate::package_installer::install_verified_package(package)
    })
    .await
    .map_err(|e| e.to_string())??;

    progress(
        app,
        "configuring",
        "Registering engine installation",
    );

    if crate::engine_detection::detect_engine(true).is_some()
        || matches!(
            crate::process_manager::get_engine_status()?.state.as_str(),
            "running" | "launching" | "validating"
        )
    {
        return Err(
            "Engine installed but activation requires closing the game".into()
        );
    }

    let mut config =
        crate::configuration::load_launcher_config()?;

    if config.engine_directory != original_directory {
        return Err(
            "Engine installed but selection changed during download".into()
        );
    }

    config.engine_directory =
        installed.engine_directory.clone();

    crate::configuration::save_launcher_config(config)?;

    progress(
        app,
        "completed",
        "Engine installation completed successfully",
    );

    Ok(installed)
}
