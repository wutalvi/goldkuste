use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

static REGISTRY_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineEntry {
    pub version: String,
    pub edition: String,
    pub cpu_target: String,
    pub directory: String,
    pub commit: Option<String>,
    pub managed: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EngineRegistry {
    pub installations: Vec<EngineEntry>,
}

fn registry_path() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    Ok(PathBuf::from(local)
        .join("Goldkuste")
        .join("launcher")
        .join("engines.json"))
}

fn read_registry() -> Result<EngineRegistry, String> {
    match std::fs::read_to_string(registry_path()?) {
        Ok(text) => serde_json::from_str(
            text.trim_start_matches('\u{feff}')
        ).map_err(|e| e.to_string()),

        Err(e) if e.kind() == std::io::ErrorKind::NotFound =>
            Ok(EngineRegistry::default()),

        Err(e) => Err(e.to_string()),
    }
}

fn write_registry(
    registry: &EngineRegistry
) -> Result<(), String> {
    let path = registry_path()?;
    let parent = path.parent()
        .ok_or("Invalid registry path")?;

    std::fs::create_dir_all(parent)
        .map_err(|e| e.to_string())?;

    let text = serde_json::to_string_pretty(registry)
        .map_err(|e| e.to_string())?;

    let temporary = parent.join("engines.json.tmp");

    std::fs::write(&temporary, text)
        .map_err(|e| e.to_string())?;

    std::fs::rename(&temporary, &path)
        .map_err(|e| e.to_string())
}

fn upsert(
    registry: &mut EngineRegistry,
    entry: EngineEntry,
) {
    registry.installations.retain(|existing| {
        !existing.directory.eq_ignore_ascii_case(
            &entry.directory
        )
    });

    registry.installations.push(entry);

    registry.installations.sort_by(|a, b| {
        semver::Version::parse(&b.version).ok()
            .cmp(&semver::Version::parse(&a.version).ok())
    });
}

pub(crate) fn register(
    entry: EngineEntry
) -> Result<(), String> {
    let _guard = REGISTRY_LOCK.lock()
        .map_err(|e| e.to_string())?;

    let mut registry = read_registry()?;

    upsert(&mut registry, entry);

    write_registry(&registry)
}

#[tauri::command]
pub fn get_engine_registry()
    -> Result<EngineRegistry, String>
{
    let _guard = REGISTRY_LOCK.lock()
        .map_err(|e| e.to_string())?;

    read_registry()
}

#[tauri::command]
pub async fn register_current_engine()
    -> Result<EngineRegistry, String>
{
    let installed =
        crate::installed_engine::get_installed_engine().await?;

    if installed.state != "installed" {
        return Err(installed.message);
    }

    let directory = std::fs::canonicalize(
        &installed.directory
    ).map_err(|e| e.to_string())?;

    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    let managed_root = PathBuf::from(local)
        .join("Goldkuste")
        .join("engines");

    let managed = std::fs::canonicalize(managed_root)
        .map(|root| directory.starts_with(root))
        .unwrap_or(false);

    register(EngineEntry {
        version: installed.version
            .ok_or("Unknown engine version")?,
        edition: installed.edition
            .ok_or("Unknown engine edition")?,
        cpu_target: installed.cpu_target
            .ok_or("Unknown compiler target")?,
        directory: directory.to_string_lossy().into_owned(),
        commit: installed.commit,
        managed,
    })?;

    get_engine_registry()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(version: &str, directory: &str) -> EngineEntry {
        EngineEntry {
            version: version.into(),
            edition: "Universal".into(),
            cpu_target: "x86-64-v3".into(),
            directory: directory.into(),
            commit: None,
            managed: false,
        }
    }

    #[test]
    fn registry_does_not_duplicate_paths() {
        let mut registry = EngineRegistry::default();

        upsert(&mut registry, entry("2.6.3", "C:\\Engine"));
        upsert(&mut registry, entry("2.7.0", "c:\\engine"));

        assert_eq!(registry.installations.len(), 1);
        assert_eq!(registry.installations[0].version, "2.7.0");
    }

    #[test]
    fn registry_preserves_previous_versions() {
        let mut registry = EngineRegistry::default();

        upsert(&mut registry, entry("2.6.3", "C:\\Engine1"));
        upsert(&mut registry, entry("2.7.0", "C:\\Engine2"));

        assert_eq!(registry.installations.len(), 2);
        assert_eq!(registry.installations[0].version, "2.7.0");
    }

    #[test]
    fn registry_uses_semantic_version_order() {
        let mut registry = EngineRegistry::default();

        upsert(&mut registry, entry("2.9.0", "C:\\Engine1"));
        upsert(&mut registry, entry("2.10.0", "C:\\Engine2"));

        assert_eq!(registry.installations[0].version, "2.10.0");
    }
}

pub(crate) async fn register_if_present()
    -> Result<(), String>
{
    let installed =
        crate::installed_engine::get_installed_engine().await?;

    match installed.state.as_str() {
        "missing" => Ok(()),

        "installed" => {
            register_current_engine().await?;
            Ok(())
        }

        _ => Err(format!(
            "Unable to preserve current engine: {}",
            installed.message
        )),
    }
}

pub(crate) fn register_batch(
    entries: Vec<EngineEntry>,
) -> Result<(usize, usize, usize), String> {
    let _guard = REGISTRY_LOCK.lock()
        .map_err(|e| e.to_string())?;

    let mut registry = read_registry()?;

    let mut added = 0usize;
    let mut updated = 0usize;
    let mut unchanged = 0usize;

    for mut entry in entries {
        let existing = registry.installations.iter()
            .find(|current| {
                current.directory.eq_ignore_ascii_case(
                    &entry.directory
                )
            });

        if let Some(current) = existing {
            if current.version == entry.version
                && current.edition == entry.edition
                && current.cpu_target == entry.cpu_target
                && current.commit == entry.commit
                && current.managed == entry.managed
            {
                unchanged += 1;
                continue;
            }

            entry.directory = current.directory.clone();

            updated += 1;
        } else {
            added += 1;
        }

        upsert(&mut registry, entry);
    }

    if added > 0 || updated > 0 {
        write_registry(&registry)?;
    }

    Ok((added, updated, unchanged))
}
