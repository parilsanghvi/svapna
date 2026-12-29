//! Output: decoding, cleaning, cutting, the log copy and redaction (O1 to O5; A3, A5, A12): T-P2.3-58 to 71.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use svapna_agent::shell::{
    Hides, LOG_MAX_BYTES, LOG_PART_BYTES, LOSSY_NOTE, Shell, ShellRun, cut_marker,
};
use svapna_policy::ShellKind;

use crate::b_run::model_out;
use crate::h::{self, HK, Lab, Opts};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// A spy command writing each piece with its own write, `gap_ms` apart.
fn writes(pieces: &[&[u8]], gap_ms: u64) -> String {
    pieces
        .iter()
        .map(|p| format!("out={};sleep={gap_ms}", hex(p)))
        .collect::<Vec<_>>()
        .join(";")
}

fn spy_shell(lab: &Lab) -> Shell {
    h::spy(&lab.root.join("spy"), "bash.exe", ShellKind::Bash)
}

fn spy_run(lab: &Lab, shell: &Shell, cmd: &str) -> ShellRun {
    h::run_opts(
        shell,
        &lab.ws,
        cmd,
        &Opts {
            held: Some(&h::held_hk()),
            ..Opts::default()
        },
    )
}

/// T-P2.3-58: UTF-8 split across writes arrives whole, with no lossy note (O1, A12).
#[test]
fn t58_utf8_split_across_reads() {
    let lab = Lab::new("t58");
    let spy = spy_shell(&lab);
    let e = "é".as_bytes();
    let j = "日".as_bytes();
    let s = "😀".as_bytes();
    let rows: [(Vec<&[u8]>, &str); 6] = [
        (vec![&e[..1], &e[1..]], "é"),
        (vec![&j[..1], &j[1..]], "日"),
        (vec![&j[..2], &j[2..]], "日"),
        (vec![&s[..1], &s[1..]], "😀"),
        (vec![&s[..2], &s[2..]], "😀"),
        (vec![&s[..3], &s[3..]], "😀"),
    ];
    for (pieces, want) in rows {
        let r = spy_run(&lab, &spy, &writes(&pieces, 150));
        assert_eq!(r.log_text, want);
        assert_eq!(model_out(&r.model_text), want);
        assert!(!r.model_text.contains(LOSSY_NOTE));
    }
    let many: Vec<u8> = "日".repeat(300).into_bytes();
    let pieces: Vec<&[u8]> = many.chunks(1).collect();
    let cmd = pieces
        .iter()
        .map(|p| format!("out={}", hex(p)))
        .collect::<Vec<_>>()
        .join(";");
    let r = spy_run(&lab, &spy, &cmd);
    assert_eq!(r.log_text, "日".repeat(300));
}

/// T-P2.3-59: invalid UTF-8 is replaced as `from_utf8_lossy` does and noted once (O1, A12, Q35).
#[test]
fn t59_invalid_utf8() {
    let lab = Lab::new("t59");
    let spy = spy_shell(&lab);
    let rows: [&[u8]; 6] = [
        b"\xff",
        b"a\xc3Ab",
        b"ok\xe6\x97",
        b"\xc0\xaf",
        b"\xed\xa0\x80",
        b"x\xffy\xfez\xc3",
    ];
    for bytes in rows {
        let r = spy_run(&lab, &spy, &format!("out={}", hex(bytes)));
        let want = String::from_utf8_lossy(bytes);
        assert_eq!(r.log_text, want, "{bytes:?}");
        assert_eq!(
            r.model_text.matches(LOSSY_NOTE).count(),
            1,
            "{}",
            r.model_text
        );
    }
    let r = spy_run(&lab, &spy, "out=6f6b");
    assert!(!r.model_text.contains(LOSSY_NOTE));
}

