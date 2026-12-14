use serde::{Deserialize, Serialize};

use crate::codec::{decode_exact, DecodeError};
use crate::hex::{decode_hex, encode_hex};
use crate::{MAX_MESSAGE_LEN, PROTOCOL_VERSION};

pub const DEVICE_ID_LEN: usize = 16;

// Identifies a paired phone to the host. Not secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceId(pub [u8; DEVICE_ID_LEN]);

impl DeviceId {
    pub fn to_hex(self) -> String {
        encode_hex(&self.0)
    }

    pub fn from_hex(text: &str) -> Option<DeviceId> {
        decode_hex::<DEVICE_ID_LEN>(text).map(DeviceId)
    }
}

/*
    The phone's first, unencrypted message on a new connection. It says whether the phone
    wants to pair with a code or reconnect with a saved secret. The protocol version is
    encoded ahead of the body so a host can answer a newer phone with a clear refusal.
*/
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HelloRequest {
    // `spake_message` is the phone's SPAKE2 message for the pairing code.
    Pair { spake_message: Vec<u8> },
    Resume { device_id: DeviceId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    VersionMismatch { host_version: u16 },
    UnknownDevice,
    // Too many wrong codes; the user has to make a new code on the PC.
    PairingLocked,
    // Sent in place of the second handshake message when the pairing code did not match.
    WrongCode,
}

// The host's unencrypted answer to a `HelloRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HelloReply {
    PairChallenge { spake_message: Vec<u8> },
    ResumeReady,
    Rejected(RejectReason),
}

// Largest SPAKE2 message accepted; the Ed25519 group uses 33 bytes.
const MAX_SPAKE_MESSAGE_LEN: usize = 64;

impl HelloRequest {
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        let mut bytes = postcard::to_stdvec(&PROTOCOL_VERSION).map_err(DecodeError::Encode)?;
        let body = postcard::to_stdvec(self).map_err(DecodeError::Encode)?;
        bytes.extend_from_slice(&body);
        Ok(bytes)
    }

    /*
        Returns the version the phone speaks and, when it matches ours, the request.
        A different version yields `Ok((version, None))` so the host can reply with
        `RejectReason::VersionMismatch` instead of dropping the connection.
    */
    pub fn decode(bytes: &[u8]) -> Result<(u16, Option<HelloRequest>), DecodeError> {
        if bytes.len() > MAX_MESSAGE_LEN {
            return Err(DecodeError::TooLong);
        }
        let (version, body) =
            postcard::take_from_bytes::<u16>(bytes).map_err(DecodeError::Malformed)?;
        if version != PROTOCOL_VERSION {
            return Ok((version, None));
        }
        let request: HelloRequest = decode_exact(body)?;
        if let HelloRequest::Pair { spake_message } = &request {
            if spake_message.is_empty() || spake_message.len() > MAX_SPAKE_MESSAGE_LEN {
                return Err(DecodeError::Invalid);
            }
        }
        Ok((version, Some(request)))
    }
}

impl HelloReply {
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        postcard::to_stdvec(self).map_err(DecodeError::Encode)
    }

    pub fn decode(bytes: &[u8]) -> Result<HelloReply, DecodeError> {
        if bytes.len() > MAX_MESSAGE_LEN {
            return Err(DecodeError::TooLong);
        }
        let reply: HelloReply = decode_exact(bytes)?;
        if let HelloReply::PairChallenge { spake_message } = &reply {
            if spake_message.is_empty() || spake_message.len() > MAX_SPAKE_MESSAGE_LEN {
                return Err(DecodeError::Invalid);
            }
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_id_hex_round_trip() {
        let id = DeviceId([0xab; DEVICE_ID_LEN]);
        assert_eq!(DeviceId::from_hex(&id.to_hex()), Some(id));
        assert_eq!(DeviceId::from_hex("abc"), None);
        assert_eq!(DeviceId::from_hex(&"zz".repeat(DEVICE_ID_LEN)), None);
        assert_eq!(DeviceId::from_hex(&"é".repeat(DEVICE_ID_LEN)), None);
    }

    #[test]
    fn hello_round_trip() {
        let request = HelloRequest::Resume {
            device_id: DeviceId([7; DEVICE_ID_LEN]),
        };
        let bytes = request.encode().expect("encode");
        assert_eq!(
            HelloRequest::decode(&bytes).expect("decode"),
            (PROTOCOL_VERSION, Some(request))
        );
    }

    #[test]
    fn hello_from_other_version_reports_version_only() {
        let mut bytes = postcard::to_stdvec(&(PROTOCOL_VERSION + 1)).expect("encode");
        bytes.extend_from_slice(&[0xff, 0xff, 0xff]);
        assert_eq!(
            HelloRequest::decode(&bytes).expect("decode"),
            (PROTOCOL_VERSION + 1, None)
        );
    }

    #[test]
    fn hello_rejects_bad_spake_lengths() {
        for length in [0, MAX_SPAKE_MESSAGE_LEN + 1] {
            let request = HelloRequest::Pair {
                spake_message: vec![1; length],
            };
            let bytes = request.encode().expect("encode");
            assert!(matches!(
                HelloRequest::decode(&bytes),
                Err(DecodeError::Invalid)
            ));
        }
    }

    #[test]
    fn hello_rejects_trailing_bytes() {
        let mut bytes = HelloRequest::Resume {
            device_id: DeviceId([1; DEVICE_ID_LEN]),
        }
        .encode()
        .expect("encode");
        bytes.push(0);
        assert!(matches!(
            HelloRequest::decode(&bytes),
            Err(DecodeError::TrailingBytes)
        ));
    }

    #[test]
    fn reply_round_trip() {
        let reply = HelloReply::Rejected(RejectReason::VersionMismatch { host_version: 1 });
        let bytes = reply.encode().expect("encode");
        assert_eq!(HelloReply::decode(&bytes).expect("decode"), reply);
    }
}
