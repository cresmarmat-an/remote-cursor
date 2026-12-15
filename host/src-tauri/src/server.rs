use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rc_link::{
    accept_pair, accept_resume, read_hello, reject, LinkError, Session, SessionReader,
    SessionWriter,
};
use rc_protocol::{
    ClientMessage, DecodeError, DeviceId, DiscoveryProbe, DiscoveryReply, HostMessage, InputEvent,
    LockKeys, Notice, PairGrant, RejectReason, PROTOCOL_VERSION,
};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{interval, sleep_until, timeout, MissedTickBehavior};

use crate::pairing::AttemptOutcome;
use crate::repeat::{Repeater, SILENCE_LIMIT};
use crate::sink::{InputSink, SinkFactory, SystemProbe};
use crate::state::Shared;

// A phone has this long to finish the handshake after connecting.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(8);
// The phone pings every two seconds; silence this long means it is gone.
const IDLE_TIMEOUT: Duration = Duration::from_secs(10);
// How often to look at the window in front while a phone is connected.
const FOREGROUND_CHECK: Duration = Duration::from_millis(400);
// Decoded messages waiting for the session task.
const MESSAGE_QUEUE: usize = 256;

pub struct ServerConfig {
    pub bind_ip: IpAddr,
    pub session_port: u16,
    // `None` turns discovery off, for tests.
    pub discovery_port: Option<u16>,
}

pub struct Server {
    shared: Arc<Shared>,
    sinks: SinkFactory,
    probe: Arc<dyn SystemProbe>,
}

impl Server {
    pub fn new(
        shared: Arc<Shared>,
        sinks: SinkFactory,
        probe: Arc<dyn SystemProbe>,
    ) -> Arc<Server> {
        Arc::new(Server {
            shared,
            sinks,
            probe,
        })
    }

