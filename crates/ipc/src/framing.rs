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

/// Reads `\n`-terminated lines up to a byte limit (16 MiB by default); `next_line` is cancel safe.
#[derive(Debug)]
pub struct LineReader<R> {
    inner: R,
    buf: Vec<u8>,
    /// Where the next line starts in `buf`; the bytes before it are consumed.
    head: usize,
    /// `buf[head..scanned]` holds no `\n`.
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
            head: 0,
            scanned: 0,
            limit,
        }
    }

    /// The next line without its `\n`; `Ok(None)` at end of input, dropping a partial last line.
    /// # Errors
    /// [`FrameError`] when over the limit, not UTF-8, or the read fails; then close the connection.
    pub async fn next_line(&mut self) -> Result<Option<String>, FrameError> {
        loop {
            if let Some(rel) = self.buf[self.scanned..].iter().position(|&b| b == b'\n') {
                let end = self.scanned + rel;
                if end - self.head > self.limit {
                    return Err(FrameError::TooLong);
                }
                let start = self.head;
                self.head = end + 1;
                self.scanned = self.head;
                let line = std::str::from_utf8(&self.buf[start..end]).map(str::to_owned);
                self.compact();
                return line.map(Some).map_err(|_| FrameError::InvalidUtf8);
            }
            self.scanned = self.buf.len();
            if self.buf.len() - self.head > self.limit {
                return Err(FrameError::TooLong);
            }
            self.compact();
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

    /// Drops the consumed bytes once all are consumed or they pass one read chunk, so the buffer stays bounded (K12).
    fn compact(&mut self) {
        if self.head == self.buf.len() {
            self.buf.clear();
        } else if self.head >= READ_CHUNK {
            self.buf.drain(..self.head);
        } else {
            return;
        }
        self.scanned -= self.head;
        self.head = 0;
    }
}

#[cfg(feature = "test-support")]
impl<R> LineReader<R> {
    /// The buffer's capacity in bytes (test-only).
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.buf.capacity()
    }

    /// Where the next line starts in the buffer (test-only).
    #[must_use]
    pub fn head(&self) -> usize {
        self.head
    }

    /// How many bytes the buffer holds, consumed ones included (test-only).
    #[must_use]
    pub fn buffered(&self) -> usize {
        self.buf.len()
    }
}

/// True for pipe errors meaning the other end has gone, which count as end of input.
fn is_closed(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::BrokenPipe
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
    )
}

/// Writes one message as a JSON line and flushes it.
/// # Errors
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
