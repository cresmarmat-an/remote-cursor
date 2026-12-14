use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use rc_protocol::MAX_NAME_BYTES;

use crate::state::Shared;

// How often to re-read the address and network profile, which change when Wi-Fi changes.
const REFRESH_EVERY: Duration = Duration::from_secs(15);
const FALLBACK_NAME: &str = "This PC";

// The PC's name as phones will show it: trimmed, without control characters, at most 64 bytes.
pub fn host_name() -> String {
    let raw = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let cleaned: String = raw
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    let mut name = String::new();
    for character in cleaned.trim().chars() {
        if name.len() + character.len_utf8() > MAX_NAME_BYTES {
            break;
        }
        name.push(character);
    }
    if name.is_empty() {
        FALLBACK_NAME.to_owned()
    } else {
        name
    }
}

/*
    The IPv4 address other devices on the local network can use to reach this PC. Asking
    the OS which address it would use for an outside destination finds it without sending
    anything; 192.0.2.1 is a documentation address that never answers.
*/
fn primary_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket
        .connect(SocketAddr::from((Ipv4Addr::new(192, 0, 2, 1), 9)))
        .ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(address) if !address.is_loopback() && !address.is_unspecified() => Some(address),
        _ => None,
    }
}

#[cfg(windows)]
fn on_public_network() -> bool {
    // A failed check shows no warning rather than a wrong one.
    rc_windows::connected_to_public_network().unwrap_or(false)
}

#[cfg(not(windows))]
fn on_public_network() -> bool {
    false
}

// Keeps the address and the public-network warning current while the app runs.
pub async fn watch_system(shared: Arc<Shared>) {
    let mut ticker = tokio::time::interval(REFRESH_EVERY);
    loop {
        ticker.tick().await;
        let checked = tokio::task::spawn_blocking(|| (primary_ipv4(), on_public_network())).await;
        let Ok((address, public)) = checked else {
            continue;
        };
        let addresses: Vec<String> = address
            .into_iter()
            .map(|address| address.to_string())
            .collect();
        let changed = shared
            .read(|core| core.addresses != addresses || core.public_network != public)
            .unwrap_or(false);
        if changed {
            shared.update(|core| {
                core.addresses = addresses;
                core.public_network = public;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_name_is_bounded_and_clean() {
        let name = host_name();
        assert!(!name.is_empty());
        assert!(name.len() <= MAX_NAME_BYTES);
        assert!(!name.chars().any(char::is_control));
    }
}
