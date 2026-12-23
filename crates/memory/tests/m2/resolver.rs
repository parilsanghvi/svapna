//! The resolver on real checkouts (T-M2-68, 69, 71 to 74, 77 to 81).

use std::path::Path;
use std::time::Duration;

use svapna_memory::{
    AtTip, Checkout, CheckoutGit, CheckoutRead, CodeRef, Head, NoHead, NodeFile, RefResult,
    Unchecked,
};

use crate::build::*;
use crate::co::{Edit, *};
use crate::fake::*;
use crate::fx::{Built, Fx, MISSING, Plant, append, write};
use crate::h::{Lab, files_below, log_lines, put, real_git, slash, snap};

const PRESENT: RefResult = RefResult::Present;
const PARTIAL: RefResult = RefResult::Unchecked(Unchecked::PartialClone);

fn states(desk: &Desk, checkout: &Checkout, refs: &[CodeRef]) -> Vec<svapna_memory::RefState> {
    let (project, cancel) = (project_id("PA"), Flag::default());
    let resolver = &desk.resolver;
    resolver.check_project(&project, checkout, memory_commit(1), refs, &cancel)
}

fn node_states(desk: &Desk, checkout: &Checkout, refs: &[CodeRef]) -> Vec<svapna_memory::RefState> {
    let (project, cancel) = (project_id("PA"), Flag::default());
    let node = NodeFile {
        code_refs: refs.to_vec(),
        ..n("A node")
    };
    let resolver = &desk.resolver;
    resolver.check_node(&project, checkout, memory_commit(1), &node, &cancel)
}

#[test]
fn t68_the_exact_call_forms() {
    let main = Main::new("m2-forms");
    let (co, c1) = (&main.co, &main.c1);
    let c2 = co.commit(MAIN, &[c1], &[put_text("src/a.ts", "runSnapshots 2\n")]);
    main.origin(&c2);
    let desk = co.desk();
    let whole = with_symbol(at(c1, "src/a.ts"), "runSnapshots");
    let checkout = co.checkout();
    let v1 = [
        "cat-file",
        "-Z",
        "--batch-check=%(objectname) %(objecttype)",
    ];
    co.read_only(|| {
        let refs = [on_branch(whole.clone(), "main")];
        assert_eq!(at_commit(&desk.resolver, &checkout, &refs), [PRESENT]);
        let calls = desk.git.take();
        assert_eq!(forms(&calls), [Form::V1, Form::V2]);
        assert_eq!(calls[0].args, v1);
        let names = [format!("{c1}:src/a.ts"), format!("{c1}^{{commit}}")];
        let mut asked = calls[0].names();
        asked.sort();
        assert_eq!(asked, names);
        let v2 = [
            "grep",
            "-F",
            "-w",
            "-q",
            "-e",
            "runSnapshots",
            c1,
            "--",
            "src/a.ts",
        ];
        assert_eq!(calls[1].args, v2);
        assert!(calls.iter().all(|call| call.git_dir == co.dir.join(".git")));

        let head = desk.resolver.head(&checkout).expect("a head");
        let want = Head {
            branch: Some("main".to_owned()),
            commit: c2.clone(),
        };
        assert_eq!(head, want);
        let calls = desk.git.take();
        assert_eq!(forms(&calls), [Form::V5, Form::V6]);
        assert_eq!(calls[0].args, ["symbolic-ref", "-q", "HEAD"]);
        let v6 = [
            "rev-parse",
            "--verify",
            "-q",
            "--end-of-options",
            "HEAD^{commit}",
        ];
        assert_eq!(calls[1].args, v6);

        assert_eq!(states(&desk, &checkout, &refs).len(), 1);
        let calls = desk.git.take();
        assert_eq!(forms(&calls), [Form::V3, Form::V1, Form::V4, Form::V1]);
        assert_eq!(calls[0].args, ["symbolic-ref", "-q", ORIGIN_HEAD]);
        let merged = format!("--merged={c2}");
        let v4 = ["for-each-ref", &merged, "--format=%(refname)", "--stdin"];
        assert_eq!(calls[2].args, v4);
        assert_eq!(calls[2].stdin, b"refs/heads/main\n");
        let tips = calls[1].names();
        for name in ["refs/heads/main", "refs/remotes/origin/main"] {
            assert!(tips.contains(&format!("{name}^{{commit}}")), "{tips:?}");
        }

        let described = format!("x-1-g{}", &c1[..7]);
        states(&desk, &checkout, &[on_branch(whole.clone(), &described)]);
        let calls = desk.git.take();
        assert_eq!(forms(&calls), [Form::V3, Form::V1, Form::V7, Form::V1]);
        let v7 = ["for-each-ref", "--format=%(refname)", "--stdin"];
        assert_eq!(calls[2].args, v7);
        assert_eq!(calls[2].names(), [format!("refs/heads/{described}")]);

        node_states(&desk, &checkout, &refs);
        let calls = desk.git.take();
        let want = [Form::V3, Form::V1, Form::V4, Form::V1, Form::V2];
        assert_eq!(forms(&calls), want);
        assert_eq!(calls[4].searched(), ("runSnapshots", &*c2, "src/a.ts"));
    });
}

