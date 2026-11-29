//! Opening a file as text, streamed (P1.4 R1, H25, H26).
//!
//! The first 8 KB decide: a UTF-8 BOM is dropped; a UTF-16 BOM (either byte
//! order) makes the file UTF-16 text, decoded to UTF-8 as it is read; with
//! no BOM, a NUL byte in the first 8 KB makes the file binary. Bytes that
//! are not valid UTF-8 are left for the line reader to decode lossily.

use std::io::{self, BufRead, BufReader, Read};

/// A NUL byte in this many first bytes makes a file binary (R1).
pub const BINARY_SNIFF_BYTES: usize = 8 * 1024;

/// What a file opened as text turned out to be.
pub enum TextFile {
    /// Text, as a stream of UTF-8 (or not-quite-UTF-8) bytes.
    Text(Box<dyn BufRead + Send>),
    /// A binary file.
    Binary,
}

/// Reads up to `n` bytes, fewer only at the end of the stream.
fn read_head(reader: &mut impl Read, n: usize) -> io::Result<Vec<u8>> {
    let mut head = Vec::with_capacity(n);
    reader.take(n as u64).read_to_end(&mut head)?;
    Ok(head)
}

/// Opens `reader` as text (H25, H26).
///
/// # Errors
///
/// Fails if the first bytes cannot be read.
pub fn open_text<R: Read + Send + 'static>(mut reader: R) -> io::Result<TextFile> {
    let head = read_head(&mut reader, BINARY_SNIFF_BYTES)?;
    let utf16 = match head.get(..2) {
        Some([0xFF, 0xFE]) => Some(false),
        Some([0xFE, 0xFF]) => Some(true),
        _ => None,
    };
    if let Some(big_endian) = utf16 {
        let rest = io::Cursor::new(head[2..].to_vec()).chain(reader);
        let decoded = Utf16Reader::new(rest, big_endian);
        return Ok(TextFile::Text(Box::new(BufReader::with_capacity(
            64 * 1024,
            decoded,
        ))));
    }
    let body = head.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&head);
    if body.contains(&0) {
        return Ok(TextFile::Binary);
    }
    let rest = io::Cursor::new(body.to_vec()).chain(reader);
    Ok(TextFile::Text(Box::new(BufReader::with_capacity(
        64 * 1024,
        rest,
    ))))
}

/// Decodes UTF-16 to UTF-8 as it reads. Unpaired surrogates become U+FFFD.
struct Utf16Reader<R> {
    inner: R,
    big_endian: bool,
    odd: Option<u8>,
    high: Option<u16>,
    out: Vec<u8>,
    pos: usize,
    done: bool,
}

impl<R: Read> Utf16Reader<R> {
    fn new(inner: R, big_endian: bool) -> Self {
        Self {
            inner,
            big_endian,
            odd: None,
            high: None,
            out: Vec::new(),
            pos: 0,
            done: false,
        }
    }

    fn push_char(&mut self, c: char) {
        let mut buf = [0u8; 4];
        self.out
            .extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
    }

    fn push_unit(&mut self, unit: u16) {
        if let Some(high) = self.high.take() {
            if (0xDC00..=0xDFFF).contains(&unit) {
                let c = 0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(unit) - 0xDC00);
                self.push_char(char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER));
                return;
            }
            self.push_char(char::REPLACEMENT_CHARACTER);
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            self.high = Some(unit);
        } else if (0xDC00..=0xDFFF).contains(&unit) {
            self.push_char(char::REPLACEMENT_CHARACTER);
        } else {
            self.push_char(char::from_u32(u32::from(unit)).unwrap_or(char::REPLACEMENT_CHARACTER));
        }
    }

    fn refill(&mut self) -> io::Result<()> {
        self.out.clear();
        self.pos = 0;
        let mut raw = [0u8; 16 * 1024];
        while self.out.is_empty() && !self.done {
            let n = self.inner.read(&mut raw)?;
            if n == 0 {
                self.done = true;
                if self.odd.take().is_some() || self.high.take().is_some() {
                    self.push_char(char::REPLACEMENT_CHARACTER);
                }
                break;
            }
            let mut bytes = &raw[..n];
            if let Some(first) = self.odd.take() {
                let unit = self.unit(first, bytes[0]);
                self.push_unit(unit);
                bytes = &bytes[1..];
            }
            let (pairs, rest) = bytes.as_chunks::<2>();
            for pair in pairs {
                let unit = self.unit(pair[0], pair[1]);
                self.push_unit(unit);
            }
            if let [last] = rest {
                self.odd = Some(*last);
            }
        }
        Ok(())
    }

    fn unit(&self, a: u8, b: u8) -> u16 {
        if self.big_endian {
            u16::from_be_bytes([a, b])
        } else {
            u16::from_le_bytes([a, b])
        }
    }
}

impl<R: Read> Read for Utf16Reader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.out.len() {
            self.refill()?;
        }
        let available = &self.out[self.pos..];
        let n = available.len().min(buf.len());
        buf[..n].copy_from_slice(&available[..n]);
        self.pos += n;
        Ok(n)
    }
}
