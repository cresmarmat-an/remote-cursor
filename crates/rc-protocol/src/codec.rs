use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::message::{ClientMessage, HostMessage};
use crate::MAX_MESSAGE_LEN;

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("message is longer than {MAX_MESSAGE_LEN} bytes")]
    TooLong,
    #[error("message is malformed: {0}")]
    Malformed(postcard::Error),
    #[error("message has bytes after its end")]
    TrailingBytes,
    #[error("message has a value outside its allowed range")]
    Invalid,
    #[error("message could not be encoded: {0}")]
    Encode(postcard::Error),
}

pub fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, DecodeError> {
    let bytes = postcard::to_stdvec(value).map_err(DecodeError::Encode)?;
    if bytes.len() > MAX_MESSAGE_LEN {
        return Err(DecodeError::TooLong);
    }
    Ok(bytes)
}

pub fn decode_client_message(bytes: &[u8]) -> Result<ClientMessage, DecodeError> {
    let message: ClientMessage = decode_bounded(bytes)?;
    if !message.is_valid() {
        return Err(DecodeError::Invalid);
    }
    Ok(message)
}

pub fn decode_host_message(bytes: &[u8]) -> Result<HostMessage, DecodeError> {
    let message: HostMessage = decode_bounded(bytes)?;
    if !message.is_valid() {
        return Err(DecodeError::Invalid);
    }
    Ok(message)
}

fn decode_bounded<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    if bytes.len() > MAX_MESSAGE_LEN {
        return Err(DecodeError::TooLong);
    }
    decode_exact(bytes)
}

// Decodes one value and requires that it uses every byte.
pub(crate) fn decode_exact<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    let (value, rest) = postcard::take_from_bytes::<T>(bytes).map_err(DecodeError::Malformed)?;
    if !rest.is_empty() {
        return Err(DecodeError::TrailingBytes);
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{InputEvent, Key, Modifiers, MouseButton};
    use crate::message::{Notice, PairGrant, DEVICE_SECRET_LEN};
    use crate::{DeviceId, DEVICE_ID_LEN, MAX_NAME_BYTES};

    fn client_round_trip(message: ClientMessage) {
        let bytes = encode(&message).expect("encode");
        assert_eq!(decode_client_message(&bytes).expect("decode"), message);
    }

    #[test]
    fn client_messages_round_trip() {
        client_round_trip(ClientMessage::Ping { id: u32::MAX });
        client_round_trip(ClientMessage::Input(InputEvent::PointerMove {
            dx: -3,
            dy: 12,
        }));
        client_round_trip(ClientMessage::Input(InputEvent::Scroll { dx: 0, dy: -240 }));
        client_round_trip(ClientMessage::Input(InputEvent::Button {
            button: MouseButton::Right,
            pressed: true,
        }));
        client_round_trip(ClientMessage::Input(InputEvent::Text {
            text: "Kumusta 🌏".into(),
        }));
        client_round_trip(ClientMessage::Input(InputEvent::Key {
            key: Key::Char('c'),
            modifiers: Modifiers::CTRL,
        }));
    }

    #[test]
    fn pointer_move_is_small_on_the_wire() {
        let bytes = encode(&ClientMessage::Input(InputEvent::PointerMove {
            dx: 5,
            dy: -5,
        }))
        .expect("encode");
        assert!(bytes.len() <= 6, "got {} bytes", bytes.len());
    }

    #[test]
    fn rejects_invalid_values_after_decoding() {
        let bytes = encode(&ClientMessage::Input(InputEvent::Text {
            text: "\u{7}".into(),
        }))
        .expect("encode");
        assert!(matches!(
            decode_client_message(&bytes),
            Err(DecodeError::Invalid)
        ));
    }

    #[test]
    fn rejects_garbage_empty_and_oversized_input() {
        assert!(matches!(
            decode_client_message(&[]),
            Err(DecodeError::Malformed(_))
        ));
        assert!(matches!(
            decode_client_message(&[0xff, 0xff]),
            Err(DecodeError::Malformed(_))
        ));
        let oversized = vec![0u8; MAX_MESSAGE_LEN + 1];
        assert!(matches!(
            decode_client_message(&oversized),
            Err(DecodeError::TooLong)
        ));
    }

    #[test]
    fn rejects_trailing_bytes() {
        let mut bytes = encode(&ClientMessage::Ping { id: 1 }).expect("encode");
        bytes.push(0);
        assert!(matches!(
            decode_client_message(&bytes),
            Err(DecodeError::TrailingBytes)
        ));
    }

    #[test]
    fn host_messages_round_trip_and_validate_names() {
        let grant = PairGrant {
            device_id: DeviceId([1; DEVICE_ID_LEN]),
            device_secret: [2; DEVICE_SECRET_LEN],
            host_id: [3; 16],
            host_name: "DESKTOP-1".into(),
        };
        for message in [
            HostMessage::PairGranted(grant),
            HostMessage::Pong { id: 9 },
            HostMessage::Notice(Notice::ElevatedWindow { active: true }),
        ] {
            let bytes = encode(&message).expect("encode");
            assert_eq!(decode_host_message(&bytes).expect("decode"), message);
        }
        for bad_name in [
            String::new(),
            "a".repeat(MAX_NAME_BYTES + 1),
            "tab\there".into(),
        ] {
            let grant = PairGrant {
                device_id: DeviceId([1; DEVICE_ID_LEN]),
                device_secret: [2; DEVICE_SECRET_LEN],
                host_id: [3; 16],
                host_name: bad_name,
            };
            let bytes = encode(&HostMessage::PairGranted(grant)).expect("encode");
            assert!(matches!(
                decode_host_message(&bytes),
                Err(DecodeError::Invalid)
            ));
        }
    }

    #[test]
    fn grant_debug_hides_the_secret() {
        let grant = PairGrant {
            device_id: DeviceId([1; DEVICE_ID_LEN]),
            device_secret: [0xee; DEVICE_SECRET_LEN],
            host_id: [3; 16],
            host_name: "PC".into(),
        };
        let printed = format!("{grant:?}");
        assert!(printed.contains("redacted"));
        assert!(!printed.contains("238"));
    }
}
