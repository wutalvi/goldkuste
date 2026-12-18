use crate::installed_engine::{
    inspect_directory,
    InstalledEngine,
};

use serde::Serialize;
use semver::Version;
use std::cmp::Ordering;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReuseReport {
    pub state: String,
    pub directory: Option<String>,
    pub version: Option<String>,
    pub edition: Option<String>,
}

fn compare_engines(
    a: &InstalledEngine,
    b: &InstalledEngine,
) -> Ordering {
    let version_a = a.version.as_deref()
        .and_then(|v| Version::parse(v).ok());

    let version_b = b.version.as_deref()
        .and_then(|v| Version::parse(v).ok());

    let zen_a = a.cpu_target.as_deref() == Some("znver5");
    let zen_b = b.cpu_target.as_deref() == Some("znver5");

    version_b.cmp(&version_a)
        .then_with(|| zen_b.cmp(&zen_a))
        .then_with(|| a.directory.cmp(&b.directory))
}

fn select_best(
    mut engines: Vec<InstalledEngine>,
) -> Option<InstalledEngine> {
    engines.retain(|engine| {
        engine.state == "installed"
            && engine.version.as_deref()
                .and_then(|v| Version::parse(v).ok())
                .is_some()
            && matches!(
                engine.cpu_target.as_deref(),
                Some("znver5") | Some("x86-64-v3")
            )
    });

    engines.sort_by(compare_engines);

    engines.into_iter().next()
}

fn registered_engine()
    -> Result<Option<InstalledEngine>, String>
{
    let registry =
        crate::engine_registry::get_engine_registry()?;

    let directories: Vec<String> = registry.installations
        .into_iter()
        .map(|entry| entry.directory)
        .collect();

    if directories.is_empty() {
        return Ok(None);
    }

    let report =
        crate::installation_verification::verify_candidates(
            directories,
        )?;

    if report.cancelled {
        return Err("Engine verification cancelled".into());
    }

    let eligible = report.installations.into_iter()
        .filter(|engine| {
            engine.version.as_deref()
                .is_some_and(|version| {
                    !crate::release_manager::is_withdrawn_version(version)
                })
        })
        .collect();

    Ok(select_best(eligible))
}

fn make_report(
    state: &str,
    engine: InstalledEngine,
) -> ReuseReport {
    ReuseReport {
        state: state.into(),
        directory: Some(engine.directory),
        version: engine.version,
        edition: engine.edition,
    }
}

fn resolve_engine() -> Result<ReuseReport, String> {
    let config =
        crate::configuration::load_launcher_config()?;

    let original = config.engine_directory.clone();

    if !original.trim().is_empty() {
        let current = inspect_directory(original.clone())?;

        if current.state == "installed" {
            return Ok(make_report("configured", current));
        }
    }

    let selected = registered_engine()?;

    if let Some(engine) = selected {
        let mut latest =
            crate::configuration::load_launcher_config()?;

        if latest.engine_directory != original {
            return Err(
                "Engine configuration changed during discovery".into()
            );
        }

        latest.engine_directory = engine.directory.clone();

        crate::configuration::save_launcher_config(latest)?;

        return Ok(make_report("reused", engine));
    }

    Ok(ReuseReport {
        state: "missing".into(),
        directory: None,
        version: None,
        edition: None,
    })
}

