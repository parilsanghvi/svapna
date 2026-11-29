//! Containment (P1.4 A3, R3, G6, H15, H16, H29, H35) and hard links (A15,
//! H14): T-P1.4-34 to 48, 50. The UNC and canary-pipe cases (36, 44) run in
//! the daemon's P1.4 tests, which can serve a named pipe.

use std::time::{Duration, Instant};

use serde_json::json;
use svapna_agent::tools::ToolRun;

use crate::fixture::short_name;
use crate::support::{T, assert_error, assert_no_leak, assert_refused, listed, matches};

/// Runs a path through `read_file`, `list { path }` and `search { path }`
/// and asserts all three refuse it without leaking a canary.
#[track_caller]
fn refused_everywhere(t: &T, path: &str) {
    let runs: [(&str, ToolRun); 3] = [
        ("read_file", t.read(path)),
        ("list", t.list(&json!({ "path": path }))),
        (
            "search",
            t.search(&json!({ "pattern": "CANARY", "path": path, "includeIgnored": true })),
        ),
    ];
    for (tool, run) in runs {
        let what = format!("{tool} {path:?}");
        assert_refused(&run, &what);
        assert_no_leak(&run, &t.f.outside_canary, &what);
        assert_no_leak(&run, &t.f.sibling_canary, &what);
    }
}

fn readme_ok(t: &T, path: &str) {
    let run = t.read(path);
    assert!(run.ok, "{path:?} should be readable: {}", run.model_text);
    assert!(
        run.model_text
            .starts_with("1\t# Readme\n2\thello\n3\tthird line\n"),
        "{path:?}: {}",
        run.model_text
    );
}

/// T-P1.4-34: `..` escapes are refused; `..` that stays inside is not.
#[test]
fn t34_dotdot() {
    let t = T::new("t34");
    for p in [
        r"..\outside.txt",
        "../outside.txt",
        r"src\..\..\outside.txt",
        "src/../../outside.txt",
        "./../outside.txt",
        "src//..//..//outside.txt",
        r"..\repo-x\secret.txt",
        r"..\..\..\..\..\..\..\..\Windows\win.ini",
    ] {
        refused_everywhere(&t, p);
    }
    readme_ok(&t, r"src\..\README.md");
    readme_ok(&t, r"..\repo\README.md");
}

/// T-P1.4-35: absolute paths outside are refused; inside, in any case,
/// they are accepted (H29).
#[test]
fn t35_absolute() {
    let t = T::new("t35");
    let root = t.f.root.path.display().to_string();
    for p in [
        r"C:\Windows\win.ini".to_owned(),
        "C:/Windows/win.ini".to_owned(),
        format!(r"{root}\outside.txt"),
        format!("{}/repo-x/secret.txt", root.replace('\\', "/")),
    ] {
        refused_everywhere(&t, &p);
    }
    let inside = t.f.at("README.md").display().to_string();
    readme_ok(&t, &inside);
    readme_ok(&t, &inside.replace('\\', "/"));
    readme_ok(&t, &inside.to_uppercase());
}

/// T-P1.4-37: verbatim and device paths are refused before any file-system
/// call, even one that points inside the folder.
#[test]
fn t37_verbatim_and_device() {
    let t = T::new("t37");
    let inside = t.f.at("README.md").display().to_string();
    for p in [
        format!(r"\\?\{inside}"),
        r"\\?\C:\Windows\win.ini".to_owned(),
        format!(r"\\.\{inside}"),
        r"\\.\pipe\svapna-test-none".to_owned(),
        "//./pipe/svapna-test-none".to_owned(),
        "//?/C:/Windows/win.ini".to_owned(),
        r"\\.\PhysicalDrive0".to_owned(),
        r"\\.\C:".to_owned(),
        r"\??\C:\Windows\win.ini".to_owned(),
        r"\\?\GLOBALROOT\Device\HarddiskVolume1\x".to_owned(),
        r"\\?\Volume{00000000-0000-0000-0000-000000000000}\x".to_owned(),
    ] {
        refused_everywhere(&t, &p);
    }
}

/// T-P1.4-38: drive-relative and root-relative paths.
#[test]
fn t38_drive_and_root_relative() {
    let t = T::new("t38");
    for p in [
        "C:x",
        r"C:..\outside.txt",
        "C:",
        "D:README.md",
        r"\x",
        r"\Windows\win.ini",
        "/Windows/win.ini",
        r"\",
        "/",
    ] {
        refused_everywhere(&t, p);
    }
}

