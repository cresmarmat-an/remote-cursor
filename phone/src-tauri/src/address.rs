use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use rc_protocol::DEFAULT_SESSION_PORT;

/*
    Reads an address the user typed, such as "192.168.1.20" or "192.168.1.20:47824".
    Only IP addresses are accepted: host names would need DNS, which home networks
    rarely serve for PCs, and the PC window shows its IP address to type.
*/
pub fn parse_manual_address(text: &str) -> Result<SocketAddr, &'static str> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Type the address shown on the PC.");
    }
    if let Ok(address) = trimmed.parse::<SocketAddr>() {
        return if address.port() == 0 {
            Err("The port must be between 1 and 65535.")
        } else {
            Ok(address)
        };
    }
    trimmed
        .parse::<IpAddr>()
        .map(|ip| SocketAddr::new(ip, DEFAULT_SESSION_PORT))
        .map_err(|_| "That is not an address. It looks like 192.168.1.20:47824.")
}

/*
    The broadcast address of the /24 network around `local`. Home networks are almost
    always /24; on a larger network the global broadcast probe still reaches the PC.
*/
pub fn directed_broadcast(local: Ipv4Addr) -> Option<Ipv4Addr> {
    if local.is_loopback() || local.is_unspecified() || local.is_link_local() {
        return None;
    }
    let [a, b, c, _] = local.octets();
    Some(Ipv4Addr::new(a, b, c, 255))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_addresses_with_and_without_port() {
        assert_eq!(
            parse_manual_address(" 192.168.1.20 "),
            Ok(SocketAddr::from(([192, 168, 1, 20], DEFAULT_SESSION_PORT)))
        );
        assert_eq!(
            parse_manual_address("10.0.0.5:5000"),
            Ok(SocketAddr::from(([10, 0, 0, 5], 5000)))
        );
    }

    #[test]
    fn refuses_what_is_not_an_address() {
        assert!(parse_manual_address("").is_err());
        assert!(parse_manual_address("my-pc").is_err());
        assert!(parse_manual_address("10.0.0.5:0").is_err());
        assert!(parse_manual_address("10.0.0.5:70000").is_err());
        assert!(parse_manual_address("300.1.1.1").is_err());
    }

    #[test]
    fn finds_the_local_broadcast() {
        assert_eq!(
            directed_broadcast(Ipv4Addr::new(192, 168, 1, 37)),
            Some(Ipv4Addr::new(192, 168, 1, 255))
        );
        assert_eq!(directed_broadcast(Ipv4Addr::LOCALHOST), None);
        assert_eq!(directed_broadcast(Ipv4Addr::new(169, 254, 3, 4)), None);
    }
}
