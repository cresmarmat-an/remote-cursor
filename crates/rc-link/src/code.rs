use std::fmt;

use crate::LinkError;

const CODE_DIGITS: usize = 6;
const CODE_SPACE: u32 = 1_000_000;

// The 6-digit code the host shows and the user types on the phone.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingCode(String);

impl PairingCode {
    // Draws a uniformly random code from the operating system's random source.
    pub fn generate() -> Result<PairingCode, LinkError> {
        // Largest multiple of CODE_SPACE that fits in u32; values above it would bias the result.
        let accept_below = u32::MAX - (u32::MAX % CODE_SPACE);
        loop {
            let mut bytes = [0u8; 4];
            getrandom::fill(&mut bytes)
                .map_err(|error| LinkError::Crypto(format!("no random source: {error}")))?;
            let value = u32::from_le_bytes(bytes);
            if value < accept_below {
                return Ok(PairingCode(format!("{:06}", value % CODE_SPACE)));
            }
        }
    }

    // Accepts exactly six ASCII digits, ignoring spaces the user may have typed.
    pub fn parse(text: &str) -> Option<PairingCode> {
        let digits: String = text.chars().filter(|character| *character != ' ').collect();
        if digits.len() == CODE_DIGITS && digits.bytes().all(|byte| byte.is_ascii_digit()) {
            Some(PairingCode(digits))
        } else {
            None
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// Hand-written so a code never ends up in a log line by accident.
impl fmt::Debug for PairingCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PairingCode(<hidden>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_codes_are_six_digits() {
        for _ in 0..200 {
            let code = PairingCode::generate().expect("random source");
            assert_eq!(code.as_str().len(), CODE_DIGITS);
            assert!(code.as_str().bytes().all(|byte| byte.is_ascii_digit()));
        }
    }

    #[test]
    fn parse_rules() {
        assert_eq!(
            PairingCode::parse("012 345").map(|code| code.0),
            Some("012345".into())
        );
        assert!(PairingCode::parse("12345").is_none());
        assert!(PairingCode::parse("1234567").is_none());
        assert!(PairingCode::parse("12345a").is_none());
        assert!(PairingCode::parse("١٢٣٤٥٦").is_none());
        assert!(PairingCode::parse("").is_none());
    }

    #[test]
    fn debug_hides_the_code() {
        let code = PairingCode::parse("424242").expect("valid");
        assert!(!format!("{code:?}").contains("4242"));
    }
}