/// T-P2.3-60: escape sequences are removed for the model and kept in the log (O2, O3, A12; the coder's reading of Q22: `ESC (` is a two-character sequence, so `ESC ( B` leaves `B`).
#[test]
fn t60_escape_sequences() {
    let lab = Lab::new("t60");
    let spy = spy_shell(&lab);
    let rows: [(&str, &str); 22] = [
        ("\x1b[31mred\x1b[0m", "red"),
        ("\x1b[1;32;4mx\x1b[m", "x"),
        ("\x1b[38;2;255;0;0mx", "x"),
        ("\x1b[2K\x1b[1Gx", "x"),
        ("\x1b[?25lx\x1b[?25h", "x"),
        ("\x1b]0;title\x07x", "x"),
        ("\x1b]0;title\x1b\\x", "x"),
        ("\x1b]8;;https://e.test\x1b\\text\x1b]8;;\x1b\\", "text"),
        ("\x1b7x\x1b8", "x"),
        ("\x1b=x\x1b>", "x"),
        ("\x1bcx", "x"),
        ("\x1b(Bx", "Bx"),
        ("x\x1b[31", "x"),
        ("x\x1b]0;title\nmore", "x"),
        ("x\x1b", "x"),
        ("\u{9b}31mx", "\u{9b}31mx"),
        ("a\0b", "a\0b"),
        ("a\x07b", "a\x07b"),
        ("a\x08b", "a\x08b"),
        ("a\x0cb", "a\x0cb"),
        ("a\x7fb", "a\x7fb"),
        ("", "(no output)"),
    ];
    for (raw, want) in rows {
        let r = spy_run(&lab, &spy, &format!("out={}", hex(raw.as_bytes())));
        assert_eq!(
            model_out(&r.model_text),
            want.strip_suffix('\n').unwrap_or(want),
            "{}",
            raw.escape_debug()
        );
        assert_eq!(r.log_text, raw, "log for {}", raw.escape_debug());
        assert!(!model_out(&r.model_text).contains('\x1b'));
    }
    if let Some(b) = h::bash() {
        let r = h::run_in(b, &lab, "ls --color=always; grep --color=always a a.txt");
        assert!(r.log_text.contains('\x1b'), "no colours to strip");
        assert!(
            !r.model_text.contains('\x1b'),
            "{}",
            r.model_text.escape_debug()
        );
        assert!(model_out(&r.model_text).contains("a.txt"));
    }
}

/// T-P2.3-61: carriage returns: CR LF is a line end, a bare CR takes back its line, a final CR does nothing (O2, A12).
#[test]
fn t61_carriage_returns() {
    let lab = Lab::new("t61");
    let spy = spy_shell(&lab);
    let rows = [
        ("a\r\nb\r\n", "a\nb\n"),
        ("10%\r20%\r100%\n", "100%\n"),
        ("abc\r", "abc"),
        ("\rabc\n", "abc\n"),
        ("a\rb\rc", "c"),
        ("abc\r\r\n", "abc\n"),
        ("x\r\x1b[2K50%\r100%", "100%"),
        ("a\nb\r\nc", "a\nb\nc"),
    ];
    for (raw, want) in rows {
        let r = spy_run(&lab, &spy, &format!("out={}", hex(raw.as_bytes())));
        assert_eq!(
            model_out(&r.model_text),
            want.strip_suffix('\n').unwrap_or(want),
            "{}",
            raw.escape_debug()
        );
        assert_eq!(r.log_text, raw);
    }
    if let Some(b) = h::bash() {
        let r = h::run_in(
            b,
            &lab,
            "for i in $(seq 100000); do printf '\\r%d%%' $i; done; printf '\\ndone\\n'",
        );
        assert_eq!(model_out(&r.model_text), "100000%\ndone");
    }
    let ps = h::powershell();
    let r = h::run_in(&ps, &lab, "1..1000 | % { \"line $_\" }");
    let out = model_out(&r.model_text);
    assert_eq!(out.lines().count(), 1000);
    assert!(!out.contains('\r'));
    assert_eq!(r.log_text.matches("\r\n").count(), 1000);
}