    /*
        Binds the session port (falling back to any free port when the preferred one is
        taken), starts discovery and accepts phones until the app exits. Returns the
        session port once listening, or the bind error.
    */
    pub async fn start(self: &Arc<Self>, config: ServerConfig) -> Result<u16, std::io::Error> {
        let listener = match TcpListener::bind((config.bind_ip, config.session_port)).await {
            Ok(listener) => listener,
            Err(_) => TcpListener::bind((config.bind_ip, 0)).await?,
        };
        let port = listener.local_addr()?.port();
        self.shared.update(|core| core.port = Some(port));

        if let Some(discovery_port) = config.discovery_port {
            match UdpSocket::bind((config.bind_ip, discovery_port)).await {
                Ok(socket) => {
                    tokio::spawn(Arc::clone(self).answer_discovery(socket));
                }
                Err(error) => {
                    self.shared.update(|core| {
                        core.discovery_error = Some(format!(
                            "Phones cannot find this PC on their own because UDP port {discovery_port} is busy ({error}). Enter the address on the phone instead."
                        ));
                    });
                }
            }
        }

        let server = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, peer)) => {
                        tokio::spawn(Arc::clone(&server).handle_connection(stream, peer));
                    }
                    // Accept errors are per-connection (for example a reset before accept); keep going.
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                }
            }
        });
        Ok(port)
    }

    async fn answer_discovery(self: Arc<Self>, socket: UdpSocket) {
        let mut buffer = [0u8; 512];
        loop {
            let (length, from) = match socket.recv_from(&mut buffer).await {
                Ok(received) => received,
                /*
                    Windows reports an earlier reply that bounced as an error on the next
                    receive (WSAECONNRESET). It says nothing about this socket, so go on.
                */
                Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => continue,
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
            };
            if DiscoveryProbe::decode(&buffer[..length]).is_none() {
                continue;
            }
            let reply = self.shared.read(|core| {
                core.port.map(|session_port| DiscoveryReply {
                    version: PROTOCOL_VERSION,
                    host_id: core.host_id(),
                    host_name: core.host_name.clone(),
                    session_port,
                })
            });
            let Some(Some(reply)) = reply else {
                continue;
            };
            if let Ok(packet) = reply.encode() {
                // A lost reply only means the phone asks again.
                let _sent = socket.send_to(&packet, from).await;
            }
        }
    }

    async fn handle_connection(self: Arc<Self>, stream: TcpStream, peer: SocketAddr) {
        let established = match timeout(HANDSHAKE_TIMEOUT, self.establish(stream)).await {
            Ok(Ok(established)) => established,
            Ok(Err(error)) => {
                if let Some(text) = describe_failure(&error, peer) {
                    self.shared.update(|core| core.note(text));
                }
                return;
            }
            Err(_) => return,
        };
        let (session, device_id) = established;
        self.run_session(session, device_id).await;
    }

    async fn establish(&self, stream: TcpStream) -> Result<(Session, DeviceId), LinkError> {
        let hello = read_hello(stream).await?;
        if let Some(version) = hello.other_version() {
            reject(
                hello,
                RejectReason::VersionMismatch {
                    host_version: PROTOCOL_VERSION,
                },
            )
            .await?;
            self.shared.update(|core| {
                core.note(format!(
                    "A phone with another version of Remote Cursor (protocol {version}) tried to connect. Update both apps to the same version."
                ))
            });
            return Err(LinkError::Rejected(RejectReason::VersionMismatch {
                host_version: PROTOCOL_VERSION,
            }));
        }
        let host_name = self
            .shared
            .read(|core| core.host_name.clone())
            .ok_or(LinkError::Closed)?;

        if let Some(device_id) = hello.resume_device() {
            let Some(secret) = self
                .shared
                .read(|core| core.device_secret(device_id))
                .flatten()
            else {
                reject(hello, RejectReason::UnknownDevice).await?;
                return Err(LinkError::Rejected(RejectReason::UnknownDevice));
            };
            let session = accept_resume(hello, &secret, &host_name).await?;
            return Ok((session, device_id));
        }

        let Some(code) = self.shared.read(|core| core.pairing_code()).flatten() else {
            reject(hello, RejectReason::PairingLocked).await?;
            return Err(LinkError::Rejected(RejectReason::PairingLocked));
        };
        let result = accept_pair(hello, &code, &host_name).await;
        let outcome = match &result {
            Ok(_) => AttemptOutcome::Paired,
            Err(LinkError::WrongCode) => AttemptOutcome::WrongCode,
            Err(_) => AttemptOutcome::Abandoned,
        };
        if let Some(Err(error)) = self.shared.update(|core| core.finish_pairing(outcome)) {
            return Err(error);
        }
        let mut session = result?;

        let added = self
            .shared
            .update(|core| core.add_device(&session.peer_name));
        let device = match added {
            Some(Ok(device)) => device,
            Some(Err(error)) => {
                self.shared
                    .update(|core| core.note(format!("Could not save the paired phone: {error}")));
                return Err(LinkError::Closed);
            }
            None => return Err(LinkError::Closed),
        };
        let grant = PairGrant {
            device_id: device.id,
            device_secret: device.secret,
            host_id: self
                .shared
                .read(|core| core.host_id())
                .ok_or(LinkError::Closed)?,
            host_name,
        };
        if let Err(error) = session
            .writer
            .send_host(&HostMessage::PairGranted(grant))
            .await
        {
            // The phone never got its secret, so the record would be useless.
            self.shared.update(|core| core.remove_device(device.id));
            return Err(error);
        }
        Ok((session, device.id))
    }

    async fn run_session(&self, session: Session, device_id: DeviceId) {
        let Session {
            reader,
            mut writer,
            peer_name,
        } = session;
        let (cancel_sender, mut cancel) = oneshot::channel();
        let Some(token) = self
            .shared
            .update(|core| core.begin_session(device_id, &peer_name, cancel_sender))
        else {
            return;
        };

        let (message_sender, mut messages) = mpsc::channel(MESSAGE_QUEUE);
        let reader_task = tokio::spawn(read_messages(reader, message_sender));
        let mut input = HeldInput((self.sinks)());
        let mut checks = interval(FOREGROUND_CHECK);
        checks.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut last_heard = Instant::now();
        let mut protected = false;
        let mut reported_input_error = false;
        let mut repeater = Repeater::new(self.probe.key_repeat());
        let mut locks = self.probe.lock_keys();
        let greeting = writer.send_host(&HostMessage::LockKeys(locks)).await;

        let reason = if let Err(error) = greeting {
            end_reason(&error)
        } else {
            loop {
                tokio::select! {
                    _ = &mut cancel => break "disconnected from this PC".to_owned(),
                    received = messages.recv() => {
                        let message = match received {
                            Some(Ok(message)) => message,
                            Some(Err(error)) => break end_reason(&error),
                            None => break "the connection closed".to_owned(),
                        };
                        last_heard = Instant::now();
                        match message {
                            ClientMessage::Ping { id } => {
                                if let Err(error) = writer.send_host(&HostMessage::Pong { id }).await {
                                    break end_reason(&error);
                                }
                            }
                            ClientMessage::Input(event) => {
                                if let Err(error) = input.0.apply(&event) {
                                    if !reported_input_error {
                                        reported_input_error = true;
                                        self.shared.update(|core| core.note(format!("Some input did not go through: {error}.")));
                                    }
                                }
                                repeater.observe(&event, last_heard);
                                if touches_keys(&event) {
                                    if let Err(error) = report_locks(&mut writer, self.probe.as_ref(), &mut locks).await {
                                        break end_reason(&error);
                                    }
                                }
                            }
                        }
                    }
                    () = sleep_until(repeat_deadline(&repeater)), if repeater.due().is_some() => {
                        // A phone that went quiet mid-press must not leave a key typing forever.
                        if last_heard.elapsed() > SILENCE_LIMIT {
                            repeater.stop();
                        } else if let Some(press) = repeater.fire(Instant::now()) {
                            // A failed repeat is reported by the press it repeats.
                            let _repeated = input.0.apply(&press);
                        }
                    }
                    _ = checks.tick() => {
                        if last_heard.elapsed() > IDLE_TIMEOUT {
                            break "the phone stopped answering".to_owned();
                        }
                        if let Err(error) = report_locks(&mut writer, self.probe.as_ref(), &mut locks).await {
                            break end_reason(&error);
                        }
                        let now_protected = self.probe.foreground_protected();
                        if now_protected != protected {
                            protected = now_protected;
                            self.shared.update(|core| core.protected_window = now_protected);
                            let notice = HostMessage::Notice(Notice::ElevatedWindow { active: now_protected });
                            if let Err(error) = writer.send_host(&notice).await {
                                break end_reason(&error);
                            }
                        }
                    }
                }
            }
        };
        reader_task.abort();
        drop(input);
        // Best effort: the phone may already be gone.
        let _closed = writer.shutdown().await;
        self.shared.update(|core| core.end_session(token, &reason));
    }
}

