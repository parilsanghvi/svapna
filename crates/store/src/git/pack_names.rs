//! The pack names a multi-pack-index holds, read without the rest of the file (M1 G8).

use std::io::{self, Read, Seek, SeekFrom};

const HEADER: usize = 12;
/// One row of the chunk table: a 4-byte id and an 8-byte offset.
const ROW: usize = 12;
const NAMES: &[u8] = b"PNAM";
const END: &[u8] = &[0; 4];

/// Every name, or an error when the file can't be parsed or the names take more than `cap` bytes.
pub(super) fn read(file: &mut (impl Read + Seek), cap: u64) -> io::Result<Vec<Vec<u8>>> {
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let size = file.seek(SeekFrom::End(0))?;
    file.rewind()?;
    let mut header = [0; HEADER];
    file.read_exact(&mut header)?;
    if !header.starts_with(b"MIDX") || !matches!(header[4], 1 | 2) {
        return Err(bad());
    }
    let chunks = usize::from(header[6]);
    let packs = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
    let mut table = vec![0; (chunks + 1) * ROW];
    file.read_exact(&mut table)?;
    let rows: Vec<(&[u8], u64)> = table
        .as_chunks::<ROW>()
        .0
        .iter()
        .map(|row| {
            let (id, offset) = row.split_at(4);
            let offset = offset.iter().fold(0, |n, b| (n << 8) | u64::from(*b));
            (id, offset)
        })
        .collect();
    let mut found = None;
    for (at, pair) in rows.windows(2).enumerate() {
        let [(id, start), (_, end)] = *pair else {
            return Err(bad());
        };
        if id == END || start > end || end > size || rows[..at].iter().any(|row| row.0 == id) {
            return Err(bad());
        }
        if id == NAMES {
            found = Some((start, end - start));
        }
    }
    let (start, len) = found.ok_or_else(bad)?;
    if rows[chunks].0 != END || len > cap {
        return Err(bad());
    }
    file.seek(SeekFrom::Start(start))?;
    let mut text = Vec::new();
    file.take(len).read_to_end(&mut text)?;
    let mut rest = text.as_slice();
    let mut names = Vec::new();
    for _ in 0..packs {
        let end = rest.iter().position(|b| *b == 0).ok_or_else(bad)?;
        names.push(rest[..end].to_vec());
        rest = &rest[end + 1..];
    }
    Ok(names)
}
