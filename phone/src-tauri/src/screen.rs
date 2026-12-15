// Screen commands that only Android's native side can carry out.
use tauri::{AppHandle, Runtime};
use tauri_plugin_rc_android::{Orientation, RcAndroidExt, SafeArea};

#[tauri::command]
pub fn set_orientation<R: Runtime>(app: AppHandle<R>, mode: Orientation) -> Result<(), String> {
    app.rc_android().set_orientation(mode)
}

#[tauri::command]
pub fn safe_area<R: Runtime>(app: AppHandle<R>) -> Result<SafeArea, String> {
    app.rc_android().safe_area()
}