fn repeat_deadline(repeater: &Repeater) -> tokio::time::Instant {
    let due = repeater
        .due()
        .unwrap_or_else(|| Instant::now() + FOREGROUND_CHECK);
    tokio::time::Instant::from_std(due)
}

fn touches_keys(event: &InputEvent) -> bool {
    matches!(
        event,
        InputEvent::Key { .. } | InputEvent::KeyState { .. } | InputEvent::ReleaseAll
    )
}

// Tells the phone when a lock key changed, whoever pressed it.
async fn report_locks(
    writer: &mut SessionWriter,
    probe: &dyn SystemProbe,
    reported: &mut LockKeys,
) -> Result<(), LinkError> {
    let current = probe.lock_keys();
    if current == *reported {
        return Ok(());
    }
    *reported = current;
    writer.send_host(&HostMessage::LockKeys(current)).await
}

// Releases held keys and mouse buttons however the session ends.
struct HeldInput(Box<dyn InputSink>);

impl Drop for HeldInput {
    fn drop(&mut self) {
        // Nothing more can be done if Windows refuses the release; the next press resets it.
        let _released = self.0.release_all();
    }
}

/*
    Reads messages on its own task so the session can wait on other things without
    cancelling a half-read frame. A message with an out-of-range value is skipped rather
    than ending the session; anything else that fails ends it.
*/
async fn read_messages(
    mut reader: SessionReader,
    sender: mpsc::Sender<Result<ClientMessage, LinkError>>,
) {
    loop {
        let result = match reader.recv_client().await {
            Err(LinkError::Protocol(DecodeError::Invalid)) => continue,
            other => other,
        };
        let failed = result.is_err();
        if sender.send(result).await.is_err() || failed {
            return;
        }
    }
}

