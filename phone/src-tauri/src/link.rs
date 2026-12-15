use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rc_link::{connect_pair, connect_resume, LinkError, PairingCode, Session};
use rc_protocol::{
    encode_hex, ClientMessage, DeviceId, HostMessage, InputEvent, LockKeys, Notice, PairGrant,
    RejectReason, DEVICE_SECRET_LEN,
};
use serde::Serialize;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{interval, timeout, Instant, MissedTickBehavior};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(6);
// Keeps the PC from closing an idle session and measures the round trip.
const PING_INTERVAL: Duration = Duration::from_secs(2);
const PONG_TIMEOUT: Duration = Duration::from_secs(6);
/*
    Input waiting to be sent. At one batch per screen frame this holds several seconds of
    input; filling it means the network has stalled and the session is closed.
*/
const OUTGOING_CAPACITY: usize = 1024;
// Most messages encrypted before one flush, so a burst never delays the first byte long.
const MAX_BATCH: usize = 64;
// Most events accepted from the screen in one call.
pub const MAX_EVENTS_PER_CALL: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkState {
    Connecting,
    Connected,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    WrongCode,
    PairingLocked,
    // The PC no longer has this phone on its list; pairing again fixes it.
    Forgotten,
    VersionMismatch,
    Unreachable,
    // The connection worked and then dropped.
    Lost,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkFailure {
    pub kind: FailureKind,
    pub message: String,
}

impl LinkFailure {
    pub fn new(kind: FailureKind, message: impl Into<String>) -> LinkFailure {
        LinkFailure {
            kind,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkStateEvent {
    pub state: LinkState,
    pub host_id: Option<String>,
    pub host_name: Option<String>,
    pub failure: Option<LinkFailure>,
}

// Where the link reports what happens; the app forwards these to the screen.
pub trait LinkEvents: Send + Sync + 'static {
    fn state(&self, event: LinkStateEvent);
    fn round_trip(&self, millis: f64);
    fn notice(&self, notice: Notice);
    fn lock_keys(&self, locks: LockKeys);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    #[error("not connected to a PC")]
    NotConnected,
    #[error("the input was not valid")]
    Invalid,
    #[error("too many events at once")]
    TooMany,
    #[error("the connection stalled")]
    Stalled,
}

// The credentials a phone needs to reconnect to a paired PC.
pub struct Resume<'a> {
    pub host_id: [u8; 16],
    pub host_name: &'a str,
    pub device_id: DeviceId,
    pub secret: &'a [u8; DEVICE_SECRET_LEN],
}

struct Active {
    generation: u64,
    host_id: [u8; 16],
    host_name: String,
    outgoing: mpsc::Sender<ClientMessage>,
    cancel: Option<oneshot::Sender<()>>,
}

/*
    The phone's one connection to a PC. Starting a new connection or disconnecting bumps a
    generation number, so a connection that finishes after it was replaced is dropped
    instead of taking over.
*/
pub struct Link {
    events: Arc<dyn LinkEvents>,
    generation: AtomicU64,
    active: Mutex<Option<Active>>,
}

impl Link {
    pub fn new(events: Arc<dyn LinkEvents>) -> Link {
        Link {
            events,
            generation: AtomicU64::new(0),
            active: Mutex::new(None),
        }
    }

    // Pairs with the code shown on the PC and stays connected. Returns what to save.
    pub async fn pair(
        self: &Arc<Self>,
        address: SocketAddr,
        code: &PairingCode,
        device_name: &str,
    ) -> Result<PairGrant, LinkFailure> {
        let generation = self.begin(None, None);
        let attempt = async {
            let stream = open(address).await?;
            let mut session = timeout(HANDSHAKE_TIMEOUT, connect_pair(stream, code, device_name))
                .await
                .map_err(|_elapsed| timed_out())?
                .map_err(describe)?;
            let first = timeout(HANDSHAKE_TIMEOUT, session.reader.recv_host())
                .await
                .map_err(|_elapsed| timed_out())?
                .map_err(describe)?;
            match first {
                HostMessage::PairGranted(grant) => Ok((session, grant)),
                _ => Err(LinkFailure::new(
                    FailureKind::Other,
                    "The PC answered in a way this app does not understand. Update both apps.",
                )),
            }
        };
        match attempt.await {
            Ok((session, grant)) => {
                self.install(generation, grant.host_id, grant.host_name.clone(), session)?;
                Ok(grant)
            }
            Err(failure) => Err(self.fail(generation, None, failure)),
        }
    }

    // Reconnects to a paired PC with its saved secret and stays connected.
    pub async fn resume(
        self: &Arc<Self>,
        address: SocketAddr,
        credentials: Resume<'_>,
        device_name: &str,
    ) -> Result<String, LinkFailure> {
        let host_id = credentials.host_id;
        let generation = self.begin(Some(host_id), Some(credentials.host_name));
        let attempt = async {
            let stream = open(address).await?;
            timeout(
                HANDSHAKE_TIMEOUT,
                connect_resume(
                    stream,
                    credentials.device_id,
                    credentials.secret,
                    device_name,
                ),
            )
            .await
            .map_err(|_elapsed| timed_out())?
            .map_err(describe)
        };
        match attempt.await {
            Ok(session) => {
                let host_name = session.peer_name.clone();
                self.install(generation, host_id, host_name.clone(), session)?;
                Ok(host_name)
            }
            Err(failure) => Err(self.fail(generation, Some(host_id), failure)),
        }
    }

    // Queues input for the PC in order. Checks every event before queuing any.
    pub fn send_input(&self, events: Vec<InputEvent>) -> Result<(), SendError> {
        if events.len() > MAX_EVENTS_PER_CALL {
            return Err(SendError::TooMany);
        }
        if !events.iter().all(InputEvent::is_valid) {
            return Err(SendError::Invalid);
        }
        let mut active = self.lock();
        let Some(current) = active.as_ref() else {
            return Err(SendError::NotConnected);
        };
        for event in events {
            match current.outgoing.try_send(ClientMessage::Input(event)) {
                Ok(()) => {}
                Err(mpsc::error::TrySendError::Closed(_)) => return Err(SendError::NotConnected),
                Err(mpsc::error::TrySendError::Full(_)) => {
                    let stalled = active.take();
                    drop(active);
                    self.close(
                        stalled,
                        Some(LinkFailure::new(
                            FailureKind::Lost,
                            "The connection to the PC stalled.",
                        )),
                    );
                    return Err(SendError::Stalled);
                }
            }
        }
        Ok(())
    }

    // Ends the current connection, or the one being made, at the user's request.
    pub fn disconnect(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        let previous = self.lock().take();
        if previous.is_some() {
            self.close(previous, None);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Active>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // Starts a new attempt, ending any current connection first.
    fn begin(&self, host_id: Option<[u8; 16]>, host_name: Option<&str>) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let previous = self.lock().take();
        if let Some(mut previous) = previous {
            if let Some(cancel) = previous.cancel.take() {
                // The session may be ending on its own; then nobody is listening.
                let _sent = cancel.send(());
            }
        }
        self.events.state(LinkStateEvent {
            state: LinkState::Connecting,
            host_id: host_id.map(|id| encode_hex(&id)),
            host_name: host_name.map(str::to_owned),
            failure: None,
        });
        generation
    }

    fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    fn fail(
        &self,
        generation: u64,
        host_id: Option<[u8; 16]>,
        failure: LinkFailure,
    ) -> LinkFailure {
        if self.is_current(generation) {
            self.events.state(LinkStateEvent {
                state: LinkState::Closed,
                host_id: host_id.map(|id| encode_hex(&id)),
                host_name: None,
                failure: Some(failure.clone()),
            });
        }
        failure
    }

    fn install(
        self: &Arc<Self>,
        generation: u64,
        host_id: [u8; 16],
        host_name: String,
        session: Session,
    ) -> Result<(), LinkFailure> {
        let (outgoing, outgoing_rx) = mpsc::channel(OUTGOING_CAPACITY);
        let (cancel, cancel_rx) = oneshot::channel();
        {
            let mut active = self.lock();
            // Checked under the lock, so a disconnect cannot slip in between.
            if !self.is_current(generation) {
                return Err(LinkFailure::new(
                    FailureKind::Other,
                    "The connection was replaced by another one.",
                ));
            }
            *active = Some(Active {
                generation,
                host_id,
                host_name: host_name.clone(),
                outgoing,
                cancel: Some(cancel),
            });
        }
        self.events.state(LinkStateEvent {
            state: LinkState::Connected,
            host_id: Some(encode_hex(&host_id)),
            host_name: Some(host_name),
            failure: None,
        });
        let events = Arc::clone(&self.events);
        let ended = run_session(session, outgoing_rx, cancel_rx, events);
        // The task holds the link only while the session runs, so there is no cycle.
        let link = Arc::clone(self);
        tokio::spawn(async move {
            let failure = ended.await;
            link.finished(generation, failure);
        });
        Ok(())
    }

    // Called when a session task ends; reports it unless it was already replaced.
    fn finished(&self, generation: u64, failure: Option<LinkFailure>) {
        let ended = {
            let mut active = self.lock();
            if active.as_ref().map(|current| current.generation) != Some(generation) {
                return;
            }
            active.take()
        };
        self.close(ended, failure);
    }

    fn close(&self, ended: Option<Active>, failure: Option<LinkFailure>) {
        let Some(mut ended) = ended else {
            return;
        };
        if let Some(cancel) = ended.cancel.take() {
            let _sent = cancel.send(());
        }
        self.events.state(LinkStateEvent {
            state: LinkState::Closed,
            host_id: Some(encode_hex(&ended.host_id)),
            host_name: Some(ended.host_name),
            failure,
        });
    }
}

async fn open(address: SocketAddr) -> Result<TcpStream, LinkFailure> {
    match timeout(CONNECT_TIMEOUT, TcpStream::connect(address)).await {
        Ok(Ok(stream)) => Ok(stream),
        Ok(Err(_)) | Err(_) => Err(unreachable_pc()),
    }
}

fn unreachable_pc() -> LinkFailure {
    LinkFailure::new(
        FailureKind::Unreachable,
        "Could not reach the PC. Check that Remote Cursor is open on it and that both are on the same Wi-Fi.",
    )
}

fn timed_out() -> LinkFailure {
    LinkFailure::new(
        FailureKind::Unreachable,
        "The PC took too long to answer. Try again.",
    )
}

// Turns a link error into a sentence for the phone screen.
pub fn describe(error: LinkError) -> LinkFailure {
    match error {
        LinkError::WrongCode => LinkFailure::new(
            FailureKind::WrongCode,
            "That code did not match. The PC now shows a new code; type that one.",
        ),
        LinkError::Rejected(RejectReason::WrongCode) => LinkFailure::new(
            FailureKind::WrongCode,
            "That code did not match. The PC now shows a new code; type that one.",
        ),
        LinkError::Rejected(RejectReason::PairingLocked) => LinkFailure::new(
            FailureKind::PairingLocked,
            "Pairing is paused on the PC after too many wrong codes. Press New code on the PC, then try again.",
        ),
        LinkError::Rejected(RejectReason::UnknownDevice) | LinkError::AuthenticationFailed => {
            LinkFailure::new(
                FailureKind::Forgotten,
                "This PC no longer has this phone on its list. Pair again with the code on the PC.",
            )
        }
        LinkError::Rejected(RejectReason::VersionMismatch { .. }) => LinkFailure::new(
            FailureKind::VersionMismatch,
            "The PC runs another version of Remote Cursor. Update both apps to the same version.",
        ),
        LinkError::InvalidName => LinkFailure::new(
            FailureKind::Other,
            "The phone name is empty or too long. Change it in Settings.",
        ),
        LinkError::Io(_) | LinkError::Closed => unreachable_pc(),
        other => LinkFailure::new(FailureKind::Other, format!("The connection failed: {other}.")),
    }
}

/*
    Runs one connected session until it fails or is cancelled. Returns why it ended, or
    `None` when the user ended it. Input goes out in batches: everything waiting is
    encrypted, then flushed with one write.
*/
async fn run_session(
    session: Session,
    mut outgoing: mpsc::Receiver<ClientMessage>,
    mut cancel: oneshot::Receiver<()>,
    events: Arc<dyn LinkEvents>,
) -> Option<LinkFailure> {
    let Session {
        mut reader,
        mut writer,
        ..
    } = session;
    let (incoming_tx, mut incoming) = mpsc::channel(16);
    let reader_task = tokio::spawn(async move {
        loop {
            let received = reader.recv_host().await;
            let failed = received.is_err();
            if incoming_tx.send(received).await.is_err() || failed {
                break;
            }
        }
    });

    let mut ticker = interval(PING_INTERVAL);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut next_ping: u32 = 0;
    let mut waiting_pong: Option<(u32, Instant)> = None;

    let outcome = loop {
        tokio::select! {
            _ = &mut cancel => break None,
            message = outgoing.recv() => {
                let Some(message) = message else { break None };
                if let Err(error) = send_batch(&mut writer, message, &mut outgoing).await {
                    break Some(lost(error));
                }
            }
            _ = ticker.tick() => {
                if let Some((_, sent_at)) = waiting_pong {
                    if sent_at.elapsed() > PONG_TIMEOUT {
                        break Some(LinkFailure::new(FailureKind::Lost, "The PC stopped answering."));
                    }
                    continue;
                }
                next_ping = next_ping.wrapping_add(1);
                if let Err(error) = writer.send_client(&ClientMessage::Ping { id: next_ping }).await {
                    break Some(lost(error));
                }
                waiting_pong = Some((next_ping, Instant::now()));
            }
            received = incoming.recv() => {
                match received {
                    Some(Ok(HostMessage::Pong { id })) => {
                        if let Some((expected, sent_at)) = waiting_pong {
                            if expected == id {
                                events.round_trip(sent_at.elapsed().as_secs_f64() * 1000.0);
                                waiting_pong = None;
                            }
                        }
                    }
                    Some(Ok(HostMessage::Notice(notice))) => events.notice(notice),
                    Some(Ok(HostMessage::LockKeys(locks))) => events.lock_keys(locks),
                    Some(Ok(HostMessage::PairGranted(_))) => {}
                    Some(Err(error)) => break Some(lost(error)),
                    None => break Some(LinkFailure::new(FailureKind::Lost, "The PC closed the connection.")),
                }
            }
        }
    };
    reader_task.abort();
    // The PC releases held keys and buttons when the connection ends, however it ends.
    let _closed = writer.shutdown().await;
    outcome
}

async fn send_batch(
    writer: &mut rc_link::SessionWriter,
    first: ClientMessage,
    outgoing: &mut mpsc::Receiver<ClientMessage>,
) -> Result<(), LinkError> {
    writer.queue_client(&first).await?;
    for _ in 1..MAX_BATCH {
        let Ok(next) = outgoing.try_recv() else {
            break;
        };
        writer.queue_client(&next).await?;
    }
    writer.flush().await
}

fn lost(error: LinkError) -> LinkFailure {
    match error {
        LinkError::Closed => LinkFailure::new(FailureKind::Lost, "The PC closed the connection."),
        LinkError::Io(_) => {
            LinkFailure::new(FailureKind::Lost, "The connection to the PC dropped.")
        }
        other => LinkFailure::new(
            FailureKind::Lost,
            format!("The connection failed: {other}."),
        ),
    }
}

#[cfg(test)]
mod tests {
    use rc_link::{accept_pair, accept_resume, read_hello, reject};
    use rc_protocol::{MouseButton, DEVICE_ID_LEN};
    use tokio::net::TcpListener;

    use super::*;

    #[derive(Default)]
    struct Recorded {
        states: Vec<LinkStateEvent>,
        round_trips: usize,
        notices: Vec<Notice>,
        locks: Vec<LockKeys>,
    }

    #[derive(Default)]
    struct RecordingEvents(Mutex<Recorded>);

    impl RecordingEvents {
        fn states(&self) -> Vec<LinkState> {
            self.0
                .lock()
                .expect("lock")
                .states
                .iter()
                .map(|event| event.state)
                .collect()
        }
    }

    impl LinkEvents for RecordingEvents {
        fn state(&self, event: LinkStateEvent) {
            self.0.lock().expect("lock").states.push(event);
        }

        fn round_trip(&self, _millis: f64) {
            self.0.lock().expect("lock").round_trips += 1;
        }

        fn notice(&self, notice: Notice) {
            self.0.lock().expect("lock").notices.push(notice);
        }

        fn lock_keys(&self, locks: LockKeys) {
            self.0.lock().expect("lock").locks.push(locks);
        }
    }

    const SECRET: [u8; DEVICE_SECRET_LEN] = [5; DEVICE_SECRET_LEN];
    const DEVICE: DeviceId = DeviceId([6; DEVICE_ID_LEN]);
    const HOST_ID: [u8; 16] = [4; 16];
    const CAPS_ON: LockKeys = LockKeys {
        caps_lock: true,
        num_lock: false,
        scroll_lock: false,
    };

    fn code() -> PairingCode {
        PairingCode::parse("123456").expect("code")
    }

    /*
        A stand-in PC: pairs or resumes one phone, sends a notice, answers pings and
        returns the input it received once the phone hangs up.
    */
    async fn fake_pc(listener: TcpListener) -> Vec<InputEvent> {
        let (stream, _) = listener.accept().await.expect("accept");
        let incoming = read_hello(stream).await.expect("hello");
        let mut session = if incoming.wants_pairing() {
            let mut session = accept_pair(incoming, &code(), "Desk PC")
                .await
                .expect("pair");
            let grant = PairGrant {
                device_id: DEVICE,
                device_secret: SECRET,
                host_id: HOST_ID,
                host_name: "Desk PC".into(),
            };
            session
                .writer
                .send_host(&HostMessage::PairGranted(grant))
                .await
                .expect("grant");
            session
        } else {
            accept_resume(incoming, &SECRET, "Desk PC")
                .await
                .expect("resume")
        };
        session
            .writer
            .send_host(&HostMessage::Notice(Notice::ElevatedWindow {
                active: true,
            }))
            .await
            .expect("notice");
        session
            .writer
            .send_host(&HostMessage::LockKeys(CAPS_ON))
            .await
            .expect("locks");
        let mut received = Vec::new();
        loop {
            match session.reader.recv_client().await {
                Ok(ClientMessage::Input(event)) => received.push(event),
                Ok(ClientMessage::Ping { id }) => {
                    let _sent = session.writer.send_host(&HostMessage::Pong { id }).await;
                }
                Err(_) => return received,
            }
        }
    }

    async fn open_listener() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
        let address = listener.local_addr().expect("address");
        (listener, address)
    }

    async fn wait_for(mut condition: impl FnMut() -> bool) {
        for _ in 0..300 {
            if condition() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("condition not met in time");
    }

    #[tokio::test]
    async fn pairs_sends_input_in_order_and_disconnects() {
        let (listener, address) = open_listener().await;
        let pc = tokio::spawn(fake_pc(listener));
        let events = Arc::new(RecordingEvents::default());
        let link = Arc::new(Link::new(Arc::clone(&events) as Arc<dyn LinkEvents>));

        let grant = link
            .pair(address, &code(), "Test Phone")
            .await
            .expect("pair");
        assert_eq!(grant.host_name, "Desk PC");
        let sent = vec![
            InputEvent::PointerMove { dx: 1, dy: -2 },
            InputEvent::Button {
                button: MouseButton::Left,
                pressed: true,
            },
            InputEvent::Button {
                button: MouseButton::Left,
                pressed: false,
            },
            InputEvent::Text {
                text: "héllo".into(),
            },
        ];
        link.send_input(sent.clone()).expect("send");
        let watched = Arc::clone(&events);
        wait_for(|| !watched.0.lock().expect("lock").locks.is_empty()).await;
        assert_eq!(events.0.lock().expect("lock").locks, [CAPS_ON]);

        link.disconnect();
        assert_eq!(pc.await.expect("pc"), sent);
        assert_eq!(
            events.states(),
            [
                LinkState::Connecting,
                LinkState::Connected,
                LinkState::Closed
            ]
        );
        let last = events
            .0
            .lock()
            .expect("lock")
            .states
            .last()
            .cloned()
            .expect("state");
        assert_eq!(last.failure, None);
        assert_eq!(link.send_input(Vec::new()), Err(SendError::NotConnected));
    }

    #[tokio::test]
    async fn resumes_and_measures_round_trip() {
        let (listener, address) = open_listener().await;
        let pc = tokio::spawn(fake_pc(listener));
        let events = Arc::new(RecordingEvents::default());
        let link = Arc::new(Link::new(Arc::clone(&events) as Arc<dyn LinkEvents>));
        let credentials = Resume {
            host_id: HOST_ID,
            host_name: "Desk PC",
            device_id: DEVICE,
            secret: &SECRET,
        };
        let name = link
            .resume(address, credentials, "Test Phone")
            .await
            .expect("resume");
        assert_eq!(name, "Desk PC");
        let watched = Arc::clone(&events);
        wait_for(|| watched.0.lock().expect("lock").round_trips > 0).await;
        link.disconnect();
        assert!(pc.await.expect("pc").is_empty());
    }

    #[tokio::test]
    async fn refused_resume_reads_as_forgotten() {
        let (listener, address) = open_listener().await;
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let incoming = read_hello(stream).await.expect("hello");
            reject(incoming, RejectReason::UnknownDevice)
                .await
                .expect("reject");
        });
        let events = Arc::new(RecordingEvents::default());
        let link = Arc::new(Link::new(Arc::clone(&events) as Arc<dyn LinkEvents>));
        let credentials = Resume {
            host_id: HOST_ID,
            host_name: "Desk PC",
            device_id: DEVICE,
            secret: &SECRET,
        };
        let failure = link
            .resume(address, credentials, "Test Phone")
            .await
            .expect_err("refused");
        assert_eq!(failure.kind, FailureKind::Forgotten);
        assert_eq!(events.states(), [LinkState::Connecting, LinkState::Closed]);
    }

    #[tokio::test]
    async fn wrong_code_and_unreachable_pc_are_told_apart() {
        let (listener, address) = open_listener().await;
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let incoming = read_hello(stream).await.expect("hello");
            let _refused = accept_pair(incoming, &code(), "Desk PC").await;
        });
        let link = Arc::new(Link::new(Arc::new(RecordingEvents::default())));
        let wrong = PairingCode::parse("654321").expect("code");
        let failure = link
            .pair(address, &wrong, "Test Phone")
            .await
            .expect_err("wrong code");
        assert_eq!(failure.kind, FailureKind::WrongCode);

        let (closed, address) = open_listener().await;
        drop(closed);
        let failure = link
            .pair(address, &code(), "Test Phone")
            .await
            .expect_err("nobody there");
        assert_eq!(failure.kind, FailureKind::Unreachable);
    }

    #[tokio::test]
    async fn invalid_input_is_refused_before_sending() {
        let link = Link::new(Arc::new(RecordingEvents::default()));
        let control = InputEvent::Text {
            text: "\u{7}".into(),
        };
        assert_eq!(link.send_input(vec![control]), Err(SendError::Invalid));
        let too_many = vec![InputEvent::PointerMove { dx: 1, dy: 1 }; MAX_EVENTS_PER_CALL + 1];
        assert_eq!(link.send_input(too_many), Err(SendError::TooMany));
    }
}
