use serde::Serialize;
use sha2::{Digest, Sha256};
use futures_util::StreamExt;
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::AsyncWriteExt;
use tauri::{AppHandle, Emitter};

use crate::release_manager::discover_release;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);

struct DownloadGuard;

impl Drop for DownloadGuard {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::SeqCst);
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadProgress {
    stage: String,
    downloaded: u64,
    total: u64,
    percent: f64,
    bytes_per_second: f64,
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    downloaded: u64,
    total: u64,
    speed: f64,
) {
    let _ = app.emit(
        "engine-download-progress",
        DownloadProgress {
            stage: stage.into(),
            downloaded,
            total,
            percent: if total > 0 {
                downloaded as f64 / total as f64 * 100.0
            } else {
                0.0
            },
            bytes_per_second: speed,
        },
    );
}

fn secure_asset_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}

fn allowed_storage_redirect(
    url: &reqwest::Url,
    tag: &str,
    filename: &str,
) -> bool {
    if !secure_asset_url(url)
        || url.host_str() != Some("lucia.st")
    {
        return false;
    }

    let Some(segments) = url.path_segments() else {
        return false;
    };

    let segments: Vec<&str> = segments.collect();

    segments.len() == 6
        && segments[0] == "git"
        && segments[1] == "Wutal"
        && segments[2] == "goldkuste"
        && segments[3] == tag
        && !segments[4].is_empty()
        && segments[4].bytes().all(|b| b.is_ascii_digit())
        && segments[5] == filename
}

async fn fetch_release_asset(
    client: &reqwest::Client,
    address: &str,
    tag: &str,
    filename: &str,
    label: &str,
) -> Result<reqwest::Response, String> {
    let origin = reqwest::Url::parse(address)
        .map_err(|e| e.to_string())?;

    let expected_path = format!(
        "/Wutal/goldkuste/releases/download/{tag}/{filename}"
    );

    if !secure_asset_url(&origin)
        || origin.host_str() != Some("git.gtahub.st")
        || origin.path() != expected_path
        || origin.query().is_some()
    {
        return Err(format!("{label}: invalid release asset URL"));
    }

    let response = client
        .get(origin.clone())
        .send()
        .await
        .map_err(|e| {
            format!("{label} request failed: {}", e.without_url())
        })?;

    if response.status().is_success() {
        return Ok(response);
    }

    let status = response.status();

    if !matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
        return Err(format!("{label} request failed: HTTP {status}"));
    }

    let location = response.headers()
        .get(reqwest::header::LOCATION)
        .ok_or_else(|| format!("{label}: missing redirect location"))?
        .to_str()
        .map_err(|_| format!("{label}: invalid redirect location"))?;

    let destination = origin.join(location)
        .map_err(|_| format!("{label}: invalid storage URL"))?;

    if !allowed_storage_redirect(
        &destination,
        tag,
        filename,
    ) {
        return Err(format!(
            "{label}: unapproved storage redirect"
        ));
    }

    drop(response);

    if CANCELLED.load(Ordering::SeqCst) {
        return Err("Download cancelled".into());
    }

    let response = client
        .get(destination)
        .send()
        .await
        .map_err(|e| {
            format!("{label} storage request failed: {}", e.without_url())
        })?;

    if !response.status().is_success() {
        return Err(format!(
            "{label} storage request failed: HTTP {}",
            response.status()
        ));
    }

    Ok(response)
}