fn thousands(n: usize) -> String {
    let d = n.to_string();
    d.chars().enumerate().fold(String::new(), |mut s, (i, c)| {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            s.push(',');
        }
        s.push(c);
        s
    })
}

fn bash_a(n: usize) -> String {
    format!("head -c {n} /dev/zero | tr '\\0' a")
}

/// T-P2.3-62: head and tail counted in characters, with the exact marker (O2, A3; the coder's reading of Q25: thousands separators).
#[test]
fn t62_cut_by_characters() {
    assert_eq!(
        cut_marker(1_018_576),
        "[… 1,018,576 characters left out. To see them, run the command again with a filter (grep, head, tail) or write its output to a file in the workspace and read that …]"
    );
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t62");
    for (n, cut) in [
        (0usize, None),
        (29_999, None),
        (30_000, None),
        (30_001, Some(1usize)),
        (1_048_576, Some(1_018_576)),
    ] {
        let r = h::run_in(b, &lab, &bash_a(n));
        let out = model_out(&r.model_text);
        match cut {
            None if n == 0 => assert_eq!(out, "(no output)"),
            None => assert_eq!(out, "a".repeat(n)),
            Some(left) => {
                let marker = cut_marker(left);
                let want = format!("{}\n{marker}\n{}", "a".repeat(15_000), "a".repeat(15_000));
                assert_eq!(out, want, "n = {n}");
            }
        }
    }
    let r = h::run_in(
        b,
        &lab,
        "for i in $(seq 20000); do printf '\\e[31ma\\e[0m'; done",
    );
    assert_eq!(model_out(&r.model_text), "a".repeat(20_000));
}

fn char_rows(b: &Shell, lab: &Lab, c: char, n: usize) -> String {
    let r = h::run_in(b, lab, &format!("yes '{c}' | head -n {n} | tr -d '\\n'"));
    model_out(&r.model_text).to_owned()
}

/// T-P2.3-63: head and tail counted in bytes; no character split; the model text fits P1.4 R1's cap (O2, A3).
#[test]
fn t63_cut_by_bytes() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t63");
    for (c, fit, part) in [
        ('é', 28_000usize, 14_000usize),
        ('日', 18_666, 9_333),
        ('😀', 14_000, 7_000),
    ] {
        let out = char_rows(b, &lab, c, fit);
        assert_eq!(out.chars().count(), fit, "{c} fits");
        let out = char_rows(b, &lab, c, fit + 1);
        let want = format!(
            "{}\n{}\n{}",
            c.to_string().repeat(part),
            cut_marker(fit + 1 - 2 * part),
            c.to_string().repeat(part)
        );
        assert_eq!(out, want, "{c}");
    }
    let out = char_rows(b, &lab, '日', 40_000);
    assert!(
        out.contains(&cut_marker(40_000 - 2 * 9_333)),
        "A3's CJK row"
    );
    let r = h::run_in(b, &lab, "yes '😀' | head -n 100000 | tr -d '\\n'");
    assert!(
        r.model_text.len().div_ceil(3) <= 20_000,
        "{} bytes",
        r.model_text.len()
    );
    let r = h::run_in(
        b,
        &lab,
        "head -c 27999 /dev/zero | tr '\\0' a; yes '😀' | head -n 20000 | tr -d '\\n'",
    );
    let out = model_out(&r.model_text);
    let head = out.split('\n').next().expect("head");
    assert!(head.len() <= 28_000 && head.chars().count() <= 15_000);
}

