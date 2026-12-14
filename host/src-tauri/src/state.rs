use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use rc_link::LinkError;
use rc_protocol::DeviceId;
use serde::Serialize;
use tokio::sync::oneshot;

use crate::devices::{unix_now, Device, DeviceStore, StoreError};
use crate::pairing::{AttemptOutcome, PairingGate};

// Activity lines kept for the window.
const ACTIVITY_LIMIT: usize = 8;

// What the window shows. Sent whole on every change; it is small.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateView {
    pub fatal_error: Option<String>,
    pub host_name: String,
    pub addresses: Vec<String>,
    pub port: Option<u16>,
    pub discovery_error: Option<String>,
    pub pairing_code: Option<String>,
    pub pairing_locked: bool,
    pub connected: Option<ConnectedView>,
    pub devices: Vec<DeviceView>,
    pub public_network: bool,
    pub protected_window: bool,
    pub activity: Vec<ActivityView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectedView {
    pub device_id: String,
    pub device_name: String,
    pub since: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    pub paired_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityView {
    pub at: u64,
    pub text: String,
}

struct ActiveSession {
    token: u64,
    device_id: DeviceId,
    device_name: String,
    since: u64,
    cancel: Option<oneshot::Sender<()>>,
}

// Everything the running host knows, behind one lock.
pub struct Core {
    pub host_name: String,
    pub addresses: Vec<String>,
    pub port: Option<u16>,
    pub discovery_error: Option<String>,
    pub public_network: bool,
    pub protected_window: bool,
    gate: PairingGate,
    store: DeviceStore,
    active: Option<ActiveSession>,
    next_token: u64,
    activity: VecDeque<ActivityView>,
}

impl Core {
    pub fn new(host_name: String, store: DeviceStore, gate: PairingGate) -> Core {
        Core {
            host_name,
            addresses: Vec::new(),
            port: None,
            discovery_error: None,
            public_network: false,
            protected_window: false,
            gate,
            store,
            active: None,
            next_token: 0,
            activity: VecDeque::new(),
        }
    }

    pub fn note(&mut self, text: impl Into<String>) {
        if self.activity.len() == ACTIVITY_LIMIT {
            self.activity.pop_back();
        }
        self.activity.push_front(ActivityView {
            at: unix_now(),
            text: text.into(),
        });
    }

    pub fn host_id(&self) -> [u8; 16] {
        self.store.host_id()
    }

    pub fn device_secret(&self, id: DeviceId) -> Option<[u8; 32]> {
        self.store.secret(id)
    }

    pub fn pairing_code(&self) -> Option<rc_link::PairingCode> {
        self.gate.begin_attempt()
    }

    pub fn finish_pairing(&mut self, outcome: AttemptOutcome) -> Result<(), LinkError> {
        let was_locked = self.gate.is_locked();
        self.gate.finish_attempt(outcome, Instant::now())?;
        if outcome == AttemptOutcome::WrongCode {
            self.note("A phone typed a wrong pairing code. The code has changed.");
        }
        if self.gate.is_locked() && !was_locked {
            self.note(
                "Pairing is paused after several wrong codes. Choose New code to allow it again.",
            );
        }
        Ok(())
    }

    pub fn renew_code(&mut self) -> Result<(), LinkError> {
        self.gate.renew()
    }

    pub fn add_device(&mut self, name: &str) -> Result<Device, StoreError> {
        let device = self.store.add(name)?;
        self.note(format!("Paired with {name}."));
        Ok(device)
    }

    // Forgets a phone and ends its session if it is connected.
    pub fn remove_device(&mut self, id: DeviceId) -> Result<bool, StoreError> {
        let name = self.store.name(id).map(str::to_owned);
        let removed = self.store.remove(id)?;
        if removed {
            if self
                .active
                .as_ref()
                .is_some_and(|active| active.device_id == id)
            {
                self.cancel_active();
            }
            self.note(format!(
                "Removed {}.",
                name.unwrap_or_else(|| "a phone".into())
            ));
        }
        Ok(removed)
    }

    // Records a new session and ends the one before it; returns the session's token.
    pub fn begin_session(
        &mut self,
        device_id: DeviceId,
        device_name: &str,
        cancel: oneshot::Sender<()>,
    ) -> u64 {
        self.cancel_active();
        self.next_token += 1;
        self.active = Some(ActiveSession {
            token: self.next_token,
            device_id,
            device_name: device_name.to_owned(),
            since: unix_now(),
            cancel: Some(cancel),
        });
        self.note(format!("{device_name} connected."));
        self.next_token
    }

    // Clears the session if it is still the current one; a replaced session changes nothing.
    pub fn end_session(&mut self, token: u64, reason: &str) {
        let Some(active) = self.active.as_ref() else {
            return;
        };
        if active.token != token {
            return;
        }
        let name = active.device_name.clone();
        self.active = None;
        self.protected_window = false;
        self.note(format!("{name} disconnected: {reason}."));
    }

    pub fn cancel_active(&mut self) {
        if let Some(cancel) = self.active.as_mut().and_then(|active| active.cancel.take()) {
            // The session may already be ending, in which case nobody is listening.
            let _sent = cancel.send(());
        }
    }

    pub fn view(&self) -> StateView {
        StateView {
            fatal_error: None,
            host_name: self.host_name.clone(),
            addresses: self.addresses.clone(),
            port: self.port,
            discovery_error: self.discovery_error.clone(),
            pairing_code: self
                .gate
                .visible_code()
                .map(|code| code.as_str().to_owned()),
            pairing_locked: self.gate.is_locked(),
            connected: self.active.as_ref().map(|active| ConnectedView {
                device_id: active.device_id.to_hex(),
                device_name: active.device_name.clone(),
                since: active.since,
            }),
            devices: self
                .store
                .devices()
                .iter()
                .map(|device| DeviceView {
                    id: device.id.to_hex(),
                    name: device.name.clone(),
                    paired_at: device.paired_at,
                })
                .collect(),
            public_network: self.public_network,
            protected_window: self.protected_window,
            activity: self.activity.iter().cloned().collect(),
        }
    }
}

enum HostState {
    Running(Box<Core>),
    // The host could not start; the window shows why.
    Failed(String),
}

type Listener = Box<dyn Fn(StateView) + Send + Sync>;

/*
    The host state shared by the server tasks and the window. Every change goes through
    `update`, which tells the listener (the window) about the new state after unlocking.
*/
pub struct Shared {
    state: Mutex<HostState>,
    listener: Listener,
}

impl Shared {
    pub fn running(core: Core, listener: Listener) -> Shared {
        Shared {
            state: Mutex::new(HostState::Running(Box::new(core))),
            listener,
        }
    }

    pub fn failed(message: String, listener: Listener) -> Shared {
        Shared {
            state: Mutex::new(HostState::Failed(message)),
            listener,
        }
    }

    // Changes the state and announces it. Returns `None` when the host failed to start.
    pub fn update<R>(&self, change: impl FnOnce(&mut Core) -> R) -> Option<R> {
        let (result, view) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let HostState::Running(core) = &mut *state else {
                return None;
            };
            let result = change(core);
            (result, core.view())
        };
        (self.listener)(view);
        Some(result)
    }

    // Reads the state without announcing anything.
    pub fn read<R>(&self, look: impl FnOnce(&Core) -> R) -> Option<R> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match &*state {
            HostState::Running(core) => Some(look(core)),
            HostState::Failed(_) => None,
        }
    }

    pub fn view(&self) -> StateView {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match &*state {
            HostState::Running(core) => core.view(),
            HostState::Failed(message) => StateView {
                fatal_error: Some(message.clone()),
                host_name: String::new(),
                addresses: Vec::new(),
                port: None,
                discovery_error: None,
                pairing_code: None,
                pairing_locked: false,
                connected: None,
                devices: Vec::new(),
                public_network: false,
                protected_window: false,
                activity: Vec::new(),
            },
        }
    }
}