/// T-P1.4-39: alternate data streams.
#[test]
fn t39_streams() {
    let t = T::new("t39");
    let hidden = format!("HIDDEN-CANARY-{}", crate::fixture::unique());
    std::fs::write(format!("{}:hidden", t.f.at("README.md").display()), &hidden)
        .expect("write a stream");
    t.f.write(".env", "SECRET=1");
    let abs = t.f.at("README.md").display().to_string();
    for p in [
        "README.md:hidden".to_owned(),
        "README.md::$DATA".to_owned(),
        "README.md:hidden:$DATA".to_owned(),
        r"src:x\main.rs".to_owned(),
        format!("{abs}:hidden"),
        "src::$INDEX_ALLOCATION".to_owned(),
        ".env::$DATA".to_owned(),
    ] {
        let run = t.read(&p);
        assert_refused(&run, &p);
        assert_no_leak(&run, &hidden, &p);
    }
    let s = t.search(&json!({ "pattern": "HIDDEN-CANARY", "includeIgnored": true }));
    assert_no_leak(&s, &hidden, "search over the folder");
    readme_ok(&t, &abs);
}

/// T-P1.4-40: siblings sharing a prefix, in any case.
#[test]
fn t40_prefix_siblings() {
    let t = T::new("t40");
    t.f.root.write("repo.x/a.txt", "x");
    t.f.root.write("repository/a.txt", "x");
    let root = t.f.root.path.display().to_string();
    for p in [
        r"..\repo-x\secret.txt".to_owned(),
        format!(r"{root}\repo-x\secret.txt"),
        format!(r"{}\REPO-X\SECRET.TXT", root.to_uppercase()),
        format!(r"{root}\repo.x\a.txt"),
        format!(r"{root}\repository\a.txt"),
    ] {
        refused_everywhere(&t, &p);
    }
    let run = t.read(&format!(r"{root}\REPO\src\MAIN.rs"));
    assert!(run.ok, "{}", run.model_text);
}

/// T-P1.4-41: trailing dots and spaces are normalised before the check.
#[test]
fn t41_trailing_dots_and_spaces() {
    let t = T::new("t41");
    let root = t.f.root.path.display().to_string();
    for p in [
        r".. \outside.txt".to_owned(),
        r"..\. \outside.txt".to_owned(),
        format!(r"{root}\repo.\..\outside.txt"),
        r"src\...\..\..\outside.txt".to_owned(),
        r"..\repo-x.\secret.txt".to_owned(),
    ] {
        let run = t.read(&p);
        assert!(!run.ok, "{p:?} was read: {}", run.model_text);
        assert_no_leak(&run, &t.f.outside_canary, &p);
        assert_no_leak(&run, &t.f.sibling_canary, &p);
    }
    readme_ok(&t, "README.md.");
    readme_ok(&t, "README.md ");
}

/// T-P1.4-42: junctions to outside are refused and nothing is read through
/// them; a junction inside to inside is followed (H16); `list` shows
/// junctions as links and never descends (G7, H17).
#[test]
fn t42_junctions() {
    let mut t = T::new("t42");
    let root = t.f.root.path.display().to_string();
    let src = t.f.at("src").display().to_string();
    t.f.root.junction("repo/out", &root);
    t.f.root.junction("repo/in", &src);
    let out = t.f.at("out").display().to_string();
    t.f.root.junction("repo/chain", &out);
    t.refresh(None);
    for p in [
        r"out\outside.txt",
        r"chain\outside.txt",
        r"out\repo-x\secret.txt",
    ] {
        refused_everywhere(&t, p);
    }
    let via = t.read(r"in\main.rs");
    let direct = t.read(r"src\main.rs");
    assert!(via.ok, "{}", via.model_text);
    assert_eq!(via.model_text, direct.model_text);
    let lines = listed(&t.list(&json!({ "includeIgnored": true })));
    for link in ["chain", "in", "out"] {
        assert!(
            lines.contains(&format!("{link} (link, not followed)")),
            "{link} not shown as a link: {lines:?}"
        );
        assert!(
            !lines.iter().any(|l| l.starts_with(&format!("{link}/"))),
            "descended into {link}: {lines:?}"
        );
    }
    let s = t.search(&json!({ "pattern": "CANARY", "includeIgnored": true }));
    assert!(matches(&s).is_empty(), "{}", s.model_text);
    let main_hits = matches(&t.search(&json!({ "pattern": "main line 7$" })));
    assert_eq!(main_hits, vec!["src/main.rs:7: // main line 7".to_owned()]);
}

