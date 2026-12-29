//! How stored code refs stand at the tip of their branch or of the default one (T-M2-85 to 93).

use std::collections::BTreeSet;
use std::sync::Arc;

use svapna_memory::{
    AtCommit, AtTip, Checkout, CodeRef, NodeFile, RefState, Resolver, SymbolState, Unchecked,
};
use svapna_store::git::modes::GitError;

use crate::build::*;
use crate::co::{Edit, *};
use crate::fake::*;
use crate::h::Lab;
use crate::judge::{assert_valid, briefs, check_with};
use crate::resolver::assert_all_unchecked;
use crate::valid::*;

const MASTER: &str = "refs/heads/master";
const ORIGIN_MAIN: &str = "refs/remotes/origin/main";
const GIT_FAILED: Unchecked = Unchecked::GitFailed;

/// Asks a resolver about refs of PA.
struct Ask<'a> {
    resolver: &'a Resolver,
    checkout: Checkout,
}

impl Ask<'_> {
    fn project(&self, refs: &[CodeRef]) -> Vec<RefState> {
        let (project, cancel) = (project_id("PA"), Flag::default());
        let commit = memory_commit(1);
        self.resolver
            .check_project(&project, &self.checkout, commit, refs, &cancel)
    }

    fn node(&self, refs: &[CodeRef]) -> Vec<RefState> {
        let node = NodeFile {
            code_refs: refs.to_vec(),
            ..n("A node")
        };
        let (project, cancel) = (project_id("PA"), Flag::default());
        let commit = memory_commit(1);
        self.resolver
            .check_node(&project, &self.checkout, commit, &node, &cancel)
    }
}

/// The name and commit a state was checked at.
fn tip(state: &RefState) -> Option<(&str, &str)> {
    let tip = state.tip.as_ref()?;
    Some((&tip.name, &tip.commit))
}

/// A row's name, its refs and what `origin/HEAD` names.
type Branches<'a> = (&'a str, &'a [(&'a str, &'a str)], Option<&'a str>);

