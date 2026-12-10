//! LSP transport layer: read/write JSON-RPC messages over byte streams.
//!
//! Uses the standard LSP Content-Length header framing over any async
//! `AsyncRead`/`AsyncWrite` stream. This implementation is stream-agnostic so
//! it can be used with stdio pipes, TCP sockets, or in-memory duplexes in
//! tests.

use serde::{Deserialize, Serialize};
use std::fmt;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

/// Maximum body size we will accept (16 MiB). Prevents a misbehaving server
/// from exhausting memory with a forged Content-Length.
const MAX_CONTENT_LENGTH: usize = 16 * 1024 * 1024;

/// Errors that can occur while reading or writing a framed message.
#[derive(Debug)]
pub enum TransportError {
    Io(std::io::Error),
    MissingContentLength,
    ContentLengthTooLarge(usize),
    InvalidHeader,
    Json(serde_json::Error),
    MissingContentType,
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::Io(e) => write!(f, "io error: {e}"),
            TransportError::MissingContentLength => write!(f, "missing Content-Length header"),
            TransportError::ContentLengthTooLarge(n) => {
                write!(f, "Content-Length {n} exceeds maximum")
            }
            TransportError::InvalidHeader => write!(f, "invalid header line"),
            TransportError::Json(e) => write!(f, "json error: {e}"),
            TransportError::MissingContentType => write!(f, "missing Content-Type header"),
        }
    }
}

impl std::error::Error for TransportError {}

impl From<std::io::Error> for TransportError {
    fn from(err: std::io::Error) -> Self {
        TransportError::Io(err)
    }
}

impl From<serde_json::Error> for TransportError {
    fn from(err: serde_json::Error) -> Self {
        TransportError::Json(err)
    }
}

/// Read one framed JSON-RPC message from `reader`.
pub async fn read_message<R: AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
) -> Result<String, TransportError> {
    let mut content_length: Option<usize> = None;

    loop {
        let mut header = String::new();
        let bytes_read = reader.read_line(&mut header).await?;
        if bytes_read == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "stream closed before message headers",
            )
            .into());
        }

        if header == "\r\n" || header == "\n" {
            break;
        }

        let header = header.trim_end();
        let Some((key, value)) = header.split_once(':') else {
            return Err(TransportError::InvalidHeader);
        };

        if key.eq_ignore_ascii_case("Content-Length") {
            let value = value.trim();
            content_length = Some(
                value
                    .parse::<usize>()
                    .map_err(|_| TransportError::InvalidHeader)?,
            );
        }
        // Content-Type is optional and ignored for now; LSP only requires
        // Content-Length.
    }

    let Some(length) = content_length else {
        return Err(TransportError::MissingContentLength);
    };

    if length > MAX_CONTENT_LENGTH {
        return Err(TransportError::ContentLengthTooLarge(length));
    }

    let mut body = vec![0u8; length];
    reader.read_exact(&mut body).await?;

    String::from_utf8(body).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "message body is not UTF-8").into()
    })
}

/// Write a framed JSON-RPC message to `writer`.
pub async fn write_message<W: AsyncWrite + Unpin>(
    writer: &mut W,
    body: &str,
) -> Result<(), TransportError> {
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    writer.write_all(header.as_bytes()).await?;
    writer.write_all(body.as_bytes()).await?;
    writer.flush().await?;
    Ok(())
}

/// Serialize a value and write it as a framed message.
pub async fn write_json<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    value: &T,
) -> Result<(), TransportError> {
    let body = serde_json::to_string(value)?;
    write_message(writer, &body).await
}

/// Read a framed message and deserialize it into a typed value.
pub async fn read_json<R: AsyncRead + Unpin, T: for<'de> Deserialize<'de>>(
    reader: &mut BufReader<R>,
) -> Result<T, TransportError> {
    let body = read_message(reader).await?;
    let value = serde_json::from_str(&body)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::BufReader;

    #[tokio::test]
    async fn reads_framed_message() {
        let body = r#"{"jsonrpc":"2.0","id":1}"#;
        let raw = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        let cursor = std::io::Cursor::new(raw.into_bytes());
        let mut reader = BufReader::new(cursor);
        let read = read_message(&mut reader).await.unwrap();
        assert_eq!(read, body);
    }

    #[tokio::test]
    async fn writes_framed_message() {
        let body = r#"{"jsonrpc":"2.0","id":1}"#;
        let mut out = Vec::new();
        write_message(&mut out, body).await.unwrap();
        let written = String::from_utf8(out).unwrap();
        assert_eq!(
            written,
            format!("Content-Length: {}\r\n\r\n{body}", body.len())
        );
    }

    #[tokio::test]
    async fn rejects_missing_content_length() {
        let raw = b"\r\n{\"jsonrpc\":\"2.0\"}";
        let cursor = std::io::Cursor::new(raw.to_vec());
        let mut reader = BufReader::new(cursor);
        let err = read_message(&mut reader).await.unwrap_err();
        assert!(matches!(err, TransportError::MissingContentLength));
    }

    #[tokio::test]
    async fn rejects_oversized_message() {
        let header = format!("Content-Length: {}\r\n\r\n", MAX_CONTENT_LENGTH + 1);
        let mut data = header.into_bytes();
        data.resize(data.len() + MAX_CONTENT_LENGTH + 1, b'x');
        let cursor = std::io::Cursor::new(data);
        let mut reader = BufReader::new(cursor);
        let err = read_message(&mut reader).await.unwrap_err();
        assert!(matches!(err, TransportError::ContentLengthTooLarge(_)));
    }
}
