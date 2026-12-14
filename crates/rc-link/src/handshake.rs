use rc_protocol::{
    is_valid_name, DeviceId, HelloReply, HelloRequest, RejectReason, DEVICE_SECRET_LEN,
    MAX_MESSAGE_LEN, MAX_NAME_BYTES, PROTOCOL_VERSION,
};
use snow::{Builder, HandshakeState};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use crate::frame::{read_frame, write_frame};
use crate::{LinkError, PairingCode, Session};

const NOISE_PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";
const PROLOGUE_LABEL: &[u8] = b"remote-cursor/1";
const SPAKE_PHONE_IDENTITY: &[u8] = b"remote-cursor phone";
const SPAKE_HOST_IDENTITY: &[u8] = b"remote-cursor host";
// Largest Noise handshake message: an ephemeral key, a tag and a name.
const MAX_HANDSHAKE_LEN: usize = 32 + 16 + MAX_NAME_BYTES;
// The host's second handshake message is at least an ephemeral key plus a tag.
const MIN_NOISE_REPLY_LEN: usize = 32 + 16;

// A phone's hello, read by the host, waiting for the host to decide how to answer.
pub struct IncomingHello {
    stream: TcpStream,
    raw: Vec<u8>,
    kind: HelloKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum HelloKind {
    Pair { spake_message: Vec<u8> },
    Resume { device_id: DeviceId },
    OtherVersion(u16),
}

impl IncomingHello {
    pub fn wants_pairing(&self) -> bool {
        matches!(self.kind, HelloKind::Pair { .. })
    }

    // The device that wants to reconnect, when this hello is a reconnect.
    pub fn resume_device(&self) -> Option<DeviceId> {
        match self.kind {
            HelloKind::Resume { device_id } => Some(device_id),
            _ => None,
        }
    }

