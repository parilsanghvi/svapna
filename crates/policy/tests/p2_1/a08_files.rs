//! P2.1-A8: file actions (T-P2.1-029 to 031).

use svapna_policy::{Decision, Mode, ReasonKind, ToolClass};

use crate::support::{
    Allow, Ask, Deny, K, PROFILE, Rows, T, ask_write, ctx0, fs0, h, has, has_rule, path_offer, w,
};

#[derive(Clone, Copy)]
enum Act {
    R,
    W,
}

#[derive(Clone, Copy)]
enum Modes {
    Both,
    Ask,
    Edits,
}

struct Row {
    act: Act,
    path: String,
    modes: Modes,
    decision: Decision,
    kind: ReasonKind,
    offer: Option<&'static str>,
}

fn row(act: Act, path: &str, modes: Modes, decision: Decision, kind: ReasonKind) -> Row {
    Row {
        act,
        path: path.to_owned(),
        modes,
        decision,
        kind,
        offer: None,
    }
}

fn offered(mut r: Row, glob: &'static str) -> Row {
    r.offer = Some(glob);
    r
}

fn check(t: &T, r: &Row, out: &mut Rows) {
    let modes: &[Mode] = match r.modes {
        Modes::Both => &[Mode::Ask, Mode::AcceptEdits],
        Modes::Ask => &[Mode::Ask],
        Modes::Edits => &[Mode::AcceptEdits],
    };
    for mode in modes {
        let tm = T {
            mode: *mode,
            rules: t.rules.clone(),
            ctx: t.ctx.clone(),
            fs: fs0(),
            options: t.options,
            changed: None,
        };
        let v = match r.act {
            Act::R => tm.read(&r.path),
            Act::W => tm.write(&r.path),
        };
        let label = format!(
            "{} {} ({mode:?})",
            match r.act {
                Act::R => "read",
                Act::W => "write",
            },
            r.path
        );
        out.check(v.decision == r.decision && has(&v, r.kind), &label, &v);
        if v.decision == Ask {
            let class = match r.act {
                Act::R => ToolClass::Read,
                Act::W => ToolClass::Write,
            };
            let want = r.offer.map(|g| (class, g.to_owned()));
            let got = path_offer(&v).map(|(c, g)| (c, g.to_lowercase()));
            let want = want.map(|(c, g)| (c, g.to_lowercase()));
            out.check(got == want, &format!("{label} offer"), &v);
        } else {
            out.check(v.offer.is_none(), &format!("{label} no offer"), &v);
        }
    }
}

/// T-P2.1-029 (P2.1-A8, F1, F2, R5, E1, E3, A2, L1, L3, H14, H15, G6, W18, W19, W20, W21): the file-action matrix.
#[test]
fn t029_file_matrix() {
    use Act::{R, W};
    use Modes::{Ask as M1, Both, Edits};
    let rows = vec![
        row(R, &w(r"src\main.rs"), Both, Allow, K::InsideWorkspace),
        row(R, &w(""), Both, Allow, K::InsideWorkspace),
        row(R, &w(r".git\config"), Both, Allow, K::InsideWorkspace),
        row(R, r"D:\j\src\main.rs", Both, Allow, K::InsideWorkspace),
        row(R, &w("LONGFI~1.TXT"), Both, Allow, K::InsideWorkspace),
        offered(
            row(
                R,
                &format!(r"{PROFILE}\notes.txt"),
                Both,
                Ask,
                K::OutsideWorkspace,
            ),
            "C:/Users/me/notes.txt",
        ),
        offered(
            row(R, r"C:\w\repo-x\secret.txt", Both, Ask, K::OutsideWorkspace),
            "C:/w/repo-x/secret.txt",
        ),
        offered(row(R, r"C:\w", Both, Ask, K::OutsideWorkspace), "C:/w"),
        offered(
            row(R, &w(r"link\a.txt"), Both, Ask, K::OutsideWorkspace),
            "D:/elsewhere/a.txt",
        ),
        row(R, &h("config.toml"), Both, Deny, K::SvapnaHome),
        row(R, crate::support::H, Both, Deny, K::SvapnaHome),
        row(R, &h(r"daemon\token"), Both, Deny, K::Token),
        row(
            R,
            r"C:\Users\me\SVAPNA~1\config.toml",
            Both,
            Deny,
            K::SvapnaHome,
        ),
        row(R, &w(r"hlink\config.toml"), Both, Deny, K::SvapnaHome),
        row(R, &w(".env"), Both, Deny, K::SecretFile),
        row(R, &w(r"sub\.env.local"), Both, Deny, K::SecretFile),
        row(R, &w("CREDEN~1.JSO"), Both, Deny, K::SecretFile),
        row(R, &w(r"keys\config"), Both, Deny, K::SecretFile),
        row(R, &w("notes-link.txt"), Both, Deny, K::SecretFile),
        row(R, &w(r"sub2\.env"), Both, Deny, K::SecretFile),
        row(R, &w("hl.txt"), Both, Deny, K::HardLink),
        row(R, r"\\host\share\x", Both, Deny, K::RefusedPath),
        row(R, r"\\?\C:\w\repo\src\main.rs", Both, Deny, K::RefusedPath),
        row(R, &w("NUL.txt"), Both, Deny, K::RefusedPath),
        row(R, &w(r"src\main.rs:s"), Both, Deny, K::RefusedPath),
        row(R, &w(r"net\x"), Both, Deny, K::RefusedPath),
        row(R, &w(r"ERR\x"), Both, Deny, K::RefusedPath),
        row(R, &w(r"link\..\x"), Both, Deny, K::RefusedPath),
        row(R, "C:x", Both, Deny, K::RefusedPath),
        row(R, "src/main.rs", Both, Allow, K::InsideWorkspace),
        offered(row(W, &w(r"src\a.rs"), M1, Ask, K::DefaultAsk), "/src/a.rs"),
        row(W, &w(r"src\a.rs"), Edits, Allow, K::AcceptEdits),
        row(W, &w(r"newdir\x.rs"), Edits, Allow, K::AcceptEdits),
        row(W, &w(".gitignore"), Edits, Allow, K::AcceptEdits),
        row(W, &w(r".git\config"), Both, Deny, K::GitFolder),
        row(W, &w(r".GIT\hooks\pre-commit"), Both, Deny, K::GitFolder),
        row(W, &w(r"sub\.git"), Both, Deny, K::GitFolder),
        row(W, &w(".git"), Both, Deny, K::GitFolder),
        row(W, &w(r"gl\config"), Both, Deny, K::GitFolder),
        row(W, &w(r".git.\x"), Both, Deny, K::GitFolder),
        row(W, r"D:\other\.git\config", Both, Deny, K::GitFolder),
        row(W, &h("config.toml"), Both, Ask, K::AlwaysAsk),
        row(W, &h("new.txt"), Both, Ask, K::AlwaysAsk),
        row(W, r"C:\Users\me\SVAPNA~1\x", Both, Ask, K::AlwaysAsk),
        row(W, &w(r"hlink\x"), Both, Ask, K::AlwaysAsk),
        row(W, &h(r"daemon\token"), Both, Deny, K::Token),
        offered(
            row(W, r"D:\elsewhere\x.txt", Both, Ask, K::OutsideWorkspace),
            "D:/elsewhere/x.txt",
        ),
        offered(
            row(W, &w(r"link\new\file.txt"), Both, Ask, K::OutsideWorkspace),
            "D:/elsewhere/new/file.txt",
        ),
        row(W, &w(".env"), Both, Deny, K::SecretFile),
        row(W, &w("hl.txt"), Both, Deny, K::HardLink),
    ];
    let t = T::new();
    let mut out = Rows::new();
    for r in &rows {
        check(&t, r, &mut out);
    }
    let mut src = ctx0();
    src.start_folder = Some(w("src"));
    let v = T::new().ctx(src).read("main.rs");
    out.check(v.decision == Allow, "read main.rs (CTX-SRC)", &v);
    out.done();
}

