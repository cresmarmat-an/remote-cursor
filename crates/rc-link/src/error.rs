use rc_protocol::{DecodeError, RejectReason};

#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error("network error: {0}")]
    Io(#[from] std::io::Error),
    #[error("the other side closed the connection")]
    Closed,
    #[error("received a frame of {0} bytes, which is over the limit")]
    FrameTooLong(usize),
    #[error("received a bad message: {0}")]
    Protocol(#[from] DecodeError),
    #[error("received a message that does not fit this point of the conversation")]
    UnexpectedMessage,
    #[error("encryption failed: {0}")]
    Crypto(String),
    #[error("the pairing code did not match")]
    WrongCode,
    #[error("the saved pairing is no longer valid")]
    AuthenticationFailed,
    #[error("the PC refused the connection: {0:?}")]
    Rejected(RejectReason),
    #[error("the device name is empty, too long or has control characters")]
    InvalidName,
    #[error("the session sent more messages than it can number")]
    NonceExhausted,
}

impl From<snow::Error> for LinkError {
    fn from(error: snow::Error) -> Self {
        LinkError::Crypto(error.to_string())
    }
}
