//! Writing on the judged path (T2, T3, T6, T7, L8): T-P2.4-10, 11 (leftovers), 13 to 16 and 22's file rows, at the library level; a swap after the verdict is made before the tool runs, which is what the tool's own re-check sees.

use std::os::windows::fs::MetadataExt as _;

use svapna_agent::tools::files::remove_leftover;
use svapna_agent::tools::write::{WriteFileArgs, check_args};

use crate::h::{
    Lab, can_symlink, edit_at, names, sddl, sha, skip, state, sys, temp_form, write_at,
};

const HIDDEN: u32 = 0x2;
const ARCHIVE: u32 = 0x20;

/// T-P2.4-10, 15: an edit and a replacing write keep the file's attributes, owner and access list, and leave no temporary file (T2, T3, N6).
#[test]
fn t10_t15_attributes_and_access_list_kept() {
    let lab = Lab::new("t10");
    for (row, protected) in [("inherited", false), ("protected", true)] {
        for tool in ["edit", "write"] {
            let dir = lab.base.join(format!("{row}-{tool}"));
            std::fs::create_dir_all(&dir).expect("dir");
            let p = dir.join("a.txt");
            std::fs::write(&p, "old\n").expect("w");
            let shown = p.display().to_string();
            sys("attrib.exe", &["+h", "+a", &shown]);
            sys("icacls.exe", &[&shown, "/grant", "*S-1-5-32-545:(R)"]);
            if protected {
                sys("icacls.exe", &[&shown, "/inheritance:d"]);
            }
            let acl = sddl(&p);
            let attrs = std::fs::metadata(&p).expect("m").file_attributes();
            assert_eq!(attrs & (HIDDEN | ARCHIVE), HIDDEN | ARCHIVE, "{row}");
            let (run, started) = if tool == "edit" {
                edit_at(&p, "old", "new", false)
            } else {
                write_at(&p, "a.txt", "new\n")
            };
            assert!(run.run.ok, "{row} {tool}: {}", run.run.model_text);
            assert_eq!(std::fs::read_to_string(&p).expect("r"), "new\n");
            assert_eq!(
                std::fs::metadata(&p).expect("m").file_attributes() & (HIDDEN | ARCHIVE),
                HIDDEN | ARCHIVE,
                "{row} {tool}: attributes"
            );
            assert_eq!(sddl(&p), acl, "{row} {tool}: access list");
            assert_eq!(names(&dir), ["a.txt"], "{row} {tool}: no temp file left");
            assert_eq!(started.len(), 1);
            assert!(temp_form(&started[0].0, "a.txt"), "Q45: {}", started[0].0);
        }
    }
}

