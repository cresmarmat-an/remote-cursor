use serde::Deserialize;

use crate::version::Version;

/// Every installer and checksum file must come from this repository's release downloads.
pub const DOWNLOAD_PREFIX: &str =
    "https://github.com/cresmarmat-an/remote-cursor/releases/download/";
/// Release pages shown to the user must belong to this repository.
pub const RELEASE_PAGE_PREFIX: &str = "https://github.com/cresmarmat-an/remote-cursor/releases/";
/// The file the release workflow writes with a SHA-256 line per asset.
pub const CHECKSUMS_NAME: &str = "SHA256SUMS";

const MAX_ASSET_NAME_LEN: usize = 120;

/// The part of GitHub's "latest release" answer that the updater reads.
#[derive(Debug, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<AssetInfo>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct AssetInfo {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Android,
}

impl Platform {
    /*
        Asset name endings the release workflow produces, best first. A signed Android build
        ends in "_android.apk"; one signed with a throwaway debug key ends in "_android-debug.apk".
    */
    fn asset_suffixes(self) -> &'static [&'static str] {
        match self {
            Platform::Windows => &["_x64-setup.exe"],
            Platform::Android => &["_android.apk", "_android-debug.apk"],
        }
    }
}

/// A newer release with the installer for this platform and the checksum file to verify it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    pub release_page: String,
    pub installer: AssetInfo,
    pub checksums: AssetInfo,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReleaseError {
    #[error("the latest release has an unreadable version tag")]
    BadTag,
    #[error("the latest release has no installer for this device")]
    NoInstaller,
    #[error("the latest release has no checksum file, so its installer can't be checked")]
    NoChecksums,
    #[error("the latest release points somewhere other than this app's GitHub page")]
    UntrustedUrl,
}

/// Returns the update this release offers, or `None` when it isn't newer than `current`.
pub fn pick_update(
    release: &ReleaseInfo,
    current: Version,
    platform: Platform,
) -> Result<Option<Update>, ReleaseError> {
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let version: Version = release.tag_name.parse().map_err(|_| ReleaseError::BadTag)?;
    if version <= current {
        return Ok(None);
    }
    // The page is opened in a browser, so it must also be a plain address with nothing to escape.
    if !release.html_url.starts_with(RELEASE_PAGE_PREFIX) || !is_plain_url(&release.html_url) {
        return Err(ReleaseError::UntrustedUrl);
    }
    let installer = platform
        .asset_suffixes()
        .iter()
        .find_map(|suffix| {
            release
                .assets
                .iter()
                .find(|asset| asset.name.ends_with(suffix))
        })
        .ok_or(ReleaseError::NoInstaller)?;
    let checksums = release
        .assets
        .iter()
        .find(|asset| asset.name == CHECKSUMS_NAME)
        .ok_or(ReleaseError::NoChecksums)?;
    for asset in [installer, checksums] {
        check_asset(asset, &release.tag_name)?;
    }
    Ok(Some(Update {
        version,
        release_page: release.html_url.clone(),
        installer: installer.clone(),
        checksums: checksums.clone(),
    }))
}

/*
    The asset name becomes a file name on the device, and its URL is downloaded, so both are
    held to what this repository's release for that tag can produce.
*/
fn check_asset(asset: &AssetInfo, tag: &str) -> Result<(), ReleaseError> {
    let expected_url = format!("{DOWNLOAD_PREFIX}{tag}/{}", asset.name);
    if !is_safe_file_name(&asset.name) || asset.browser_download_url != expected_url {
        return Err(ReleaseError::UntrustedUrl);
    }
    Ok(())
}

fn is_plain_url(url: &str) -> bool {
    url.len() <= 200
        && url
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/' | b':'))
}

