/// Size of a SHA-256 digest in bytes.
pub const DIGEST_LEN: usize = 32;

/*
    Finds the digest for `file_name` in `sha256sum` output: one "<64 hex> <space><name>" line per
    file, where the name may carry a "*" for binary mode. Returns None when the file is missing,
    listed twice with different digests, or the line is malformed.
*/
pub fn digest_for(sums: &str, file_name: &str) -> Option<[u8; DIGEST_LEN]> {
    let mut found: Option<[u8; DIGEST_LEN]> = None;
    for line in sums.lines() {
        let Some((hex, rest)) = line.split_once(' ') else {
            continue;
        };
        let name = rest.strip_prefix([' ', '*']).unwrap_or(rest);
        if name != file_name {
            continue;
        }
        let digest = parse_hex(hex)?;
        if found.is_some_and(|earlier| earlier != digest) {
            return None;
        }
        found = Some(digest);
    }
    found
}

fn parse_hex(hex: &str) -> Option<[u8; DIGEST_LEN]> {
    if hex.len() != DIGEST_LEN * 2 {
        return None;
    }
    let mut digest = [0u8; DIGEST_LEN];
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    for (byte, [high, low]) in digest.iter_mut().zip(pairs) {
        *byte = (nibble(*high)? << 4) | nibble(*low)?;
    }
    Some(digest)
}

// Only plain hex digits count; `from_str_radix` would also take a leading '+'.
fn nibble(digit: u8) -> Option<u8> {
    char::from(digit)
        .to_digit(16)
        .and_then(|value| u8::try_from(value).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aa00ff11aa00ff11aa00ff11aa00ff11aa00ff11aa00ff11aa00ff11aa00ff11";
    const B: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn finds_text_and_binary_mode_lines() {
        let sums = format!("{A}  first.apk\n{B} *second.exe\n");
        assert_eq!(digest_for(&sums, "first.apk").unwrap()[..2], [0xaa, 0x00]);
        assert_eq!(digest_for(&sums, "second.exe").unwrap()[..2], [0x01, 0x23]);
        assert_eq!(digest_for(&sums, "third.exe"), None);
        assert_eq!(digest_for(&sums, "first"), None);
    }

    #[test]
    fn rejects_malformed_or_conflicting_lines() {
        assert_eq!(digest_for(&format!("{}  a.apk", &A[..63]), "a.apk"), None);
        assert_eq!(digest_for(&format!("{}zz  a.apk", &A[..62]), "a.apk"), None);
        assert_eq!(digest_for(&format!("+f{}  a.apk", &A[2..]), "a.apk"), None);
        assert_eq!(
            digest_for(&format!("{A}  a.apk\n{B}  a.apk"), "a.apk"),
            None
        );
        assert!(digest_for(&format!("{A}  a.apk\n{A}  a.apk"), "a.apk").is_some());
        assert_eq!(digest_for("", "a.apk"), None);
        assert_eq!(digest_for("no spaces here", "a.apk"), None);
    }
}