#[tauri::command]
pub async fn resolve_existing_engine()
    -> Result<ReuseReport, String>
{
    tauri::async_runtime::spawn_blocking(resolve_engine)
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(
        version: &str,
        target: &str,
        state: &str,
    ) -> InstalledEngine {
        InstalledEngine {
            state: state.into(),
            version: Some(version.into()),
            edition: Some(
                if target == "znver5" {
                    "Zen5 Optimized"
                } else {
                    "Universal"
                }.into()
            ),
            cpu_target: Some(target.into()),
            commit: None,
            directory: format!(
                "C:\\Goldkuste\\{}-{}",
                version,
                target
            ),
            verified_files: 17,
            message: "Test fixture".into(),
        }
    }

    #[test]
    fn selects_latest_version() {
        let selected = select_best(vec![
            engine("2.6.3", "znver5", "installed"),
            engine("2.7.0", "x86-64-v3", "installed"),
        ]).unwrap();

        assert_eq!(selected.version.as_deref(), Some("2.7.0"));
    }

    #[test]
    fn prefers_zen5_for_same_version() {
        let selected = select_best(vec![
            engine("2.6.3", "x86-64-v3", "installed"),
            engine("2.6.3", "znver5", "installed"),
        ]).unwrap();

        assert_eq!(
            selected.cpu_target.as_deref(),
            Some("znver5")
        );
    }

    #[test]
    fn rejects_incompatible_zen5() {
        let selected = select_best(vec![
            engine("2.6.3", "znver5", "incompatible"),
            engine("2.6.3", "x86-64-v3", "installed"),
        ]).unwrap();

        assert_eq!(
            selected.cpu_target.as_deref(),
            Some("x86-64-v3")
        );
    }

    #[test]
    fn rejects_damaged_installations() {
        let result = select_best(vec![
            engine("2.7.0", "znver5", "damaged"),
        ]);

        assert!(result.is_none());
    }

    #[test]
    fn rejects_unknown_versions() {
        let result = select_best(vec![
            engine("invalid", "znver5", "installed"),
        ]);

        assert!(result.is_none());
    }

    #[test]
    fn semantic_version_order() {
        let selected = select_best(vec![
            engine("2.9.0", "znver5", "installed"),
            engine("2.10.0", "znver5", "installed"),
        ]).unwrap();

        assert_eq!(
            selected.version.as_deref(),
            Some("2.10.0")
        );
    }

    #[test]
    fn handles_empty_registry() {
        assert!(select_best(Vec::new()).is_none());
    }

    #[test]
    #[ignore]
    fn live_engine_reuse() {
        let report = resolve_engine().unwrap();

        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap()
        );

        assert!(
            report.state == "configured" ||
            report.state == "reused"
        );

        assert!(report.directory.is_some());
    }
}

fn select_registered(
    directory: String,
) -> Result<InstalledEngine, String> {
    let _guard =
        crate::scan_controller::begin("selection")?;

    if crate::engine_detection::detect_engine(true).is_some() {
        return Err(
            "Close the running engine before switching installations".into()
        );
    }

    let path = std::path::Path::new(&directory);

    if !path.is_absolute() {
        return Err("Absolute installation path required".into());
    }

    let canonical = std::fs::canonicalize(path)
        .map_err(|e| e.to_string())?;

    let selected = canonical.to_str()
        .ok_or("Unsupported installation path")?
        .to_owned();

    let registry =
        crate::engine_registry::get_engine_registry()?;

    let registered = registry.installations.iter().any(|entry| {
        std::fs::canonicalize(&entry.directory)
            .ok()
            .is_some_and(|path| {
                path.to_string_lossy()
                    .to_lowercase() == selected.to_lowercase()
            })
    });

    if !registered {
        return Err("Installation is not registered".into());
    }

    let engine = inspect_directory(selected)?;

    if engine.state != "installed" {
        return Err(engine.message);
    }

    let engine = select_best(vec![engine])
        .ok_or("Unsupported engine version or compiler target")?;

    if crate::engine_detection::detect_engine(true).is_some() {
        return Err("Engine is running".into());
    }

    let mut config =
        crate::configuration::load_launcher_config()?;

    config.engine_directory = engine.directory.clone();

    crate::configuration::save_launcher_config(config)?;

    Ok(engine)
}

#[tauri::command]
pub async fn select_registered_engine(
    directory: String,
) -> Result<InstalledEngine, String> {
    tauri::async_runtime::spawn_blocking(move || {
        select_registered(directory)
    })
    .await
    .map_err(|e| e.to_string())?
}
