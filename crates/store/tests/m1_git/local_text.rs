//! How the local check reads settings and pack names, against real git (T-M1-191).

use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::checkout::fixture;
use crate::h::{Lab, put};
use crate::local::{bones, local};

#[path = "../../src/git/config_text.rs"]
mod config_text;
#[path = "../../src/git/pack_names.rs"]
mod pack_names;

const SEED: u64 = 0x5EED_2026_1222;
const FILES: usize = 600;

/// A fixed sequence (xorshift64*).
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let n = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33;
        usize::try_from(n).expect("31 bits") % sides
    }

    fn of<'a>(&mut self, all: &[&'a [u8]]) -> &'a [u8] {
        all[self.roll(all.len())]
    }
}

const SECTIONS: [&[u8]; 14] = [
    b"[core]",
    b"[include]",
    b"[InClude]",
    b"[includeIf \"gitdir:x/\"]",
    b"[includeif.onbranch]",
    b"[a.B-c]",
    b"[a \"B.c\"]",
    b"[a \t \"q\\\"\\\\\\z\"]",
    b"[a \"\"]",
    b"[a \"]\"]",
    b"[a \"#;=\"]",
    b"[a \"\xC3\xA9\xFF\"]",
    b"[9]",
    b"[-]",
];
const BAD_SECTIONS: [&[u8]; 9] = [
    b"[a \"b\" ]",
    b"[a b]",
    b"[a",
    b"[a \"b]",
    b"[a_b]",
    b"[ a]",
    b"[a \"b\nc\"]",
    b"[a \"b\\\nc\"]",
    b"[a]]",
];
const KEYS: [&[u8]; 6] = [b"path", b"PATH", b"worktree", b"x-9", b"b", b"Z-"];
const BAD_KEYS: [&[u8]; 5] = [b"9x", b"-a", b"a_b", b"a.b", b"\xC3\xA9"];
const VALUES: [&[u8]; 26] = [
    b"a",
    b"X:/x",
    b"../y",
    b" ",
    b"  ",
    b"\t",
    b"\"",
    b"\"",
    b"\"q r\"",
    b"\"  \"",
    b"\"#;\"",
    b"\\\"",
    b"\\\\",
    b"\\t",
    b"\\n",
    b"\\b",
    b"\\\n",
    b"\\\r\n",
    b"\r",
    b"=",
    b"[a]",
    b"\xC3\xA9",
    b"\xFF",
    b"\x0B",
    b"\x01",
    b"'",
];
const ENDS: [&[u8]; 6] = [b"\n", b"\r\n", b"\n\n", b"#c \"\\\n", b" ; c\r\n", b" \n"];

fn file(dice: &mut Dice) -> Vec<u8> {
    let mut out = Vec::new();
    match dice.roll(20) {
        0 | 1 => out.extend(b"\xEF\xBB\xBF"),
        2 => out.extend(dice.of(&[b"\xEF\xBB", b"\xEF", b"\xEF\xBB\xBF\xEF\xBB\xBF"])),
        _ => {}
    }
    let bad = |dice: &mut Dice| dice.roll(60) == 0;
    for _ in 0..=dice.roll(4) {
        if bad(dice) {
            out.extend(dice.of(&BAD_SECTIONS));
        } else if dice.roll(10) > 0 {
            out.extend(dice.of(&SECTIONS));
        }
        out.extend(dice.of(&[b"\n", b"\n\t", b" ", b"", b"\r\n", b"# c\n"]));
        for _ in 0..dice.roll(4) {
            out.extend(if bad(dice) {
                dice.of(&BAD_KEYS)
            } else {
                dice.of(&KEYS)
            });
            out.extend(dice.of(&[b"", b" ", b"\t ", b" "]));
            if dice.roll(8) > 0 {
                out.push(b'=');
                for _ in 0..dice.roll(6) {
                    out.extend(dice.of(&VALUES));
                }
                if bad(dice) {
                    out.extend(dice.of(&[b"\\q", b"\\", b"\\\r"]));
                }
            }
            out.extend(dice.of(&ENDS));
        }
    }
    if dice.roll(4) == 0 {
        let cut = dice.roll(out.len() + 1);
        out.truncate(cut);
    }
    out
}

type Entries = Vec<(Vec<u8>, Option<Vec<u8>>)>;

fn ours(text: &[u8]) -> Option<Entries> {
    let entries = config_text::entries(text)?;
    Some(entries.into_iter().map(|e| (e.key, e.value)).collect())
}

/// git's own reading of the file, `None` when it refuses it.
fn gits(lab: &Lab, path: &Path) -> Option<Entries> {
    let out = lab
        .hg_cmd(&lab.dir)
        .args(["config", "--file"])
        .arg(path)
        .args(["--no-includes", "--list", "-z"])
        .output()
        .expect("git config");
    let rows = out.stdout.strip_suffix(b"\0").unwrap_or(&out.stdout);
    out.status.success().then(|| {
        rows.split(|b| *b == 0)
            .filter(|row| !row.is_empty())
            .map(|row| match row.iter().position(|b| *b == b'\n') {
                Some(at) => (row[..at].to_vec(), Some(row[at + 1..].to_vec())),
                None => (row.to_vec(), None),
            })
            .collect()
    })
}