/// T-P2.3-64: the log copy keeps 1 MB, or its first and last 512 KB with a note; the record's fields per result kind (O3, A3, R1).
#[test]
fn t64_log_copy() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t64");
    let r = h::run_in(b, &lab, &bash_a(LOG_MAX_BYTES));
    assert_eq!(r.log_text.len(), LOG_MAX_BYTES);
    for n in [LOG_MAX_BYTES + 1, 10 * 1024 * 1024] {
        let r = h::run_in(b, &lab, &bash_a(n));
        let (head, rest) = r.log_text.split_at(LOG_PART_BYTES);
        assert!(head.bytes().all(|c| c == b'a'));
        let tail = &rest[rest.len() - LOG_PART_BYTES..];
        assert!(tail.bytes().all(|c| c == b'a'));
        let note = &rest[..rest.len() - LOG_PART_BYTES];
        assert!(
            note.contains("left out") && note.contains(&thousands(n - 2 * LOG_PART_BYTES)),
            "{note}"
        );
    }
    let r = h::run_in(b, &lab, "yes '日' | head -n 400000 | tr -d '\\n'");
    assert!(r.log_text.len() <= LOG_MAX_BYTES + 200);
    let r = h::run_opts(
        b,
        &lab.ws,
        &format!("echo {HK}; head -c 2000000 /dev/zero | tr '\\0' a; echo; echo {HK}"),
        &Opts {
            held: Some(&h::held_hk()),
            ..Opts::default()
        },
    );
    assert!(
        r.log_text.starts_with("[redacted:svapna key]\n")
            && r.log_text.ends_with("[redacted:svapna key]\n")
    );
    let r = h::run_in(b, &lab, "printf '\\e[31mred\\r\\n'");
    assert_eq!(r.log_text, "\x1b[31mred\r\n");
    let keys = [
        "shell",
        "exitCode",
        "timedOut",
        "stopped",
        "leftoversStopped",
    ];
    let dir = lab.root.join("spy");
    let spy = h::spy(&dir, "bash.exe", ShellKind::Bash);
    for (cmd, shell, exit) in [
        ("true", b, Some(0)),
        ("exit 1", b, Some(1)),
        ("", b, None),
        ("x", &spy, Some(0)),
    ] {
        let r = h::run_in(shell, &lab, cmd);
        let f = r.log_fields();
        for k in keys {
            assert!(f.contains_key(k), "{k}");
        }
        assert_eq!(f["exitCode"].as_i64(), exit.map(i64::from), "{cmd}");
        assert_eq!(f["shell"], "bash");
    }
}

/// T-P2.3-65 (held-key rows): a held key is redacted in one write, across writes and one byte per write (O4, A5, N3).
#[test]
fn t65_held_key_redaction() {
    let lab = Lab::new("t65");
    let spy = spy_shell(&lab);
    let bytes = HK.as_bytes();
    let cmd = bytes
        .iter()
        .map(|c| format!("out={c:02x};sleep=15"))
        .collect::<Vec<_>>()
        .join(";");
    let r = spy_run(&lab, &spy, &format!("{cmd};out=0a"));
    assert_eq!(r.log_text, "[redacted:svapna key]\n");
    assert_eq!(model_out(&r.model_text), "[redacted:svapna key]");
    let Some(b) = h::bash() else { return };
    let o = Opts {
        held: Some(&h::held_hk()),
        ..Opts::default()
    };
    let r = h::run_opts(
        b,
        &lab.ws,
        &format!(
            "echo {HK}; printf %s '{}'; sleep 0.3; printf '%s\\n' '{}'; for i in $(seq 1000); do printf %s {HK}; done",
            &HK[..20],
            &HK[20..]
        ),
        &o,
    );
    for t in [&r.model_text, &r.log_text] {
        assert!(
            !(0..HK.len() - 8).any(|i| t.contains(&HK[i..i + 8])),
            "a piece of the key leaked"
        );
    }
    assert!(
        r.log_text
            .starts_with("[redacted:svapna key]\n[redacted:svapna key]\n")
    );
    assert_eq!(r.log_text.matches("[redacted:svapna key]").count(), 1002);
    let ps = h::powershell();
    let r = h::run_opts(&ps, &lab.ws, &format!("Write-Output '{HK}'"), &o);
    assert_eq!(r.log_text, "[redacted:svapna key]\r\n");
}

/// A held value after its name.
type Held<'a> = (&'a str, &'a str);

