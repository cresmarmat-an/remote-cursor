/*
    Discovery lets the phone find hosts on the local network without typing an address.
    The phone broadcasts a probe to `DISCOVERY_PORT`; every host answers directly with its
    name and session port. Both packets start with `DISCOVERY_MAGIC` so stray traffic on
    the port is ignored cheaply.
*/

use serde::{Deserialize, Serialize};

use crate::codec::{decode_exact, DecodeError};
use crate::message::is_valid_name;

pub const DISCOVERY_MAGIC: [u8; 4] = *b"RCUR";

// Discovery packets are tiny; anything bigger is not ours.
const MAX_DISCOVERY_LEN: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryProbe {
    pub version: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryReply {
    pub version: u16,
    pub host_id: [u8; 16],
    pub host_name: String,
    pub session_port: u16,
}

impl DiscoveryProbe {
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        encode_packet(self)
    }

    // Returns `None` for packets that are not Remote Cursor probes.
    pub fn decode(packet: &[u8]) -> Option<DiscoveryProbe> {
        decode_packet(packet)
    }
}

impl DiscoveryReply {
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        encode_packet(self)
    }

    // Returns `None` for packets that are not valid Remote Cursor replies.
    pub fn decode(packet: &[u8]) -> Option<DiscoveryReply> {
        let reply: DiscoveryReply = decode_packet(packet)?;
        if reply.session_port == 0 || !is_valid_name(&reply.host_name) {
            return None;
        }
        Some(reply)
    }
}

fn encode_packet<T: Serialize>(value: &T) -> Result<Vec<u8>, DecodeError> {
    let mut packet = DISCOVERY_MAGIC.to_vec();
    packet.extend_from_slice(&postcard::to_stdvec(value).map_err(DecodeError::Encode)?);
    if packet.len() > MAX_DISCOVERY_LEN {
        return Err(DecodeError::TooLong);
    }
    Ok(packet)
}

fn decode_packet<T: serde::de::DeserializeOwned>(packet: &[u8]) -> Option<T> {
    if packet.len() > MAX_DISCOVERY_LEN {
        return None;
    }
    let body = packet.strip_prefix(&DISCOVERY_MAGIC)?;
    decode_exact(body).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PROTOCOL_VERSION;

    #[test]
    fn probe_round_trip_and_rejects_foreign_packets() {
        let probe = DiscoveryProbe {
            version: PROTOCOL_VERSION,
        };
        let packet = probe.encode().expect("encode");
        assert_eq!(DiscoveryProbe::decode(&packet), Some(probe));
        assert_eq!(DiscoveryProbe::decode(b"HTTP/1.1"), None);
        assert_eq!(DiscoveryProbe::decode(&[]), None);
        assert_eq!(
            DiscoveryProbe::decode(&vec![b'R'; MAX_DISCOVERY_LEN + 1]),
            None
        );
    }

    #[test]
    fn reply_round_trip_and_validation() {
        let reply = DiscoveryReply {
            version: PROTOCOL_VERSION,
            host_id: [9; 16],
            host_name: "Cresmar-PC".into(),
            session_port: 47824,
        };
        let packet = reply.encode().expect("encode");
        assert_eq!(DiscoveryReply::decode(&packet), Some(reply.clone()));

        let zero_port = DiscoveryReply {
            session_port: 0,
            ..reply.clone()
        };
        assert_eq!(
            DiscoveryReply::decode(&zero_port.encode().expect("encode")),
            None
        );

        let control_name = DiscoveryReply {
            host_name: "a\u{0}b".into(),
            ..reply
        };
        assert_eq!(
            DiscoveryReply::decode(&control_name.encode().expect("encode")),
            None
        );
    }
}
