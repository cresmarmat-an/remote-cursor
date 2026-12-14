use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::http::StatusCode;
use ureq::tls::{TlsConfig, TlsProvider};
use ureq::Agent;

use crate::checksums::{self, DIGEST_LEN};
use crate::release::{self, Platform, ReleaseError, ReleaseInfo, Update};
use crate::version::Version;

pub const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/cresmarmat-an/remote-cursor/releases/latest";
/// Installers larger than this are refused before and during the download.
pub const MAX_INSTALLER_BYTES: u64 = 300 * 1024 * 1024;

const MAX_RELEASE_JSON_BYTES: u64 = 1024 * 1024;
const MAX_CHECKSUMS_BYTES: u64 = 64 * 1024;
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20 * 60);
const MAX_REDIRECTS: u32 = 5;
const PARTIAL_SUFFIX: &str = ".part";

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("couldn't reach GitHub: {0}")]
    Network(String),
    #[error("GitHub is limiting update checks right now. Try again in an hour.")]
    RateLimited,
    #[error("GitHub answered with status {0}")]
    Status(u16),
    #[error("GitHub sent a release description that can't be read")]
    BadResponse,
    #[error("this app's own version \"{0}\" can't be read")]
    BadCurrentVersion(String),
    #[error("{0}")]
    Release(#[from] ReleaseError),
    #[error("the installer is larger than expected")]
    TooLarge,
    #[error("the download ended early. Try again.")]
    Incomplete,
    #[error("the checksum file doesn't list the installer")]
    ChecksumMissing,
    #[error("the downloaded installer doesn't match its checksum, so it was deleted")]
    ChecksumMismatch,
    #[error("couldn't save the installer: {0}")]
    Io(#[from] io::Error),
}

/// Asks GitHub for the latest release and returns it when it is newer than `current_version`.
pub fn check(current_version: &str, platform: Platform) -> Result<Option<Update>, UpdateError> {
    let current: Version = current_version
        .parse()
        .map_err(|_| UpdateError::BadCurrentVersion(current_version.to_owned()))?;
    let agent = agent(current, CHECK_TIMEOUT);
    let mut response = match agent
        .get(LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
    {
        Ok(response) => response,
        Err(error) => return Err(network_error(error)),
    };
    match response.status() {
        StatusCode::OK => {}
        // GitHub answers 404 while the repository has no published release.
        StatusCode::NOT_FOUND => return Ok(None),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            return Err(UpdateError::RateLimited)
        }
        other => return Err(UpdateError::Status(other.as_u16())),
    }
    let release: ReleaseInfo = response
        .body_mut()
        .with_config()
        .limit(MAX_RELEASE_JSON_BYTES)
        .read_to_vec()
        .map_err(|error| UpdateError::Network(error.to_string()))
        .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|_| UpdateError::BadResponse))?;
    Ok(release::pick_update(&release, current, platform)?)
}

/*
    Downloads the installer into `dir`, checks it against the release's SHA256SUMS and returns
    its path. Earlier downloads in `dir` are removed first, so `dir` must belong to the updater.
    A failed or mismatched download leaves nothing behind.
*/
pub fn download(
    update: &Update,
    current_version: &str,
    dir: &Path,
) -> Result<PathBuf, UpdateError> {
    let current: Version = current_version
        .parse()
        .map_err(|_| UpdateError::BadCurrentVersion(current_version.to_owned()))?;
    if update.installer.size > MAX_INSTALLER_BYTES {
        return Err(UpdateError::TooLarge);
    }
    let agent = agent(current, DOWNLOAD_TIMEOUT);
    let expected = expected_digest(&agent, update)?;

    fs::create_dir_all(dir)?;
    remove_old_downloads(dir)?;
    let final_path = dir.join(&update.installer.name);
    let partial_path = dir.join(format!("{}{PARTIAL_SUFFIX}", update.installer.name));
    let result = fetch_to_file(&agent, update, &partial_path).and_then(|(digest, length)| {
        if length != update.installer.size {
            return Err(UpdateError::Incomplete);
        }
        if digest != expected {
            return Err(UpdateError::ChecksumMismatch);
        }
        fs::rename(&partial_path, &final_path)?;
        Ok(final_path)
    });
    if result.is_err() {
        // Best effort: a leftover partial file is also removed before the next download.
        let _ = fs::remove_file(&partial_path);
    }
    result
}

