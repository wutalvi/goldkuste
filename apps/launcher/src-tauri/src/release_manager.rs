use serde::{Deserialize, Serialize};
use semver::Version;
use std::time::Duration;

use crate::compatibility::check_target_compatibility;

const RELEASE_API: &str =
    "https://git.gtahub.st/api/v1/repos/Wutal/goldkuste/releases";

const DOWNLOAD_BASE: &str =
    "https://git.gtahub.st/Wutal/goldkuste/releases/download/";

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleasePackage {
    pub version: String,
    pub tag: String,
    pub release_name: String,
    pub edition: String,
    pub cpu_target: String,
    pub filename: String,
    pub size: u64,
    pub download_url: String,
    pub checksum_url: String,
}

const WITHDRAWN_VERSIONS: &[&str] = &[];

pub(crate) fn is_withdrawn_version(version: &str) -> bool {
    WITHDRAWN_VERSIONS.contains(&version)
}

#[tauri::command]
pub fn get_withdrawn_versions() -> Vec<String> {
    WITHDRAWN_VERSIONS.iter()
        .map(|version| (*version).to_owned())
        .collect()
}

fn recommended_targets() -> Vec<(&'static str, &'static str)> {
    let mut targets = Vec::new();

    for (edition, target) in [
        ("Zen5", "znver5"),
        ("Universal", "x86-64-v3"),
    ] {
        if check_target_compatibility(target)
            .map(|report| report.compatible)
            .unwrap_or(false)
        {
            targets.push((edition, target));
        }
    }

    targets
}

fn valid_asset_url(
    url: &str,
    tag: &str,
    filename: &str,
) -> bool {
    url == format!("{DOWNLOAD_BASE}{tag}/{filename}")
}

fn select_package(
    release: &Release,
    targets: &[(&str, &str)],
) -> Result<ReleasePackage, String> {
    if release.draft || release.prerelease {
        return Err("Release is not stable".into());
    }

    let version = Version::parse(
        release.tag_name.trim_start_matches('v')
    ).map_err(|e| e.to_string())?;

    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err("Unsupported release version".into());
    }

    if is_withdrawn_version(&version.to_string()) {
        return Err("Release has been withdrawn".into());
    }

    for &(edition, target) in targets {
        let filename = format!(
            "Goldkuste-{version}-Stable-Windows-{edition}.zip"
        );

        let checksum_name = format!("{filename}.sha256");

        let package = release.assets.iter().find(|asset| {
            asset.name == filename
                && asset.size > 0
                && asset.size <= 2 * 1024 * 1024 * 1024
                && valid_asset_url(
                    &asset.browser_download_url,
                    &release.tag_name,
                    &filename,
                )
        });

        let checksum = release.assets.iter().find(|asset| {
            asset.name == checksum_name
                && asset.size > 0
                && asset.size <= 4096
                && valid_asset_url(
                    &asset.browser_download_url,
                    &release.tag_name,
                    &checksum_name,
                )
        });

        if let (Some(package), Some(checksum)) = (package, checksum) {
            return Ok(ReleasePackage {
                version: version.to_string(),
                tag: release.tag_name.clone(),
                release_name: release.name.clone(),
                edition: edition.into(),
                cpu_target: target.into(),
                filename,
                size: package.size,
                download_url: package.browser_download_url.clone(),
                checksum_url: checksum.browser_download_url.clone(),
            });
        }
    }

    Err("No compatible verified-package candidate found".into())
}

fn latest_compatible_release(
    releases: &[Release],
    targets: &[(&str, &str)],
) -> Option<ReleasePackage> {
    releases.iter()
        .filter_map(|release| select_package(release, targets).ok())
        .filter_map(|package| {
            Version::parse(&package.version)
                .ok()
                .map(|version| (version, package))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, package)| package)
}