    // The phone's protocol version when it differs from ours.
    pub fn other_version(&self) -> Option<u16> {
        match self.kind {
            HelloKind::OtherVersion(version) => Some(version),
            _ => None,
        }
    }
}

// Host side: reads the phone's first message.
pub async fn read_hello(mut stream: TcpStream) -> Result<IncomingHello, LinkError> {
    stream.set_nodelay(true)?;
    let mut raw = Vec::new();
    read_frame(&mut stream, &mut raw, MAX_MESSAGE_LEN).await?;
    let kind = match HelloRequest::decode(&raw)? {
        (version, None) => HelloKind::OtherVersion(version),
        (_, Some(HelloRequest::Pair { spake_message })) => HelloKind::Pair { spake_message },
        (_, Some(HelloRequest::Resume { device_id })) => HelloKind::Resume { device_id },
    };
    Ok(IncomingHello { stream, raw, kind })
}

// Host side: refuses the connection with a reason the phone can show.
pub async fn reject(incoming: IncomingHello, reason: RejectReason) -> Result<(), LinkError> {
    let mut stream = incoming.stream;
    write_frame(&mut stream, &HelloReply::Rejected(reason).encode()?).await?;
    stream.shutdown().await?;
    Ok(())
}

/*
    Host side: answers a pairing hello with `code`. Returns `LinkError::WrongCode` when the
    phone used another code; the phone is told so before the connection closes.
*/
pub async fn accept_pair(
    incoming: IncomingHello,
    code: &PairingCode,
    host_name: &str,
) -> Result<Session, LinkError> {
    let HelloKind::Pair { spake_message } = &incoming.kind else {
        return Err(LinkError::UnexpectedMessage);
    };
    let (spake, host_spake_message) = Spake2::<Ed25519Group>::start_b(
        &Password::new(code.as_str().as_bytes()),
        &Identity::new(SPAKE_PHONE_IDENTITY),
        &Identity::new(SPAKE_HOST_IDENTITY),
    );
    let psk = spake_key(spake.finish(spake_message))?;
    let reply = HelloReply::PairChallenge {
        spake_message: host_spake_message,
    }
    .encode()?;
    respond(
        incoming,
        &reply,
        &psk,
        host_name,
        LinkError::WrongCode,
        RejectReason::WrongCode,
    )
    .await
}

/*
    Host side: answers a reconnect hello with the secret saved for that device. Returns
    `LinkError::AuthenticationFailed` when the phone holds another secret.
*/
pub async fn accept_resume(
    incoming: IncomingHello,
    device_secret: &[u8; DEVICE_SECRET_LEN],
    host_name: &str,
) -> Result<Session, LinkError> {
    if !matches!(incoming.kind, HelloKind::Resume { .. }) {
        return Err(LinkError::UnexpectedMessage);
    }
    let reply = HelloReply::ResumeReady.encode()?;
    respond(
        incoming,
        &reply,
        device_secret,
        host_name,
        LinkError::AuthenticationFailed,
        RejectReason::UnknownDevice,
    )
    .await
}

// Phone side: pairs with the code the user read off the PC.
pub async fn connect_pair(
    mut stream: TcpStream,
    code: &PairingCode,
    device_name: &str,
) -> Result<Session, LinkError> {
    check_name(device_name)?;
    stream.set_nodelay(true)?;
    let (spake, phone_spake_message) = Spake2::<Ed25519Group>::start_a(
        &Password::new(code.as_str().as_bytes()),
        &Identity::new(SPAKE_PHONE_IDENTITY),
        &Identity::new(SPAKE_HOST_IDENTITY),
    );
    let hello = HelloRequest::Pair {
        spake_message: phone_spake_message,
    }
    .encode()?;
    write_frame(&mut stream, &hello).await?;
    let (reply_raw, reply) = read_reply(&mut stream).await?;
    let HelloReply::PairChallenge { spake_message } = reply else {
        return Err(LinkError::UnexpectedMessage);
    };
    let psk = spake_key(spake.finish(&spake_message))?;
    initiate(stream, &hello, &reply_raw, &psk, device_name).await
}

// Phone side: reconnects with the secret saved at pairing.
pub async fn connect_resume(
    mut stream: TcpStream,
    device_id: DeviceId,
    device_secret: &[u8; DEVICE_SECRET_LEN],
    device_name: &str,
) -> Result<Session, LinkError> {
    check_name(device_name)?;
    stream.set_nodelay(true)?;
    let hello = HelloRequest::Resume { device_id }.encode()?;
    write_frame(&mut stream, &hello).await?;
    let (reply_raw, reply) = read_reply(&mut stream).await?;
    if reply != HelloReply::ResumeReady {
        return Err(LinkError::UnexpectedMessage);
    }
    initiate(stream, &hello, &reply_raw, device_secret, device_name).await
}

async fn read_reply(stream: &mut TcpStream) -> Result<(Vec<u8>, HelloReply), LinkError> {
    let mut raw = Vec::new();
    read_frame(stream, &mut raw, MAX_MESSAGE_LEN).await?;
    match HelloReply::decode(&raw)? {
        HelloReply::Rejected(reason) => Err(LinkError::Rejected(reason)),
        reply => Ok((raw, reply)),
    }
}

async fn initiate(
    mut stream: TcpStream,
    hello: &[u8],
    reply: &[u8],
    psk: &[u8; DEVICE_SECRET_LEN],
    device_name: &str,
) -> Result<Session, LinkError> {
    let mut noise = build_noise(hello, reply, psk, Role::Initiator)?;
    let mut buffer = [0u8; MAX_HANDSHAKE_LEN];
    let length = noise.write_message(device_name.as_bytes(), &mut buffer)?;
    write_frame(&mut stream, &buffer[..length]).await?;

    let mut answer = Vec::new();
    read_frame(&mut stream, &mut answer, MAX_HANDSHAKE_LEN).await?;
    if answer.len() < MIN_NOISE_REPLY_LEN {
        // Shorter than any Noise reply, so it can only be a refusal from the host.
        return match HelloReply::decode(&answer)? {
            HelloReply::Rejected(RejectReason::WrongCode) => Err(LinkError::WrongCode),
            HelloReply::Rejected(RejectReason::UnknownDevice) => {
                Err(LinkError::AuthenticationFailed)
            }
            HelloReply::Rejected(reason) => Err(LinkError::Rejected(reason)),
            _ => Err(LinkError::UnexpectedMessage),
        };
    }
    let mut payload = [0u8; MAX_HANDSHAKE_LEN];
    let length = noise
        .read_message(&answer, &mut payload)
        .map_err(|_| LinkError::AuthenticationFailed)?;
    let host_name = parse_name(&payload[..length])?;
    let transport = noise.into_stateless_transport_mode()?;
    let (read_half, write_half) = stream.into_split();
    Ok(Session::new(read_half, write_half, transport, host_name))
}

async fn respond(
    incoming: IncomingHello,
    reply: &[u8],
    psk: &[u8; DEVICE_SECRET_LEN],
    host_name: &str,
    auth_error: LinkError,
    auth_reject: RejectReason,
) -> Result<Session, LinkError> {
    check_name(host_name)?;
    let IncomingHello {
        mut stream,
        raw: hello,
        ..
    } = incoming;
    write_frame(&mut stream, reply).await?;

    let mut noise = build_noise(&hello, reply, psk, Role::Responder)?;
    let mut first = Vec::new();
    read_frame(&mut stream, &mut first, MAX_HANDSHAKE_LEN).await?;
    let mut payload = [0u8; MAX_HANDSHAKE_LEN];
    let Ok(length) = noise.read_message(&first, &mut payload) else {
        // Best effort: the phone shows a clearer message if this arrives, but the result stands.
        let refusal = HelloReply::Rejected(auth_reject).encode()?;
        if write_frame(&mut stream, &refusal).await.is_ok() {
            let _closed = stream.shutdown().await;
        }
        return Err(auth_error);
    };
    let device_name = parse_name(&payload[..length])?;

    let mut buffer = [0u8; MAX_HANDSHAKE_LEN];
    let length = noise.write_message(host_name.as_bytes(), &mut buffer)?;
    write_frame(&mut stream, &buffer[..length]).await?;
    let transport = noise.into_stateless_transport_mode()?;
    let (read_half, write_half) = stream.into_split();
    Ok(Session::new(read_half, write_half, transport, device_name))
}

enum Role {
    Initiator,
    Responder,
}

// The prologue binds the unencrypted hello and reply into the handshake, so neither can be altered.
fn build_noise(
    hello: &[u8],
    reply: &[u8],
    psk: &[u8; DEVICE_SECRET_LEN],
    role: Role,
) -> Result<HandshakeState, LinkError> {
    let hello_length =
        u16::try_from(hello.len()).map_err(|_| LinkError::FrameTooLong(hello.len()))?;
    let mut prologue = Vec::with_capacity(PROLOGUE_LABEL.len() + 2 + hello.len() + reply.len());
    prologue.extend_from_slice(PROLOGUE_LABEL);
    prologue.extend_from_slice(&PROTOCOL_VERSION.to_be_bytes());
    prologue.extend_from_slice(&hello_length.to_be_bytes());
    prologue.extend_from_slice(hello);
    prologue.extend_from_slice(reply);

    let params = NOISE_PATTERN
        .parse()
        .map_err(|error: snow::Error| LinkError::from(error))?;
    let builder = Builder::new(params).prologue(&prologue)?.psk(0, psk)?;
    let state = match role {
        Role::Initiator => builder.build_initiator()?,
        Role::Responder => builder.build_responder()?,
    };
    Ok(state)
}

fn spake_key(result: Result<Vec<u8>, spake2::Error>) -> Result<[u8; DEVICE_SECRET_LEN], LinkError> {
    let key =
        result.map_err(|error| LinkError::Crypto(format!("pairing exchange failed: {error:?}")))?;
    key.try_into()
        .map_err(|_| LinkError::Crypto("pairing key has the wrong length".into()))
}

fn check_name(name: &str) -> Result<(), LinkError> {
    if is_valid_name(name) {
        Ok(())
    } else {
        Err(LinkError::InvalidName)
    }
}

fn parse_name(bytes: &[u8]) -> Result<String, LinkError> {
    let name = std::str::from_utf8(bytes).map_err(|_| LinkError::InvalidName)?;
    check_name(name)?;
    Ok(name.to_owned())
}
