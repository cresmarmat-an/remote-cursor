use std::sync::Arc;

use rc_protocol::DeviceId;
use tauri::State;

use crate::state::{Shared, StateView};

// Errors go to the window as plain sentences.
pub type CommandResult<T> = Result<T, String>;

const NOT_RUNNING: &str = "Remote Cursor did not start, so this is not available.";

#[tauri::command]
pub fn get_state(shared: State<'_, Arc<Shared>>) -> StateView {
    shared.view()
}

#[tauri::command]
pub fn renew_code(shared: State<'_, Arc<Shared>>) -> CommandResult<()> {
    shared
        .update(|core| core.renew_code())
        .ok_or_else(|| NOT_RUNNING.to_owned())?
        .map_err(|error| format!("Could not make a new code: {error}"))
}

#[tauri::command]
pub fn remove_device(shared: State<'_, Arc<Shared>>, id: String) -> CommandResult<()> {
    let device_id =
        DeviceId::from_hex(&id).ok_or_else(|| "That phone id is not valid.".to_owned())?;
    let removed = shared
        .update(|core| core.remove_device(device_id))
        .ok_or_else(|| NOT_RUNNING.to_owned())?
        .map_err(|error| format!("Could not remove the phone: {error}"))?;
    if removed {
        Ok(())
    } else {
        Err("That phone is not paired anymore.".to_owned())
    }
}

#[tauri::command]
pub fn disconnect_phone(shared: State<'_, Arc<Shared>>) -> CommandResult<()> {
    shared
        .update(|core| core.cancel_active())
        .ok_or_else(|| NOT_RUNNING.to_owned())
}

// Opens the Windows page where the network can be switched from Public to Private.
#[tauri::command]
pub fn open_network_settings() -> CommandResult<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg("ms-settings:network-status")
            .spawn()
            .map(|_child| ())
            .map_err(|error| format!("Could not open Windows Settings: {error}"))
    }
    #[cfg(not(windows))]
    {
        Err("Network settings can only be opened on Windows.".to_owned())
    }
}