fn agent(current: Version, timeout: Duration) -> Agent {
    /*
        rustls marks its ring provider deprecated only because ring lacks post-quantum key
        exchange. aws-lc-rs has it but doesn't cross-build for Android in this project's CI.
    */
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build();
    Agent::config_builder()
        .https_only(true)
        .max_redirects(MAX_REDIRECTS)
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .user_agent(format!("RemoteCursor-Updater/{current}"))
        .tls_config(tls)
        .build()
        .new_agent()
}

fn expected_digest(agent: &Agent, update: &Update) -> Result<[u8; DIGEST_LEN], UpdateError> {
    let mut response = agent
        .get(&update.checksums.browser_download_url)
        .call()
        .map_err(network_error)?;
    if response.status() != StatusCode::OK {
        return Err(UpdateError::Status(response.status().as_u16()));
    }
    let sums = response
        .body_mut()
        .with_config()
        .limit(MAX_CHECKSUMS_BYTES)
        .read_to_string()
        .map_err(|_| UpdateError::BadResponse)?;
    checksums::digest_for(&sums, &update.installer.name).ok_or(UpdateError::ChecksumMissing)
}

fn fetch_to_file(
    agent: &Agent,
    update: &Update,
    path: &Path,
) -> Result<([u8; DIGEST_LEN], u64), UpdateError> {
    let mut response = agent
        .get(&update.installer.browser_download_url)
        .call()
        .map_err(network_error)?;
    if response.status() != StatusCode::OK {
        return Err(UpdateError::Status(response.status().as_u16()));
    }
    let reader = response
        .body_mut()
        .with_config()
        .limit(MAX_INSTALLER_BYTES)
        .reader();
    let mut file = File::create(path)?;
    let (digest, length) = copy_hashed(reader, &mut file).map_err(|error| {
        if error.kind() == io::ErrorKind::InvalidData {
            UpdateError::TooLarge
        } else {
            UpdateError::Network(error.to_string())
        }
    })?;
    file.sync_all()?;
    Ok((digest, length))
}

/// Copies everything from `reader` into `writer` and returns the SHA-256 and length of it.
fn copy_hashed(
    mut reader: impl Read,
    writer: &mut impl Write,
) -> io::Result<([u8; DIGEST_LEN], u64)> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut length: u64 = 0;
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        hasher.update(&buffer[..read]);
        writer.write_all(&buffer[..read])?;
        length += read as u64;
    }
    writer.flush()?;
    Ok((hasher.finalize().into(), length))
}

fn remove_old_downloads(dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

fn network_error(error: ureq::Error) -> UpdateError {
    UpdateError::Network(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir() -> PathBuf {
        let mut suffix = [0u8; 8];
        getrandom::fill(&mut suffix).unwrap();
        let name = suffix
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let dir = std::env::temp_dir().join(format!("rc-update-test-{name}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn hashes_while_copying() {
        let data = b"remote cursor".repeat(10_000);
        let mut out = Vec::new();
        let (digest, length) = copy_hashed(&data[..], &mut out).unwrap();
        assert_eq!(out, data);
        assert_eq!(length, data.len() as u64);
        assert_eq!(digest, <[u8; DIGEST_LEN]>::from(Sha256::digest(&data)));
    }

    #[test]
    fn hashes_empty_input() {
        let (digest, length) = copy_hashed(&b""[..], &mut Vec::new()).unwrap();
        assert_eq!(length, 0);
        assert_eq!(digest[..4], [0xe3, 0xb0, 0xc4, 0x42]);
    }

    #[test]
    fn removes_files_but_not_folders() {
        let dir = scratch_dir();
        fs::write(dir.join("old.apk"), b"x").unwrap();
        fs::write(dir.join("old.apk.part"), b"x").unwrap();
        fs::create_dir(dir.join("keep")).unwrap();
        remove_old_downloads(&dir).unwrap();
        let left: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, vec![std::ffi::OsString::from("keep")]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_a_bad_current_version() {
        assert!(matches!(
            check("dev", Platform::Windows),
            Err(UpdateError::BadCurrentVersion(_))
        ));
    }
}