fn parse_checksum(
    text: &str,
    filename: &str,
) -> Result<String, String> {
    let text = text.trim_start_matches('\u{feff}').trim();

    let mut fields = text.split_whitespace();

    let hash = fields.next()
        .ok_or("Missing SHA-256 checksum")?;

    if hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("Invalid SHA-256 checksum".into());
    }

    if let Some(name) = fields.next() {
        if name.trim_start_matches('*') != filename {
            return Err("Checksum filename mismatch".into());
        }
    }

    if fields.next().is_some() {
        return Err("Unexpected checksum format".into());
    }

    Ok(hash.to_ascii_lowercase())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    pub version: String,
    pub edition: String,
    pub filename: String,
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[tauri::command]
pub fn cancel_engine_download() {
    CANCELLED.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn download_engine_package(
    app: AppHandle,
    expected_version: Option<String>,
) -> Result<DownloadResult, String> {
    if ACTIVE.compare_exchange(
        false,
        true,
        Ordering::SeqCst,
        Ordering::SeqCst,
    ).is_err() {
        return Err("A download is already active".into());
    }

    let _guard = DownloadGuard;

    CANCELLED.store(false, Ordering::SeqCst);

    emit_progress(&app, "discovering", 0, 0, 0.0);

    let package = discover_release().await?;

    if let Some(expected) = expected_version.as_deref() {
        if package.version != expected {
            return Err(
                "Available release changed. Refresh updates and retry.".into()
            );
        }
    }

    let client = reqwest::Client::builder()
        .user_agent("Goldkuste-Launcher/1.0.0-alpha.1")
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(|e| e.to_string())?;

    emit_progress(
        &app,
        "checksum",
        0,
        package.size,
        0.0,
    );

    let checksum_filename = format!("{}.sha256", package.filename);

    let checksum_response = fetch_release_asset(
        &client,
        &package.checksum_url,
        &package.tag,
        &checksum_filename,
        "Checksum",
    ).await?;

    let mut checksum_stream = checksum_response.bytes_stream();
    let mut checksum_bytes = Vec::new();

    while let Some(chunk) = checksum_stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;

        if checksum_bytes.len() + chunk.len() > 4096 {
            return Err("Checksum response too large".into());
        }

        checksum_bytes.extend_from_slice(&chunk);
    }

    let checksum_text = std::str::from_utf8(&checksum_bytes)
        .map_err(|e| e.to_string())?;

    let expected = parse_checksum(
        checksum_text,
        &package.filename,
    )?;

    if CANCELLED.load(Ordering::SeqCst) {
        return Err("Download cancelled".into());
    }

    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA unavailable")?;

    let directory = std::path::PathBuf::from(local)
        .join("Goldkuste")
        .join("downloads");

    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(|e| e.to_string())?;

    let cached = directory.join(&package.filename);

    if cached.is_file() {
        let candidate = cached.clone();

        let valid = tauri::async_runtime::spawn_blocking(move || {
            crate::integrity::sha256_file(&candidate)
        })
        .await
        .map_err(|e| e.to_string())?
        .map(|hash| hash == expected)
        .unwrap_or(false);

        if CANCELLED.load(Ordering::SeqCst) {
            return Err("Download cancelled".into());
        }

        if valid {
            emit_progress(
                &app,
                "cached",
                package.size,
                package.size,
                0.0,
            );

            return Ok(DownloadResult {
                version: package.version,
                edition: package.edition,
                filename: package.filename,
                path: cached.to_string_lossy().into_owned(),
                sha256: expected,
                size: package.size,
            });
        }

        return Err(
            "Cached package failed verification. Remove the invalid ZIP and retry."
                .into()
        );
    }

    let temporary = tempfile::Builder::new()
        .prefix("goldkuste-")
        .suffix(".part")
        .tempfile_in(&directory)
        .map_err(|e| e.to_string())?;

    let (file, temporary_path) = temporary.into_parts();

    let mut file = tokio::fs::File::from_std(file);

    let response = fetch_release_asset(
        &client,
        &package.download_url,
        &package.tag,
        &package.filename,
        "Package",
    ).await?;

    if let Some(length) = response.content_length() {
        if length != package.size {
            return Err("Unexpected package size".into());
        }
    }

    let mut stream = response.bytes_stream();
    let mut downloaded = 0u64;
    let mut hasher = Sha256::new();

    let started = Instant::now();
    let mut last_update = Instant::now();

    while let Some(chunk) = stream.next().await {
        if CANCELLED.load(Ordering::SeqCst) {
            return Err("Download cancelled".into());
        }

        let chunk = chunk.map_err(|e| e.to_string())?;

        downloaded = downloaded
            .checked_add(chunk.len() as u64)
            .ok_or("Download size overflow")?;

        if downloaded > package.size {
            return Err("Package exceeds expected size".into());
        }

        file.write_all(&chunk)
            .await
            .map_err(|e| e.to_string())?;

        hasher.update(&chunk);

        if last_update.elapsed() >= Duration::from_millis(150) {
            let speed = downloaded as f64
                / started.elapsed().as_secs_f64().max(0.001);

            emit_progress(
                &app,
                "downloading",
                downloaded,
                package.size,
                speed,
            );

            last_update = Instant::now();
        }
    }

    if CANCELLED.load(Ordering::SeqCst) {
        return Err("Download cancelled".into());
    }

    if downloaded != package.size {
        return Err("Incomplete package download".into());
    }

    file.flush().await.map_err(|e| e.to_string())?;
    file.sync_all().await.map_err(|e| e.to_string())?;

    drop(file);

    emit_progress(
        &app,
        "verifying",
        downloaded,
        package.size,
        0.0,
    );

    let actual = format!("{:x}", hasher.finalize());

    if actual != expected {
        return Err("Package SHA-256 mismatch".into());
    }

    let destination = directory.join(&package.filename);

    temporary_path.persist_noclobber(&destination)
        .map_err(|e| e.to_string())?;

    emit_progress(
        &app,
        "verified",
        downloaded,
        package.size,
        0.0,
    );

    Ok(DownloadResult {
        version: package.version,
        edition: package.edition,
        filename: package.filename,
        path: destination.to_string_lossy().into_owned(),
        sha256: actual,
        size: downloaded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_checksum() {
        let hash = "a".repeat(64);

        let text = format!("{hash}  engine.zip");

        assert_eq!(
            parse_checksum(&text, "engine.zip").unwrap(),
            hash
        );
    }

    #[test]
    fn invalid_checksum_rejected() {
        assert!(
            parse_checksum("invalid", "engine.zip").is_err()
        );
    }

    #[test]
    fn incorrect_filename_rejected() {
        let text = format!("{}  other.zip", "a".repeat(64));

        assert!(
            parse_checksum(&text, "engine.zip").is_err()
        );
    }

    #[test]
    fn binary_checksum_format() {
        let hash = "b".repeat(64);

        let text = format!("{hash} *engine.zip");

        assert_eq!(
            parse_checksum(&text, "engine.zip").unwrap(),
            hash
        );
    }
}



#[cfg(test)]
mod routing_tests {
    use super::*;

    const TAG: &str = "v2.6.3";

    const FILE: &str =
        "Goldkuste-2.6.3-Stable-Windows-Zen5.zip.sha256";

    #[test]
    fn approves_expected_storage_route() {
        let address = format!(
            "https://lucia.st/git/Wutal/goldkuste/{TAG}/16537/{FILE}"
        );

        let url = reqwest::Url::parse(&address).unwrap();

        assert!(allowed_storage_redirect(&url, TAG, FILE));
    }

    #[test]
    fn rejects_external_redirect() {
        let address = format!(
            "https://example.com/git/Wutal/goldkuste/{TAG}/16537/{FILE}"
        );

        let url = reqwest::Url::parse(&address).unwrap();

        assert!(!allowed_storage_redirect(&url, TAG, FILE));
    }

    #[test]
    fn rejects_insecure_transport() {
        let address = format!(
            "http://lucia.st/git/Wutal/goldkuste/{TAG}/16537/{FILE}"
        );

        let url = reqwest::Url::parse(&address).unwrap();

        assert!(!allowed_storage_redirect(&url, TAG, FILE));
    }

    #[test]
    fn rejects_wrong_repository() {
        let address = format!(
            "https://lucia.st/git/Other/project/{TAG}/16537/{FILE}"
        );

        let url = reqwest::Url::parse(&address).unwrap();

        assert!(!allowed_storage_redirect(&url, TAG, FILE));
    }

    #[test]
    fn rejects_wrong_asset() {
        let url = reqwest::Url::parse(
            "https://lucia.st/git/Wutal/goldkuste/v2.6.3/16537/other.zip"
        ).unwrap();

        assert!(!allowed_storage_redirect(&url, TAG, FILE));
    }

    #[test]
    fn rejects_wrong_release_version() {
        let address = format!(
            "https://lucia.st/git/Wutal/goldkuste/v2.6.2/16537/{FILE}"
        );

        let url = reqwest::Url::parse(&address).unwrap();

        assert!(!allowed_storage_redirect(&url, TAG, FILE));
    }
}
