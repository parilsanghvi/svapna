//! Newline-delimited JSON framing (W1, W2, K12).

use std::fmt;
use std::io;

use serde::Serialize;
use svapna_protocol::MAX_LINE_BYTES;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// How much the reader asks for per read.
const READ_CHUNK: usize = 64 * 1024;

/// Why a line could not be read.
#[derive(Debug)]
pub enum FrameError {
    /// More than the limit was buffered without a newline (W2, K12).
    TooLong,
    /// The line is not valid UTF-8 (W2).
    InvalidUtf8,
    /// The pipe failed.
    Io(io::Error),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => f.write_str("line too long"),
            Self::InvalidUtf8 => f.write_str("line is not valid UTF-8"),
            Self::Io(e) => write!(f, "pipe error: {e}"),
        }
    }
}

impl std::error::Error for FrameError {}

/// Reads `\n`-terminated lines of at most a byte limit (16 MiB by default,
/// not counting the `\n`).
///
/// [`LineReader::next_line`] is cancel safe: partial input stays buffered in
/// the reader, so it can be used in `tokio::select!`.
#[derive(Debug)]
pub struct LineReader<R> {
    inner: R,
    buf: Vec<u8>,
    scanned: usize,
    limit: usize,
}

impl<R: AsyncRead + Unpin> LineReader<R> {
    /// A reader with the protocol's limit, [`MAX_LINE_BYTES`].
    pub fn new(inner: R) -> Self {
        Self::with_limit(inner, MAX_LINE_BYTES)
    }

    /// A reader with a custom limit in bytes.
    pub fn with_limit(inner: R, limit: usize) -> Self {
        Self {
            inner,
            buf: Vec::new(),
            scanned: 0,
            limit,
        }
    }

    /// The next line, without its `\n`. `Ok(None)` at end of input (a
    /// partial last line without `\n` is dropped).
    ///
    /// # Errors
    ///
    /// [`FrameError::TooLong`] as soon as more than the limit is buffered
    /// without a newline; [`FrameError::InvalidUtf8`] for a line that is not
    /// UTF-8; [`FrameError::Io`] if the read fails. After an error the
    /// connection should be closed.
    pub async fn next_line(&mut self) -> Result<Option<String>, FrameError> {
        loop {
            if let Some(rel) = self.buf[self.scanned..].iter().position(|&b| b == b'\n') {
                let end = self.scanned + rel;
                if end > self.limit {
                    return Err(FrameError::TooLong);
                }
                let mut line: Vec<u8> = self.buf.drain(..=end).collect();
                line.pop();
                self.scanned = 0;
                return String::from_utf8(line)
                    .map(Some)
                    .map_err(|_| FrameError::InvalidUtf8);
            }
            self.scanned = self.buf.len();
            if self.buf.len() > self.limit {
                return Err(FrameError::TooLong);
            }
            self.buf.reserve(READ_CHUNK);
            match self.inner.read_buf(&mut self.buf).await {
                Ok(0) => return Ok(None),
                Ok(_) => {}
                Err(e) if is_closed(&e) => return Ok(None),
                Err(e) => return Err(FrameError::Io(e)),
            }
        }
    }

    /// The wrapped reader.
    pub fn get_mut(&mut self) -> &mut R {
        &mut self.inner
    }
}

/// True for the errors a pipe reports when the other end has gone, which
/// count as end of input.
fn is_closed(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::BrokenPipe
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
    )
}

/// Writes one message as a JSON line and flushes it.
///
/// # Errors
///
/// Fails if the message cannot be serialised or the write fails.
pub async fn write_message<W, T>(writer: &mut W, message: &T) -> io::Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize + ?Sized,
{
    let mut bytes = serde_json::to_vec(message)
        .map_err(|_| io::Error::other("message could not be serialised"))?;
    bytes.push(b'\n');
    writer.write_all(&bytes).await?;
    writer.flush().await
}
