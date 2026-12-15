/*
    Remote Cursor for the phone. It finds PCs running Remote Cursor on the same Wi-Fi,
    pairs with the code a PC shows, and sends touch and keyboard input to it. Networking
    lives here in Rust: Android blocks plain sockets from the web view, and Rust keeps the
    encryption keys out of the page.
*/

mod address;
mod commands;
mod discovery;
mod hosts;
mod link;
mod screen;
mod updates;

use std::sync::{Arc, Mutex};

use rc_protocol::{LockKeys, Notice};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::AppState;
use crate::hosts::{HostStore, LoadOutcome};
use crate::link::{Link, LinkEvents, LinkStateEvent};
use crate::updates::UpdateState;

const HOSTS_FILE: &str = "paired-pcs.json";
const LINK_EVENT: &str = "link";
const ROUND_TRIP_EVENT: &str = "round-trip";
const NOTICE_EVENT: &str = "pc-notice";
const LOCKS_EVENT: &str = "pc-locks";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NoticeView {
    elevated_window: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LocksView {
    caps_lock: bool,
    num_lock: bool,
    scroll_lock: bool,
}

// Forwards link events to the screen.
struct ScreenEvents(AppHandle);

impl LinkEvents for ScreenEvents {
    // A failed emit means the screen is gone, and then there is nobody to tell.
    fn state(&self, event: LinkStateEvent) {
        let _emitted = self.0.emit(LINK_EVENT, event);
    }

    fn round_trip(&self, millis: f64) {
        let _emitted = self.0.emit(ROUND_TRIP_EVENT, millis);
    }

    fn notice(&self, notice: Notice) {
        let Notice::ElevatedWindow { active } = notice;
        let _emitted = self.0.emit(
            NOTICE_EVENT,
            NoticeView {
                elevated_window: active,
            },
        );
    }

    fn lock_keys(&self, locks: LockKeys) {
        let _emitted = self.0.emit(
            LOCKS_EVENT,
            LocksView {
                caps_lock: locks.caps_lock,
                num_lock: locks.num_lock,
                scroll_lock: locks.scroll_lock,
            },
        );
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_rc_android::init())
        .manage(UpdateState::default())
        .setup(|app| {
            let handle = app.handle().clone();
            let (store, startup_notice) = load_store(&handle)?;
            app.manage(AppState {
                link: Arc::new(Link::new(Arc::new(ScreenEvents(handle)))),
                store: Mutex::new(store),
                found: Mutex::new(Vec::new()),
                startup_notice,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::startup_notice,
            commands::paired_hosts,
            commands::find_hosts,
            commands::pair,
            commands::connect,
            commands::disconnect,
            commands::forget_host,
            commands::send_input,
            updates::app_version,
            updates::check_update,
            updates::install_update,
            screen::set_orientation,
            screen::safe_area,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Remote Cursor stopped: {error}");
        std::process::exit(1);
    }
}

fn load_store(handle: &AppHandle) -> tauri::Result<(HostStore, Option<String>)> {
    let path = handle.path().app_data_dir()?.join(HOSTS_FILE);
    Ok(match HostStore::load(&path) {
        Ok(LoadOutcome::Loaded(store)) => (store, None),
        Ok(LoadOutcome::Replaced(store)) => (
            store,
            Some(
                "The list of paired PCs could not be read, so it starts empty. Pair your PC again."
                    .to_owned(),
            ),
        ),
        Err(error) => (
            HostStore::empty(&path),
            Some(format!(
                "The list of paired PCs could not be loaded: {error}"
            )),
        ),
    })
}