pub fn is_safe_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_ASSET_NAME_LEN
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(tag: &str, name: &str) -> AssetInfo {
        AssetInfo {
            name: name.to_owned(),
            browser_download_url: format!("{DOWNLOAD_PREFIX}{tag}/{name}"),
            size: 1000,
        }
    }

    fn release(tag: &str, names: &[&str]) -> ReleaseInfo {
        ReleaseInfo {
            tag_name: tag.to_owned(),
            html_url: format!("{RELEASE_PAGE_PREFIX}tag/{tag}"),
            draft: false,
            prerelease: false,
            assets: names.iter().map(|name| asset(tag, name)).collect(),
        }
    }

    fn current() -> Version {
        "0.1.0".parse().unwrap()
    }

    const ALL: &[&str] = &[
        "Remote-Cursor_v0.1.1_x64-setup.exe",
        "Remote-Cursor_v0.1.1_android-debug.apk",
        "Remote-Cursor_v0.1.1_android.apk",
        "SHA256SUMS",
    ];

    #[test]
    fn picks_the_installer_for_each_platform() {
        let latest = release("v0.1.1", ALL);
        let windows = pick_update(&latest, current(), Platform::Windows)
            .unwrap()
            .unwrap();
        assert_eq!(windows.installer.name, "Remote-Cursor_v0.1.1_x64-setup.exe");
        assert_eq!(windows.checksums.name, "SHA256SUMS");
        assert_eq!(windows.version.to_string(), "0.1.1");
        let android = pick_update(&latest, current(), Platform::Android)
            .unwrap()
            .unwrap();
        assert_eq!(android.installer.name, "Remote-Cursor_v0.1.1_android.apk");
    }

    #[test]
    fn falls_back_to_the_debug_signed_apk() {
        let latest = release(
            "v0.1.1",
            &["Remote-Cursor_v0.1.1_android-debug.apk", "SHA256SUMS"],
        );
        let android = pick_update(&latest, current(), Platform::Android)
            .unwrap()
            .unwrap();
        assert_eq!(
            android.installer.name,
            "Remote-Cursor_v0.1.1_android-debug.apk"
        );
    }

    #[test]
    fn ignores_same_older_draft_and_prerelease() {
        assert_eq!(
            pick_update(&release("v0.1.0", ALL), current(), Platform::Windows),
            Ok(None)
        );
        assert_eq!(
            pick_update(&release("v0.0.9", ALL), current(), Platform::Windows),
            Ok(None)
        );
        let mut draft = release("v0.2.0", ALL);
        draft.draft = true;
        assert_eq!(pick_update(&draft, current(), Platform::Windows), Ok(None));
        let mut pre = release("v0.2.0", ALL);
        pre.prerelease = true;
        assert_eq!(pick_update(&pre, current(), Platform::Windows), Ok(None));
    }

    #[test]
    fn reports_missing_files_and_bad_tags() {
        assert_eq!(
            pick_update(&release("nightly", ALL), current(), Platform::Windows),
            Err(ReleaseError::BadTag)
        );
        assert_eq!(
            pick_update(
                &release("v0.1.1", &["SHA256SUMS"]),
                current(),
                Platform::Android
            ),
            Err(ReleaseError::NoInstaller)
        );
        assert_eq!(
            pick_update(
                &release("v0.1.1", &["Remote-Cursor_v0.1.1_x64-setup.exe"]),
                current(),
                Platform::Windows
            ),
            Err(ReleaseError::NoChecksums)
        );
    }

    #[test]
    fn refuses_urls_outside_this_release() {
        let mut other_host = release("v0.1.1", ALL);
        other_host.assets[0].browser_download_url =
            "https://example.com/Remote-Cursor_v0.1.1_x64-setup.exe".to_owned();
        assert_eq!(
            pick_update(&other_host, current(), Platform::Windows),
            Err(ReleaseError::UntrustedUrl)
        );

        let mut other_tag = release("v0.1.1", ALL);
        other_tag.assets[3].browser_download_url = format!("{DOWNLOAD_PREFIX}v0.0.1/SHA256SUMS");
        assert_eq!(
            pick_update(&other_tag, current(), Platform::Windows),
            Err(ReleaseError::UntrustedUrl)
        );

        let mut other_page = release("v0.1.1", ALL);
        other_page.html_url = "https://example.com/releases/v0.1.1".to_owned();
        assert_eq!(
            pick_update(&other_page, current(), Platform::Windows),
            Err(ReleaseError::UntrustedUrl)
        );

        let mut odd_page = release("v0.1.1", ALL);
        odd_page.html_url = format!("{RELEASE_PAGE_PREFIX}tag/v0.1.1\" && calc");
        assert_eq!(
            pick_update(&odd_page, current(), Platform::Windows),
            Err(ReleaseError::UntrustedUrl)
        );

        let traversal = release("v0.1.1", &["..%2F_x64-setup.exe", "SHA256SUMS"]);
        assert_eq!(
            pick_update(&traversal, current(), Platform::Windows),
            Err(ReleaseError::UntrustedUrl)
        );
    }

    #[test]
    fn reads_github_json() {
        let json = r#"{
            "tag_name": "v0.1.1",
            "html_url": "https://github.com/cresmarmat-an/remote-cursor/releases/tag/v0.1.1",
            "draft": false,
            "prerelease": false,
            "body": "notes",
            "assets": [{
                "name": "SHA256SUMS",
                "browser_download_url": "https://github.com/cresmarmat-an/remote-cursor/releases/download/v0.1.1/SHA256SUMS",
                "size": 300,
                "content_type": "text/plain"
            }]
        }"#;
        let parsed: ReleaseInfo = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.tag_name, "v0.1.1");
        assert_eq!(parsed.assets.len(), 1);
        assert_eq!(parsed.assets[0].size, 300);
    }

    #[test]
    fn safe_file_names() {
        assert!(is_safe_file_name("Remote-Cursor_v0.1.1_x64-setup.exe"));
        for name in [
            "",
            ".hidden",
            "a/b",
            "a\\b",
            "a b",
            "ä.apk",
            &"a".repeat(121),
        ] {
            assert!(!is_safe_file_name(name), "{name:?}");
        }
    }
}