/// V2.5 D4 IN8: the places of held values in any text, as a command's output has them.
#[test]
fn d4_places_of_held_values() {
    let own = |rows: &[Held]| -> Vec<(String, String)> {
        let row = |(name, value): &Held| ((*name).to_owned(), (*value).to_owned());
        rows.iter().map(row).collect()
    };
    let hidden = |rows: &[Held], text: &str| {
        let hides = Hides::new(&own(rows)).expect("values that can be searched for");
        let mut out = text.to_owned();
        for (place, marker) in hides.find(text).into_iter().rev() {
            out.replace_range(place, &marker);
        }
        out
    };
    let key = ("svapna key", HK);
    let rows: [(&[Held], String, &str); 9] = [
        (&[], format!("a {HK} b"), "kept"),
        (&[key], "nothing here".to_owned(), "nothing here"),
        (&[key], HK.to_owned(), "[redacted:svapna key]"),
        (&[key], format!("é{HK}é"), "é[redacted:svapna key]é"),
        (
            &[key],
            format!("{HK}{HK}"),
            "[redacted:svapna key][redacted:svapna key]",
        ),
        (
            &[key],
            format!("a {HK}, {HK}."),
            "a [redacted:svapna key], [redacted:svapna key].",
        ),
        // One value inside another, and two that share a part: the longer one names the place.
        (
            &[("A", "abcdefgh"), ("B", "xabcdefghx")],
            "-xabcdefghx-".to_owned(),
            "-[redacted:B]-",
        ),
        (
            &[("A", "abcdefgh"), ("B", "efghijklmn")],
            "-abcdefghijklmn-".to_owned(),
            "-[redacted:B]-",
        ),
        (
            &[("A", "abcdefgh"), ("B", "abcdefgh")],
            "abcdefgh".to_owned(),
            "[redacted:A]",
        ),
    ];
    for (values, text, want) in rows {
        let want = if values.is_empty() { &*text } else { want };
        assert_eq!(hidden(values, &text), want, "{text}");
    }
}

/// T-P2.3-66: a value broken up by escape codes or carriage returns is caught in the model copy; the log holds no contiguous copy (O4, O2, A5, F4).
#[test]
fn t66_redaction_through_escapes() {
    let lab = Lab::new("t66");
    let spy = spy_shell(&lab);
    let (a, z) = HK.split_at(20);
    let rows: [(String, bool); 5] = [
        (format!("{a}\x1b[31m{z}\n"), false),
        (format!("{a}\x1b]0;x\x07{z}\n"), false),
        (format!("zzz\r{HK}\n"), true),
        (format!("{}\x1b[0m\r{HK}\n", &HK[..10]), true),
        (format!("\x1b]0;{HK}\x07\n"), true),
    ];
    for (raw, log_marker) in rows {
        let r = spy_run(&lab, &spy, &format!("out={}", hex(raw.as_bytes())));
        assert!(
            !r.model_text.contains(HK) && !r.log_text.contains(HK),
            "{}",
            raw.escape_debug()
        );
        if raw.starts_with("\x1b]0;") {
            assert_eq!(model_out(&r.model_text), "");
        } else {
            assert!(
                r.model_text.contains("[redacted:svapna key]"),
                "{}: {}",
                raw.escape_debug(),
                r.model_text.escape_debug()
            );
        }
        assert_eq!(
            r.log_text.contains("[redacted:svapna key]"),
            log_marker,
            "{}",
            raw.escape_debug()
        );
    }
}