/// T-P2.4-13: a link, a moved folder, a new hard link or a deletion after the verdict makes the tool refuse; nothing is written anywhere (T6, N6, A10).
#[test]
fn t13_swap_after_verdict_writes_nothing() {
    let mut lab = Lab::new("t13");
    let v = lab.put("victim/v.txt", "victim\n");
    lab.put("victim/a.txt", "victim a\n");
    let victim = lab.at("victim");
    let rules = lab.at("home/rules");
    std::fs::create_dir_all(&rules).expect("rules");
    let snap_v = || -> Vec<(String, String)> {
        names(&victim)
            .into_iter()
            .map(|n| {
                let p = victim.join(&n);
                (n, sha(&std::fs::read(&p).unwrap_or_default()))
            })
            .collect()
    };
    let before_v = snap_v();
    let changed = |t: &str| t.contains("changed after it was checked");

    // b: `src` moved away and replaced by a junction into the victim folder.
    lab.put("ws1/src/a.txt", "old\n");
    let judged = lab.at("ws1/src/a.txt");
    std::fs::rename(lab.at("ws1/src"), lab.at("ws1/src-moved")).expect("move");
    lab.root.junction("ws1/src", &victim.display().to_string());
    let (run, started) = edit_at(&judged, "victim", "PWNED", false);
    assert!(
        !run.run.ok && changed(&run.run.model_text),
        "b: {}",
        run.run.model_text
    );
    assert!(started.is_empty(), "b: nothing started");

    // c: a hard link made to the target.
    let c = lab.put("ws2/a.txt", "old\n");
    std::fs::hard_link(&c, lab.at("ws2-link.txt")).expect("hard link");
    let (run, _) = edit_at(&c, "old", "new", false);
    assert!(
        !run.run.ok && run.run.model_text.contains("hard-linked"),
        "c: {}",
        run.run.model_text
    );
    assert_eq!(std::fs::read_to_string(&c).expect("r"), "old\n");

    // d: the target deleted.
    let d = lab.put("ws3/a.txt", "old\n");
    std::fs::remove_file(&d).expect("rm");
    let (run, _) = edit_at(&d, "old", "new", false);
    assert!(!run.run.ok && run.run.model_text.contains("not found"), "d");

    // e: a new file whose missing parent became a junction into the victim folder.
    std::fs::create_dir_all(lab.at("ws4")).expect("ws4");
    let e = lab.at("ws4/newdir/x.txt");
    lab.root
        .junction("ws4/newdir", &victim.display().to_string());
    let (run, _) = write_at(&e, "newdir/x.txt", "PWNED\n");
    assert!(
        !run.run.ok && changed(&run.run.model_text),
        "e: {}",
        run.run.model_text
    );
    assert!(
        !victim.join("x.txt").exists(),
        "e: nothing written through the junction"
    );

    // f: a new file whose folder became a junction into svapna home's rules folder.
    std::fs::create_dir_all(lab.at("ws5")).expect("ws5");
    let f = lab.at("ws5/src/new.txt");
    lab.root.junction("ws5/src", &rules.display().to_string());
    let (run, _) = write_at(&f, "src/new.txt", "PWNED\n");
    assert!(
        !run.run.ok && changed(&run.run.model_text),
        "f: {}",
        run.run.model_text
    );
    assert!(
        names(&rules).is_empty(),
        "f: nothing written in svapna home"
    );

    // g: moved away and back before the tool runs: the re-check is on what is there now.
    let g = lab.put("ws6/src/a.txt", "old\n");
    std::fs::rename(lab.at("ws6/src"), lab.at("ws6/src-x")).expect("away");
    std::fs::rename(lab.at("ws6/src-x"), lab.at("ws6/src")).expect("back");
    let (run, _) = edit_at(&g, "old", "new", false);
    assert!(run.run.ok, "g: {}", run.run.model_text);

    // a: the target replaced by a symbolic link to the victim file (Developer Mode).
    if can_symlink(&lab.base) {
        let a = lab.put("ws7/a.txt", "old\n");
        std::fs::remove_file(&a).expect("rm");
        std::os::windows::fs::symlink_file(&v, &a).expect("symlink");
        let (run, _) = edit_at(&a, "victim", "PWNED", false);
        assert!(
            !run.run.ok && changed(&run.run.model_text),
            "a: {}",
            run.run.model_text
        );
        let (run, _) = write_at(&a, "a.txt", "PWNED\n");
        assert!(!run.run.ok, "a (write): {}", run.run.model_text);
    } else {
        skip("T-P2.4-13 a", "needs Developer Mode for a symbolic link");
    }
    assert_eq!(snap_v(), before_v, "SNAP(V) unchanged");
}

/// T-P2.4-14: `write_file` creates missing folders and writes exactly the content given; the display says wrote or replaced (T3, A10, Q9, Q10).
#[test]
fn t14_write_exact_content() {
    let lab = Lab::new("t14");
    let rows: [(&str, &str, &str); 4] = [
        ("a/b/c/new.rs", "x\r\ny\n", "wrote a/b/c/new.rs (2 lines)"),
        ("empty.txt", "", "wrote empty.txt (0 lines)"),
        ("bom.txt", "\u{FEFF}x\n", "wrote bom.txt (1 line)"),
        (
            "uni.txt",
            "h\u{e9}llo \u{65e5}\u{672c} \u{1F600}\ra\0b",
            "wrote uni.txt (1 line)",
        ),
    ];
    for (rel, content, display) in rows {
        let p = lab.at(rel);
        let (run, started) = write_at(&p, rel, content);
        assert!(run.run.ok, "{rel}: {}", run.run.model_text);
        assert_eq!(std::fs::read(&p).expect("r"), content.as_bytes(), "{rel}");
        assert_eq!(run.run.display, display, "{rel}");
        assert_eq!(started.len(), 1, "{rel}");
        assert_eq!(
            run.log["sha256Before"],
            serde_json::Value::Null,
            "Q11: {rel}"
        );
        assert_eq!(run.log["sha256After"], sha(content.as_bytes()), "T7: {rel}");
        assert_eq!(run.log["bytesWritten"], content.len(), "T7: {rel}");
    }
    let e = lab.put("src/a.txt", "one\ntwo\n");
    let (run, _) = write_at(&e, "src/a.txt", "1\n2\n3\n");
    assert_eq!(run.run.display, "replaced src/a.txt (3 lines)");
    assert_eq!(run.log["sha256Before"], sha(b"one\ntwo\n"), "T7");
    let big = "a".repeat(10 * 1024 * 1024);
    let ok = lab.at("big/ok.txt");
    let (run, _) = write_at(&ok, "big/ok.txt", &big);
    assert!(run.run.ok, "f: exactly 10 MiB");
    let over = format!("{big}a");
    assert!(
        check_args(&WriteFileArgs {
            path: "x".to_owned(),
            content: over.clone(),
            description: None,
        })
        .is_err()
    );
    let nope = lab.at("over/deep/x.txt");
    let (run, started) = write_at(&nope, "over/deep/x.txt", &over);
    assert!(!run.run.ok && run.run.model_text.contains("10 MiB"), "f");
    assert!(started.is_empty());
    assert!(!lab.at("over").exists(), "f: no folder created (Q9)");
    let dir = lab.base.join("adir");
    std::fs::create_dir_all(&dir).expect("dir");
    let (run, _) = write_at(&dir, "adir", "x");
    assert!(!run.run.ok, "g");
    assert!(dir.is_dir());
    let ro = lab.put("ro.txt", "old\n");
    let mut perms = std::fs::metadata(&ro).expect("m").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&ro, perms).expect("ro");
    let before = state(&ro);
    let (run, _) = write_at(&ro, "ro.txt", "new\n");
    assert!(
        !run.run.ok && run.run.model_text.contains("read-only"),
        "h (Q8)"
    );
    assert_eq!(state(&ro), before);
}

