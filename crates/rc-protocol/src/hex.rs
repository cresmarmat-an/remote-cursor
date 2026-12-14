// Lowercase hexadecimal for ids and secrets kept in JSON files.

pub fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

// Decodes exactly `N` bytes; returns `None` for any other length or a non-hex character.
pub fn decode_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0u8; N];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let bytes = [0x00, 0x7f, 0xab, 0xff];
        assert_eq!(encode_hex(&bytes), "007fabff");
        assert_eq!(decode_hex::<4>("007fabff"), Some(bytes));
        assert_eq!(decode_hex::<4>("007FABFF"), Some(bytes));
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(decode_hex::<2>("abc"), None);
        assert_eq!(decode_hex::<2>("abcdef"), None);
        assert_eq!(decode_hex::<2>("zzzz"), None);
        assert_eq!(decode_hex::<2>("+1ab"), None);
        assert_eq!(decode_hex::<2>("éé"), None);
        assert_eq!(decode_hex::<0>(""), Some([]));
    }
}
