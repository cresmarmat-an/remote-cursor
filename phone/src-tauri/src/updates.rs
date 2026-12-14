/*
    Update checks for the phone. The release found by a check is kept here, so installing
    only ever uses an installer that this side vetted, never a URL from the page. Android
    can't install silently outside an app store: the downloaded APK goes to the system
    installer, which asks the person to confirm.
*/
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use rc_update::{Platform, Update};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_rc_android::{InstallStart, RcAndroidExt};

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
// Must match the folder RcAndroidPlugin accepts APKs from (inside the app's cache folder).
const UPDATES_FOLDER: &str = "updates";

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
pub async fn check_update(state: State<'_, UpdateState>) -> Result<Option<UpdateView>, String> {
    let found = tauri::async_runtime::spawn_blocking(|| {
        rc_update::check(CURRENT_VERSION, Platform::Android)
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
pub async fn install_update<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, UpdateState>,
) -> Result<InstallStart, String> {
    let update = state
        .found()
        .ok_or_else(|| "Check for updates first.".to_owned())?;
    if state.installing.swap(true, Ordering::AcqRel) {
        return Err("The update is already downloading.".to_owned());
    }
    let _guard = InstallGuard(&state.installing);
    let folder = app
        .path()
        .app_cache_dir()
        .map_err(|error| format!("The phone has no folder for downloads: {error}"))?
        .join(UPDATES_FOLDER);
    let apk = tauri::async_runtime::spawn_blocking(move || {
        rc_update::download(&update, CURRENT_VERSION, &folder)
    })
    .await
    .map_err(|_| "The download stopped unexpectedly.".to_owned())?
    .map_err(|error| error.to_string())?;
    let path = apk
        .to_str()
        .ok_or_else(|| "The update was saved under a name Android can't open.".to_owned())?;
    app.rc_android().install_apk(path)
}

#[tauri::command]
pub fn set_orientation<R: Runtime>(
    app: AppHandle<R>,
    mode: tauri_plugin_rc_android::Orientation,
) -> Result<(), String> {
    app.rc_android().set_orientation(mode)
}
