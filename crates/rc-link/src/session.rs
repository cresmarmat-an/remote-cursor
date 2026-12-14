use std::sync::Arc;

use rc_protocol::{
    decode_client_message, decode_host_message, encode, ClientMessage, HostMessage, MAX_MESSAGE_LEN,
};
use snow::StatelessTransportState;
use tokio::io::{AsyncWriteExt, BufReader, BufWriter};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

use crate::frame::{read_frame, write_frame};
use crate::LinkError;

// ChaCha20-Poly1305 adds a 16-byte tag to every message.
const TAG_LEN: usize = 16;
const MAX_CIPHERTEXT_LEN: usize = MAX_MESSAGE_LEN + TAG_LEN;

// An established, encrypted connection, split so reading and writing can run in separate tasks.
pub struct Session {
    pub reader: SessionReader,
    pub writer: SessionWriter,
    // The name the other side gave during the handshake.
    pub peer_name: String,
}

pub struct SessionReader {
    stream: BufReader<OwnedReadHalf>,
    transport: Arc<StatelessTransportState>,
    next_nonce: u64,
    ciphertext: Vec<u8>,
    plaintext: Vec<u8>,
}

pub struct SessionWriter {
    stream: BufWriter<OwnedWriteHalf>,
    transport: Arc<StatelessTransportState>,
    next_nonce: u64,
    ciphertext: Vec<u8>,
}

impl Session {
    pub(crate) fn new(
        read_half: OwnedReadHalf,
        write_half: OwnedWriteHalf,
        transport: StatelessTransportState,
        peer_name: String,
    ) -> Session {
        let transport = Arc::new(transport);
        Session {
            reader: SessionReader {
                stream: BufReader::new(read_half),
                transport: Arc::clone(&transport),
                next_nonce: 0,
                ciphertext: Vec::with_capacity(MAX_CIPHERTEXT_LEN),
                plaintext: vec![0; MAX_MESSAGE_LEN],
            },
            writer: SessionWriter {
                stream: BufWriter::new(write_half),
                transport,
                next_nonce: 0,
                ciphertext: vec![0; MAX_CIPHERTEXT_LEN],
            },
            peer_name,
        }
    }
}

impl SessionReader {
    pub async fn recv_client(&mut self) -> Result<ClientMessage, LinkError> {
        let plaintext = self.recv_plaintext().await?;
        Ok(decode_client_message(plaintext)?)
    }

    pub async fn recv_host(&mut self) -> Result<HostMessage, LinkError> {
        let plaintext = self.recv_plaintext().await?;
        Ok(decode_host_message(plaintext)?)
    }

    async fn recv_plaintext(&mut self) -> Result<&[u8], LinkError> {
        read_frame(&mut self.stream, &mut self.ciphertext, MAX_CIPHERTEXT_LEN).await?;
        let nonce = take_nonce(&mut self.next_nonce)?;
        let length = self
            .transport
            .read_message(nonce, &self.ciphertext, &mut self.plaintext)
            .map_err(|_| LinkError::AuthenticationFailed)?;
        Ok(&self.plaintext[..length])
    }
}

impl SessionWriter {
    /*
        Encrypts a message into the write buffer without sending it. Call `flush` after
        queueing a batch so the batch leaves in as few packets as possible.
    */
    pub async fn queue_client(&mut self, message: &ClientMessage) -> Result<(), LinkError> {
        let plaintext = encode(message)?;
        self.queue_encoded(&plaintext).await
    }

    pub async fn queue_host(&mut self, message: &HostMessage) -> Result<(), LinkError> {
        let plaintext = encode(message)?;
        self.queue_encoded(&plaintext).await
    }

    pub async fn send_client(&mut self, message: &ClientMessage) -> Result<(), LinkError> {
        self.queue_client(message).await?;
        self.flush().await
    }

    pub async fn send_host(&mut self, message: &HostMessage) -> Result<(), LinkError> {
        self.queue_host(message).await?;
        self.flush().await
    }

    pub async fn flush(&mut self) -> Result<(), LinkError> {
        self.stream.flush().await?;
        Ok(())
    }

    // Closes the sending side so the peer sees a clean end of stream.
    pub async fn shutdown(&mut self) -> Result<(), LinkError> {
        self.stream.shutdown().await?;
        Ok(())
    }

    async fn queue_encoded(&mut self, plaintext: &[u8]) -> Result<(), LinkError> {
        let nonce = take_nonce(&mut self.next_nonce)?;
        let length = self
            .transport
            .write_message(nonce, plaintext, &mut self.ciphertext)?;
        write_frame(&mut self.stream, &self.ciphertext[..length]).await
    }
}

fn take_nonce(next: &mut u64) -> Result<u64, LinkError> {
    let nonce = *next;
    *next = next.checked_add(1).ok_or(LinkError::NonceExhausted)?;
    Ok(nonce)
}
