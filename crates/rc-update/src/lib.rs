/*
    Update checks for Remote Cursor. The latest GitHub release is read, the installer for this
    platform is picked, and a download is only kept when it matches the release's SHA256SUMS.
    Installing is left to each app, because Windows and Android hand it off differently.
*/

mod checksums;
mod fetch;
mod release;
mod version;

pub use fetch::{check, download, UpdateError, LATEST_RELEASE_URL, MAX_INSTALLER_BYTES};
pub use release::{AssetInfo, Platform, ReleaseError, Update};
pub use version::{Version, VersionError};