/// T-M1-191: settings are read as real git reads them, on files made from a fixed seed (G8).
#[test]
fn t191_settings_are_read_as_git_reads_them() {
    println!("seed {SEED:#x}, {FILES} files");
    let lab = Lab::new("t191");
    let mut dice = Dice(SEED);
    let files: Vec<Vec<u8>> = (0..FILES).map(|_| file(&mut dice)).collect();
    let (next, read, refused) = (
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
    );
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::SeqCst);
                    let Some(text) = files.get(n) else { return };
                    let path = lab.dir.join(format!("c{n}"));
                    put(&path, text);
                    let git = gits(&lab, &path);
                    let count = if git.is_some() { &read } else { &refused };
                    count.fetch_add(1, Ordering::SeqCst);
                    assert_eq!(
                        ours(text),
                        git,
                        "seed {SEED:#x}, file {n}: {:?}",
                        String::from_utf8_lossy(text)
                    );
                }
            });
        }
    });
    let (read, refused) = (read.into_inner(), refused.into_inner());
    println!("{read} read, {refused} refused");
    assert!(read > FILES / 4 && refused > FILES / 10, "{read} {refused}");
}

/// A pack index of two packs from real git, and its packs' names.
fn pack_index(lab: &Lab) -> (Vec<u8>, Vec<String>) {
    let fx = fixture(lab);
    let ck = fx.clean("ck");
    fx.hg(&ck.path, &["repack", "-dq"]);
    fx.hg(
        &ck.path,
        &["commit", "-q", "--allow-empty", "-m", "one more"],
    );
    fx.hg(&ck.path, &["repack", "-dq"]);
    fx.hg(&ck.path, &["multi-pack-index", "write"]);
    let pack = ck.path.join(".git/objects/pack");
    let mut names: Vec<String> = std::fs::read_dir(&pack)
        .expect("packs")
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "idx"))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 2);
    let bytes = std::fs::read(pack.join("multi-pack-index")).expect("index");
    (bytes, names)
}

/// T-M1-191: the pack names are the ones git wrote, and a cut or altered index gives none (G8).
#[test]
fn t191_pack_names_are_read_whole() {
    let lab = Lab::new("t191p");
    let (bytes, names) = pack_index(&lab);
    let read = |bytes: &[u8], cap| {
        pack_names::read(&mut Cursor::new(bytes), cap).map(|names| {
            names
                .into_iter()
                .map(|n| String::from_utf8_lossy(&n).into_owned())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(read(&bytes, 4096).expect("names"), names);
    assert!(read(&bytes, 8).is_err(), "more than the cap");
    let checksum = 20;
    for cut in 0..bytes.len() - checksum {
        assert!(read(&bytes[..cut], 4096).is_err(), "cut at {cut}");
    }
    for (what, at, byte) in [
        ("signature", 0, b'X'),
        ("version", 4, 9),
        ("fewer chunks", 6, 1),
        ("more chunks", 6, 200),
        ("more packs", 8, 1),
    ] {
        let mut other = bytes.clone();
        other[at] = byte;
        assert!(read(&other, 4096).is_err(), "{what}");
    }
    let row = bytes
        .windows(4)
        .position(|w| w == b"PNAM")
        .expect("the names' row");
    for (what, at) in [("start", row + 4), ("end", row + 16)] {
        let mut other = bytes.clone();
        other[at] = 0x7F;
        assert!(read(&other, 4096).is_err(), "{what}");
    }
    let mut twice = bytes.clone();
    twice.copy_within(row..row + 4, row + 12);
    assert!(read(&twice, 4096).is_err(), "two lists of names");
}

/// T-M1-188: a name in git data that isn't a plain file name stops the call (G8).
#[test]
fn t188_names_are_plain_file_names() {
    let lab = Lab::new("t188n");
    let (bytes, names) = pack_index(&lab);
    let at = bytes
        .windows(names[1].len())
        .position(|w| w == names[1].as_bytes())
        .expect("the second name");
    let last = at + names[1].len() - 1;
    let git_dir = bones(&lab.dir.join("n/.git"));
    let objects = git_dir.join("objects/pack");
    for (n, file) in [
        "multi-pack-index",
        "multi-pack-index.d/multi-pack-index-1.midx",
    ]
    .iter()
    .enumerate()
    {
        let file = objects.join(file);
        for (at, byte, want) in [
            (at + 4, b'-', true),
            (at + 4, b'_', true),
            (at + 4, b'\\', false),
            (at + 4, b'/', false),
            (at + 4, b':', false),
            (at + 4, 1, false),
            (at + 4, 0xFF, false),
            (at, 0, false),
            (last, b'.', false),
            (last, b' ', false),
        ] {
            let mut other = bytes.clone();
            other[at] = byte;
            put(&file, other);
            assert_eq!(local(&lab, &git_dir), want, "{n}: {byte:#x}");
        }
        std::fs::remove_file(&file).expect("remove");
    }
    let tables = git_dir.join("reftable/tables.list");
    for (text, want) in [
        ("", true),
        ("0x01-0x02-ab.ref\n", true),
        ("0x01-0x02-ab.ref\n0x03-0x03-cd.ref\n", true),
        ("0x01-0x02-ab.ref\n../cd.ref\n", false),
        ("a\\b\n", false),
        ("C:x\n", false),
        ("..\n", false),
        ("a.ref \n", false),
        ("a.ref\r\n", false),
    ] {
        put(&tables, text);
        assert_eq!(local(&lab, &git_dir), want, "{text:?}");
    }
}
