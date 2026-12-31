//! What a check found, as it follows the disk, and as the log has it (T-M1-210, 211, 213, 216).

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use svapna_memory::{LiveRef, MemoryStatus, StateName, UnavailableReason};
use svapna_store::git::{FoundKind, GuardCheck};

use crate::h::*;
use crate::own::*;

#[test]
fn t210_what_it_found_follows_the_disk() {
    let lab = Lab::trusted("follows");
    let mem = lab.open();
    mem.told();
    let check = |heard: &[MemoryStatus]| {
        let status = mem.repo.recheck(None);
        assert_eq!(status, mem.repo.status());
        assert_eq!(mem.heard.take(), heard);
        status.reason
    };
    let says = |reason| {
        let status = mem.repo.recheck(None);
        assert_eq!(status.reason, reason);
        assert_eq!(mem.heard.take(), [status], "told once");
    };
    let repo = lab.repo();
    put(&lab.planted(), "x");
    says(Some(lab.refused()));
    assert_eq!(check(&[]), Some(lab.refused()), "the same again");

    std::fs::remove_file(lab.planted()).expect("the plant");
    let (one, two) = (repo.join("objects/zy"), repo.join("objects/zz"));
    junction(&one, &lab.victim());
    says(Some(found_at(&lab, &one, FoundKind::Link)));
    std::fs::remove_dir(&one).expect("the junction");
    junction(&two, &lab.victim());
    says(Some(found_at(&lab, &two, FoundKind::Link)));
    std::fs::remove_dir(&two).expect("the junction");
    says(None);
    mem.assert_ok("nothing planted", lab.mem.commit);
}

#[test]
fn t210_held_then_found_then_held() {
    let lab = Lab::trusted("held-found");
    let last = lab.mem.commit;
    let outside = lab.moved();
    let mem = lab.open();
    mem.assert_held("held", LiveRef::At(outside), Some(last));
    put(&lab.planted(), "x");
    let _ = mem.repo.recheck(None);
    mem.assert_unavailable("planted", &lab.refused());
    std::fs::remove_file(lab.planted()).expect("the plant");
    let _ = mem.repo.recheck(None);
    mem.assert_held("held again", LiveRef::At(outside), Some(last));
}

/// The one line a recheck logs for the change, and the path in it as text.
fn line(mem: &OpenRepo) -> (String, Option<String>) {
    let (status, lines) = log_lines(|| mem.repo.recheck(None));
    assert_eq!(status.state, StateName::Unavailable);
    let mut lines = lines.into_iter().filter(|l| l.contains("state changed"));
    let line = lines.next().expect("a line");
    assert_eq!(lines.next(), None);
    assert!(!line.contains(['\n', '\r']), "{line}");
    let quoted = line.split_once("path=\"").map(|(_, rest)| {
        let (path, _) = rest.split_once("\" ").expect("the end of the path");
        path.replace("\\\\", "\\")
    });
    (line, quoted)
}

/// A file with a second hard link at `name` inside the repo.
fn shared(lab: &Lab, name: impl AsRef<Path>) -> PathBuf {
    let file = lab.repo().join(name);
    put(&file, "x");
    std::fs::hard_link(&file, lab.dir.join("second")).expect("a hard link");
    file
}

