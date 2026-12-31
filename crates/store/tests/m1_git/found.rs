//! What check 3 refuses, and the one entry it names (T-M1-17, 207 to 209).

use std::path::Path;
use std::process::Command;

use svapna_store::git::modes::Access;
use svapna_store::git::{FoundKind, GuardCheck};

use crate::guards::{names, names_one_of};
use crate::h::{Entry, Lab, assert_found, assert_unread, files_below, junction, put, symlink};

const EXTRA: FoundKind = FoundKind::Extra;
const LINK: FoundKind = FoundKind::Link;
const SHARED: FoundKind = FoundKind::Shared;

fn entry(name: &str, what: FoundKind) -> Entry {
    (name.to_owned(), what)
}

fn folder(lab: &Lab, name: &str) {
    std::fs::create_dir_all(lab.repo().join(name)).expect("mkdir");
}

/// A folder of the victim's holding this file.
fn beside(lab: &Lab, name: &str) -> std::path::PathBuf {
    let dir = lab.victim.join("beside");
    std::fs::create_dir_all(&dir).expect("mkdir");
    if !name.is_empty() {
        put(&dir.join(name), "x");
    }
    dir
}

fn second_link(lab: &Lab, file: &Path) {
    std::fs::hard_link(file, lab.victim.join("second")).expect("a hard link");
}

/// T-M1-17, 207: the entries that may not be in `memory.git`, each named as `extra` (G5, P-S1).
#[test]
fn t17_t207_entries_that_are_refused() {
    for (rel, text, named) in [
        ("commondir", "../victim\n", "commondir"),
        ("objects/info/alternates", "../../victim\n", ""),
        (
            "objects/info/http-alternates",
            "http://example.invalid/\n",
            "",
        ),
        ("info/grafts", "", ""),
        ("info/attributes", "* filter=other\n", ""),
        ("shallow", "", ""),
        ("config.worktree", "[core]\n", ""),
        ("worktrees/x/HEAD", "ref: refs/heads/live\n", "worktrees"),
        ("modules/x/config", "[core]\n", "modules"),
        ("COMMONDIR", "../victim\n", "commondir"),
        ("hooks", "", ""),
        ("refs/replace", "", ""),
    ] {
        names(rel, |lab| {
            put(&lab.repo().join(rel), text);
            entry(if named.is_empty() { rel } else { named }, EXTRA)
        });
    }
}

/// T-M1-17, 207: folders, named and not what is in them (G5).
#[test]
fn t17_t207_folders_that_are_refused() {
    for name in ["commondir", "worktrees", "modules"] {
        names(&format!("{name}, an empty folder"), |lab| {
            folder(lab, name);
            entry(name, EXTRA)
        });
    }
    names("a hook", |lab| {
        lab.put_hook(&lab.repo().join("hooks"), "reference-transaction");
        entry("hooks", EXTRA)
    });
    names("hooks with an empty folder in it", |lab| {
        folder(lab, "hooks/x");
        entry("hooks", EXTRA)
    });
    names("hooks with many files", |lab| {
        for n in 0..50 {
            put(&lab.repo().join(format!("hooks/{n}.sample")), "x");
        }
        entry("hooks", EXTRA)
    });
    names("a replace ref", |lab| {
        lab.hg(&["replace", &lab.mem.blobs[0], &lab.mem.blobs[1]]);
        entry("refs/replace", EXTRA)
    });
}

/// T-M1-17, 207: links and files with a second name, anywhere inside `memory.git` (G5).
#[test]
fn t17_t207_links_are_refused() {
    for rel in ["refs/heads/x", "objects/zz"] {
        names(&format!("{rel} is a junction"), |lab| {
            junction(&lab.repo().join(rel), &lab.victim);
            entry(rel, LINK)
        });
    }
    names("a junction to nothing", |lab| {
        let gone = beside(lab, "");
        junction(&lab.repo().join("objects/zz"), &gone);
        std::fs::remove_dir(gone).expect("remove");
        entry("objects/zz", LINK)
    });
    names("a loose object with a second link", |lab| {
        let object = lab.object(&lab.mem.blobs[0]);
        second_link(lab, &object);
        let inside = object.strip_prefix(lab.repo()).expect("inside");
        entry(inside.to_str().expect("text"), SHARED)
    });
    names("a pack index with a second link", |lab| {
        lab.hg(&["gc", "--quiet"]);
        let index = files_below(&lab.repo())
            .into_iter()
            .map(|(rel, _)| rel)
            .find(|p| p.extension().is_some_and(|x| x == "idx"))
            .expect("a pack index");
        second_link(lab, &lab.repo().join(&index));
        entry(index.to_str().expect("text"), SHARED)
    });
    names("HEAD with a second link", |lab| {
        second_link(lab, &lab.repo().join("HEAD"));
        entry("HEAD", SHARED)
    });
    names("a file svapna doesn't know, with a second link", |lab| {
        let notes = lab.repo().join("notes.txt");
        put(&notes, "x");
        second_link(lab, &notes);
        entry("notes.txt", SHARED)
    });
}

/// T-M1-207, 208: file symbolic links, which need Developer Mode or elevation.
#[test]
fn t207_t208_symbolic_links() {
    let probe = Lab::new("probe");
    let target = |lab: &Lab| lab.victim.join("v.txt");
    if !symlink(&probe.dir.join("l"), &target(&probe)) {
        return;
    }
    for name in ["description", "commondir"] {
        names(&format!("{name} is a symbolic link"), |lab| {
            let link = lab.repo().join(name);
            let _ = std::fs::remove_file(&link);
            assert!(symlink(&link, &target(lab)));
            entry(name, LINK)
        });
    }
    names("shallow is a symbolic link to nothing", |lab| {
        let link = lab.repo().join("shallow");
        assert!(symlink(&link, &lab.victim.join("gone")));
        entry("shallow", LINK)
    });
    names("a symbolic link with a second hard link", |lab| {
        let link = lab.repo().join("description");
        let _ = std::fs::remove_file(&link);
        assert!(symlink(&link, &target(lab)));
        second_link(lab, &link);
        entry("description", LINK)
    });
}