fn end_reason(error: &LinkError) -> String {
    match error {
        LinkError::Closed => "the phone closed the connection".to_owned(),
        LinkError::Io(_) => "the network connection dropped".to_owned(),
        other => other.to_string(),
    }
}

// Failures worth a line in the window; quiet ones such as port scans return `None`.
fn describe_failure(error: &LinkError, peer: SocketAddr) -> Option<String> {
    match error {
        LinkError::AuthenticationFailed => Some(format!(
            "A phone at {} used an old pairing. Pair it again with the code.",
            peer.ip()
        )),
        LinkError::Rejected(RejectReason::UnknownDevice) => Some(format!(
            "A phone at {} is not paired with this PC anymore. Pair it again with the code.",
            peer.ip()
        )),
        LinkError::Rejected(RejectReason::PairingLocked) => Some(format!(
            "Refused pairing from {} because pairing is paused.",
            peer.ip()
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use rc_link::{connect_pair, connect_resume, PairingCode};
    use rc_protocol::{Key, MouseButton};
    use rc_windows::RepeatTiming;

    use super::*;
    use crate::devices::{DeviceStore, LoadOutcome};
    use crate::pairing::PairingGate;
    use crate::sink::SinkError;
    use crate::state::Core;

    #[derive(Debug, Clone, PartialEq)]
    enum Recorded {
        Event(InputEvent),
        ReleaseAll,
    }

    type Log = Arc<Mutex<Vec<Recorded>>>;

    struct RecordingSink(Log);

    impl InputSink for RecordingSink {
        fn apply(&mut self, event: &InputEvent) -> Result<(), SinkError> {
            self.0
                .lock()
                .expect("log")
                .push(Recorded::Event(event.clone()));
            Ok(())
        }

        fn release_all(&mut self) -> Result<(), SinkError> {
            self.0.lock().expect("log").push(Recorded::ReleaseAll);
            Ok(())
        }
    }

    const TEST_REPEAT: RepeatTiming = RepeatTiming {
        delay: Duration::from_millis(40),
        interval: Duration::from_millis(15),
    };

    struct FixedProbe {
        protected: bool,
        locks: Arc<Mutex<LockKeys>>,
    }

    impl SystemProbe for FixedProbe {
        fn foreground_protected(&self) -> bool {
            self.protected
        }

        fn key_repeat(&self) -> RepeatTiming {
            TEST_REPEAT
        }

        fn lock_keys(&self) -> LockKeys {
            *self.locks.lock().expect("locks")
        }
    }

    struct Harness {
        shared: Arc<Shared>,
        log: Log,
        locks: Arc<Mutex<LockKeys>>,
        port: u16,
        _folder: TempFolder,
    }

    struct TempFolder(std::path::PathBuf);

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _removed = std::fs::remove_dir_all(&self.0);
        }
    }

    async fn start(protected: bool) -> Harness {
        let mut suffix = [0u8; 8];
        getrandom::fill(&mut suffix).expect("random");
        let folder =
            std::env::temp_dir().join(format!("rc-server-{}", rc_protocol::encode_hex(&suffix)));
        let store = match DeviceStore::load(&folder.join("devices.json")).expect("store") {
            LoadOutcome::Created(store) => store,
            _ => panic!("expected a new store"),
        };
        let core = Core::new("Test-PC".into(), store, PairingGate::new().expect("gate"));
        let shared = Arc::new(Shared::running(core, Box::new(|_| {})));
        let log: Log = Arc::default();
        let sink_log = Arc::clone(&log);
        let sinks: SinkFactory = Arc::new(move || Box::new(RecordingSink(Arc::clone(&sink_log))));
        let locks: Arc<Mutex<LockKeys>> = Arc::default();
        let probe = FixedProbe {
            protected,
            locks: Arc::clone(&locks),
        };
        let server = Server::new(Arc::clone(&shared), sinks, Arc::new(probe));
        let config = ServerConfig {
            bind_ip: IpAddr::from([127, 0, 0, 1]),
            session_port: 0,
            discovery_port: None,
        };
        let port = server.start(config).await.expect("start");
        Harness {
            shared,
            log,
            locks,
            port,
            _folder: TempFolder(folder),
        }
    }

    fn current_code(harness: &Harness) -> PairingCode {
        harness
            .shared
            .read(|core| core.pairing_code())
            .flatten()
            .expect("code")
    }

    async fn wait_for(mut condition: impl FnMut() -> bool) {
        for _ in 0..200 {
            if condition() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("condition not met in time");
    }

    #[tokio::test]
    async fn pairs_applies_input_and_releases_buttons_on_disconnect() {
        let harness = start(false).await;
        let stream = TcpStream::connect(("127.0.0.1", harness.port))
            .await
            .expect("connect");
        let mut session = connect_pair(stream, &current_code(&harness), "Test Phone")
            .await
            .expect("pair");
        let HostMessage::PairGranted(grant) = session.reader.recv_host().await.expect("grant")
        else {
            panic!("expected a pairing grant");
        };
        assert_eq!(grant.host_name, "Test-PC");
        expect_locks(&mut session, LockKeys::default()).await;

        let events = [
            InputEvent::PointerMove { dx: 3, dy: 4 },
            InputEvent::Button {
                button: MouseButton::Left,
                pressed: true,
            },
        ];
        for event in &events {
            session
                .writer
                .queue_client(&ClientMessage::Input(event.clone()))
                .await
                .expect("queue");
        }
        session
            .writer
            .send_client(&ClientMessage::Ping { id: 5 })
            .await
            .expect("ping");
        assert_eq!(
            session.reader.recv_host().await.expect("pong"),
            HostMessage::Pong { id: 5 }
        );
        drop(session);

        let log = Arc::clone(&harness.log);
        wait_for(|| log.lock().expect("log").contains(&Recorded::ReleaseAll)).await;
        let recorded = harness.log.lock().expect("log").clone();
        assert_eq!(
            recorded,
            vec![
                Recorded::Event(events[0].clone()),
                Recorded::Event(events[1].clone()),
                Recorded::ReleaseAll
            ]
        );

        // The phone can come back with the secret it was given.
        let stream = TcpStream::connect(("127.0.0.1", harness.port))
            .await
            .expect("connect");
        let mut session =
            connect_resume(stream, grant.device_id, &grant.device_secret, "Test Phone")
                .await
                .expect("resume");
        expect_locks(&mut session, LockKeys::default()).await;
        session
            .writer
            .send_client(&ClientMessage::Ping { id: 6 })
            .await
            .expect("ping");
        assert_eq!(
            session.reader.recv_host().await.expect("pong"),
            HostMessage::Pong { id: 6 }
        );
    }

    #[tokio::test]
    async fn wrong_codes_lock_pairing() {
        let harness = start(false).await;
        for _ in 0..crate::pairing::MAX_FAILURES {
            let right = current_code(&harness);
            let wrong_digits = format!(
                "{:06}",
                (right.as_str().parse::<u32>().expect("digits") + 1) % 1_000_000
            );
            let wrong = PairingCode::parse(&wrong_digits).expect("code");
            let stream = TcpStream::connect(("127.0.0.1", harness.port))
                .await
                .expect("connect");
            let result = connect_pair(stream, &wrong, "Guesser").await;
            assert!(
                matches!(result, Err(LinkError::WrongCode)),
                "{:?}",
                result.err()
            );
        }
        assert_eq!(
            harness.shared.read(|core| core.view().pairing_locked),
            Some(true)
        );
        let stream = TcpStream::connect(("127.0.0.1", harness.port))
            .await
            .expect("connect");
        let any = PairingCode::parse("000000").expect("code");
        let result = connect_pair(stream, &any, "Guesser").await;
        assert!(matches!(
            result,
            Err(LinkError::Rejected(RejectReason::PairingLocked))
        ));
    }

    #[tokio::test]
    async fn removed_phone_is_refused_and_disconnected() {
        let harness = start(false).await;
        let stream = TcpStream::connect(("127.0.0.1", harness.port))
            .await
            .expect("connect");
        let mut session = connect_pair(stream, &current_code(&harness), "Test Phone")
            .await
            .expect("pair");
        let HostMessage::PairGranted(grant) = session.reader.recv_host().await.expect("grant")
        else {
            panic!("expected a pairing grant");
        };
        expect_locks(&mut session, LockKeys::default()).await;
        let shared = Arc::clone(&harness.shared);
        wait_for(|| shared.read(|core| core.view().connected.is_some()) == Some(true)).await;

        harness
            .shared
            .update(|core| core.remove_device(grant.device_id))
            .expect("running")
            .expect("removed");
        assert!(matches!(
            session.reader.recv_host().await,
            Err(LinkError::Closed)
        ));

        let stream = TcpStream::connect(("127.0.0.1", harness.port))
            .await
            .expect("connect");
        let result =
            connect_resume(stream, grant.device_id, &grant.device_secret, "Test Phone").await;
        assert!(matches!(
            result,
            Err(LinkError::Rejected(RejectReason::UnknownDevice))
        ));
    }

    #[tokio::test]
    async fn protected_window_is_reported_to_the_phone() {
        let harness = start(true).await;
        let stream = TcpStream::connect(("127.0.0.1", harness.port))
            .await
            .expect("connect");
        let mut session = connect_pair(stream, &current_code(&harness), "Test Phone")
            .await
            .expect("pair");
        assert!(matches!(
            session.reader.recv_host().await.expect("grant"),
            HostMessage::PairGranted(_)
        ));
        expect_locks(&mut session, LockKeys::default()).await;
        assert_eq!(
            session.reader.recv_host().await.expect("notice"),
            HostMessage::Notice(Notice::ElevatedWindow { active: true })
        );
    }

    async fn expect_locks(session: &mut Session, expected: LockKeys) {
        assert_eq!(
            session.reader.recv_host().await.expect("locks"),
            HostMessage::LockKeys(expected)
        );
    }

    async fn paired_session(harness: &Harness) -> Session {
        let stream = TcpStream::connect(("127.0.0.1", harness.port))
            .await
            .expect("connect");
        let mut session = connect_pair(stream, &current_code(harness), "Test Phone")
            .await
            .expect("pair");
        assert!(matches!(
            session.reader.recv_host().await.expect("grant"),
            HostMessage::PairGranted(_)
        ));
        expect_locks(&mut session, LockKeys::default()).await;
        session
    }

    #[tokio::test]
    async fn lock_key_changes_reach_the_phone() {
        let harness = start(false).await;
        let mut session = paired_session(&harness).await;
        let caps_on = LockKeys {
            caps_lock: true,
            ..LockKeys::default()
        };
        *harness.locks.lock().expect("locks") = caps_on;
        expect_locks(&mut session, caps_on).await;
    }

    #[tokio::test]
    async fn held_key_repeats_until_released() {
        let harness = start(false).await;
        let mut session = paired_session(&harness).await;
        let down = InputEvent::KeyState {
            key: Key::Char('a'),
            pressed: true,
        };
        let up = InputEvent::KeyState {
            key: Key::Char('a'),
            pressed: false,
        };
        session
            .writer
            .send_client(&ClientMessage::Input(down.clone()))
            .await
            .expect("down");
        let log = Arc::clone(&harness.log);
        let count_down = move || {
            log.lock()
                .expect("log")
                .iter()
                .filter(|recorded| **recorded == Recorded::Event(down.clone()))
                .count()
        };
        let counter = count_down.clone();
        wait_for(move || counter() >= 3).await;
        session
            .writer
            .send_client(&ClientMessage::Input(up.clone()))
            .await
            .expect("up");
        let log = Arc::clone(&harness.log);
        wait_for(move || {
            log.lock()
                .expect("log")
                .contains(&Recorded::Event(up.clone()))
        })
        .await;
        let settled = count_down();
        tokio::time::sleep(TEST_REPEAT.delay * 3).await;
        assert_eq!(count_down(), settled);
        drop(session);
    }
}