#[test]
fn t69_paths_and_symbols_are_taken_as_they_are() {
    let main = Main::new("m2-plain");
    let (co, c1) = (&main.co, &*main.c1);
    let desk = co.desk();
    let checkout = co.checkout();
    let own = [
        ("-x.ts", "inDash"),
        ("app/[id]/route.ts", "inBrackets"),
        ("app/i/route.ts", "inLetter"),
        ("(group)/page.ts", "inGroup"),
        ("*", "inStar"),
    ];
    let symbols = [
        "-e",
        "--open-files-in-pager=touch m2-marked",
        "-Otouch m2-marked",
        "--no-index",
        ".*",
        "run.napshots",
        "$(x)",
        "\"; x",
    ];
    let before = files_below(&co.lab.home).len();
    co.read_only(|| {
        for (path, symbol) in own {
            let refs = [at(c1, path), with_symbol(at(c1, path), symbol)];
            let got = at_commit(&desk.resolver, &checkout, &refs);
            assert_eq!(got, [PRESENT; 2], "{path}");
            for (other, theirs) in own.iter().filter(|(other, _)| *other != path) {
                let refs = [with_symbol(at(c1, path), theirs)];
                let got = at_commit(&desk.resolver, &checkout, &refs);
                assert_eq!(got, [RefResult::SymbolMissing], "{path} for {other}'s");
            }
        }
        let refs = [
            with_symbol(at(c1, "*"), "runSnapshots"),
            at(c1, "--output=x"),
        ];
        let got = at_commit(&desk.resolver, &checkout, &refs);
        assert_eq!(got, [RefResult::SymbolMissing, RefResult::PathMissing]);
        desk.git.take();
        let refs = symbols.map(|symbol| with_symbol(at(c1, "src/a.ts"), symbol));
        let got = at_commit(&desk.resolver, &checkout, &refs);
        assert_eq!(got, [RefResult::SymbolMissing; 8]);
        let calls = desk.git.take();
        let searched = calls.iter().filter(|call| call.form == Form::V2);
        let searched: Vec<_> = searched.map(|call| call.searched().0.to_owned()).collect();
        assert_eq!(searched, symbols);
    });
    let marked = |(path, _): &(std::path::PathBuf, _)| path.ends_with("m2-marked");
    assert!(!files_below(&co.lab.dir).iter().any(marked));
    assert_eq!(files_below(&co.lab.home).len(), before);
}

/// A partial clone's remote on this computer over ssh, whose ssh program is a marker.
fn ssh_config(fx: &Fx, remote: &str, marker: &str) -> String {
    let run = fx.mark(marker).replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "[core]\n\trepositoryformatversion = 1\n\tsshCommand = \"{run}\"\n[extensions]\n\tpartialClone = {remote}\n[remote \"{remote}\"]\n\turl = ssh://localhost/{remote}.git\n\tpromisor = true\n\tpartialclonefilter = blob:none\n"
    )
}

