/*
    The secure link between a phone and a host.

    A connection starts with one unencrypted hello in each direction (pair or resume),
    then a Noise NNpsk0 handshake keyed either by a SPAKE2 run over the 6-digit pairing
    code or by the 32-byte secret the host granted at pairing. After that every message
    is encrypted and authenticated, so another device on the same Wi-Fi can neither read
    keystrokes nor inject input, and an observer cannot brute-force the code offline.
*/

mod code;
mod error;
mod frame;
mod handshake;
mod session;

pub use code::PairingCode;
pub use error::LinkError;
pub use handshake::{
    accept_pair, accept_resume, connect_pair, connect_resume, read_hello, reject, IncomingHello,
};
pub use session::{Session, SessionReader, SessionWriter};