/// T-M1-207: what is allowed passes (G5).
#[test]
fn t207_a_plain_file_passes() {
    let lab = Lab::new("t207");
    put(&lab.repo().join("notes.txt"), "x");
    folder(&lab, "hooks");
    folder(&lab, "refs/replace");
    let git = lab.runner();
    let _ = git.begin().expect("checks 1 and 3 pass");
    git.check_memory(Access::Shared).expect("passes");
}

/// T-M1-208: a listed name that is a link is a link, whatever it leads to (G5).
#[test]
fn t208_a_listed_name_that_is_a_link() {
    for name in ["worktrees", "modules", "hooks", "refs/replace"] {
        for holds in ["", "x"] {
            names(&format!("{name} is a junction, {holds:?} in it"), |lab| {
                junction(&lab.repo().join(name), &beside(lab, holds));
                entry(name, LINK)
            });
        }
    }
}

/// T-M1-208: a listed name is `extra` before it is `shared`, and is named instead of what is in it (G5).
#[test]
fn t208_a_listed_name_and_not_what_is_in_it() {
    names("commondir with a second link", |lab| {
        let file = lab.repo().join("commondir");
        put(&file, "x");
        second_link(lab, &file);
        entry("commondir", EXTRA)
    });
    for name in ["hooks", "refs/replace", "worktrees"] {
        names(&format!("a junction in {name}"), |lab| {
            folder(lab, name);
            junction(&lab.repo().join(name).join("x"), &lab.victim);
            entry(name, EXTRA)
        });
    }
    names("a hook with a second link", |lab| {
        let hook = lab.repo().join("hooks/x");
        put(&hook, "x");
        second_link(lab, &hook);
        entry("hooks", EXTRA)
    });
}

/// T-M1-208 (Q43): the folder above a listed name is the link, so the folder is named (G5).
#[test]
fn t208_a_link_above_a_listed_name() {
    let away = |lab: &Lab, name: &str| {
        let to = beside(lab, "");
        let kept = to.join("kept");
        let from = lab.repo().join(name);
        if from.exists() {
            std::fs::rename(&from, &kept).expect("move");
        } else {
            std::fs::create_dir_all(&kept).expect("mkdir");
        }
        junction(&from, &kept);
        kept
    };
    for (name, file) in [
        ("info", "attributes"),
        ("info", "grafts"),
        ("objects/info", "alternates"),
        ("objects", "info/alternates"),
        ("refs", "replace/x"),
    ] {
        names(&format!("{name} is a junction, with {file}"), |lab| {
            put(&away(lab, name).join(file), "x");
            entry(name, LINK)
        });
    }
    names("info is a junction, with nothing listed", |lab| {
        away(lab, "info");
        entry("info", LINK)
    });
}

/// T-M1-208: the listed names are looked at before the walk, and one of equals is named (G5).
#[test]
fn t208_more_than_one() {
    names("a listed name and a junction", |lab| {
        put(&lab.repo().join("config.worktree"), "x");
        junction(&lab.repo().join("objects/zz"), &lab.victim);
        entry("config.worktree", EXTRA)
    });
    names("a hook and a file with a second link", |lab| {
        put(&lab.repo().join("hooks/x"), "x");
        second_link(lab, &lab.object(&lab.mem.blobs[0]));
        entry("hooks", EXTRA)
    });
    names_one_of("two listed names", |lab| {
        let two = ["commondir", "shallow"];
        for name in two {
            put(&lab.repo().join(name), "x");
        }
        two.map(|name| entry(name, EXTRA)).into()
    });
    names_one_of("a junction and a file with a second link", |lab| {
        junction(&lab.repo().join("objects/zz"), &lab.victim);
        second_link(lab, &lab.repo().join("HEAD"));
        vec![entry("objects/zz", LINK), entry("HEAD", SHARED)]
    });
}

pub fn icacls(dir: &Path, args: &[&str]) {
    let ran = Command::new("icacls").arg(dir).args(args).output();
    let ran = ran.expect("icacls");
    assert!(ran.status.success(), "{ran:?}");
}

/// T-M1-209: a folder that can't be listed fails check 3 with nothing named, unless a listed name is there (G5).
#[test]
fn t209_what_cannot_be_read() {
    let everyone = "*S-1-1-0";
    for name in ["objects/zz", "hooks", "refs/heads"] {
        let lab = Lab::new("t209");
        let git = lab.runner();
        folder(&lab, name);
        let dir = lab.repo().join(name.replace('/', "\\"));
        icacls(&dir, &["/deny", &format!("{everyone}:(RD)")]);
        assert!(std::fs::read_dir(&dir).is_err(), "{name}: still listed");
        assert_unread(name, git.begin(), GuardCheck::Contents);
        assert_unread(name, git.check_memory(Access::Shared), GuardCheck::Contents);
        let commondir = lab.repo().join("commondir");
        put(&commondir, "x");
        let first = [entry("commondir", EXTRA)];
        assert_found(name, git.check_memory(Access::Shared), &lab, &first);
        std::fs::remove_file(commondir).expect("remove");
        icacls(&dir, &["/remove:d", everyone]);
        git.check_memory(Access::Shared).expect("passes");
    }
}
