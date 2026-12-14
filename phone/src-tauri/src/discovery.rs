use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;

use rc_protocol::{DiscoveryProbe, DiscoveryReply, DISCOVERY_PORT, PROTOCOL_VERSION};
use tokio::net::UdpSocket;
use tokio::time::{timeout_at, Instant};

use crate::address::directed_broadcast;

// How long to listen for answers after asking.
pub const SEARCH_TIME: Duration = Duration::from_millis(1200);
// A second probe goes out after this, in case Wi-Fi dropped the first.
const REPEAT_AFTER: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundHost {
    pub host_id: [u8; 16],
    pub name: String,
    pub address: SocketAddr,
}

/*
    Asks every PC on the local network running Remote Cursor to answer, and collects the
    answers for `SEARCH_TIME`. Replies are not trusted for anything but showing a name and
    an address: the pairing code or saved secret is what proves which PC answered.
*/
pub async fn discover() -> std::io::Result<Vec<FoundHost>> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    socket.set_broadcast(true)?;
    let probe = DiscoveryProbe {
        version: PROTOCOL_VERSION,
    }
    .encode()
    .map_err(std::io::Error::other)?;
    let targets = probe_targets(local_ipv4());

    send_probes(&socket, &probe, &targets).await?;
    let deadline = Instant::now() + SEARCH_TIME;
    let repeat_at = Instant::now() + REPEAT_AFTER;
    let mut repeated = false;
    let mut found: Vec<FoundHost> = Vec::new();
    let mut buffer = [0u8; 512];
    loop {
        let wake_at = if repeated { deadline } else { repeat_at };
        match timeout_at(wake_at, socket.recv_from(&mut buffer)).await {
            Err(_elapsed) if !repeated => {
                repeated = true;
                send_probes(&socket, &probe, &targets).await?;
            }
            Err(_elapsed) => break,
            Ok(Err(error)) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
            Ok(Err(error)) => return Err(error),
            Ok(Ok((length, from))) => {
                if let Some(host) = read_reply(&buffer[..length], from) {
                    if !found.iter().any(|known| known.host_id == host.host_id) {
                        found.push(host);
                    }
                }
            }
        }
    }
    Ok(found)
}

async fn send_probes(
    socket: &UdpSocket,
    probe: &[u8],
    targets: &[SocketAddrV4],
) -> std::io::Result<()> {
    let mut last_error = None;
    let mut sent_any = false;
    for target in targets {
        // One unreachable target (say, no route for the global broadcast) is not fatal.
        match socket.send_to(probe, target).await {
            Ok(_) => sent_any = true,
            Err(error) => last_error = Some(error),
        }
    }
    match (sent_any, last_error) {
        (false, Some(error)) => Err(error),
        _ => Ok(()),
    }
}

fn read_reply(packet: &[u8], from: SocketAddr) -> Option<FoundHost> {
    let reply = DiscoveryReply::decode(packet)?;
    if reply.version != PROTOCOL_VERSION {
        return None;
    }
    Some(FoundHost {
        host_id: reply.host_id,
        name: reply.host_name,
        address: SocketAddr::new(from.ip(), reply.session_port),
    })
}

fn probe_targets(local: Option<Ipv4Addr>) -> Vec<SocketAddrV4> {
    let mut targets = vec![SocketAddrV4::new(Ipv4Addr::BROADCAST, DISCOVERY_PORT)];
    if let Some(broadcast) = local.and_then(directed_broadcast) {
        targets.push(SocketAddrV4::new(broadcast, DISCOVERY_PORT));
    }
    targets
}

/*
    The phone's own Wi-Fi address, found by asking the OS which interface would reach a
    documentation address. Nothing is sent: connecting a UDP socket only picks a route.
*/
fn local_ipv4() -> Option<Ipv4Addr> {
    let socket = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(address) => Some(*address.ip()),
        SocketAddr::V6(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_global_and_local_broadcast() {
        let targets = probe_targets(Some(Ipv4Addr::new(192, 168, 0, 12)));
        assert_eq!(
            targets,
            vec![
                SocketAddrV4::new(Ipv4Addr::BROADCAST, DISCOVERY_PORT),
                SocketAddrV4::new(Ipv4Addr::new(192, 168, 0, 255), DISCOVERY_PORT),
            ]
        );
        assert_eq!(probe_targets(None).len(), 1);
    }

    #[test]
    fn reply_address_uses_sender_ip_and_advertised_port() {
        let packet = DiscoveryReply {
            version: PROTOCOL_VERSION,
            host_id: [7; 16],
            host_name: "Desk PC".into(),
            session_port: 5001,
        }
        .encode()
        .expect("encode");
        let from = SocketAddr::from(([192, 168, 1, 9], DISCOVERY_PORT));
        let host = read_reply(&packet, from).expect("reply");
        assert_eq!(host.address, SocketAddr::from(([192, 168, 1, 9], 5001)));
        assert_eq!(host.name, "Desk PC");
        assert_eq!(read_reply(b"junk", from), None);
    }
}