/// Plants the same as [`Plant::Ssh`], [`Plant::Submodule`] and [`Plant::Include`], with every remote on this computer.
fn plant_near(fx: &Fx, plant: Plant, name: &str) -> Built {
    let mut built = fx.clean(name);
    let config = built.path.join(".git/config");
    let ghost = |remote: &str| {
        let ghost = built.path.join(format!(".git/refs/heads/ghost-{remote}"));
        write(&ghost, &format!("{MISSING}\n"));
    };
    let fsmonitor = |marker: &str| {
        let run = fx.mark(marker);
        format!("[core]\n\tfsmonitor = \"{run}\"\n")
    };
    match plant {
        Plant::Ssh => {
            append(&config, &ssh_config(fx, "pssh", "c-ssh"));
            ghost("pssh");
        }
        Plant::Include => {
            let included = fx.base.join(format!("included-{name}.gitconfig"));
            let text = ssh_config(fx, "inc", "c-include-ssh") + &fsmonitor("c-include-fsmonitor");
            write(&included, &text);
            let line = format!("[include]\n\tpath = \"{}\"\n", slash(&included));
            append(&config, &line);
            ghost("inc");
        }
        Plant::Submodule => {
            let sub = built.path.join("sub");
            std::fs::create_dir_all(&sub).expect("sub");
            fx.hg(&sub, &["init", "-q", "-b", "main"]);
            write(&sub.join("s.rs"), "pub fn alpha_sub() {}\n");
            fx.hg(&sub, &["add", "-A"]);
            fx.hg(&sub, &["commit", "-q", "-m", "s"]);
            let text = "[submodule \"sub\"]\n\tpath = sub\n\turl = ./sub\n";
            write(&built.path.join(".gitmodules"), text);
            fx.hg(&built.path, &["add", ".gitmodules"]);
            let entry = format!("160000,{MISSING},sub");
            let add = ["update-index", "--add", "--cacheinfo", &entry];
            fx.hg(&built.path, &add);
            fx.hg(&built.path, &["commit", "-q", "-m", "sub"]);
            built.head = fx.hg(&built.path, &["rev-parse", "HEAD"]);
            let text = ssh_config(fx, "origin", "c-sub-ssh") + &fsmonitor("c-sub-fsmonitor");
            append(&sub.join(".git/config"), &text);
            let text = "[submodule \"sub\"]\n\turl = ./sub\n\tactive = true\n[submodule]\n\trecurse = true\n";
            append(&config, text);
        }
        other => unreachable!("{other:?}"),
    }
    fx.clear();
    built
}

/// Asks everything the resolver can be asked of a planted checkout.
fn ask_all(desk: &Desk, built: &Built, ghost: &str) {
    let checkout = Checkout::At(built.path.clone());
    let head = &*built.head;
    let described = format!("x-1-g{}", &head[..7]);
    let refs = [
        on_branch(with_symbol(at(head, "src/lib.rs"), "alpha"), "main"),
        with_symbol(at(head, "src/lib.rs"), "alpha"),
        on_branch(at(head, "src/none.rs"), "main"),
        at(MISSING, "src/lib.rs"),
        on_branch(with_symbol(at(head, "src/lib.rs"), "beta"), ghost),
        at(head, "sub/s.rs"),
        on_branch(at(head, "src/lib.rs"), &described),
    ];
    let got = at_commit(&desk.resolver, &checkout, &refs);
    assert_eq!(got[..2], [PRESENT; 2]);
    assert_eq!(got[3], RefResult::CommitMissing);
    assert_ne!(got[2], PRESENT);
    let found = desk.resolver.head(&checkout).expect("a head");
    assert_eq!(found.commit, built.head);
    assert_eq!(states(desk, &checkout, &refs).len(), refs.len());
    let fresh = Desk {
        git: desk.git.clone(),
        resolver: svapna_memory::Resolver::new(desk.git.clone()),
    };
    assert_eq!(node_states(&fresh, &checkout, &refs).len(), refs.len());
    let mut seen = forms(&desk.git.take());
    seen.sort();
    seen.dedup();
    let all = [
        Form::V1,
        Form::V2,
        Form::V3,
        Form::V4,
        Form::V5,
        Form::V6,
        Form::V7,
    ];
    assert_eq!(seen, all);
}

/// An unguarded read and the marker it leaves.
type Control<'a> = Option<(&'a [&'a str], &'a str)>;

