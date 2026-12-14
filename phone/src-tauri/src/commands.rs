use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rc_link::PairingCode;
use rc_protocol::{decode_hex, encode_hex, InputEvent};
use serde::Serialize;
use tauri::State;

use crate::address::parse_manual_address;
use crate::discovery::{discover, FoundHost};
use crate::hosts::{HostStore, PairedHost};
use crate::link::{FailureKind, Link, LinkFailure, Resume};

// Everything the commands share, kept by Tauri for the life of the app.
pub struct AppState {
    pub link: Arc<Link>,
    pub store: Mutex<HostStore>,
    // The latest search results, so connecting can use a PC's current address.
    pub found: Mutex<Vec<FoundHost>>,
    // Something the user should hear about once, such as a list that had to start over.
    pub startup_notice: Option<String>,
}

impl AppState {
    fn store(&self) -> MutexGuard<'_, HostStore> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn found(&self) -> MutexGuard<'_, Vec<FoundHost>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundHostView {
    pub host_id: String,
    pub name: String,
    pub address: String,
    pub paired: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedHostView {
    pub host_id: String,
    pub name: String,
    pub last_address: String,
    pub last_used: u64,
}

impl From<&PairedHost> for PairedHostView {
    fn from(host: &PairedHost) -> PairedHostView {
        PairedHostView {
            host_id: encode_hex(&host.host_id),
            name: host.name.clone(),
            last_address: host.last_address.to_string(),
            last_used: host.last_used,
        }
    }
}

#[tauri::command]
pub fn startup_notice(state: State<'_, AppState>) -> Option<String> {
    state.startup_notice.clone()
}

#[tauri::command]
pub fn paired_hosts(state: State<'_, AppState>) -> Vec<PairedHostView> {
    state
        .store()
        .hosts()
        .iter()
        .map(PairedHostView::from)
        .collect()
}

#[tauri::command]
pub async fn find_hosts(state: State<'_, AppState>) -> Result<Vec<FoundHostView>, String> {
    let found = discover()
        .await
        .map_err(|error| format!("Could not search the network: {error}"))?;
    let views = {
        let store = state.store();
        found
            .iter()
            .map(|host| FoundHostView {
                host_id: encode_hex(&host.host_id),
                name: host.name.clone(),
                address: host.address.to_string(),
                paired: store.get(host.host_id).is_some(),
            })
            .collect()
    };
    *state.found() = found;
    Ok(views)
}

#[tauri::command]
pub async fn pair(
    state: State<'_, AppState>,
    address: String,
    code: String,
    device_name: String,
) -> Result<PairedHostView, LinkFailure> {
    let address = parse_manual_address(&address)
        .map_err(|message| LinkFailure::new(FailureKind::Unreachable, message))?;
    let code = PairingCode::parse(&code).ok_or_else(|| {
        LinkFailure::new(FailureKind::WrongCode, "Type the 6 digits shown on the PC.")
    })?;
    let grant = state.link.pair(address, &code, &device_name).await?;
    let saved = state.store().add(&grant, address);
    match saved {
        Ok(host) => Ok(PairedHostView::from(&host)),
        Err(error) => {
            state.link.disconnect();
            Err(LinkFailure::new(
                FailureKind::Other,
                format!("Paired, but the phone could not save it: {error}"),
            ))
        }
    }
}

/*
    Reconnects to a paired PC. Tries the address from the latest search, then the one that
    worked last time; if neither answers, searches once more in case the PC got a new
    address from the router.
*/
#[tauri::command]
pub async fn connect(
    state: State<'_, AppState>,
    host_id: String,
    device_name: String,
) -> Result<String, LinkFailure> {
    let host_id = decode_hex::<16>(&host_id)
        .ok_or_else(|| LinkFailure::new(FailureKind::Other, "That PC id is not valid."))?;
    let host = state.store().get(host_id).cloned().ok_or_else(|| {
        LinkFailure::new(
            FailureKind::Forgotten,
            "This PC is not paired. Pair it first.",
        )
    })?;
    let mut tried: Vec<SocketAddr> = Vec::new();
    let mut last_failure = None;
    for round in 0..2 {
        if round == 1 {
            if let Ok(found) = discover().await {
                *state.found() = found;
            }
        }
        let addresses = candidate_addresses(&state.found(), &host);
        for address in addresses {
            if tried.contains(&address) {
                continue;
            }
            tried.push(address);
            match resume(&state, &host, address, &device_name).await {
                Ok(name) => return Ok(name),
                Err(failure) if failure.kind == FailureKind::Unreachable => {
                    last_failure = Some(failure);
                }
                Err(failure) => return Err(failure),
            }
        }
    }
    Err(last_failure.unwrap_or_else(|| {
        LinkFailure::new(
            FailureKind::Unreachable,
            "Could not find this PC on the network.",
        )
    }))
}

async fn resume(
    state: &AppState,
    host: &PairedHost,
    address: SocketAddr,
    device_name: &str,
) -> Result<String, LinkFailure> {
    let credentials = Resume {
        host_id: host.host_id,
        host_name: &host.name,
        device_id: host.device_id,
        secret: &host.secret,
    };
    let name = state.link.resume(address, credentials, device_name).await?;
    // Failing to note the address only means the next connect may search again.
    let _noted = state.store().mark_used(host.host_id, address, &name);
    Ok(name)
}

fn candidate_addresses(found: &[FoundHost], host: &PairedHost) -> Vec<SocketAddr> {
    let mut addresses: Vec<SocketAddr> = found
        .iter()
        .filter(|candidate| candidate.host_id == host.host_id)
        .map(|candidate| candidate.address)
        .collect();
    if !addresses.contains(&host.last_address) {
        addresses.push(host.last_address);
    }
    addresses
}

#[tauri::command]
pub fn disconnect(state: State<'_, AppState>) {
    state.link.disconnect();
}

#[tauri::command]
pub fn forget_host(state: State<'_, AppState>, host_id: String) -> Result<(), String> {
    let host_id =
        decode_hex::<16>(&host_id).ok_or_else(|| "That PC id is not valid.".to_owned())?;
    state
        .store()
        .remove(host_id)
        .map(|_removed| ())
        .map_err(|error| format!("Could not forget the PC: {error}"))
}

// Called once per screen frame with everything the user did in that frame, in order.
#[tauri::command]
pub fn send_input(state: State<'_, AppState>, events: Vec<InputEvent>) -> Result<(), String> {
    state
        .link
        .send_input(events)
        .map_err(|error| error.to_string())
}
