/*
    Remote Cursor for the PC. It listens on the local network for the phone app, pairs
    with a 6-digit code, and turns what the phone sends into mouse and keyboard input.
    Closing the window keeps it running in the tray so the phone can still connect.
*/

mod commands;
mod devices;
mod pairing;
mod repeat;
mod server;
mod sink;
mod state;
mod system;
mod updates;

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use rc_protocol::{DEFAULT_SESSION_PORT, DISCOVERY_PORT};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

use crate::devices::{DeviceStore, LoadOutcome};
use crate::pairing::PairingGate;
use crate::server::{Server, ServerConfig};
use crate::state::{Core, Shared, StateView};

const MAIN_WINDOW: &str = "main";
const STATE_EVENT: &str = "state";
const DEVICES_FILE: &str = "paired-phones.json";
const MENU_SHOW: &str = "show";
const MENU_QUIT: &str = "quit";

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            |app, _arguments, _folder| show_main_window(app),
        ))
        .manage(updates::UpdateState::default())
        .setup(|app| {
            let handle = app.handle().clone();
            let shared = Arc::new(start_state(&handle));
            app.manage(Arc::clone(&shared));
            if shared.read(|_| ()).is_some() {
                start_server(Arc::clone(&shared));
                tauri::async_runtime::spawn(system::watch_system(shared));
            }
            build_tray(&handle)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == MAIN_WINDOW {
                    api.prevent_close();
                    // Hiding can only fail if the window is already gone, which is the goal anyway.
                    let _hidden = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::renew_code,
            commands::remove_device,
            commands::disconnect_phone,
            commands::open_network_settings,
            updates::app_version,
            updates::check_update,
            updates::install_update,
            updates::open_release_page,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Remote Cursor stopped: {error}");
        std::process::exit(1);
    }
}

fn start_state(handle: &AppHandle) -> Shared {
    let emitter = handle.clone();
    let listener = Box::new(move |view: StateView| {
        // The window may not be loaded yet; it asks for the full state when it is.
        let _emitted = emitter.emit_to(MAIN_WINDOW, STATE_EVENT, view);
    });
    let store_path = match handle.path().app_data_dir() {
        Ok(folder) => folder.join(DEVICES_FILE),
        Err(error) => {
            return Shared::failed(
                format!("Could not find the app data folder: {error}"),
                listener,
            )
        }
    };
    let (store, warning) = match DeviceStore::load(&store_path) {
        Ok(LoadOutcome::Loaded(store) | LoadOutcome::Created(store)) => (store, None),
        Ok(LoadOutcome::Replaced { store, kept_at }) => (
            store,
            Some(format!(
                "The list of paired phones could not be read, so it starts empty. The old file is at {}.",
                kept_at.display()
            )),
        ),
        Err(error) => return Shared::failed(format!("Could not load the paired phones: {error}"), listener),
    };
    let gate = match PairingGate::new() {
        Ok(gate) => gate,
        Err(error) => {
            return Shared::failed(format!("Could not make a pairing code: {error}"), listener)
        }
    };
    let mut core = Core::new(system::host_name(), store, gate);
    if let Some(warning) = warning {
        core.note(warning);
    }
    Shared::running(core, listener)
}

fn start_server(shared: Arc<Shared>) {
    let server = Server::new(
        Arc::clone(&shared),
        sink::sink_factory(),
        sink::system_probe(),
    );
    tauri::async_runtime::spawn(async move {
        let config = ServerConfig {
            bind_ip: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            session_port: DEFAULT_SESSION_PORT,
            discovery_port: Some(DISCOVERY_PORT),
        };
        if let Err(error) = server.start(config).await {
            shared.update(|core| core.note(format!("Could not listen for phones: {error}")));
        }
    });
}

fn build_tray(handle: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(handle, MENU_SHOW, "Open Remote Cursor", true, None::<&str>)?;
    let quit = MenuItem::with_id(handle, MENU_QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(handle, &[&show, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Remote Cursor")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_SHOW => show_main_window(app),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = handle.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(handle)?;
    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        // Each step can only fail if the window is closing, and then there is nothing to show.
        let _shown = window.show();
        let _unminimized = window.unminimize();
        let _focused = window.set_focus();
    }
}
