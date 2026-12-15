use serde::{Deserialize, Serialize};

use crate::handshake::DeviceId;
use crate::input::InputEvent;
use crate::MAX_NAME_BYTES;

// Length of the secret a host gives a phone at pairing, in bytes.
pub const DEVICE_SECRET_LEN: usize = 32;

// Messages the phone sends inside an established session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMessage {
    Input(InputEvent),
    // Asks for a `HostMessage::Pong` with the same id; used for keepalive and round-trip time.
    Ping { id: u32 },
}

impl ClientMessage {
    pub(crate) fn is_valid(&self) -> bool {
        match self {
            ClientMessage::Input(event) => event.is_valid(),
            ClientMessage::Ping { .. } => true,
        }
    }
}

// What a phone keeps after pairing so it can reconnect without a code.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairGrant {
    pub device_id: DeviceId,
    pub device_secret: [u8; DEVICE_SECRET_LEN],
    pub host_id: [u8; 16],
    pub host_name: String,
}

// Hand-written so the secret never ends up in a log line.
impl std::fmt::Debug for PairGrant {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PairGrant")
            .field("device_id", &self.device_id)
            .field("device_secret", &"<redacted>")
            .field("host_id", &self.host_id)
            .field("host_name", &self.host_name)
            .finish()
    }
}

// Conditions on the PC the phone should tell its user about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    /*
        The window in front runs as administrator (or is otherwise protected), so Windows
        drops the input this app sends to it. `active` goes back to false once it is gone.
    */
    ElevatedWindow { active: bool },
}

// Whether the PC's lock keys are on, so the phone can light its Caps and Num keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockKeys {
    pub caps_lock: bool,
    pub num_lock: bool,
    pub scroll_lock: bool,
}

// Messages the host sends inside an established session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostMessage {
    // First message after a pairing handshake.
    PairGranted(PairGrant),
    Pong { id: u32 },
    Notice(Notice),
    // Sent when a session starts and whenever a lock key changes on the PC.
    LockKeys(LockKeys),
}

impl HostMessage {
    pub(crate) fn is_valid(&self) -> bool {
        match self {
            HostMessage::PairGranted(grant) => is_valid_name(&grant.host_name),
            HostMessage::Pong { .. } | HostMessage::Notice(_) | HostMessage::LockKeys(_) => true,
        }
    }
}

// Names shown to the user: non-empty, bounded and free of control characters.
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_NAME_BYTES && !name.chars().any(char::is_control)
}