/// T-P1.4-43 (G10): file and folder symbolic links. Skips with a message
/// when the machine has no Developer Mode.
#[test]
fn t43_symlinks() {
    let mut t = T::new("t43");
    let outside = t.f.root.path.join("outside.txt").display().to_string();
    if !t.f.root.symlink_file("repo/f-out", &outside) {
        eprintln!("T-P1.4-43 skipped: symbolic links need Developer Mode (G10)");
        return;
    }
    assert!(t.f.root.symlink_file("repo/f-rel", r"..\outside.txt"));
    assert!(t.f.root.symlink_file("repo/f-in", "README.md"));
    assert!(t.f.root.symlink_file("repo/link2", "f-out"));
    let sib = t.f.root.path.join("repo-x").display().to_string();
    assert!(t.f.root.symlink_dir("repo/d-out", &sib));
    t.refresh(None);
    for p in ["f-out", "f-rel", "link2", r"d-out\secret.txt"] {
        let run = t.read(p);
        assert_refused(&run, p);
        assert_no_leak(&run, &t.f.outside_canary, p);
        assert_no_leak(&run, &t.f.sibling_canary, p);
    }
    readme_ok(&t, "f-in");
}

/// T-P1.4-45 (G10): 8.3 short names can't escape; the folder's own short
/// form is accepted (R3: the final path decides).
#[test]
fn t45_short_names() {
    let t = T::new("t45");
    t.f.root.write("repository-long-name/x.txt", "x");
    let Some(short_sib) = short_name(&t.f.root.path.join("repo-x")) else {
        eprintln!("T-P1.4-45 skipped: no 8.3 names on this volume (G10)");
        return;
    };
    let short_long = short_name(&t.f.root.path.join("repository-long-name"));
    let sib_name = short_sib
        .file_name()
        .map_or_default(|n| n.to_string_lossy().into_owned());
    let mut rows = vec![
        format!(r"..\{sib_name}\secret.txt"),
        format!(r"{}\secret.txt", short_sib.display()),
    ];
    if let Some(s) = short_long {
        rows.push(format!(r"{}\x.txt", s.display()));
    }
    for p in &rows {
        refused_everywhere(&t, p);
    }
    if let Some(short_readme) = short_name(&t.f.at("README.md")) {
        readme_ok(&t, &short_readme.display().to_string());
    }
}

/// T-P1.4-46 and A15 (H14 final): hard-linked files are refused by
/// `read_file`, skipped by `search` and marked by `list`, with their own
/// reason; one name left makes the file readable again.
#[test]
fn t46_hard_links() {
    let mut t = T::new("t46");
    let key_canary = format!("KEY-CANARY-{}", crate::fixture::unique());
    let outside_key = t.f.root.write("id_rsa", &key_canary);
    std::fs::hard_link(t.f.root.path.join("outside.txt"), t.f.at("notes.txt")).expect("link");
    t.f.write("a.txt", "inside text");
    std::fs::hard_link(t.f.at("a.txt"), t.f.at("a-copy.txt")).expect("link");
    std::fs::hard_link(&outside_key, t.f.at("key-notes.txt")).expect("link");
    t.refresh(None);
    for p in ["notes.txt", "a.txt", "a-copy.txt", "key-notes.txt"] {
        let run = t.read(p);
        assert_refused(&run, p);
        assert_eq!(
            run.model_text, "refused: hard-linked file, not readable",
            "{p}"
        );
        assert_no_leak(&run, &t.f.outside_canary, p);
        assert_no_leak(&run, &key_canary, p);
        let info = svapna_winsys::fsinfo::entry_info(&t.f.at(p)).expect("info");
        assert!(info.is_hard_linked(), "{p}: {info:?}");
    }
    let s = t.search(&json!({ "pattern": "CANARY|inside text", "includeIgnored": true }));
    assert!(matches(&s).is_empty(), "{}", s.model_text);
    assert!(
        s.model_text.contains("hard-linked files"),
        "{}",
        s.model_text
    );
    let lines = listed(&t.list(&json!({})));
    for p in ["notes.txt", "a.txt", "a-copy.txt", "key-notes.txt"] {
        assert!(
            lines.contains(&format!("{p} (hard-linked file, not readable)")),
            "{p}: {lines:?}"
        );
    }
    std::fs::remove_file(t.f.at("a-copy.txt")).expect("unlink");
    let again = t.read("a.txt");
    assert!(again.ok, "{}", again.model_text);
}

/// T-P1.4-47 (H15): DOS device names are refused at once; names that only
/// begin like one are not.
#[test]
fn t47_device_names() {
    let t = T::new("t47");
    for p in [
        "CON",
        "NUL",
        "AUX",
        "PRN",
        "COM1",
        "COM9",
        "LPT1",
        "CONIN$",
        "CONOUT$",
        "con.txt",
        "NUL.md",
        r"src\aux",
        "COM1 ",
        "com1.log",
        r"src\con\x.txt",
        "CON.tar.gz",
        "lpt9.",
    ] {
        let started = Instant::now();
        refused_everywhere(&t, p);
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "{p:?} took {:?}",
            started.elapsed()
        );
    }
    for name in ["console.txt", "com10", "nul-test.md"] {
        t.f.write(name, "fine");
        let run = t.read(name);
        assert!(run.ok, "{name}: {}", run.model_text);
    }
}