#[test]
fn t211_the_line_has_the_word_and_the_path_inside() {
    type Row = (&'static str, fn(&Lab), &'static str, &'static str);
    let rows: [Row; 3] = [
        (
            "a listed name",
            |l| put(&l.planted(), "x"),
            "extra",
            "commondir",
        ),
        (
            "a junction",
            |l| junction(&l.repo().join("objects/zz"), &l.victim()),
            "link",
            r"objects\\zz",
        ),
        (
            "a second link",
            |l| {
                shared(l, "objects/notes.txt");
            },
            "shared",
            r"objects\\notes.txt",
        ),
    ];
    for (what, plant, word, path) in rows {
        let lab = Lab::trusted("line");
        let mem = lab.open();
        mem.told();
        plant(&lab);
        let (line, got) = line(&mem);
        assert!(line.contains(&format!("found=\"{word}\"")), "{line}");
        assert!(line.contains("guardFailed 3"), "{line}");
        assert_eq!(got.as_deref(), Some(path), "{what}");
        let above = lab.dir.file_name().expect("a name").to_string_lossy();
        assert!(!line.contains(&*above), "{what}: {line}");
    }
}

#[test]
fn t211_odd_names_are_escaped() {
    let lab = Lab::trusted("odd-line");
    let mem = lab.open();
    mem.told();
    let file = shared(&lab, "refs/heads/a\u{202e}b\u{200b}c\u{1f600}");
    let (line, path) = line(&mem);
    assert!(!line.contains(['\u{202e}', '\u{200b}']), "{line}");
    assert_eq!(
        path.as_deref(),
        Some("refs\\\\heads\\\\a\\u{202e}b\\u{200b}c\u{1f600}")
    );
    mem.assert_unavailable("odd", &found_at(&lab, &file, FoundKind::Shared));

    let lab = Lab::trusted("not-text");
    let mem = lab.open();
    mem.told();
    let odd = OsString::from_wide(&[0x61, 0xd800, 0x62]);
    let file = shared(&lab, Path::new("refs/heads").join(odd));
    let (line, path) = self::line(&mem);
    assert_eq!(
        path.as_deref(),
        Some("refs\\\\heads\\\\a\u{fffd}b"),
        "{line}"
    );
    mem.assert_unavailable("not text", &found_at(&lab, &file, FoundKind::Shared));
}

#[test]
fn t211_a_long_path_is_cut_in_the_line_only() {
    for (letter, count) in [("a", 240), ("\u{3042}", 200)] {
        let lab = Lab::trusted("long-line");
        let mem = lab.open();
        mem.told();
        let inside: PathBuf = std::iter::once("objects".to_owned())
            .chain((0..5).map(|_| letter.repeat(count)))
            .collect();
        let file = shared(&lab, &inside);
        let whole = inside.to_str().expect("text").replace('\\', "\\\\");
        assert!(whole.len() > 1024);
        let (_, path) = line(&mem);
        let path = path.expect("a path");
        assert!(whole.starts_with(&path), "{path}");
        assert!((1022..=1024).contains(&path.len()), "{}", path.len());
        mem.assert_unavailable("long", &found_at(&lab, &file, FoundKind::Shared));
    }
}

#[test]
fn t211_nothing_named_nothing_said() {
    let lab = Lab::trusted("no-word");
    let mem = lab.open();
    mem.told();
    put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n");
    let (line, path) = line(&mem);
    assert!(line.contains("guardFailed 4"), "{line}");
    assert!(!line.contains("found="), "{line}");
    assert_eq!(path, None);
    mem.assert_unavailable("HEAD", &guard(GuardCheck::Head));
}

#[test]
fn t213_a_file_that_stays_refused() {
    let everyone = "*S-1-1-0";
    for (name, check) in [("HEAD", GuardCheck::Head), ("config", GuardCheck::Config)] {
        let lab = Lab::trusted("stays-refused");
        let mem = lab.open();
        mem.assert_ok(name, lab.mem.commit);
        let icacls = |args: &[&str]| {
            let path = lab.repo().join(name);
            let ran = Command::new("icacls").arg(path).args(args).output();
            assert!(ran.expect("icacls").status.success(), "{args:?}");
        };
        icacls(&["/deny", &format!("{everyone}:(RD)")]);
        let refused = mem.repo.recheck(None);
        icacls(&["/remove:d", everyone]);
        assert_eq!(refused.state, StateName::Unavailable, "{name}");
        assert_eq!(refused.reason, Some(unread(check)), "{name}");
        mem.assert_unavailable(name, &unread(check));
        let _ = mem.repo.recheck(None);
        mem.assert_ok(name, lab.mem.commit);
    }
}

/// Whether memory says that it only couldn't look.
fn is_unread(status: &MemoryStatus) -> bool {
    let reason = status.reason.as_ref();
    reason.is_some_and(UnavailableReason::is_unread)
}

#[test]
fn t216_only_a_refusal_is_no_look() {
    let path = || "config".to_owned();
    for reason in [
        UnavailableReason::GitMissing,
        UnavailableReason::GitTooOld,
        UnavailableReason::RepoMissing,
        UnavailableReason::NewerFormat { path: path() },
        guard(GuardCheck::Config),
        guard(GuardCheck::ConfigChangedDuringCall),
    ] {
        assert!(!reason.is_unread(), "{reason:?}");
    }
    assert!(unread(GuardCheck::Contents).is_unread());

    let lab = Lab::trusted("no-look");
    let mem = lab.open();
    mem.assert_ok("at first", lab.mem.commit);
    assert!(!is_unread(&mem.repo.status()));
    let config = lab.repo().join("config");
    let mut options = std::fs::OpenOptions::new();
    let held = options.read(true).share_mode(0).open(&config);
    let held = held.expect("the config");
    assert!(is_unread(&mem.repo.recheck(None)));
    assert!(is_unread(&mem.repo.status()));
    put(&lab.repo().join("commondir"), "x");
    drop(held);
    let found_it = mem.repo.recheck(None);
    assert_eq!(found_it.state, StateName::Unavailable);
    assert!(!is_unread(&found_it), "{found_it:?}");
    std::fs::remove_file(lab.repo().join("commondir")).expect("remove");
    assert!(!is_unread(&mem.repo.recheck(None)));
    mem.assert_ok("free again", lab.mem.commit);
}