pub async fn discover_release() -> Result<ReleasePackage, String> {
    let targets = recommended_targets();

    if targets.is_empty() {
        return Err("CPU does not meet the supported build requirements".into());
    }

    let client = reqwest::Client::builder()
        .user_agent("Goldkuste-Launcher/1.0.0-alpha.1")
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let mut releases = Vec::new();

    for page in 1..=20 {
        let batch = client
            .get(RELEASE_API)
            .query(&[("page", page), ("limit", 50)])
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json::<Vec<Release>>()
            .await
            .map_err(|e| e.to_string())?;

        if batch.is_empty() {
            return latest_compatible_release(&releases, &targets)
                .ok_or("No compatible stable release available".into());
        }

        releases.extend(batch);
    }

    Err("Release catalog exceeds the supported pagination limit".into())
}

#[tauri::command]
pub async fn get_latest_engine_release()
    -> Result<ReleasePackage, String>
{
    discover_release().await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Release {
        let mut assets = Vec::new();

        for edition in ["Zen5", "Universal"] {
            let name = format!(
                "Goldkuste-2.6.2-Stable-Windows-{edition}.zip"
            );

            assets.push(ReleaseAsset {
                name: name.clone(),
                size: 172_000_000,
                browser_download_url:
                    format!("{DOWNLOAD_BASE}v2.6.2/{name}"),
            });

            let checksum = format!("{name}.sha256");

            assets.push(ReleaseAsset {
                name: checksum.clone(),
                size: 111,
                browser_download_url:
                    format!("{DOWNLOAD_BASE}v2.6.2/{checksum}"),
            });
        }

        Release {
            tag_name: "v2.6.2".into(),
            name: "Goldkuste 2.6.2 Stable".into(),
            draft: false,
            prerelease: false,
            assets,
        }
    }

    #[test]
    fn zen5_is_preferred() {
        let release = fixture();

        let package = select_package(
            &release,
            &[("Zen5", "znver5"), ("Universal", "x86-64-v3")],
        ).unwrap();

        assert_eq!(package.edition, "Zen5");
    }

    #[test]
    fn universal_is_supported() {
        let release = fixture();

        let package = select_package(
            &release,
            &[("Universal", "x86-64-v3")],
        ).unwrap();

        assert_eq!(package.cpu_target, "x86-64-v3");
    }

    #[test]
    fn missing_checksum_is_rejected() {
        let mut release = fixture();

        release.assets.retain(|asset| {
            !asset.name.ends_with(".sha256")
        });

        assert!(select_package(
            &release,
            &[("Zen5", "znver5")],
        ).is_err());
    }

    #[test]
    fn prerelease_is_rejected() {
        let mut release = fixture();
        release.prerelease = true;

        assert!(select_package(
            &release,
            &[("Universal", "x86-64-v3")],
        ).is_err());
    }

    #[test]
    fn external_download_url_is_rejected() {
        let mut release = fixture();

        for asset in &mut release.assets {
            asset.browser_download_url =
                "https://example.com/package.zip".into();
        }

        assert!(select_package(
            &release,
            &[("Universal", "x86-64-v3")],
        ).is_err());
    }

    #[test]
    fn incompatible_cpu_has_no_package() {
        assert!(select_package(&fixture(), &[]).is_err());
    }

    #[test]
    fn local_cpu_recommendation() {
        println!("Compatible targets: {:?}", recommended_targets());
    }
}


#[cfg(test)]
mod channel_tests {
    use super::*;

    #[test]
    fn republished_release_requires_compatible_package() {
        let release = Release {
            tag_name: "v2.6.3".into(),
            name: "Goldkuste 2.6.3 Stable".into(),
            draft: false,
            prerelease: false,
            assets: Vec::new(),
        };

        assert!(!is_withdrawn_version("2.6.3"));

        assert_eq!(
            select_package(
                &release,
                &[("Zen5", "znver5")]
            ).unwrap_err(),
            "No compatible verified-package candidate found"
        );
    }

    #[test]
    fn approved_version_is_not_withdrawn() {
        assert!(!is_withdrawn_version("2.6.2"));
    }

    #[test]
    fn empty_catalog_has_no_recommendation() {
        assert!(
            latest_compatible_release(
                &[],
                &[("Universal", "x86-64-v3")]
            ).is_none()
        );
    }

    #[test]
    fn policy_does_not_block_republished_release() {
        assert!(
            !get_withdrawn_versions()
                .contains(&"2.6.3".to_owned())
        );
    }
}