#[test]
fn t85_the_default_branch() {
    let co = Co::empty("m2-default");
    let files = [put_text("src/a.ts", "run\n")];
    let c1 = &*co.commit("refs/fixture/1", &[], &files);
    let c2 = &*co.commit("refs/fixture/2", &[c1], &[put_text("b", "b\n")]);
    let origin = |name: &str| {
        let head = format!("ref: refs/remotes/origin/{name}");
        co.raw_ref(ORIGIN_HEAD, &head);
    };
    let lost = "01".repeat(20);
    let trunk = "refs/remotes/origin/trunk";
    let described = &*format!("x-1-g{}", &c1[..7]);
    let remote = &*format!("refs/remotes/origin/{described}");
    let rows: [(Branches<'_>, Option<(&str, &str)>); 10] = [
        (
            ("both", &[(ORIGIN_MAIN, c2), (MAIN, c1)], Some("main")),
            Some((ORIGIN_MAIN, c2)),
        ),
        (("trunk", &[(trunk, c1)], Some("trunk")), Some((trunk, c1))),
        (
            ("a missing branch", &[(MAIN, c1)], Some("none")),
            Some((MAIN, c1)),
        ),
        (
            ("one git takes for c1", &[(MAIN, c2)], Some(described)),
            Some((MAIN, c2)),
        ),
        (
            (
                "that one, there",
                &[(remote, c1), (MAIN, c2)],
                Some(described),
            ),
            Some((remote, c1)),
        ),
        (
            ("no origin/HEAD", &[(MAIN, c1), (MASTER, c2)], None),
            Some((MAIN, c1)),
        ),
        (
            ("a lost main", &[(MAIN, &lost), (MASTER, c2)], None),
            Some((MASTER, c2)),
        ),
        (("only master", &[(MASTER, c1)], None), Some((MASTER, c1))),
        (("only origin/main", &[(ORIGIN_MAIN, c1)], None), None),
        (("nothing", &[], None), None),
    ];
    let desk = co.desk();
    let ask = Ask {
        resolver: &desk.resolver,
        checkout: co.checkout(),
    };
    let gone = [on_branch(at(c1, "src/a.ts"), "gone")];
    for ((what, refs, head), want) in rows {
        for folder in ["refs/heads", "refs/remotes"] {
            let _ = std::fs::remove_dir_all(co.dir.join(".git").join(folder));
        }
        // git takes a folder for a repo only while it has this one.
        std::fs::create_dir_all(co.dir.join(".git/refs/heads")).expect("a folder");
        for (name, commit) in refs {
            co.raw_ref(name, commit);
        }
        if let Some(head) = head {
            origin(head);
        }
        let states = co.read_only(|| ask.project(&gone));
        assert_eq!(tip(&states[0]), want, "{what}");
        let now = match want {
            Some(_) => AtTip::Present,
            None => AtTip::Unchecked(Unchecked::NoDefaultBranch),
        };
        assert_eq!(states[0].at_tip, now, "{what}");
        let calls = forms(&desk.git.take());
        let mut form = vec![Form::V3, Form::V1, Form::V1];
        if head == Some(described) {
            form.insert(2, Form::V7);
        }
        assert_eq!(calls, form, "{what}: no branch to be merged");
    }
}

/// V2.5 D4 OUT6: what a pointer may name is a file or folder of the default branch, as it is there and not in the folder.
#[test]
fn d4_a_path_on_the_default_branch() {
    let co = Co::empty("m2-on-default");
    let files = [
        put_text("src/a.ts", "run\n"),
        put_text("README.md", "read\n"),
    ];
    let c1 = co.commit(MAIN, &[], &files);
    co.commit(
        "refs/heads/other",
        &[&c1],
        &[put_text("only-there.md", "x\n")],
    );
    std::fs::write(co.dir.join("not-committed.md"), "x\n").expect("a file");
    let desk = co.desk();
    let (here, go) = (co.checkout(), Flag::default());
    let is_there = |path: &str| desk.resolver.is_on_default_branch(&here, path, &go);
    co.read_only(|| {
        for path in ["README.md", "src/a.ts", "src"] {
            assert!(is_there(path), "{path}");
        }
        for path in [
            "",
            ".",
            "..",
            "../README.md",
            "src/../README.md",
            "/README.md",
            "C:/README.md",
            "src\\a.ts",
            "readme.md",
            "src/b.ts",
            "only-there.md",
            "not-committed.md",
            "main:README.md",
            "--help",
            ".git/config",
        ] {
            assert!(!is_there(path), "{path}");
        }
    });
    let none = Checkout::None;
    assert!(!desk.resolver.is_on_default_branch(&none, "README.md", &go));
    let stop = Flag::default();
    stop.set();
    let stopped = desk
        .resolver
        .is_on_default_branch(&here, "README.md", &stop);
    assert!(!stopped, "given up");

    let co = Co::empty("m2-no-default");
    co.commit("refs/heads/lone", &[], &[put_text("README.md", "read\n")]);
    let (desk, here) = (co.desk(), co.checkout());
    assert!(!desk.resolver.is_on_default_branch(&here, "README.md", &go));
}

#[test]
fn t86_which_tip_a_ref_is_checked_at() {
    let main = Main::new("m2-tips");
    let (co, c1) = (&main.co, &*main.c1);
    let lone = |name: &str| {
        let path = format!("{name}.txt");
        let name = format!("refs/heads/{name}");
        co.commit(&name, &[c1], &[put_text(&path, "x\n")])
    };
    let (open, merged, squashed) = (lone("open"), lone("merged"), lone("squashed"));
    let m = co.commit(MAIN, &[c1, &merged], &[put_text("merged.txt", "x\n")]);
    let tip_of_main = co.commit(MAIN, &[&m], &[put_text("squashed.txt", "x\n")]);
    let described = format!("x-1-g{}", &c1[..7]);
    let uncounted = format!("x-g{}", &c1[..7]);
    let upper = format!("x-1-g{}", c1[..7].to_uppercase());
    let above = format!("above-1-g{}", &c1[..7]);
    co.set(&format!("refs/heads/{above}/b"), &open);
    co.raw_ref("refs/heads/lost", &"01".repeat(20));
    let desk = co.desk();
    let ask = Ask {
        resolver: &desk.resolver,
        checkout: co.checkout(),
    };
    let on = |branch: &str| on_branch(at(c1, "src/a.ts"), branch);
    let default = (MAIN, &*tip_of_main);
    let rows = [
        ("open", ("refs/heads/open", &*open)),
        ("merged", default),
        ("squashed", ("refs/heads/squashed", &*squashed)),
        ("main", default),
        ("never", default),
        ("lost", default),
        (&*described, default),
        (&*uncounted, default),
        (&*upper, default),
        (&*above, default),
    ];
    let refs = rows.map(|(branch, _)| on(branch));
    let states = co.read_only(|| ask.project(&refs));
    for ((branch, want), state) in rows.iter().zip(&states) {
        assert_eq!(tip(state), Some(*want), "{branch}");
        assert_eq!(state.at_tip, AtTip::Present, "{branch}");
    }
    let states = ask.project(&[at(c1, "src/a.ts")]);
    let state = &states[0];
    assert_eq!((state.at_tip, tip(state)), (AtTip::None, None));
    assert_eq!(state.at_commit, AtCommit::Present);

    co.delete("refs/heads/squashed");
    let states = ask.project(&[on("squashed")]);
    assert_eq!(tip(&states[0]), Some(default));
}

#[test]
fn t86_a_branch_named_like_a_description_of_itself() {
    let main = Main::new("m2-described");
    let (co, c1) = (&main.co, &*main.c1);
    let c2 = &*co.commit("refs/fixture/2", &[c1], &[put_text("b", "b\n")]);
    let branches = ["fix-1-g", "fix-g"].map(|start| format!("{start}{}", &c2[..7]));
    let names = branches.each_ref().map(|b| format!("refs/heads/{b}"));
    for name in &names {
        co.set(name, c2);
    }
    let desk = co.desk();
    let ask = Ask {
        resolver: &desk.resolver,
        checkout: co.checkout(),
    };
    let refs = branches.map(|b| on_branch(at(c1, "src/a.ts"), &b));
    let states = ask.project(&refs);
    for (state, name) in states.iter().zip(&names) {
        assert_eq!(tip(state), Some((&**name, c2)));
    }
}

#[test]
fn t86_main_beside_its_remote_and_no_default() {
    let main = Main::new("m2-remote");
    let (co, c1) = (&main.co, &*main.c1);
    let c2 = &*co.commit("refs/fixture/2", &[c1], &[put_text("b", "b\n")]);
    main.origin(c2);
    let desk = co.desk();
    let ask = Ask {
        resolver: &desk.resolver,
        checkout: co.checkout(),
    };
    let on = |branch: &str| [on_branch(at(c1, "src/a.ts"), branch)];
    let states = ask.project(&on("main"));
    assert_eq!(tip(&states[0]), Some((ORIGIN_MAIN, c2)), "behind");
    main.origin(c1);
    co.set(MAIN, c2);
    let states = ask.project(&on("main"));
    assert_eq!(tip(&states[0]), Some((MAIN, c2)), "ahead");

    let bare = Co::empty("m2-no-default");
    let files = [put_text("src/a.ts", "run\n")];
    let c1 = &*bare.commit("refs/heads/open", &[], &files);
    let desk = bare.desk();
    let ask = Ask {
        resolver: &desk.resolver,
        checkout: bare.checkout(),
    };
    let refs = [
        on_branch(at(c1, "src/a.ts"), "open"),
        on_branch(at(c1, "src/a.ts"), "gone"),
    ];
    let states = ask.project(&refs);
    assert_eq!(tip(&states[0]), Some(("refs/heads/open", c1)));
    let want = AtTip::Unchecked(Unchecked::NoDefaultBranch);
    assert_eq!((states[1].at_tip, tip(&states[1])), (want, None));
    assert_eq!(states[1].at_commit, AtCommit::Present);
}

#[test]
fn t87_a_project_check_is_at_most_four_processes() {
    let mut world = World::default();
    let files: Vec<String> = (0..5_000).map(|k| format!("src/{k}.ts")).collect();
    let holding = |words: &str| -> Vec<(&str, Thing)> {
        files.iter().map(|path| (&**path, file(words))).collect()
    };
    world.commit(&c(1), &holding("run"));
    world.commit(&c(2), &holding("run now"));
    world.set(MAIN, &c(2));
    for k in 0..40 {
        world.set(
            &format!("refs/heads/b{k}"),
            &c(if k % 2 == 0 { 1 } else { 2 }),
        );
    }
    world.merged = (0..10).map(|k| format!("refs/heads/b{k}")).collect();
    let (_lab, checkout) = folder("m2-four");
    let fake = Fake::new(world);
    let resolver = Resolver::new(fake.clone());
    let ask = Ask {
        resolver: &resolver,
        checkout,
    };
    let of = |(k, path): (usize, &String)| {
        let plain = on_branch(at(&c(1), path), &format!("b{}", k % 40));
        if k % 2 == 0 {
            with_symbol(plain, "run")
        } else {
            plain
        }
    };
    let mut refs: Vec<_> = files.iter().enumerate().map(of).collect();
    refs[7].path = "src/none.ts".to_owned();
    let states = ask.project(&refs);
    assert_eq!(states.len(), refs.len());
    let wrong = |state: &RefState| state.at_commit != AtCommit::Present;
    let wrong: Vec<_> = (0..refs.len()).filter(|k| wrong(&states[*k])).collect();
    assert_eq!(wrong, [7], "the answers are in the refs' order");
    let calls = fake.take();
    assert_eq!(forms(&calls), [Form::V3, Form::V1, Form::V4, Form::V1]);
    let asked: BTreeSet<_> = calls[3].names().into_iter().collect();
    let mut want: BTreeSet<_> = [1, 2].map(|k| format!("{}^{{commit}}", c(k))).into();
    for (k, code_ref) in refs.iter().enumerate() {
        want.insert(format!("{}:{}", c(1), code_ref.path));
        let own = if k % 40 >= 10 && k % 2 == 0 { 1 } else { 2 };
        want.insert(format!("{}:{}", c(own), code_ref.path));
    }
    assert!(asked == want, "the last V1's names");

    let plain: Vec<_> = refs.iter().map(|r| at(&r.commit, &r.path)).collect();
    assert_eq!(ask.project(&plain).len(), plain.len());
    let calls = forms(&fake.take());
    assert_eq!(calls, [Form::V1]);
    ask.project(&refs[..1]);
    let calls = fake.take();
    assert!(calls.len() <= 4 && forms(&calls).iter().all(|form| *form != Form::V2));
}

#[test]
fn t87_one_more_process_for_a_name_git_can_misread() {
    let mut world = symbols_world();
    let there = format!("there-g{}", c(1));
    let gone = format!("gone-g{}", c(1));
    let trunk = format!("refs/remotes/origin/trunk-g{}", c(1));
    let other = format!("other-g{}", c(2));
    world.set(&format!("refs/heads/{there}"), &c(1));
    world.set(&format!("refs/heads/{other}"), &c(1));
    let fake = Fake::new(world);
    let (_lab, checkout) = folder("m2-five");
    let resolver = Resolver::new(fake.clone());
    let ask = Ask {
        resolver: &resolver,
        checkout,
    };
    let on = |branch: &str| on_branch(at(&c(1), "same.ts"), branch);
    let five = [Form::V3, Form::V1, Form::V7, Form::V4, Form::V1];
    let own = format!("refs/heads/{there}");
    let states = ask.project(&[on(&there), on("main")]);
    assert_eq!(tip(&states[0]), Some((&*own, &*c(1))));
    let calls = fake.take();
    assert_eq!(forms(&calls), five);
    assert_eq!(calls[2].names(), [&*own]);

    fake.change(|world| world.origin_head = Some(trunk.clone()));
    let states = ask.project(&[on(&there), on(&gone), on(&other)]);
    let of_other = format!("refs/heads/{other}");
    let default = Some((MAIN, &*c(2)));
    assert_eq!(tip(&states[0]), Some((&*own, &*c(1))));
    assert_eq!(tip(&states[1]), default);
    assert_eq!(tip(&states[2]), Some((&*of_other, &*c(1))));
    let calls = fake.take();
    assert_eq!(forms(&calls), five);
    let asked: BTreeSet<_> = calls[2].names().into_iter().collect();
    let of_gone = format!("refs/heads/{gone}");
    assert_eq!(asked, [own, of_gone, trunk].into());

    // Names of the form whose commit isn't there, or whose ref is somewhere else.
    fake.change(|world| world.origin_head = None);
    let nowhere = format!("nowhere-g{}", c(9));
    ask.project(&[on(&other), on(&nowhere), on("x-g1"), on("x-gone")]);
    let calls = forms(&fake.take());
    assert_eq!(calls, [Form::V3, Form::V1, Form::V4, Form::V1]);
}

#[test]
fn t80_only_names_v7_was_asked_count() {
    let branch = format!("x-g{}", c(1));
    let name = format!("refs/heads/{branch}");
    let mut world = symbols_world();
    world.set(&name, &c(1));
    let fake = Fake::new(world);
    let (_lab, checkout) = folder("m2-v7-lines");
    let resolver = Resolver::new(fake.clone());
    let ask = Ask {
        resolver: &resolver,
        checkout,
    };
    let refs = [on_branch(at(&c(1), "same.ts"), &branch)];
    let default = (MAIN, &*c(2));
    let rows = [
        (format!("{name}\n"), (&*name, &*c(1))),
        (format!("{name}/b\n{name}\n"), (&*name, &*c(1))),
        (format!("{name}/b\n"), default),
        (format!("{name} \n refs/heads/main\n"), default),
        (format!("{}\n", name.to_uppercase()), default),
        (String::new(), default),
    ];
    for (printed, want) in rows {
        let text = printed.clone();
        fake.script(move |call, _| (call.form == Form::V7).then(|| said(&*text)));
        let states = ask.project(&refs);
        assert_eq!(tip(&states[0]), Some(want), "{printed:?}");
        assert_eq!(fake.count(Form::V7), 1);
        fake.take();
    }
}

#[test]
fn t88_present_gone_and_moved_files() {
    let co = Co::empty("m2-moved");
    let lost = &*co.commit("refs/fixture/0", &[], &[put_text("src/a.ts", "x\n")]);
    let files = [
        put_text("src/a.ts", "run\n"),
        put_text("src/old.ts", "old words\n"),
        put_text("src/was.ts", "moved words\n"),
    ];
    let c1 = &*co.commit(MAIN, &[], &files);
    let edits = [
        Edit::Gone("src/old.ts"),
        Edit::Gone("src/was.ts"),
        put_text("src/is.ts", "moved words\n"),
        put_text("src/new.ts", "new\n"),
    ];
    let c2 = &*co.commit(MAIN, &[c1], &edits);
    co.delete("refs/fixture/0");
    co.git(&["reflog", "expire", "--expire=now", "--all"]);
    co.git(&["gc", "-q", "--prune=now"]);
    assert!(!co.has(lost));
    let desk = co.desk();
    let ask = Ask {
        resolver: &desk.resolver,
        checkout: co.checkout(),
    };
    let (there, moved) = ((AtCommit::Present, AtTip::Present), AtTip::PathMissing);
    let gone = AtCommit::CommitMissing;
    let rows = [
        (at(c1, "src/a.ts"), there, false),
        (at(c1, "src"), there, false),
        (at(c1, "src/old.ts"), (AtCommit::Present, moved), true),
        (at(c1, "src/was.ts"), (AtCommit::Present, moved), true),
        (at(lost, "src/a.ts"), (gone, AtTip::Present), false),
        (at(lost, "src/old.ts"), (gone, moved), true),
        (
            at(c1, "src/new.ts"),
            (AtCommit::PathMissing, AtTip::Present),
            false,
        ),
    ];
    let refs = rows.each_ref().map(|row| on_branch(row.0.clone(), "main"));
    let states = co.read_only(|| ask.project(&refs));
    for ((code_ref, want, stale), state) in rows.iter().zip(&states) {
        let path = &code_ref.path;
        assert_eq!((state.at_commit, state.at_tip), *want, "{path}");
        assert_eq!(state.is_stale(), *stale, "{path}");
        assert_eq!(tip(state), Some((MAIN, c2)), "{path}");
    }
}

/// One row of T-M2-89: the ref, its symbol in each check, the node check's searches, and whether it is stale then.
type Row = (&'static str, CodeRef, SymbolState, SymbolState, usize, bool);

/// The repo T-M2-89's refs are in: `main` moved from the first commit to the second.
fn symbols_world() -> World {
    let mut world = World::default();
    let old = [
        ("same.ts", file("run")),
        ("changed.ts", file("run before")),
        ("lost.ts", file("run once")),
        ("gone.ts", file("run gone")),
        ("folder", file("run folder")),
    ];
    world.commit(&c(1), &old);
    let new = [
        ("same.ts", file("run")),
        ("changed.ts", file("run after")),
        ("lost.ts", file("walk")),
        ("folder", Thing::Folder),
    ];
    world.commit(&c(2), &new);
    world.set(MAIN, &c(2));
    world
}

fn state_rows() -> Vec<Row> {
    use SymbolState::{Missing, None as NoSymbol, NotCheckedYet, Present};
    let old = |path: &str| with_symbol(at(&c(1), path), "run");
    let main = |code_ref| on_branch(code_ref, "main");
    let gone = |path: &str| with_symbol(at(&c(9), path), "run");
    let no_commit = SymbolState::Unchecked(Unchecked::CommitMissing);
    vec![
        (
            "no symbol",
            main(at(&c(1), "changed.ts")),
            NoSymbol,
            NoSymbol,
            0,
            false,
        ),
        (
            "a folder now",
            main(old("folder")),
            Missing,
            Missing,
            0,
            true,
        ),
        ("gone now", main(old("gone.ts")), Missing, Missing, 0, true),
        (
            "changed",
            main(old("changed.ts")),
            NotCheckedYet,
            Present,
            1,
            false,
        ),
        (
            "changed, the symbol gone",
            main(old("lost.ts")),
            NotCheckedYet,
            Missing,
            1,
            true,
        ),
        (
            "the commit gone",
            main(gone("changed.ts")),
            NotCheckedYet,
            Present,
            1,
            false,
        ),
        (
            "no branch",
            old("same.ts"),
            NotCheckedYet,
            Present,
            1,
            false,
        ),
        (
            "no branch, no symbol there",
            with_symbol(old("same.ts"), "walk"),
            NotCheckedYet,
            Missing,
            1,
            true,
        ),
        (
            "no branch, no file",
            old("none.ts"),
            Missing,
            Missing,
            0,
            true,
        ),
        (
            "no branch, no commit",
            gone("same.ts"),
            no_commit,
            no_commit,
            0,
            false,
        ),
    ]
}

#[test]
fn t89_the_state_of_a_symbol() {
    for (what, code_ref, project, node, searches, stale) in state_rows() {
        let fake = Fake::new(symbols_world());
        let (_lab, checkout) = folder("m2-symbol");
        let resolver = Resolver::new(fake.clone());
        let ask = Ask {
            resolver: &resolver,
            checkout,
        };
        let refs = [code_ref.clone()];
        let states = ask.project(&refs);
        assert_eq!(states[0].symbol, project, "{what}: the project check");
        assert_eq!(fake.count(Form::V2), 0, "{what}");
        let states = ask.node(&refs);
        assert_eq!(states[0].symbol, node, "{what}: the node check");
        assert_eq!(states[0].is_stale(), stale, "{what}");
        let searched = fake.take().into_iter().filter(|call| call.form == Form::V2);
        let searched: Vec<_> = searched.collect();
        assert_eq!(searched.len(), searches, "{what}");
        let at = if code_ref.branch.is_some() { 2 } else { 1 };
        for call in &searched {
            assert_eq!(call.searched().1, c(at), "{what}");
        }
        let states = ask.project(&refs);
        assert_eq!(states[0].symbol, node, "{what}: known by now");
        assert_eq!(fake.count(Form::V2), 0, "{what}");
        if what == "no branch, no commit" {
            let state = &states[0];
            let want = (AtCommit::CommitMissing, AtTip::None, None);
            assert_eq!((state.at_commit, state.at_tip, tip(state)), want);
        }
    }
}

#[test]
fn t89_a_symbol_beside_a_tip_nobody_checked() {
    let (_lab, checkout) = folder("m2-symbol-tip");
    let failing = |form: Form| {
        move |call: &Call, _: &dyn svapna_store::git::run::Cancel| {
            (call.form == form).then(|| exit(128, "fatal"))
        }
    };
    let whole = |path: &str, branch: &str| on_branch(with_symbol(at(&c(1), path), "run"), branch);
    let check = |fake: Arc<Fake>, code_ref: &CodeRef, project, node, searches| {
        let resolver = Resolver::new(fake.clone());
        let ask = Ask {
            resolver: &resolver,
            checkout: checkout.clone(),
        };
        let refs = [code_ref.clone()];
        assert_eq!(ask.project(&refs)[0].symbol, project);
        let state = ask.node(&refs).remove(0);
        assert_eq!(state.symbol, node);
        assert!(!state.is_stale(), "{state:?}");
        assert_eq!(fake.count(Form::V2), searches);
        state
    };

    let mut world = symbols_world();
    world.refs.clear();
    let no_default = SymbolState::Unchecked(Unchecked::NoDefaultBranch);
    let gone = whole("changed.ts", "gone");
    let state = check(Fake::new(world), &gone, no_default, no_default, 0);
    assert_eq!(state.at_tip, AtTip::Unchecked(Unchecked::NoDefaultBranch));

    let failed = SymbolState::Unchecked(GIT_FAILED);
    let fake = Fake::new(symbols_world());
    fake.script(failing(Form::V4));
    let state = check(fake, &whole("changed.ts", "main"), failed, failed, 0);
    assert_eq!(state.at_tip, AtTip::Unchecked(GIT_FAILED));

    let fake = Fake::new(symbols_world());
    fake.script(failing(Form::V2));
    let later = SymbolState::NotCheckedYet;
    check(fake, &whole("changed.ts", "main"), later, failed, 1);
}

#[test]
fn t89_a_symbol_in_a_partial_clone() {
    let lab = Lab::new("m2-symbol-part");
    let folder = lab.dir.join("ck");
    crate::h::put(&folder.join(".git/objects/pack/x.promisor"), "");
    let fake = Fake::new(symbols_world());
    let resolver = Resolver::new(fake.clone());
    let ask = Ask {
        resolver: &resolver,
        checkout: Checkout::At(folder),
    };
    let refs = [on_branch(with_symbol(at(&c(1), "gone.ts"), "run"), "main")];
    let partial = Unchecked::PartialClone;
    for states in [ask.project(&refs), ask.node(&refs)] {
        assert_eq!(states[0].at_tip, AtTip::Unchecked(partial));
        assert_eq!(states[0].symbol, SymbolState::Unchecked(partial));
        assert!(!states[0].is_stale());
    }
    assert_eq!(fake.count(Form::V2), 0);
}

#[test]
fn t90_an_unchanged_file_needs_no_search() {
    let mut world = symbols_world();
    world.commit(
        &c(3),
        &[("same.ts", file("run")), ("changed.ts", file("run before"))],
    );
    world.set(MAIN, &c(3));
    let fake = Fake::new(world);
    let (_lab, checkout) = folder("m2-unchanged");
    let resolver = Resolver::new(fake.clone());
    let ask = Ask {
        resolver: &resolver,
        checkout,
    };
    let main = |path: &str, symbol: &str| on_branch(with_symbol(at(&c(1), path), symbol), "main");
    let refs = [
        main("same.ts", "run"),
        main("changed.ts", "run"),
        main("same.ts", "neverThere"),
    ];
    for states in [ask.project(&refs), ask.node(&refs)] {
        let symbols: Vec<_> = states.iter().map(|state| state.symbol).collect();
        assert_eq!(symbols, [SymbolState::Present; 3]);
    }
    assert_eq!(fake.count(Form::V2), 0);
    let refs = [on_branch(with_symbol(at(&c(9), "same.ts"), "run"), "main")];
    assert_eq!(ask.project(&refs)[0].symbol, SymbolState::NotCheckedYet);
    assert_eq!(fake.count(Form::V2), 0);
    assert_eq!(ask.node(&refs)[0].symbol, SymbolState::Present);
    assert_eq!(fake.count(Form::V2), 1);
}

/// Refs on a branch that is there, on one that has gone, and on none.
fn three_refs() -> [CodeRef; 3] {
    let whole = |path: &str| with_symbol(at(&c(1), path), "run");
    [
        on_branch(whole("changed.ts"), "open"),
        on_branch(whole("changed.ts"), "gone"),
        whole("gone.ts"),
    ]
}

fn open_world() -> World {
    let mut world = symbols_world();
    world.set("refs/heads/open", &c(1));
    world
}

#[test]
fn t91_when_v4_fails() {
    for timed_out in [false, true] {
        let fake = Fake::new(open_world());
        fake.script(move |call, _| {
            (call.form == Form::V4).then(|| {
                if timed_out {
                    Err(GitError::TimedOut)
                } else {
                    exit(128, "fatal")
                }
            })
        });
        let cause = if timed_out {
            Unchecked::TimedOut
        } else {
            GIT_FAILED
        };
        let (_lab, checkout) = folder("m2-v4");
        let resolver = Resolver::new(fake.clone());
        let ask = Ask {
            resolver: &resolver,
            checkout,
        };
        let states = ask.project(&three_refs());
        assert_eq!(states.len(), 3);
        assert!(states.iter().all(|s| s.at_commit == AtCommit::Present));
        assert_eq!(states[0].at_tip, AtTip::Unchecked(cause));
        assert_eq!(states[0].symbol, SymbolState::Unchecked(cause));
        assert_eq!(states[1].at_tip, AtTip::Present);
        assert_eq!(tip(&states[1]), Some((MAIN, &*c(2))));
        assert_eq!((states[2].at_tip, tip(&states[2])), (AtTip::None, None));
        assert_eq!(states[2].symbol, SymbolState::NotCheckedYet);
    }
}

#[test]
fn t91_when_v7_fails() {
    for timed_out in [false, true] {
        let there = format!("there-g{}", c(1));
        let trunk = format!("refs/remotes/origin/trunk-g{}", c(1));
        let mut world = open_world();
        world.set(&format!("refs/heads/{there}"), &c(1));
        world.set(&trunk, &c(1));
        world.origin_head = Some(trunk);
        let fake = Fake::new(world);
        fake.script(move |call, _| {
            (call.form == Form::V7).then(|| {
                if timed_out {
                    Err(GitError::TimedOut)
                } else {
                    exit(128, "fatal")
                }
            })
        });
        let (_lab, checkout) = folder("m2-v7");
        let resolver = Resolver::new(fake.clone());
        let ask = Ask {
            resolver: &resolver,
            checkout,
        };
        let unsure = on_branch(with_symbol(at(&c(1), "changed.ts"), "run"), &there);
        let [open, gone, plain] = three_refs();
        let states = ask.project(&[open, unsure, gone, plain]);
        assert!(states.iter().all(|s| s.at_commit == AtCommit::Present));
        assert_eq!(tip(&states[0]), Some(("refs/heads/open", &*c(1))));
        assert_eq!(states[0].at_tip, AtTip::Present);
        assert_eq!(states[1].at_tip, AtTip::Unchecked(GIT_FAILED));
        assert_eq!(states[1].symbol, SymbolState::Unchecked(GIT_FAILED));
        assert_eq!(tip(&states[1]), None);
        assert_eq!(tip(&states[2]), Some((MAIN, &*c(2))), "not origin's");
        assert_eq!(states[3].at_tip, AtTip::None);
        assert_eq!(fake.count(Form::V7), 1);
    }
}

#[test]
fn t91_when_v3_or_the_last_v1_fails() {
    let (_lab, checkout) = folder("m2-v3");
    let fake = Fake::new(open_world());
    fake.change(|world| world.origin_head = Some("refs/remotes/origin/trunk".to_owned()));
    fake.change(|world| world.set("refs/remotes/origin/trunk", &c(1)));
    fake.script(|call, _| (call.form == Form::V3).then(|| exit(128, "fatal")));
    let resolver = Resolver::new(fake.clone());
    let ask = Ask {
        resolver: &resolver,
        checkout: checkout.clone(),
    };
    let states = ask.project(&three_refs());
    assert_eq!(tip(&states[1]), Some((MAIN, &*c(2))));
    assert_eq!(states[0].at_tip, AtTip::Present);

    let fake = Fake::new(open_world());
    fake.script(|call, _| (call.form == Form::V1 && call.nth == 1).then(|| exit(128, "fatal")));
    let resolver = Resolver::new(fake.clone());
    let ask = Ask {
        resolver: &resolver,
        checkout,
    };
    let states = ask.project(&three_refs());
    assert_eq!(states.len(), 3);
    assert_all_unchecked(&states, GIT_FAILED);
}

#[test]
fn t92_staleness_is_only_a_warning() {
    const AT: &str = "PA/nodes/aaaaaaa2";
    let main = |code_ref| on_branch(with_symbol(code_ref, "run"), "main");
    let (_lab, checkout) = folder("m2-warning");
    let rows = [
        ("the path gone", main(at(&c(1), "gone.ts")), true),
        ("the symbol gone", main(at(&c(1), "lost.ts")), true),
        ("the commit gone", main(at(&c(9), "same.ts")), false),
    ];
    for (what, code_ref, stale) in rows {
        let old = base().with(|t| t.edit(AT, |node| node.code_refs = vec![code_ref.clone()]));
        let shown = || {
            let view = svapna_memory::MemoryView::build(&old.view(), Some(&project_id("PA")));
            let view = view.expect("a view");
            let entries = svapna_memory::render_entries(&view, &[crate::nodes::id(A1)]);
            (svapna_memory::render_open(&view, &old.node(AT)), entries)
        };
        let before = shown();
        let resolver = Resolver::new(Fake::new(symbols_world()));
        let ask = Ask {
            resolver: &resolver,
            checkout: checkout.clone(),
        };
        let state = ask.node(&[code_ref]).remove(0);
        assert_eq!(state.is_stale(), stale, "{what}: {state:?}");
        let gone = state.at_commit == AtCommit::CommitMissing;
        assert_eq!(gone, !stale, "{what}");
        assert_eq!(shown(), before, "{what}");
        let edited = old.with(|t| t.edit(AT, |node| node.title.push('x')));
        let got = check_with(&edited, Some(&old), &[], None);
        assert_eq!(briefs(&got), Vec::<String>::new(), "{what}");
        assert_valid(&old);
    }
}

#[test]
fn t93_a_node_check_searches_ten_times_at_most() {
    let paths: Vec<String> = (0..12).map(|k| format!("src/{k}.ts")).collect();
    let mut world = World::default();
    let holding = |word: &str| -> Vec<(&str, Thing)> {
        let one = |path: &'_ String| file(&format!("run {word} {path}"));
        paths.iter().map(|path| (&**path, one(path))).collect()
    };
    world.commit(&c(1), &holding("before"));
    world.commit(&c(2), &holding("after"));
    world.set(MAIN, &c(2));
    let fake = Fake::new(world);
    let (_lab, checkout) = folder("m2-ten");
    let resolver = Resolver::new(fake.clone());
    let ask = Ask {
        resolver: &resolver,
        checkout,
    };
    let of = |path: &String| on_branch(with_symbol(at(&c(1), path), "run"), "main");
    let refs: Vec<_> = paths.iter().map(of).collect();
    let states = ask.node(&refs[..10]);
    assert!(states.iter().all(|s| s.symbol == SymbolState::Present));
    let calls = fake.take();
    let searched = calls.iter().filter(|call| call.form == Form::V2);
    let searched: BTreeSet<_> = searched.map(Call::searched).collect();
    let tip = c(2);
    let want = paths[..10].iter().map(|path| ("run", &*tip, &**path));
    assert_eq!(searched, want.collect());
    assert_eq!(calls.len(), 4 + 10);
    let states = ask.project(&refs);
    assert_eq!(fake.count(Form::V2), 0);
    assert!(fake.take().len() <= 4);
    let later = states
        .iter()
        .filter(|s| s.symbol == SymbolState::NotCheckedYet);
    assert_eq!(later.count(), 2);
}