/// T-P2.3-68: a value straddling a cut point leaves no piece of 8 or more characters in either copy (O4, O2, O3, O5, N3).
#[test]
fn t68_redaction_at_cut_points() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t68");
    let o = Opts {
        held: Some(&h::held_hk()),
        ..Opts::default()
    };
    let mib3 = 3 * 1024 * 1024;
    for (before, total) in [
        (14_990usize, 200_000usize),
        (200_000 - 15_005, 200_000),
        (LOG_PART_BYTES - 10, mib3),
        (mib3 - LOG_PART_BYTES - 10, mib3),
    ] {
        let after = total - before - HK.len();
        let r = h::run_opts(
            b,
            &lab.ws,
            &format!(
                "head -c {before} /dev/zero | tr '\\0' a; printf %s {HK}; head -c {after} /dev/zero | tr '\\0' b"
            ),
            &o,
        );
        for t in [&r.model_text, &r.log_text] {
            assert!(
                !(0..=HK.len() - 8).any(|i| t.contains(&HK[i..i + 8])),
                "before = {before}: a piece of the key leaked"
            );
        }
    }
}

/// T-P2.3-69: many redaction values over a large output (O4, O5); heavy, on demand.
#[test]
#[ignore = "on demand (p2_3_heavy): 50 MB with 1,000 values"]
fn t69_p2_3_heavy_many_values() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t69");
    let keys: Vec<svapna_protocol::Secret> = (0..1000)
        .map(|i| svapna_protocol::Secret::new(format!("K{i:04}-{}", "q".repeat(34))))
        .collect();
    let script: String = (0..1000)
        .map(|i| format!("K{i:04}-{}\n", "q".repeat(34)))
        .collect::<String>()
        .repeat(10);
    std::fs::write(lab.src().join("keys.txt"), &script).expect("keys");
    let started = Instant::now();
    let r = h::run_opts(
        b,
        &lab.ws,
        "for i in $(seq 125); do cat keys.txt; head -c 360000 /dev/zero | tr '\\0' x; done",
        &Opts {
            held: Some(&keys),
            timeout: h::secs(300),
            ..Opts::default()
        },
    );
    assert!(
        started.elapsed() < Duration::from_secs(120),
        "{:?}",
        started.elapsed()
    );
    assert!(
        !r.log_text.contains("qqqqqqqqqq\n"),
        "a value was not redacted"
    );
}

/// T-P2.3-70, 71: large outputs end without deadlock, with exact counts; memory is checked on demand (O5, X11, A3).
#[test]
fn t71_large_output() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t71");
    let started = Instant::now();
    let r = h::run_in(b, &lab, &bash_a(50_000_000));
    assert!(
        r.ok && started.elapsed() < Duration::from_secs(60),
        "{:?}",
        started.elapsed()
    );
    assert!(model_out(&r.model_text).contains(&cut_marker(50_000_000 - 30_000)));
    let ps = h::powershell();
    let r = h::run_opts(
        &ps,
        &lab.ws,
        "1..200000 | % { 'x' * 100 }",
        &Opts {
            timeout: h::secs(120),
            ..Opts::default()
        },
    );
    assert!(r.ok, "{}", r.model_text);
    assert!(
        model_out(&r.model_text).contains(&cut_marker(200_000 * 101 - 30_000)),
        "{}",
        &r.model_text[r.model_text.len().saturating_sub(300)..]
    );
}

/// T-P2.3-70: memory stays bounded for a 1 GB output; heavy, on demand.
#[test]
#[ignore = "on demand (p2_3_heavy): 1 GB of output"]
fn t70_p2_3_heavy_memory() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t70");
    let peak = || {
        let out = h::output(std::process::Command::new("powershell").args([
            "-NoProfile",
            "-Command",
            &format!("(Get-Process -Id {}).PeakWorkingSet64", std::process::id()),
        ]))
        .expect("peak");
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u64>()
            .expect("bytes")
    };
    let before = peak();
    let r = h::run_opts(
        b,
        &lab.ws,
        &bash_a(1 << 30),
        &Opts {
            timeout: h::secs(600),
            ..Opts::default()
        },
    );
    assert!(model_out(&r.model_text).contains(&cut_marker((1 << 30) - 30_000)));
    let after = peak();
    assert!(
        after.saturating_sub(before) < 64 * 1024 * 1024,
        "{before} -> {after}"
    );
}
