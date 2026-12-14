use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::LinkError;

// Every frame on the wire is a big-endian u16 length followed by that many bytes.
pub(crate) async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    bytes: &[u8],
) -> Result<(), LinkError> {
    let length = u16::try_from(bytes.len()).map_err(|_| LinkError::FrameTooLong(bytes.len()))?;
    writer.write_all(&length.to_be_bytes()).await?;
    writer.write_all(bytes).await?;
    Ok(())
}

/*
    Reads one frame into `buffer`, replacing its contents. Frames longer than `limit` are
    refused before their body is read, so a peer cannot make us allocate much memory.
*/
pub(crate) async fn read_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
    buffer: &mut Vec<u8>,
    limit: usize,
) -> Result<(), LinkError> {
    let mut length_bytes = [0u8; 2];
    match reader.read_exact(&mut length_bytes).await {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
            return Err(LinkError::Closed)
        }
        Err(error) => return Err(error.into()),
    }
    let length = usize::from(u16::from_be_bytes(length_bytes));
    if length > limit {
        return Err(LinkError::FrameTooLong(length));
    }
    buffer.clear();
    buffer.resize(length, 0);
    match reader.read_exact(buffer).await {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Err(LinkError::Closed),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn round_trip_and_limits() {
        let (mut left, mut right) = tokio::io::duplex(1024);
        write_frame(&mut left, b"hello").await.expect("write");
        write_frame(&mut left, b"").await.expect("write empty");
        let mut buffer = Vec::new();
        read_frame(&mut right, &mut buffer, 16).await.expect("read");
        assert_eq!(buffer, b"hello");
        read_frame(&mut right, &mut buffer, 16)
            .await
            .expect("read empty");
        assert!(buffer.is_empty());

        write_frame(&mut left, &[0u8; 17])
            .await
            .expect("write long");
        assert!(matches!(
            read_frame(&mut right, &mut buffer, 16).await,
            Err(LinkError::FrameTooLong(17))
        ));
    }

    #[tokio::test]
    async fn closed_stream_reports_closed() {
        let (left, mut right) = tokio::io::duplex(64);
        drop(left);
        let mut buffer = Vec::new();
        assert!(matches!(
            read_frame(&mut right, &mut buffer, 16).await,
            Err(LinkError::Closed)
        ));
    }

    #[tokio::test]
    async fn truncated_body_reports_closed() {
        let (mut left, mut right) = tokio::io::duplex(64);
        left.write_all(&[0, 5, b'a']).await.expect("write");
        drop(left);
        let mut buffer = Vec::new();
        assert!(matches!(
            read_frame(&mut right, &mut buffer, 16).await,
            Err(LinkError::Closed)
        ));
    }

    #[tokio::test]
    async fn oversized_write_is_refused() {
        let (mut left, _right) = tokio::io::duplex(64);
        let too_long = vec![0u8; usize::from(u16::MAX) + 1];
        assert!(matches!(
            write_frame(&mut left, &too_long).await,
            Err(LinkError::FrameTooLong(_))
        ));
    }
}
