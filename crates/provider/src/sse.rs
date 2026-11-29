//! A hand-written server-sent events reader (G4, V26). The eventsource-stream
//! crate failed the maintenance check (no release or commit since February
//! 2022; see `docs/versions.md`), so svapna reads SSE itself.
//!
//! It takes the body in whatever chunks the network delivers and yields the
//! `data` of each event. It handles events split across chunks, several
//! events in one chunk, LF, CRLF and CR-only line endings (a CRLF split
//! across two chunks counts once), comment and keep-alive lines, a UTF-8
//! byte-order mark at the start, and a final event with no terminating
//! blank line ([`SseReader::finish`]). Fields other than `data` (`event`,
//! `id`, `retry`) are ignored.

/// A UTF-8 byte-order mark.
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// One dispatched event's data, as raw bytes. The caller checks UTF-8 and
/// treats invalid text like invalid JSON.
pub type SseData = Vec<u8>;

/// Incremental SSE reader.
#[derive(Debug)]
pub struct SseReader {
    /// Bytes seen before it is known whether the stream starts with a BOM.
    start: Option<Vec<u8>>,
    /// Bytes of the current, unfinished line.
    line: Vec<u8>,
    /// The data lines of the current event, joined with `\n`.
    data: Vec<u8>,
    /// Whether the current event has a `data` field yet.
    has_data: bool,
    /// The last byte seen was a CR, so an LF straight after it belongs to
    /// the same line ending.
    after_cr: bool,
}

impl Default for SseReader {
    fn default() -> Self {
        Self::new()
    }
}

impl SseReader {
    /// A reader at the start of a stream.
    #[must_use]
    pub fn new() -> Self {
        Self {
            start: Some(Vec::new()),
            line: Vec::new(),
            data: Vec::new(),
            has_data: false,
            after_cr: false,
        }
    }

    /// Feeds one network chunk and returns the data of every event it
    /// completed, in order.
    pub fn feed(&mut self, chunk: &[u8]) -> Vec<SseData> {
        let mut events = Vec::new();
        if let Some(mut start) = self.start.take() {
            start.extend_from_slice(chunk);
            if start.len() < BOM.len() && BOM.starts_with(&start) {
                self.start = Some(start);
                return events;
            }
            let rest = start.strip_prefix(BOM).unwrap_or(&start);
            self.process(rest, &mut events);
        } else {
            self.process(chunk, &mut events);
        }
        events
    }

    /// Ends the stream and returns the data of the events it completes: a
    /// final event with no terminating blank line is dispatched (V26).
    pub fn finish(&mut self) -> Vec<SseData> {
        let mut events = Vec::new();
        if let Some(start) = self.start.take() {
            self.process(&start, &mut events);
        }
        if !self.line.is_empty() {
            let line = std::mem::take(&mut self.line);
            self.line_done(&line, &mut events);
        }
        self.dispatch(&mut events);
        events
    }

    fn process(&mut self, bytes: &[u8], events: &mut Vec<SseData>) {
        let mut i = 0;
        if self.after_cr && !bytes.is_empty() {
            self.after_cr = false;
            if bytes[0] == b'\n' {
                i = 1;
            }
        }
        while i < bytes.len() {
            match bytes[i] {
                b'\n' => {
                    let line = std::mem::take(&mut self.line);
                    self.line_done(&line, events);
                    i += 1;
                }
                b'\r' => {
                    let line = std::mem::take(&mut self.line);
                    self.line_done(&line, events);
                    i += 1;
                    if i == bytes.len() {
                        self.after_cr = true;
                    } else if bytes[i] == b'\n' {
                        i += 1;
                    }
                }
                _ => {
                    let end = bytes[i..]
                        .iter()
                        .position(|b| *b == b'\n' || *b == b'\r')
                        .map_or(bytes.len(), |p| i + p);
                    self.line.extend_from_slice(&bytes[i..end]);
                    i = end;
                }
            }
        }
    }

    fn line_done(&mut self, line: &[u8], events: &mut Vec<SseData>) {
        if line.is_empty() {
            self.dispatch(events);
            return;
        }
        if line[0] == b':' {
            // A comment or keep-alive line.
            return;
        }
        let (field, value) = match line.iter().position(|b| *b == b':') {
            Some(colon) => {
                let value = &line[colon + 1..];
                (&line[..colon], value.strip_prefix(b" ").unwrap_or(value))
            }
            None => (line, &[][..]),
        };
        if field == b"data" {
            if self.has_data {
                self.data.push(b'\n');
            }
            self.data.extend_from_slice(value);
            self.has_data = true;
        }
    }

    fn dispatch(&mut self, events: &mut Vec<SseData>) {
        if self.has_data {
            events.push(std::mem::take(&mut self.data));
            self.has_data = false;
        }
    }
}