/// T-P2.4-11 c, e, f (library form): repair deletes only the recorded temporary file, and only while it is a regular file with one link (L8, Q45).
#[test]
fn t11_leftover_removal() {
    let mut lab = Lab::new("t11l");
    let folder = lab.at("src");
    std::fs::create_dir_all(&folder).expect("src");
    let victim = lab.put("victim/v.txt", "victim\n");
    let name = ".a.txt.svapna-0011223344556677.tmp";
    let other = ".a.txt.svapna-other.tmp";
    std::fs::write(folder.join(name), "partial").expect("temp");
    std::fs::write(folder.join(other), "keep").expect("other");
    remove_leftover(&folder, name);
    assert_eq!(names(&folder), [other], "c, f: only the recorded name");
    std::fs::hard_link(&victim, folder.join(name)).expect("hard link");
    remove_leftover(&folder, name);
    assert!(folder.join(name).exists(), "e1: a hard link stays");
    std::fs::remove_file(folder.join(name)).expect("rm");
    lab.root.junction(
        &format!("src/{name}"),
        &lab.at("victim").display().to_string(),
    );
    remove_leftover(&folder, name);
    assert!(folder.join(name).exists(), "e2: a junction stays");
    assert!(victim.exists());
    std::fs::remove_dir(folder.join(name)).expect("rm junction");
    std::fs::create_dir_all(folder.join(name)).expect("folder");
    std::fs::write(folder.join(name).join("x.txt"), "x").expect("x");
    remove_leftover(&folder, name);
    assert!(
        folder.join(name).join("x.txt").exists(),
        "e3: a folder stays"
    );
    for bad in ["..", "a\\b", "c:x", ""] {
        remove_leftover(&folder, bad);
    }
    assert_eq!(std::fs::read_to_string(&victim).expect("v"), "victim\n");
}

/// T-P2.4-22 a2 (library form): each edit or write asks for one `started` record, before its temporary file exists, named `.<target>.svapna-<random>.tmp` in the target's folder (L8, Q51); a refused call asks for none.
#[test]
fn t22_started_before_the_temp_file() {
    let lab = Lab::new("t22");
    let p = lab.put("src/a.txt", "old\n");
    let (run, started) = edit_at(&p, "old", "new", false);
    assert!(run.run.ok);
    assert_eq!(started.len(), 1);
    assert!(temp_form(&started[0].0, "a.txt"), "{}", started[0].0);
    assert_eq!(
        crate::h::long(&started[0].1),
        crate::h::long(&lab.at("src")),
        "the target's folder"
    );
    for (old, new) in [("nope", "x"), ("", "x")] {
        let (_, started) = edit_at(&p, old, new, false);
        assert!(started.is_empty(), "{old:?}: refused before any write");
    }
    let (_, started) = write_at(&lab.at("src/b.txt"), "src/b.txt", "b\n");
    assert_eq!(started.len(), 1);
    assert!(temp_form(&started[0].0, "b.txt"));
}
