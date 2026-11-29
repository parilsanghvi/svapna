//! Streaming a text file line by line (P1.4 R1, H25): `\n` ends a line, a
//! final newline adds no line, a `\r` before the `\n` is dropped (CRLF is
//! shown as LF), and a lone `\r` is not a line break. Only as many bytes of
//! a line are held as the caller asks for.

use std::io::{self, BufRead};
use std::ops::ControlFlow;

/// One line handed to the caller.
pub struct Line<'a> {
    /// The 1-based line number.
    pub number: u64,
    /// The kept bytes, without the line ending.
    pub bytes: &'a [u8],
    /// Whether the line had more bytes than were kept.
    pub overflow: bool,
}

/// Reads every line of `reader`, checking `stop` before each chunk (an
/// `Interrupted` error when it says stop, P1.5 S2). For each line `wants(number)` decides
/// whether its bytes are kept (at most `keep` of them) and handed to
/// `on_line`; other lines are only counted. `on_line` can stop the scan.
/// Returns the number of lines read.
///
/// # Errors
///
/// Fails if reading fails.
pub fn scan_lines(
    reader: &mut dyn BufRead,
    keep: usize,
    stop: super::Stop<'_>,
    mut wants: impl FnMut(u64) -> bool,
    mut on_line: impl FnMut(Line<'_>) -> ControlFlow<()>,
) -> io::Result<u64> {
    let mut count: u64 = 0;
    let mut current: Vec<u8> = Vec::new();
    let mut overflow = false;
    let mut in_line = false;
    let mut keeping = wants(1);
    let mut finish =
        |current: &mut Vec<u8>, overflow: &mut bool, keeping: bool, count: &mut u64| {
            *count += 1;
            let flow = if keeping {
                if !*overflow && current.last() == Some(&b'\r') {
                    current.pop();
                }
                on_line(Line {
                    number: *count,
                    bytes: current,
                    overflow: *overflow,
                })
            } else {
                ControlFlow::Continue(())
            };
            current.clear();
            *overflow = false;
            flow
        };
    loop {
        // P1.5 S2: a Stop is seen at least once per chunk read (64 KB at
        // most, the readers' buffer size).
        if stop() {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        let len = buf.len();
        let mut start = 0;
        while start < len {
            let end = buf[start..]
                .iter()
                .position(|&b| b == b'\n')
                .map(|i| start + i);
            let piece = &buf[start..end.unwrap_or(len)];
            in_line = true;
            if keeping {
                let room = keep.saturating_sub(current.len());
                if piece.len() > room {
                    overflow = true;
                }
                current.extend_from_slice(&piece[..piece.len().min(room)]);
            }
            match end {
                Some(e) => {
                    in_line = false;
                    let flow = finish(&mut current, &mut overflow, keeping, &mut count);
                    if flow.is_break() {
                        return Ok(count);
                    }
                    keeping = wants(count + 1);
                    start = e + 1;
                }
                None => start = len,
            }
        }
        reader.consume(len);
    }
    if in_line {
        let _ = finish(&mut current, &mut overflow, keeping, &mut count);
    }
    Ok(count)
}