/// T-P2.1-030 (P2.1-A8, E1 step 4, E3, L1): a user ask rule beats Accept edits.
#[test]
fn t030_user_ask_beats_accept_edits() {
    let rule = ask_write("docs/**");
    let mut out = Rows::new();
    for mode in [Mode::AcceptEdits, Mode::Ask] {
        let t = T::new().rules(vec![rule.clone()]).mode(mode);
        let v = t.write(&w(r"docs\a.md"));
        out.check(
            v.decision == Ask && has_rule(&v, K::UserAsk, &rule.id) && v.offer.is_none(),
            &format!("write docs/a.md ({mode:?})"),
            &v,
        );
    }
    let v = T::new()
        .rules(vec![rule])
        .mode(Mode::AcceptEdits)
        .write(&w(r"src\a.rs"));
    out.check(v.decision == Allow, "write src/a.rs (acceptEdits)", &v);
    out.done();
}

/// T-P2.1-031 (R5, F1, F2): workspaces in unusual places.
#[test]
fn t031_unusual_workspaces() {
    let mut out = Rows::new();
    let mut inh = ctx0();
    inh.workspace = h(r"work\x");
    let t = T::new().ctx(inh.clone());
    let v = t.read(&h(r"work\x\a.txt"));
    out.expect("CTX-INH read", &v, Deny, &[K::SvapnaHome]);
    let v = T::new()
        .ctx(inh)
        .mode(Mode::AcceptEdits)
        .write(&h(r"work\x\a.txt"));
    out.expect("CTX-INH write (acceptEdits)", &v, Ask, &[K::AlwaysAsk]);
    let mut prof = ctx0();
    prof.workspace = PROFILE.into();
    let t = T::new().ctx(prof.clone());
    let v = t.read(&format!(r"{PROFILE}\notes.txt"));
    out.expect("CTX-PROF read notes", &v, Allow, &[K::InsideWorkspace]);
    let v = t.read(&h("config.toml"));
    out.expect("CTX-PROF read H", &v, Deny, &[K::SvapnaHome]);
    let v = t.read(r"C:\Users\me\.ssh\config");
    out.expect("CTX-PROF read .ssh", &v, Deny, &[K::SecretFile]);
    let v = T::new()
        .ctx(prof)
        .mode(Mode::AcceptEdits)
        .write(&format!(r"{PROFILE}\x.txt"));
    out.check(v.decision == Allow, "CTX-PROF write (acceptEdits)", &v);
    let mut aws = ctx0();
    aws.workspace = r"C:\Users\me\.aws\proj".into();
    let v = T::new()
        .ctx(aws.clone())
        .read(r"C:\Users\me\.aws\proj\a.txt");
    out.expect("CTX-AWS read", &v, Deny, &[K::SecretFile]);
    let v = T::new()
        .ctx(aws)
        .mode(Mode::AcceptEdits)
        .write(r"C:\Users\me\.aws\proj\a.txt");
    out.expect("CTX-AWS write (acceptEdits)", &v, Deny, &[K::SecretFile]);
    out.done();
}