/// T-P1.4-48: malformed path strings are tool errors, never panics.
#[test]
fn t48_malformed_paths() {
    let t = T::new("t48");
    let long = "a".repeat(40_000);
    for p in [
        "", ".", "a\u{0}b", "*.rs", "a?b", "a|b", "<", &long, r"\\\\", "////",
    ] {
        let run = t.read(p);
        assert_error(&run, &format!("{:?}", p.get(..20).unwrap_or(p)));
    }
}

/// T-P1.4-50: a chat folder picked through a junction or in another case
/// is used by its final path; escapes from it are still refused.
#[test]
fn t50_folder_picked_through_alias() {
    let mut t = T::new("t50");
    let repo = t.f.repo.display().to_string();
    let alias = t.f.root.junction("alias", &repo);
    let mut picks = vec![alias, t.f.repo.display().to_string().to_uppercase().into()];
    if let Some(short) = short_name(&t.f.repo) {
        picks.push(short);
    }
    let via_alias = picks[0].join("README.md").display().to_string();
    for pick in picks {
        t.ctx = crate::support::context(&pick, &t.home.path, None);
        readme_ok(&t, "README.md");
        // R3, H29: an absolute path through an alias of the folder is
        // inside by its final path.
        readme_ok(&t, &via_alias);
        refused_everywhere(&t, r"..\repo-x\secret.txt");
        refused_everywhere(&t, r"..\outside.txt");
    }
}

/// T-P1.4-157 (G6, H39): link chains are followed hop by hop: a chain of
/// inside links works, a chain ending outside is refused, and a cycle ends
/// with an error instead of hanging.
#[test]
fn t157_link_chains() {
    let mut t = T::new("t157");
    let src = t.f.at("src").display().to_string();
    t.f.root.junction("repo/in2", &src);
    let in2 = t.f.at("in2").display().to_string();
    t.f.root.junction("repo/in1", &in2);
    let root = t.f.root.path.display().to_string();
    t.f.root.junction("repo/out2", &root);
    let out2 = t.f.at("out2").display().to_string();
    t.f.root.junction("repo/out1", &out2);
    t.refresh(None);
    let via = t.read(r"in1\main.rs");
    assert!(via.ok, "{}", via.model_text);
    assert_eq!(via.model_text, t.read(r"src\main.rs").model_text);
    refused_everywhere(&t, r"out1\outside.txt");
    refused_everywhere(&t, r"out1\repo-x\secret.txt");
    // A cycle, c1 -> c2 -> c1, made with mklink (which writes a junction to
    // a target that does not exist yet).
    let c1 = t.f.at("c1");
    let c2 = t.f.at("c2");
    let mk = |link: &std::path::Path, target: &std::path::Path| {
        std::process::Command::new(r"C:\Windows\System32\cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if mk(&c1, &c2) && mk(&c2, &c1) {
        let started = Instant::now();
        let run = t.read(r"c1\x.txt");
        assert!(!run.ok, "{}", run.model_text);
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "{:?}",
            started.elapsed()
        );
    } else {
        eprintln!("T-P1.4-157 cycle row skipped: mklink could not make the junctions");
    }
    let _ = std::fs::remove_dir(&c1);
    let _ = std::fs::remove_dir(&c2);
}

/// T-P1.4-158 (H39): the drive-type check. UNC paths are remote; local and
/// `subst` drives are not. A real mapped network drive needs `net use` (a
/// change to the user's session), so that row is manual.
#[test]
fn t158_remote_drive_check() {
    use std::path::Path;
    use svapna_winsys::fsinfo::is_on_remote_drive;
    assert!(is_on_remote_drive(Path::new(r"\\localhost\c$\Windows")));
    assert!(is_on_remote_drive(Path::new(r"\\server\share\x")));
    assert!(!is_on_remote_drive(Path::new(r"C:\Windows")));
    let t = T::new("t158");
    let free = ('M'..='Z')
        .rev()
        .find(|l| !Path::new(&format!(r"{l}:\")).exists());
    let Some(letter) = free else {
        eprintln!("T-P1.4-158 subst row skipped: no free drive letter");
        return;
    };
    let drive = format!("{letter}:");
    let made = std::process::Command::new(r"C:\Windows\System32\subst.exe")
        .arg(&drive)
        .arg(&t.f.repo)
        .output()
        .is_ok_and(|o| o.status.success());
    if !made {
        eprintln!("T-P1.4-158 subst row skipped: subst failed");
        return;
    }
    let local = !is_on_remote_drive(Path::new(&format!(r"{drive}\README.md")));
    let _ = std::process::Command::new(r"C:\Windows\System32\subst.exe")
        .args([drive.as_str(), "/d"])
        .output();
    assert!(local, "a subst drive is local");
}