#[test]
fn t71_nothing_planted_runs() {
    let read = ["cat-file", "-e", MISSING];
    let text = ["grep", "--textconv", "alpha", "HEAD", "--", "src/lib.rs"];
    // Each plant's ghost branch, and the unguarded read that sets it off with its marker.
    let rows: [(Plant, &str, Control<'_>); 11] = [
        (Plant::Ssh, "ghost-pssh", Some((&read, "c-ssh"))),
        (Plant::Ext, "ghost-pext", Some((&read, "c-ext"))),
        (Plant::File, "ghost-pfile", Some((&read, "c-uploadpack"))),
        (Plant::Submodule, "none", None),
        (Plant::Textconv, "none", Some((&text, "textconv"))),
        (Plant::Pager, "none", None),
        (Plant::Fsmonitor, "none", None),
        (Plant::Include, "ghost-inc", Some((&read, "c-include-ssh"))),
        (Plant::AltRefs, "none", None),
        (Plant::AltOnly, "none", None),
        (Plant::Clean, "none", None),
    ];
    let lab = Lab::new("m2-plants");
    for (n, (plant, ghost, control)) in rows.into_iter().enumerate() {
        let fx = Fx::new(&lab.dir, &format!("p{n}"), &real_git());
        let near = matches!(plant, Plant::Ssh | Plant::Submodule | Plant::Include);
        let built = if near {
            plant_near(&fx, plant, "ck")
        } else {
            fx.build("ck", &[plant])
        };
        let before = snap(&built.path);
        ask_all(&Desk::new(&lab), &built, ghost);
        fx.assert_none(&format!("{plant:?}"));
        assert!(
            snap(&built.path) == before,
            "{plant:?} changed the checkout"
        );
        if let Some((args, marker)) = control {
            let _ = fx.out(&built.path, args);
            let hits = fx.hits();
            assert!(hits.iter().any(|hit| hit == marker), "{plant:?}: {hits:?}");
        }
    }
}

#[test]
fn t72_a_checkout_nobody_can_read() {
    let main = Main::new("m2-no-call");
    let (lab, c1) = (&main.co.lab, &*main.c1);
    let plain = lab.dir.join("plain");
    std::fs::create_dir(&plain).expect("a folder");
    let missing = Desk::on(lab, Some(lab.dir.join("no-git").join("git.exe")));
    let real = Desk::new(lab);
    let rows = [
        (&real, Checkout::None, Unchecked::NoCheckout),
        (&real, Checkout::Mismatched, Unchecked::Mismatched),
        (&real, Checkout::At(plain), Unchecked::NotGit),
        (&real, Checkout::At(lab.dir.join("gone")), Unchecked::NotGit),
        (&missing, main.co.checkout(), Unchecked::GitMissing),
        (&real, on_no_drive(lab), Unchecked::NotLocal),
    ];
    let refs = [
        on_branch(with_symbol(at(c1, "src/a.ts"), "runSnapshots"), "main"),
        at(c1, "src"),
        at(c1, "gone.ts"),
    ];
    for (desk, checkout, cause) in rows {
        let got = at_commit(&desk.resolver, &checkout, &refs);
        assert_eq!(got, [RefResult::Unchecked(cause); 3], "{cause:?}");
        let head = desk.resolver.head(&checkout);
        assert_eq!(head, Err(NoHead::Unchecked(cause)));
        let (project, lines) = log_lines(|| states(desk, &checkout, &refs));
        let node = node_states(desk, &checkout, &refs);
        assert_eq!(project, node);
        assert_all_unchecked(&project, cause);
        let line = lines.iter().find(|line| line.contains("processes="));
        let line = line.expect("the check's line");
        assert!(line.contains("processes=0 "), "{cause:?}: {line}");
    }
}

/// Every state has this one cause wherever the ref has something to check.
#[track_caller]
pub fn assert_all_unchecked(states: &[svapna_memory::RefState], cause: Unchecked) {
    for state in states {
        let said = format!("{state:?}");
        let (at_commit, symbol) = (state.at_commit, state.symbol);
        assert_eq!(at_commit, svapna_memory::AtCommit::Unchecked(cause));
        let tip = matches!(state.at_tip, AtTip::None) || state.at_tip == AtTip::Unchecked(cause);
        let none = svapna_memory::SymbolState::None;
        let symbol = symbol == none || symbol == svapna_memory::SymbolState::Unchecked(cause);
        assert!(tip && symbol && state.tip.is_none(), "{said}");
        assert!(!state.is_stale(), "{said}");
    }
}

#[test]
fn t73_every_result_from_a_real_checkout() {
    for main in [Main::new("m2-results"), Main::sha256("m2-results-256")] {
        let c1 = &*main.c1;
        let lost = "0".repeat(c1.len() - 1) + "1";
        let symbol = |path, symbol| with_symbol(at(c1, path), symbol);
        let rows = [
            (at(c1, "src/a.ts"), PRESENT),
            (at(c1, "src"), PRESENT),
            (symbol("src/a.ts", "runSnapshots"), PRESENT),
            (at(c1, "link.ts"), PRESENT),
            (at(&lost, "src/a.ts"), RefResult::CommitMissing),
            (at(c1, "src/b.ts"), RefResult::PathMissing),
            (at(c1, "SRC/a.ts"), RefResult::PathMissing),
            (at(c1, "readme.md"), RefResult::PathMissing),
            (at(c1, "sub"), RefResult::PathMissing),
            (at(c1, "sub/x"), RefResult::PathMissing),
            (symbol("src", "runSnapshots"), RefResult::SymbolOnFolder),
            (symbol("src/a.ts", "noSuchName"), RefResult::SymbolMissing),
            (symbol("link.ts", "runSnapshots"), RefResult::SymbolMissing),
            (symbol("u16.txt", "runSnapshots"), RefResult::SymbolMissing),
        ];
        let (refs, want): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
        let desk = main.co.desk();
        let got = main
            .co
            .read_only(|| at_commit(&desk.resolver, &main.co.checkout(), &refs));
        for ((code_ref, got), want) in refs.iter().zip(&got).zip(&want) {
            assert_eq!(got, want, "{code_ref:?}");
        }
        let calls = forms(&desk.git.take());
        let want = [Form::V1, Form::V2, Form::V2, Form::V2, Form::V2];
        assert_eq!(calls, want);
    }
}

#[test]
fn t74_ids_that_are_not_the_commit() {
    let main = Main::new("m2-ids");
    let (co, c1) = (&main.co, &*main.c1);
    let object = |kind: &str, text: &str| {
        let file = co.lab.dir.join("object");
        put(&file, text);
        let file = slash(&file);
        co.git(&["hash-object", "-t", kind, "-w", "--literally", &file])
    };
    let who = "tagger Fixture <fixture@example.test> 1797580000 +0000";
    let tag = object(
        "tag",
        &format!("object {c1}\ntype commit\ntag v1\n{who}\n\nv1\n"),
    );
    co.set("refs/tags/v1", &tag);
    assert_eq!(co.id("refs/tags/v1^{commit}"), c1);
    let wide = Main::sha256("m2-ids-256");
    let desk = co.desk();
    let other = Co::empty("m2-ids-other");
    let elsewhere = other.commit(MAIN, &[], &[put_text("src/a.ts", "another\n")]);
    for id in [
        tag,
        co.id(&format!("{c1}^{{tree}}")),
        co.id(&format!("{c1}:src/a.ts")),
        wide.c1.clone(),
        elsewhere,
    ] {
        let got = at_commit(&desk.resolver, &co.checkout(), &[at(&id, "src/a.ts")]);
        assert_eq!(got, [RefResult::CommitMissing], "{id}");
    }
    let start = &wide.c1[..40];
    let desk = wide.co.desk();
    let refs = [at(start, "src/a.ts"), at(&wide.c1, "src/a.ts")];
    let got = at_commit(&desk.resolver, &wide.co.checkout(), &refs);
    assert_eq!(got, [RefResult::CommitMissing, PRESENT]);
}

/// Clones a checkout on this computer into a folder beside it, with nothing checked out.
fn clone(co: &Co, name: &str, how: &str) -> std::path::PathBuf {
    co.git(&["config", "uploadpack.allowFilter", "true"]);
    let to = co.lab.dir.join(name);
    let from = format!("file:///{}", slash(&co.dir));
    co.git(&["clone", "-q", "--no-checkout", how, &from, &slash(&to)]);
    to
}

fn in_folder(co: &Co, folder: &Path, args: &[&str]) -> String {
    let folder = slash(folder);
    co.git(&[&["-C", &folder], args].concat())
}

#[test]
fn t77_partial_shallow_and_linked_checkouts() {
    let main = Main::new("m2-partial");
    let (co, c1) = (&main.co, &*main.c1);
    let c2 = &*co.commit(MAIN, &[c1], &[put_text("src/b.ts", "second\n")]);
    let desk = co.desk();
    let ask = |folder: &Path, refs: &[CodeRef]| {
        let before = snap(folder);
        let checkout = Checkout::At(folder.to_owned());
        let got = at_commit(&desk.resolver, &checkout, refs);
        assert!(snap(folder) == before, "{}", folder.display());
        got
    };
    let part = clone(co, "part", "--filter=blob:none");
    let file = at(c1, "src/a.ts");
    let symbol = with_symbol(file.clone(), "runSnapshots");
    let absent = at(c1, "src/none.ts");
    let refs = [file.clone(), symbol, absent.clone(), at(c1, "src")];
    let got = ask(&part, &refs);
    assert_eq!(got, [PARTIAL, PARTIAL, PARTIAL, PRESENT]);
    in_folder(co, &part, &["cat-file", "-p", &format!("{c1}:src/a.ts")]);
    let refs = [file.clone(), at(c1, "Readme.md")];
    assert_eq!(ask(&part, &refs), [PRESENT, PARTIAL]);
    let linked = co.lab.dir.join("part-linked");
    let add = ["worktree", "add", "-q", "--no-checkout", "--detach"];
    in_folder(co, &part, &[&add[..], &[&slash(&linked)]].concat());
    assert!(linked.join(".git").is_file());
    assert_eq!(
        ask(&linked, std::slice::from_ref(&absent)),
        [RefResult::PathMissing]
    );

    let bare = clone(co, "tree0", "--filter=tree:0");
    assert_eq!(ask(&bare, std::slice::from_ref(&file)), [PARTIAL]);

    let shallow = clone(co, "shallow", "--depth=1");
    let refs = [file.clone(), at(c2, "src/a.ts")];
    assert_eq!(ask(&shallow, &refs), [RefResult::CommitMissing, PRESENT]);

    let tree = co.lab.dir.join("linked");
    co.git(&[
        "worktree",
        "add",
        "-q",
        "--no-checkout",
        "-b",
        "side",
        &slash(&tree),
    ]);
    assert!(tree.join(".git").is_file());
    let refs = [file.clone(), absent.clone()];
    assert_eq!(ask(&tree, &refs), [PRESENT, RefResult::PathMissing]);

    let objects = co.dir.join(".git").join("objects");
    put(&objects.join("x.promisor"), "");
    assert_eq!(ask(&co.dir, &refs), [PRESENT, RefResult::PathMissing]);
    put(&objects.join("pack").join("x.promisor"), "");
    assert_eq!(ask(&co.dir, &refs), [PRESENT, PARTIAL]);
    assert_eq!(ask(&tree, &refs), [PRESENT, RefResult::PathMissing]);
}

#[test]
fn t78_the_current_branch_and_commit() {
    let main = Main::new("m2-head");
    let (co, c1) = (&main.co, &*main.c1);
    let desk = co.desk();
    let head = |checkout: &Checkout| desk.resolver.head(checkout);
    let on = |branch: Option<&str>, commit: &str| {
        Ok(Head {
            branch: branch.map(str::to_owned),
            commit: commit.to_owned(),
        })
    };
    assert_eq!(head(&co.checkout()), on(Some("main"), c1));
    let c2 = &*co.commit("refs/heads/feat/x", &[c1], &[Edit::Gone("Readme.md")]);
    co.raw_ref("HEAD", "ref: refs/heads/feat/x");
    assert_eq!(head(&co.checkout()), on(Some("feat/x"), c2));
    let tree = co.lab.dir.join("linked");
    let add = ["worktree", "add", "-q", "--no-checkout", "-b", "side"];
    co.git(&[&add[..], &[&slash(&tree), c1]].concat());
    assert_eq!(head(&Checkout::At(tree)), on(Some("side"), c1));
    co.raw_ref("HEAD", c1);
    co.read_only(|| assert_eq!(head(&co.checkout()), on(None, c1)));

    let empty = Co::empty("m2-head-empty");
    let got = empty.read_only(|| empty.desk().resolver.head(&empty.checkout()));
    assert_eq!(got, Err(NoHead::NoCommits));

    let wide = Main::sha256("m2-head-256");
    let got = wide.co.desk().resolver.head(&wide.co.checkout());
    assert_eq!(got, on(Some("main"), &wide.c1));
}

#[test]
fn t79_names_git_holds_but_svapna_refuses() {
    let main = Main::new("m2-names");
    let (co, c1) = (&main.co, &*main.c1);
    let desk = co.desk();
    let odd = "x\u{202E}y";
    co.set(&format!("refs/remotes/origin/{odd}"), c1);
    let gone = [on_branch(at(c1, "src/a.ts"), "gone")];
    for name in ["x@{u}", odd] {
        let head = format!("ref: refs/remotes/origin/{name}");
        co.raw_ref("refs/remotes/origin/HEAD", &head);
        let got = states(&desk, &co.checkout(), &gone);
        let tip = got[0].tip.as_ref().map(|tip| &*tip.name);
        assert_eq!(tip, Some(MAIN), "{name:?}");
        let calls = desk.git.take();
        assert!(!calls.iter().any(|call| call.holds(name)), "{name:?}");
    }
    co.raw_ref("HEAD", "ref: refs/heads/x@{u}");
    let got = desk.resolver.head(&co.checkout());
    let failed = Err(NoHead::Unchecked(Unchecked::GitFailed));
    let no_branch = |head: &Head| head.branch.is_none();
    assert!(
        got == failed || got.as_ref().is_ok_and(no_branch),
        "{got:?}"
    );
    co.set(&format!("refs/heads/{odd}"), c1);
    co.raw_ref("HEAD", &format!("ref: refs/heads/{odd}"));
    let want = Head {
        branch: None,
        commit: c1.to_owned(),
    };
    assert_eq!(desk.resolver.head(&co.checkout()), Ok(want));
}

#[test]
fn t80_a_branch_below_a_deleted_one() {
    let main = Main::new("m2-below");
    let (co, c1) = (&main.co, &*main.c1);
    co.set("refs/heads/a", c1);
    co.delete("refs/heads/a");
    co.set("refs/heads/a/b", c1);
    let c2 = &*co.commit(MAIN, &[c1], &[Edit::Gone("Readme.md")]);
    let desk = co.desk();
    let merged = format!("--merged={c2}");
    let cancel = Flag::default();
    let out = desk.git.read(CheckoutRead {
        git_dir: &co.dir.join(".git"),
        args: &["for-each-ref", &merged, "--format=%(refname)", "--stdin"],
        stdin: Some(b"refs/heads/a\n"),
        limit: Duration::from_secs(10),
        cancel: &cancel,
    });
    assert_eq!(out.expect("V4").stdout, b"refs/heads/a/b\n");
    let refs = [
        on_branch(at(c1, "src/a.ts"), "a"),
        on_branch(at(c1, "src/a.ts"), "main"),
    ];
    let got = states(&desk, &co.checkout(), &refs);
    for state in got {
        let tip = state.tip.expect("a tip");
        assert_eq!((&*tip.name, &*tip.commit), (MAIN, c2));
    }
}

#[test]
fn t81_what_a_symbol_match_is() {
    let co = Co::empty("m2-words");
    let text = "foo(1)\nxrunSnapshotsy\nrun_all\nnew Parser\n// oldName\n";
    let c1 = &*co.commit(MAIN, &[], &[put_text("src/a.ts", text)]);
    let desk = co.desk();
    let rows = [
        ("foo", PRESENT),
        ("run_all", PRESENT),
        ("new Parser", PRESENT),
        ("oldName", PRESENT),
        ("foo(", RefResult::SymbolMissing),
        ("runSnapshots", RefResult::SymbolMissing),
        ("run", RefResult::SymbolMissing),
        ("FOO", RefResult::SymbolMissing),
    ];
    let refs = rows.map(|(symbol, _)| with_symbol(at(c1, "src/a.ts"), symbol));
    let got = co.read_only(|| at_commit(&desk.resolver, &co.checkout(), &refs));
    assert_eq!(got, rows.map(|(_, want)| want));
}
