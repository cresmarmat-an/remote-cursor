/*
    Update checks for the PC app. The release found by a check is kept here, so installing
    only ever runs an installer that this side vetted against the release's SHA256SUMS,
    never a URL from the page. The installer runs with Windows' administrator prompt, and
    this app closes so the installer can replace it.
*/
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use rc_update::{Platform, Update};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::commands::CommandResult;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
// A folder of its own under %TEMP%, because each download clears what is in it.
const DOWNLOAD_FOLDER: &str = "RemoteCursorUpdate";

#[derive(Default)]
pub struct UpdateState {
    found: Mutex<Option<Update>>,
    installing: AtomicBool,
}

impl UpdateState {
    fn found(&self) -> Option<Update> {
        self.found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn remember(&self, update: Option<Update>) {
        *self.found.lock().unwrap_or_else(PoisonError::into_inner) = update;
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    pub version: String,
    pub release_page: String,
}

// Clears the busy flag however the install attempt ends.
struct InstallGuard<'a>(&'a AtomicBool);

impl Drop for InstallGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[tauri::command]
pub fn app_version() -> &'static str {
    CURRENT_VERSION
}

#[tauri::command]
pub async fn check_update(state: State<'_, UpdateState>) -> CommandResult<Option<UpdateView>> {
    let found = tauri::async_runtime::spawn_blocking(|| {
        rc_update::check(CURRENT_VERSION, Platform::Windows)
    })
    .await
    .map_err(|_| "The update check stopped unexpectedly.".to_owned())?
    .map_err(|error| error.to_string())?;
    let view = found.as_ref().map(|update| UpdateView {
        version: update.version.to_string(),
        release_page: update.release_page.clone(),
    });
    state.remember(found);
    Ok(view)
}

#[tauri::command]
pub async fn install_update(app: AppHandle, state: State<'_, UpdateState>) -> CommandResult<()> {
    let update = state
        .found()
        .ok_or_else(|| "Check for updates first.".to_owned())?;
    if state.installing.swap(true, Ordering::AcqRel) {
        return Err("The update is already downloading.".to_owned());
    }
    let _guard = InstallGuard(&state.installing);
    let folder = std::env::temp_dir().join(DOWNLOAD_FOLDER);
    let installer = tauri::async_runtime::spawn_blocking(move || {
        rc_update::download(&update, CURRENT_VERSION, &folder)
    })
    .await
    .map_err(|_| "The download stopped unexpectedly.".to_owned())?
    .map_err(|error| error.to_string())?;
    run_installer(&installer)?;
    // The installer replaces this app's files, so the app steps aside once it has started.
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn open_release_page(state: State<'_, UpdateState>) -> CommandResult<()> {
    let update = state
        .found()
        .ok_or_else(|| "Check for updates first.".to_owned())?;
    open_in_browser(&update.release_page)
}

#[cfg(windows)]
fn run_installer(installer: &std::path::Path) -> CommandResult<()> {
    rc_windows::open_installer(installer)
        .map_err(|error| format!("The update downloaded, but {error}."))
}

#[cfg(not(windows))]
fn run_installer(_installer: &std::path::Path) -> CommandResult<()> {
    Err("Updates can only be installed on Windows.".to_owned())
}

// The address was checked to be this app's GitHub release page when the update was found.
#[cfg(windows)]
fn open_in_browser(address: &str) -> CommandResult<()> {
    std::process::Command::new("explorer.exe")
        .arg(address)
        .spawn()
        .map(|_child| ())
        .map_err(|error| format!("Could not open the release page: {error}"))
}

#[cfg(not(windows))]
fn open_in_browser(_address: &str) -> CommandResult<()> {
    Err("The release page can only be opened on Windows.".to_owned())
}
