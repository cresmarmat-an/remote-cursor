use std::time::{Duration, Instant};

use rc_link::{
    accept_pair, accept_resume, connect_pair, connect_resume, read_hello, reject, LinkError,
    PairingCode, Session,
};
use rc_protocol::{
    ClientMessage, DeviceId, HostMessage, InputEvent, Notice, RejectReason, DEVICE_ID_LEN,
};
use tokio::net::{TcpListener, TcpStream};

const HOST_NAME: &str = "Test-PC";
const PHONE_NAME: &str = "Test Phone";

async fn listener() -> (TcpListener, std::net::SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    (listener, address)
}

async fn pair(
    host_code: &str,
    phone_code: &str,
) -> (Result<Session, LinkError>, Result<Session, LinkError>) {
    let (listener, address) = listener().await;
    let host_code = PairingCode::parse(host_code).expect("host code");
    let phone_code = PairingCode::parse(phone_code).expect("phone code");
    let host = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        let hello = read_hello(stream).await.expect("hello");
        assert!(hello.wants_pairing());
        accept_pair(hello, &host_code, HOST_NAME).await
    });
    let stream = TcpStream::connect(address).await.expect("connect");
    let phone = connect_pair(stream, &phone_code, PHONE_NAME).await;
    (host.await.expect("host task"), phone)
}

#[tokio::test]
async fn pairing_with_the_right_code_opens_a_session_both_ways() {
    let (host, phone) = pair("123456", "123456").await;
    let mut host = host.expect("host session");
    let mut phone = phone.expect("phone session");
    assert_eq!(host.peer_name, PHONE_NAME);
    assert_eq!(phone.peer_name, HOST_NAME);

    let events = [
        ClientMessage::Input(InputEvent::PointerMove { dx: 4, dy: -2 }),
        ClientMessage::Input(InputEvent::Text {
            text: "hello".into(),
        }),
        ClientMessage::Ping { id: 7 },
    ];
    for event in &events {
        phone.writer.queue_client(event).await.expect("queue");
    }
    phone.writer.flush().await.expect("flush");
    for event in &events {
        assert_eq!(&host.reader.recv_client().await.expect("recv"), event);
    }

    let notice = HostMessage::Notice(Notice::ElevatedWindow { active: true });
    host.writer.send_host(&notice).await.expect("send");
    assert_eq!(phone.reader.recv_host().await.expect("recv"), notice);
}

#[tokio::test]
async fn pairing_with_a_wrong_code_fails_on_both_sides() {
    let (host, phone) = pair("123456", "654321").await;
    assert!(
        matches!(host, Err(LinkError::WrongCode)),
        "host: {:?}",
        host.err()
    );
    assert!(
        matches!(phone, Err(LinkError::WrongCode)),
        "phone: {:?}",
        phone.err()
    );
}

async fn resume(
    host_secret: [u8; 32],
    phone_secret: [u8; 32],
) -> (Result<Session, LinkError>, Result<Session, LinkError>) {
    let (listener, address) = listener().await;
    let device_id = DeviceId([5; DEVICE_ID_LEN]);
    let host = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        let hello = read_hello(stream).await.expect("hello");
        assert_eq!(hello.resume_device(), Some(device_id));
        accept_resume(hello, &host_secret, HOST_NAME).await
    });
    let stream = TcpStream::connect(address).await.expect("connect");
    let phone = connect_resume(stream, device_id, &phone_secret, PHONE_NAME).await;
    (host.await.expect("host task"), phone)
}

#[tokio::test]
async fn resume_with_the_saved_secret_works() {
    let (host, phone) = resume([9; 32], [9; 32]).await;
    let mut host = host.expect("host session");
    let mut phone = phone.expect("phone session");
    phone
        .writer
        .send_client(&ClientMessage::Ping { id: 1 })
        .await
        .expect("send");
    assert_eq!(
        host.reader.recv_client().await.expect("recv"),
        ClientMessage::Ping { id: 1 }
    );
}

#[tokio::test]
async fn resume_with_another_secret_is_refused() {
    let (host, phone) = resume([9; 32], [8; 32]).await;
    assert!(matches!(host, Err(LinkError::AuthenticationFailed)));
    assert!(matches!(phone, Err(LinkError::AuthenticationFailed)));
}

#[tokio::test]
async fn host_refusals_reach_the_phone() {
    let (listener, address) = listener().await;
    let host = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        let hello = read_hello(stream).await.expect("hello");
        reject(hello, RejectReason::PairingLocked).await
    });
    let stream = TcpStream::connect(address).await.expect("connect");
    let code = PairingCode::parse("000000").expect("code");
    let phone = connect_pair(stream, &code, PHONE_NAME).await;
    host.await.expect("host task").expect("reject sent");
    assert!(matches!(
        phone,
        Err(LinkError::Rejected(RejectReason::PairingLocked))
    ));
}

#[tokio::test]
async fn invalid_device_names_are_refused_before_connecting() {
    let (_listener, address) = listener().await;
    let stream = TcpStream::connect(address).await.expect("connect");
    let code = PairingCode::parse("000000").expect("code");
    let result = connect_pair(stream, &code, "bad\nname").await;
    assert!(matches!(result, Err(LinkError::InvalidName)));
}

/*
    Measures what this crate adds to input latency: encrypt, frame, send over loopback TCP,
    decrypt and decode, for a ping and its pong. Wi-Fi adds its own round trip on top.
    Run with `cargo test -p rc-link --release -- --ignored --nocapture`.
*/
#[tokio::test]
#[ignore = "timing measurement, run on demand"]
async fn measure_round_trip_overhead() {
    const ROUNDS: u32 = 5000;
    let (host, phone) = pair("111111", "111111").await;
    let mut host = host.expect("host session");
    let mut phone = phone.expect("phone session");
    let echo = tokio::spawn(async move {
        while let Ok(ClientMessage::Ping { id }) = host.reader.recv_client().await {
            if host
                .writer
                .send_host(&HostMessage::Pong { id })
                .await
                .is_err()
            {
                break;
            }
        }
    });
    let mut samples = Vec::with_capacity(ROUNDS as usize);
    for id in 0..ROUNDS {
        let started = Instant::now();
        phone
            .writer
            .send_client(&ClientMessage::Ping { id })
            .await
            .expect("send");
        assert_eq!(
            phone.reader.recv_host().await.expect("recv"),
            HostMessage::Pong { id }
        );
        samples.push(started.elapsed());
    }
    drop(phone);
    echo.await.expect("echo task");
    samples.sort();
    let at = |fraction: f64| samples[((samples.len() - 1) as f64 * fraction) as usize];
    println!(
        "round trip over loopback, {ROUNDS} pings: p50 {:?}, p99 {:?}, max {:?}",
        at(0.5),
        at(0.99),
        at(1.0)
    );
    assert!(at(0.5) < Duration::from_millis(5));
}
