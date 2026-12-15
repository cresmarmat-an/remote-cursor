/*
    Wire messages shared by the Remote Cursor host (the PC) and the phone app.

    Everything here is pure data and validation: no sockets, no crypto. Every value that
    arrives from the network goes through `decode_*`, which rejects malformed bytes and
    out-of-range fields before any app code sees them.
*/

mod codec;
mod discovery;
mod handshake;
mod hex;
mod input;
mod message;

pub use codec::{decode_client_message, decode_host_message, encode, DecodeError};
pub use discovery::{DiscoveryProbe, DiscoveryReply, DISCOVERY_MAGIC};
pub use handshake::{DeviceId, HelloReply, HelloRequest, RejectReason, DEVICE_ID_LEN};
pub use hex::{decode_hex, encode_hex};
pub use input::{InputEvent, Key, Modifiers, MouseButton};
pub use message::{
    is_valid_name, ClientMessage, HostMessage, LockKeys, Notice, PairGrant, DEVICE_SECRET_LEN,
};

/*
    Version of the message format. Both sides refuse a peer that speaks another version.
    Version 2 added key down and up events, left and right modifiers and lock key state.
*/
pub const PROTOCOL_VERSION: u16 = 2;

// UDP port the host listens on for discovery probes.
pub const DISCOVERY_PORT: u16 = 47823;

// TCP port the host prefers for sessions; it advertises another one if this is taken.
pub const DEFAULT_SESSION_PORT: u16 = 47824;

// Longest text the phone may send in one message, in Unicode scalar values.
pub const MAX_TEXT_CHARS: usize = 256;

// Longest device or host name, in bytes of UTF-8.
pub const MAX_NAME_BYTES: usize = 64;

// Largest pointer movement accepted in one message, in pixels on either axis.
pub const MAX_POINTER_DELTA: i32 = 4096;

// Largest scroll accepted in one message, in 1/120 wheel-notch units on either axis.
pub const MAX_SCROLL_DELTA: i32 = 120 * 64;

// Largest encoded plaintext message; anything bigger is rejected before decoding.
pub const MAX_MESSAGE_LEN: usize = 2048;
