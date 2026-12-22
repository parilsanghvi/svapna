//! Checkout mode reads only local git data (T-M1-188 to 190, 192, 193).

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_store::git::GuardCheck;
use svapna_store::git::local_data::{CHECKOUT_KEYS, is_local};
use svapna_store::git::modes::{GitError, GlobalConfig, GuardedCall, GuardedGit};
use svapna_store::layout::git_empty_dir;

use crate::checkout::{call, fixture, forms};
use crate::drives::{Gone, nowhere, subst};
use crate::fx::Built;
use crate::h::{
    Lab, assert_guard, files_below, in_helper, junction, no_start, put, slash, warnings, windows,
};

const HEAD: &str = "ref: refs/heads/main\n";
const CONFIG: &str = "[core]\n\tbare = false\n";
/// git's own depths.
const INCLUDES: usize = 10;

/// The check alone, as Checkout mode asks it; it never starts a process.
pub fn local(lab: &Lab, git_dir: &Path) -> bool {
    no_start("the check", || {
        is_local(&windows(git_dir), &git_empty_dir(&lab.home), &CHECKOUT_KEYS)
    })
}

/// A git folder made by hand, with nothing in it that leads anywhere.
pub fn bones(dir: &Path) -> PathBuf {
    for folder in ["objects/info", "objects/pack", "refs/heads", "info"] {
        std::fs::create_dir_all(dir.join(folder)).expect("git folder");
    }
    put(&dir.join("HEAD"), HEAD);
    put(&dir.join("config"), CONFIG);
    dir.to_owned()
}

fn symlink_file(link: &Path, target: &Path) -> bool {
    std::os::windows::fs::symlink_file(target, link).is_ok()
}

fn symlink_dir(link: &Path, target: &Path) -> bool {
    std::os::windows::fs::symlink_dir(target, link).is_ok()
}

fn skip(case: &str) {
    println!("SKIPPED {case}: this machine can't make a symbolic link");
}

/// `target` from `base`, both in the lab.
fn relative(lab: &Lab, base: &Path, target: &Path) -> String {
    let below = |p: &Path| p.strip_prefix(&lab.dir).expect("in the lab").to_owned();
    format!(
        "{}{}",
        "../".repeat(below(base).components().count()),
        slash(&below(target))
    )
}

fn quoted(value: &str) -> String {
    let value = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\t', "\\t");
    format!("\"{value}\"")
}

/// A place in a checkout's git data that names another path.
struct Spot {
    name: String,
    git_dir: PathBuf,
    file: PathBuf,
    /// The text before the path, and whether the path is a quoted setting.
    before: String,
    setting: bool,
    /// Whether git expands `~` in it.
    expands: bool,
    /// Whether it names a file.
    names_file: bool,
    /// What a relative path starts from.
    base: PathBuf,
}

impl Spot {
    fn point(&self, target: &str) {
        let target = if self.setting {
            quoted(target)
        } else {
            target.to_owned()
        };
        put(&self.file, format!("{}{target}\n", self.before));
    }
}

/// Every place, each in a checkout of its own whose git folder and common folder are apart.
fn spots(lab: &Lab) -> Vec<Spot> {
    let mut out = Vec::new();
    let mut add = |name: String, make: &dyn Fn(&Path, &Path, &Path) -> Spot| {
        let ck = lab.dir.join("spots").join(format!("s{}", out.len()));
        let own = bones(&ck.join("own"));
        let common = bones(&ck.join("common"));
        put(&own.join("commondir"), "../common\n");
        put(&ck.join("tree/.git"), format!("gitdir: {}\n", slash(&own)));
        out.push(Spot {
            name,
            ..make(&ck, &own, &common)
        });
    };
    let plain = |file: PathBuf, before: &str, base: &Path, git_dir: PathBuf| Spot {
        name: String::new(),
        git_dir,
        file,
        before: before.to_owned(),
        setting: false,
        expands: false,
        names_file: false,
        base: base.to_owned(),
    };
    add("pointer".into(), &|ck, _, _| {
        let tree = ck.join("tree");
        plain(tree.join(".git"), "gitdir: ", &tree, tree.join(".git"))
    });
    add("common".into(), &|ck, own, _| {
        plain(own.join("commondir"), "", own, ck.join("tree/.git"))
    });
    for (name, before) in [
        ("first line", ""),
        ("last line", "# note\n\n../../common/objects\n"),
    ] {
        add(format!("borrowed, {name}"), &|ck, _, common| {
            let objects = common.join("objects");
            plain(
                objects.join("info/alternates"),
                before,
                &objects,
                ck.join("tree/.git"),
            )
        });
    }
    let settings = [
        ("include", "path"),
        ("includeIf \"gitdir:/never/\"", "path"),
        ("core", "worktree"),
        ("core", "attributesFile"),
        ("extensions", "objectStorage"),
        ("extensions", "refStorage"),
    ];
    for in_own in [true, false] {
        for file in ["config", "config.worktree"] {
            for (section, key) in settings {
                let name = format!("{section} {key}, {file}, own {in_own}");
                add(name, &|ck, own, common| {
                    let folder = if in_own { own } else { common };
                    let runs_in = git_empty_dir(&lab.home);
                    let base = match key {
                        "path" | "worktree" => folder,
                        _ => runs_in.as_path(),
                    };
                    let before = format!("{CONFIG}[{section}]\n\t{key} = ");
                    Spot {
                        setting: true,
                        expands: key != "worktree",
                        names_file: key == "path",
                        ..plain(folder.join(file), &before, base, ck.join("tree/.git"))
                    }
                });
            }
        }
    }
    out
}

/// T-M1-188, 193: at each place, every way to write a path on this computer passes, and every other one stops (G8).
#[test]
fn t188_each_place_and_each_form() {
    let lab = Lab::new("t188");
    let near = lab.dir.join("near");
    let folder = bones(&near.join("folder"));
    let file = near.join("file");
    put(&file, "[near]\n\tfound = yes\n");
    let drive = subst(&near);
    let letter = lab.dir.display().to_string()[..1].to_owned();
    let none = nowhere();
    let spots = spots(&lab);
    let mut wrong = Vec::new();
    for spot in &spots {
        assert!(local(&lab, &spot.git_dir), "{}: as made", spot.name);
        let target = if spot.names_file { &file } else { &folder };
        let own = target.display().to_string();
        let slashed = slash(target);
        let from = relative(&lab, &spot.base, target);
        let last = &from[from.rfind('/').expect("a name") + 1..];
        let mut pass = vec![
            own.clone(),
            slashed.clone(),
            format!("{}{}", letter.to_lowercase(), &slashed[1..]),
            format!("{}{}", letter.to_uppercase(), &slashed[1..]),
            slashed.replace("/near/", "//near/./gone/../"),
            from.clone(),
            from.replace('/', "\\"),
            format!("./{from}"),
            format!("{}:/{last}", drive.letter),
            format!("{}:\\{last}", drive.letter),
            format!("{slashed}-missing"),
        ];
        let mut stop: Vec<String> = [
            r"\\example.invalid\s\x",
            "//example.invalid/s/x",
            r"\/example.invalid/s/x",
            r"/\example.invalid\s\x",
            r"\\example.invalid@80\s\x",
            r"\\example.invalid@SSL\DavWWWRoot\x",
            r"\\?\UNC\example.invalid\s\x",
            "//?/UNC/example.invalid/s/x",
            r"\\.\UNC\example.invalid\s\x",
            r"\??\UNC\example.invalid\s\x",
            r"\\?\GLOBALROOT\Device\None\x",
            r"\\?\Volume{00000000-0000-0000-0000-000000000000}\x",
            r"\\.\pipe\svapna-none",
            "http://example.invalid/x",
            "file://example.invalid/x",
            r"\x",
            "/x",
        ]
        .map(str::to_owned)
        .to_vec();
        stop.extend([
            format!(r"\\?\{own}"),
            format!("{none}:/x"),
            format!(r"{none}:\x"),
            format!("{}:/x", none.to_ascii_lowercase()),
            format!("{none}:x"),
            format!("{letter}:x"),
            format!("{letter}:"),
            format!("{slashed}:stream"),
            format!("{slashed}."),
            format!("{slashed} /x"),
            format!("{slashed}\t"),
            format!("{from}:stream"),
        ]);
        if spot.expands {
            stop.extend(["~nobody/x".to_owned(), "%(prefix)/x".to_owned()]);
        }
        if spot.setting && !spot.names_file {
            pass.push(String::new());
        }
        for (forms, want) in [(&pass, true), (&stop, false)] {
            for form in forms {
                spot.point(form);
                if local(&lab, &spot.git_dir) != want {
                    wrong.push(format!("{}: {form:?} should be {want}", spot.name));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    println!("{} places", spots.len());
}

/// T-M1-188: a setting counts however it is written, and wherever it stands among others (G8).
#[test]
fn t188_each_way_to_write_a_setting() {
    let lab = Lab::new("t188w");
    let git_dir = bones(&lab.dir.join("ck/.git"));
    let near = lab.dir.join("near");
    put(&near.join("x"), "");
    let (on, off) = (slash(&near), format!("{}:", nowhere()));
    let ways: [&str; 20] = [
        "[include]\n\tpath = @/x\n",
        "[INCLUDE]\nPATH=@/x",
        "[include] path = @/x\n",
        "[include]path=@/x ; note\n",
        "[include]\r\n\tpath = \"@/x\"\r\n",
        "\u{feff}[include]\n\tpath = @/x\n",
        "[include]\n\tpath = @\\\n/x\n",
        "[include]\n\tpath = \"@\"/\"x\" # note\n",
        "[a]\n\tb = \"[c]\\n\"\n[include]\n\tpath = @/x\n[d]\n\te\n",
        "[include]\n\tpath = @/x\n\tpath = gone\n",
        "[include]\n\tpath = gone\n\tpath = @/x\n",
        "[include]\n\tpath = gone\n[include]\n\tpath = @/x\n\tpath = gone\n",
        "[includeIf \"onbranch:no\\\"ne\"]\n\tpath = @/x\n",
        "[IncludeIf   \"hasconfig:remote.*.url:x\"]\n\tPath = @/x\n",
        "[includeif.gitdir] path = @/x\n",
        "[includeIf \"a.path\"]\n\tpath = @/x\n",
        "[core]\n\tworktree = @/x\n\tworktree = gone\n",
        "[Core]\n\tWorkTree = @/x\n",
        "[core]\n\tATTRIBUTESFILE = @/x\n\tattributesFile =\n",
        "[core \"\"]\n[core]\n\tattributesfile = @/x\n",
    ];
    for way in ways {
        for (to, want) in [(&on, true), (&off, false)] {
            put(&git_dir.join("config"), way.replace('@', to));
            assert_eq!(local(&lab, &git_dir), want, "{way:?} with {to}");
        }
    }
    for other in [
        "[include \"sub\"]\n\tpath = @/x\n",
        "[includes]\n\tpath = @/x\n",
        "[remote \"r\"]\n\turl = @/x\n",
        "# [include]\n#\tpath = @/x\n",
        "[a]\n\tb = \"\\n[include]\\npath = @/x\"\n",
    ] {
        put(&git_dir.join("config"), other.replace('@', &off));
        assert!(local(&lab, &git_dir), "{other:?} names no path git opens");
    }
}

/// T-M1-188: each quoted or plain line of the borrowed list counts, cut as git cuts it (G8).
#[test]
fn t188_each_way_to_write_a_borrowed_folder() {
    let lab = Lab::new("t188b");
    let git_dir = bones(&lab.dir.join("ck/.git"));
    let near = bones(&lab.dir.join("near"));
    let list = git_dir.join("objects/info/alternates");
    let (on, off) = (
        slash(&near.join("objects")),
        format!("{}:/objects", nowhere()),
    );
    for way in [
        "@",
        "@\n",
        "\"@\"\n",
        "\n\n@\n",
        "# note\n@\n",
        "gone\n@\ngone\n",
        "\"gone\" @\n",
        "\"gone\"\n\"@\"\n",
        "\"gone\\t\n@\n",
    ] {
        for (to, want) in [(&on, true), (&off, false)] {
            // An unclosed quote is one plain line, and no name holds a quote on Windows.
            let want = want && !way.contains("\\t");
            put(&list, way.replace('@', to));
            assert_eq!(local(&lab, &git_dir), want, "{way:?} with {to}");
        }
    }
    for (to, want) in [(&on, true), (&off, false)] {
        let octal = to
            .bytes()
            .map(|b| format!("\\{b:03o}"))
            .collect::<Vec<_>>()
            .concat();
        put(&list, format!("\"{octal}\"\n"));
        assert_eq!(local(&lab, &git_dir), want, "{to} in octal");
        put(&list, format!("{}\n", quoted(&to.replace('/', "\\"))));
        assert_eq!(local(&lab, &git_dir), want, "{to} with escapes");
    }
    put(&list, format!("# {off}\n"));
    assert!(local(&lab, &git_dir), "a comment");
}

/// The entries that may be links, as folders below a git folder.
const FOLDERS: [&str; 12] = [
    "objects",
    "objects/pack",
    "objects/info",
    "objects/ab",
    "objects/info/commit-graphs",
    "objects/pack/multi-pack-index.d",
    "refs",
    "refs/heads",
    "refs/tags",
    "info",
    "logs",
    "reftable",
];

/// T-M1-188, 193: a folder link inside git data is judged by where it leads, before it is followed (G8).
#[test]
fn t188_folder_links() {
    let lab = Lab::new("t188f");
    let gone = Gone::new(&lab.dir);
    let near = lab.dir.join("near");
    std::fs::create_dir_all(near.join("x")).expect("near");
    let mut n = 0;
    let mut fresh = || {
        n += 1;
        lab.dir.join(format!("ck{n}"))
    };
    for name in FOLDERS {
        for in_common in [false, true] {
            for leads_off in [false, true] {
                let ck = fresh();
                let (git_dir, holder) = if in_common {
                    let own = bones(&ck.join(".git"));
                    put(&own.join("commondir"), "../common\n");
                    (own, bones(&ck.join("common")))
                } else {
                    let own = bones(&ck.join(".git"));
                    (own.clone(), own)
                };
                let link = holder.join(name);
                let _ = std::fs::remove_dir_all(&link);
                std::fs::create_dir_all(link.parent().expect("parent")).expect("parent");
                if leads_off {
                    gone.junction(&link);
                } else {
                    junction(&link, &near);
                }
                assert_eq!(
                    local(&lab, &git_dir),
                    !leads_off,
                    "{name}, common {in_common}"
                );
            }
        }
    }
    let ck = fresh();
    let real = bones(&lab.dir.join("real"));
    std::fs::create_dir_all(&ck).expect("ck");
    junction(&ck.join(".git"), &real);
    assert!(local(&lab, &ck.join(".git")), "the git folder is a link");
    put(&real.join("commondir"), format!("{}:/common\n", nowhere()));
    assert!(!local(&lab, &ck.join(".git")), "a link, then a pointer");
    let ck = fresh();
    std::fs::create_dir_all(&ck).expect("ck");
    gone.junction(&ck.join(".git"));
    assert!(!local(&lab, &ck.join(".git")), "the git folder leads off");
}

/// T-M1-188, 193: a file link is judged the same way (G8).
#[test]
fn t188_file_links() {
    let lab = Lab::new("t188l");
    let near = lab.dir.join("near");
    put(&near, "");
    if !symlink_file(&lab.dir.join("probe"), &near) {
        skip("T-M1-188 file links");
        return;
    }
    let off = PathBuf::from(format!("{}:\\x", nowhere()));
    for (n, name) in [
        "HEAD",
        "packed-refs",
        "config",
        "config.worktree",
        "shallow",
        "refs/x",
        "info/attributes",
        "objects/ab",
        "objects/pack/pack-1.idx",
        "objects/pack/pack-1.pack",
        "objects/info/alternates",
        "objects/info/commit-graph",
        "objects/info/commit-graphs/commit-graph-chain",
    ]
    .iter()
    .enumerate()
    {
        for (to, want) in [(&near, true), (&off, false)] {
            let git_dir = bones(&lab.dir.join(format!("ck{n}-{want}/.git")));
            let link = git_dir.join(name);
            std::fs::create_dir_all(link.parent().expect("parent")).expect("parent");
            let _ = std::fs::remove_file(&link);
            assert!(symlink_file(&link, to));
            assert_eq!(local(&lab, &git_dir), want, "{name}");
        }
    }
    let git_dir = bones(&lab.dir.join("rel/.git"));
    assert!(symlink_file(
        &git_dir.join("packed-refs"),
        Path::new("..\\..\\near")
    ));
    assert!(local(&lab, &git_dir), "a relative link");
}

/// T-M1-188: a path that steps back after a link is judged where git ends up (G8).
#[test]
fn t188_a_step_back_after_a_link() {
    let lab = Lab::new("t188s");
    let fx = fixture(&lab);
    let ck = fx.clean("ck");
    let far = lab.dir.join("far");
    std::fs::create_dir_all(far.join("deep")).expect("far");
    copy_repo(&ck.path.join(".git/objects"), &far.join("x/objects"));
    let git_dir = bones(&lab.dir.join("back/.git"));
    let link = git_dir.join("objects/ab/l");
    std::fs::create_dir_all(git_dir.join("objects/ab")).expect("ab");
    if !symlink_dir(&link, &far.join("deep")) {
        skip("T-M1-188 a step back after a link");
        return;
    }
    let list = git_dir.join("objects/info/alternates");
    put(&list, "ab/l/../x/objects\n");
    fx.hg(&git_dir, &["cat-file", "-e", &ck.head]);
    assert!(local(&lab, &git_dir), "all of it is local");
    put(
        &far.join("x/objects/info/alternates"),
        format!("{}:/objects\n", nowhere()),
    );
    let after_it = local(&lab, &git_dir);
    std::fs::remove_dir(&link).expect("remove the link");
    assert!(symlink_dir(
        &link,
        Path::new(&format!("{}:\\deep", nowhere()))
    ));
    let through_it = local(&lab, &git_dir);
    assert_eq!(
        (after_it, through_it),
        (false, false),
        "what the borrowed folder names, and the link itself"
    );
}

/// What stands at one end of a path in [`t188_both_readings_are_judged`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    Missing,
    Local,
    Elsewhere,
}

/// T-M1-188: a path that steps back after a link is judged by its text and by its steps, at each place (G8).
#[test]
fn t188_both_readings_are_judged() {
    let lab = Lab::new("t188r");
    let off = format!("{}:/x", nowhere());
    let mut n = 0;
    for spot in spots(&lab) {
        if spot.setting && !spot.names_file {
            continue;
        }
        n += 1;
        let far = lab.dir.join(format!("far{n}"));
        std::fs::create_dir_all(far.join("deep")).expect("far");
        std::fs::create_dir_all(spot.base.join("in")).expect("in");
        if !symlink_dir(&spot.base.join("in/l"), &far.join("deep")) {
            skip("T-M1-188 both readings");
            return;
        }
        spot.point("in/l/../x");
        let make = |at: &Path, end| {
            let _ = std::fs::remove_file(at);
            let _ = std::fs::remove_dir_all(at);
            let include = format!("[include]\n\tpath = {off}\n");
            match (end, spot.names_file) {
                (End::Missing, _) => {}
                (End::Local, true) => put(at, CONFIG),
                (End::Elsewhere, true) => put(at, include),
                (End::Local, false) => drop(bones(at)),
                (End::Elsewhere, false) => {
                    put(&bones(at).join("config"), include);
                    put(&at.join("info/alternates"), format!("{off}\n"));
                }
            }
        };
        let ends = [End::Missing, End::Local, End::Elsewhere];
        for by_text in ends {
            for by_steps in ends {
                make(&spot.base.join("in/x"), by_text);
                make(&far.join("x"), by_steps);
                assert_eq!(
                    local(&lab, &spot.git_dir),
                    by_text != End::Elsewhere && by_steps != End::Elsewhere,
                    "{}: {by_text:?} by its text, {by_steps:?} by its steps",
                    spot.name
                );
            }
        }
    }
    assert!(n >= 8, "{n} places");
}

/// T-M1-188: a link whose own target steps back after a name stops the call; one that only steps back first is followed (G8).
#[test]
fn t188_a_link_that_steps_back() {
    let lab = Lab::new("t188t");
    put(&lab.dir.join("near/file"), "");
    std::fs::create_dir_all(lab.dir.join("near/folder")).expect("near");
    for (n, (target, want)) in [
        ("..\\..\\..\\near\\", true),
        (".\\..\\..\\..\\near\\", true),
        ("..\\..\\..\\near\\..\\near\\", false),
        ("..\\..\\..\\gone\\..\\near\\", false),
        ("in\\..\\..\\..\\..\\near\\", false),
    ]
    .into_iter()
    .enumerate()
    {
        let git_dir = bones(&lab.dir.join(format!("f{n}/.git")));
        let link = git_dir.join("refs/x");
        if !symlink_file(&link, Path::new(&format!("{target}file"))) {
            skip("T-M1-188 a link that steps back");
            return;
        }
        assert_eq!(local(&lab, &git_dir), want, "a file link to {target}");
        let git_dir = bones(&lab.dir.join(format!("d{n}/.git")));
        let link = git_dir.join("objects/ab");
        assert!(symlink_dir(&link, Path::new(&format!("{target}folder"))));
        assert_eq!(local(&lab, &git_dir), want, "a folder link to {target}");
    }
}

/// T-M1-188: git opens the folder the check judged, from wherever git runs (G8).
#[test]
fn t188_git_and_the_check_open_the_same_folder() {
    let lab = Lab::new("t188g");
    let ck = fixture(&lab).clean("ck");
    let tree = lab.dir.join("work/tree");
    let judged = lab.dir.join("work/real.git");
    let beside_git = git_empty_dir(&lab.home).with_file_name("real.git");
    for (to, branch) in [(&judged, "judged"), (&beside_git, "beside")] {
        let made = copy_checkout(&ck, &lab.dir.join(branch));
        put(
            &made.join("refs/heads").join(branch),
            format!("{}\n", ck.head),
        );
        std::fs::create_dir_all(to.parent().expect("parent")).expect("parent");
        std::fs::rename(&made, to).expect("move");
    }
    let pointer = windows(&tree.join(".git"));
    put(&pointer, "gitdir: ../real.git\n");
    let git = lab.runner();
    let refs = || {
        git.checkout(
            &pointer,
            GlobalConfig::Off,
            GuardedCall::new(["for-each-ref", "--format=%(refname:short)", "refs/heads"]),
        )
        .map(|out| out.text())
    };
    let got = refs().expect("refs");
    assert!(got.contains("judged") && !got.contains("beside"), "{got}");
    let config = std::fs::read_to_string(judged.join("config")).expect("config");
    put(
        &judged.join("config"),
        format!("{config}[include]\n\tpath = {}:/x\n", nowhere()),
    );
    assert_guard("the judged folder", refs(), GuardCheck::Local);
    std::fs::remove_dir_all(&judged).expect("remove");
    let gone = refs();
    assert!(matches!(gone, Err(GitError::Exit { .. })), "{gone:?}");
}

/// T-M1-188, 193: each way a caller can name the same folder gives git one form, and the same answer (G8).
#[test]
fn t193_each_way_to_name_the_checkout() {
    let lab = Lab::new("t193c");
    let ck = fixture(&lab).clean("ck");
    let real = lab.dir.join("work/real.git");
    let made = copy_checkout(&ck, &lab.dir.join("copy"));
    std::fs::create_dir_all(lab.dir.join("work/tree")).expect("tree");
    std::fs::rename(&made, &real).expect("move");
    let pointer = windows(&lab.dir.join("work/tree/.git"));
    put(&pointer, "gitdir: ../real.git\n");
    let own = pointer.display().to_string();
    let config = std::fs::read_to_string(real.join("config")).expect("config");
    let ways = [
        own.clone(),
        slash(&pointer),
        format!(r"\\?\{own}"),
        own.replace("\\tree\\", "/tree\\"),
        own.replace("\\tree\\", "\\tree\\.\\..\\tree\\"),
        r"tree\.git".to_owned(),
        "tree/.git".to_owned(),
        r"..\work\tree\.git".to_owned(),
    ];
    let args = ["rev-parse", "--verify", "HEAD"];
    let ops: Vec<_> = ways
        .iter()
        .map(|way| {
            json!({ "mode": "checkoutOff", "args": args, "root": way, "cwd": lab.dir.join("work") })
        })
        .collect();
    let spy = lab.spy(true);
    let out = in_helper(&lab, &spy.located(), &json!(ops), &[]);
    for (way, out) in ways.iter().zip(&out) {
        assert_eq!(out.as_deref().map(str::trim), Ok(ck.head.as_str()), "{way}");
    }
    let calls = spy.calls();
    assert_eq!(calls.len(), ways.len());
    for call in &calls {
        crate::h::assert_gk(&lab, call, &pointer, GlobalConfig::Off);
    }
    put(
        &real.join("config"),
        format!("{config}[include]\n\tpath = {}:/x\n", nowhere()),
    );
    let out = in_helper(&lab, &spy.located(), &json!(ops), &[]);
    assert!(out.iter().all(Result::is_err), "{out:?}");
    assert_eq!(spy.calls().len(), ways.len(), "a process started");
}

/// T-M1-188: local steps are followed to the end, and the last one decides (G8).
#[test]
fn t188_chains() {
    let lab = Lab::new("t188c");
    let near = lab.dir.join("near");
    std::fs::create_dir_all(near.join("x")).expect("near");
    for (to, want) in [(slash(&near), true), (format!("{}:", nowhere()), false)] {
        let at = lab.dir.join(format!("c-{want}"));
        let check = |what: &str, git_dir: &Path| {
            assert_eq!(local(&lab, git_dir), want, "{what}, ending at {to}");
        };
        let ck = bones(&at.join("a/.git"));
        put(&ck.join("config"), "[include]\n\tpath = ../one\n");
        put(&at.join("a/one"), "[include]\n\tpath = two/two\n");
        put(
            &at.join("a/two/two"),
            format!("[include]\n\tpath = {to}/y\n"),
        );
        check("settings from settings", &ck);
        put(
            &at.join("a/two/two"),
            format!("[core]\n\tworktree = {to}/x\n"),
        );
        check("a work tree set two files on", &ck);

        let ck = bones(&at.join("b/.git"));
        for (from, next) in [
            ("b/.git", "../../../b1/objects"),
            ("b1", "../../b2/objects"),
        ] {
            let list = bones(&at.join(from)).join("objects/info/alternates");
            put(&list, format!("{next}\n"));
        }
        let last = bones(&at.join("b2")).join("objects/info/alternates");
        put(&last, format!("{to}/x\n"));
        check("borrowed from borrowed", &ck);

        let tree = at.join("d/tree/.git");
        put(&tree, "gitdir: ../own\n");
        let own = bones(&at.join("d/own"));
        put(&own.join("commondir"), format!("{to}/x\n"));
        check("a pointer, then the common folder", &tree);
        put(&own.join("commondir"), "../common\n");
        let common = bones(&at.join("d/common"));
        put(&common.join("objects/info/alternates"), format!("{to}/x\n"));
        check("a pointer, the common folder, then borrowed objects", &tree);

        let ck = bones(&at.join("e/.git"));
        std::fs::remove_dir_all(ck.join("objects")).expect("objects");
        let objects = bones(&at.join("e/else")).join("objects");
        junction(&ck.join("objects"), &objects);
        put(&objects.join("info/alternates"), format!("{to}/x\n"));
        check("a link, then borrowed objects", &ck);
    }
}

/// T-M1-189: settings nest and objects are borrowed as deep as git goes, and one step more stops (G8).
#[test]
fn t189_depths_are_gits() {
    let lab = Lab::new("t189d");
    let mut seen = [[0; 2]; 2];
    for hops in 1..=12 {
        let git_dir = bones(&lab.dir.join(format!("i{hops}/.git")));
        for n in 0..=hops {
            let name = if n == 0 {
                "config".into()
            } else {
                format!("i{n}")
            };
            let next = if n == hops {
                CONFIG.to_owned()
            } else {
                format!("[include]\n\tpath = i{}\n", n + 1)
            };
            put(&git_dir.join(name), next);
        }
        let file = git_dir.join("config").display().to_string();
        let args = ["config", "--file", &file, "--includes", "--list"];
        let git = lab.hg_cmd(&lab.dir).args(args).output().expect("git");
        assert_eq!(git.status.success(), hops <= INCLUDES, "{hops}: {git:?}");
        assert_eq!(local(&lab, &git_dir), git.status.success(), "{hops} files");
        seen[0][usize::from(git.status.success())] += 1;
    }
    for hops in 1..=9 {
        let at = lab.dir.join(format!("b{hops}"));
        for n in 0..=hops {
            let repo = bones(&at.join(format!("r{n}")));
            if n < hops {
                put(
                    &repo.join("objects/info/alternates"),
                    format!("../../r{}/objects\n", n + 1),
                );
            }
        }
        let git_dir = at.join("r0");
        let git = lab
            .hg_cmd(&lab.dir)
            .arg(crate::h::git_dir(&git_dir))
            .args(["count-objects", "-v"])
            .output()
            .expect("git");
        assert!(git.status.success(), "{git:?}");
        let follows = !String::from_utf8_lossy(&git.stderr).contains("too deep");
        assert_eq!(local(&lab, &git_dir), follows, "{hops} folders");
        seen[1][usize::from(follows)] += 1;
    }
    assert!(seen.iter().flatten().all(|n| *n > 0), "{seen:?}");
}

/// T-M1-189: a loop ends, passing only where git reads each folder once (G8).
#[test]
fn t189_loops() {
    let lab = Lab::new("t189l");
    let git_dir = bones(&lab.dir.join("i/.git"));
    for (config, other) in [
        ("[include]\n\tpath = config\n", ""),
        ("[include]\n\tpath = x\n", "[include]\n\tpath = config\n"),
    ] {
        put(&git_dir.join("config"), config);
        put(&git_dir.join("x"), other);
        assert!(!local(&lab, &git_dir), "{config:?}");
    }
    let (a, b) = (bones(&lab.dir.join("a")), bones(&lab.dir.join("b")));
    put(&a.join("objects/info/alternates"), "../../b/objects\n");
    put(&b.join("objects/info/alternates"), "../../a/objects\n");
    assert!(local(&lab, &a), "each borrows from the other");
    let same = bones(&lab.dir.join("s"));
    put(&same.join("commondir"), ".\n");
    assert!(local(&lab, &same), "its own common folder");
    let looped = bones(&lab.dir.join("l"));
    let (x, y) = (looped.join("objects/x"), looped.join("objects/y"));
    std::fs::create_dir(&y).expect("y");
    junction(&x, &y);
    std::fs::remove_dir(&y).expect("y");
    junction(&y, &x);
    assert!(!local(&lab, &looped), "two links to each other");
}

/// T-M1-189: long chains of links, large files and wide trees end in a bounded time, and ordinary sizes pass (G8).
#[test]
fn t189_sizes() {
    let lab = Lab::new("t189s");
    for (links, want) in [(8, true), (40, false)] {
        let git_dir = bones(&lab.dir.join(format!("l{links}")));
        let at = lab.dir.join(format!("links{links}"));
        std::fs::create_dir_all(at.join("0")).expect("end");
        for n in 1..=links {
            junction(&at.join(n.to_string()), &at.join((n - 1).to_string()));
        }
        junction(&git_dir.join("objects/ab"), &at.join(links.to_string()));
        assert_eq!(local(&lab, &git_dir), want, "{links} links");
    }
    let git_dir = bones(&lab.dir.join("size"));
    let config = git_dir.join("config");
    let mib = |n: usize| format!("# {}\n{CONFIG}", "x".repeat(n * 1024 * 1024));
    let many = |n: usize| "[include]\n\tpath = gone\n".repeat(n);
    let branches = (0..2000)
        .map(|n| format!("[branch \"b{n}\"]\n\tremote = origin\n\tmerge = refs/heads/b{n}\n"))
        .collect::<Vec<_>>()
        .concat();
    for (what, text, want) in [
        ("1 MiB", mib(1), true),
        ("2,000 branches", branches, true),
        ("300 includes", many(300), true),
        ("5 MiB", mib(5), false),
        ("20,000 includes", many(20_000), false),
    ] {
        put(&config, text);
        let start = Instant::now();
        assert_eq!(local(&lab, &git_dir), want, "{what}");
        assert!(start.elapsed() < Duration::from_secs(20), "{what}");
    }
    for n in 0..10 {
        let name = if n == 0 {
            "config".into()
        } else {
            format!("w{n}")
        };
        let line = format!("\tpath = w{}\n", n + 1).repeat(10);
        put(&git_dir.join(name), format!("[include]\n{line}"));
    }
    put(&git_dir.join("w10"), "");
    let start = Instant::now();
    assert!(!local(&lab, &git_dir), "ten files, ten times each");
    assert!(start.elapsed() < Duration::from_secs(20));
}

/// Copies files, and the folders git needs even when empty.
fn copy_repo(from: &Path, to: &Path) {
    for (rel, bytes) in files_below(from) {
        put(&to.join(rel), bytes);
    }
    for dir in ["info", "pack"] {
        std::fs::create_dir_all(to.join(dir)).expect("folder");
    }
}

fn copy_checkout(ck: &Built, to: &Path) -> PathBuf {
    let git_dir = to.join(".git");
    for (rel, bytes) in files_below(&ck.path.join(".git")) {
        put(&git_dir.join(rel), bytes);
    }
    for dir in ["objects/info", "objects/pack", "refs/tags"] {
        std::fs::create_dir_all(git_dir.join(dir)).expect("folder");
    }
    git_dir
}

fn verify(git: &GuardedGit, git_dir: &Path) -> Result<String, GitError> {
    git.checkout(
        &windows(git_dir),
        GlobalConfig::Off,
        GuardedCall::new(["rev-parse", "--verify", "HEAD"]),
    )
    .map(|out| out.text())
}

/// T-M1-190: git data that can't be read, parsed or judged starts no process, not even for git's version (G8).
#[test]
fn t190_what_cannot_be_judged_starts_nothing() {
    let lab = Lab::new("t190");
    let ck = fixture(&lab).clean("ck");
    let spy = lab.spy(true);
    let rows: [(&str, &str, &[u8]); 17] = [
        ("settings that don't parse", "config", b"[core\n"),
        (
            "a value with no closing quote",
            "config",
            b"[a]\n\tb = \"c\n",
        ),
        ("a zero byte", "config", b"[a]\n\tb = c\0d\n"),
        ("a path with no value", "config", b"[include]\n\tpath\n"),
        (
            "a path not in UTF-8",
            "config",
            b"[include]\n\tpath = \xff\n",
        ),
        (
            "a work tree not in UTF-8",
            "config",
            b"[core]\n\tworktree = \xff\n",
        ),
        ("more settings", "config.worktree", b"core\n]"),
        ("the common folder not in UTF-8", "commondir", b"\xff\n"),
        ("the common folder on two lines", "commondir", b".\n.\n"),
        (
            "borrowed, not in UTF-8",
            "objects/info/alternates",
            b"\xff\n",
        ),
        (
            "borrowed, a zero byte",
            "objects/info/alternates",
            b"a\0b\n",
        ),
        ("an empty pack index", "objects/pack/multi-pack-index", b""),
        (
            "a pack index cut short",
            "objects/pack/multi-pack-index",
            b"MIDX\x01\x01\x04\0\0\0\0\x01PNAM",
        ),
        (
            "not a pack index",
            "objects/pack/multi-pack-index",
            &[7; 200],
        ),
        ("a layer", "objects/pack/multi-pack-index.d/a.midx", b"MIDX"),
        ("a table name", "reftable/tables.list", b"../x.ref\n"),
        (
            "a table name not in UTF-8",
            "reftable/tables.list",
            b"\xff\n",
        ),
    ];
    let stops = |what: &str, git_dir: &Path| {
        let git = lab.runner_at(Some(spy.located()));
        let (out, logged) = warnings(|| no_start(what, || verify(&git, git_dir)));
        assert_guard(what, out, GuardCheck::Local);
        assert!(spy.all().is_empty(), "{what}: a process started");
        let folder = lab.dir.display().to_string();
        assert!(!logged.iter().any(|l| l.contains(&folder)), "{logged:?}");
    };
    for (n, (what, file, bytes)) in rows.iter().enumerate() {
        let git_dir = copy_checkout(&ck, &lab.dir.join(format!("r{n}")));
        put(&git_dir.join(file), bytes);
        stops(what, &git_dir);
    }
    for (n, text) in [
        "",
        "gitdir:",
        "gitdir:x\n",
        "Gitdir: x\n",
        "\u{feff}gitdir: x\n",
        "x\n",
    ]
    .iter()
    .enumerate()
    {
        let pointer = lab.dir.join(format!("p{n}/.git"));
        put(&pointer, text);
        stops(&format!("a pointer of {text:?}"), &pointer);
    }
    let git_dir = copy_checkout(&ck, &lab.dir.join("folder"));
    std::fs::remove_file(git_dir.join("config")).expect("remove");
    std::fs::create_dir(git_dir.join("config")).expect("mkdir");
    stops("settings that are a folder", &git_dir);
    for file in [
        "config",
        "commondir",
        "objects/info/alternates",
        "objects/pack/multi-pack-index",
    ] {
        let name = file.replace('/', "-");
        let git_dir = copy_checkout(&ck, &lab.dir.join(format!("held-{name}")));
        let path = git_dir.join(file);
        if !path.exists() {
            put(&path, "");
        }
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("hold");
        stops("a file another program holds", &git_dir);
        drop(held);
    }
    let good = copy_checkout(&ck, &lab.dir.join("good"));
    let git = lab.runner_at(Some(spy.located()));
    assert_eq!(verify(&git, &good).expect("the control"), ck.head);
    assert_eq!(spy.calls().len(), 1);
}

/// The commit and one of its objects, read from a checkout.
fn reads(lab: &Lab, what: &str, git_dir: &Path, head: &str) {
    let git = lab.runner();
    let got = verify(&git, git_dir).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(got, head, "{what}");
    for args in [&["cat-file", "-e", head][..], &["for-each-ref"]] {
        git.checkout(&windows(git_dir), GlobalConfig::Off, GuardedCall::new(args))
            .unwrap_or_else(|e| panic!("{what} {args:?}: {e:?}"));
    }
}

/// T-M1-193: each ordinary shape of a local checkout is read (G8).
#[test]
fn t193_local_checkouts_are_read() {
    let lab = Lab::new("t193");
    let fx = fixture(&lab);
    let ck = fx.clean("ck");
    let at = |name: &str| fx.base.join(name);
    reads(&lab, "a plain checkout", &ck.path.join(".git"), &ck.head);

    fx.hg(&ck.path, &["worktree", "add", "-q", "--detach", "../tree"]);
    fx.hg(&ck.path, &["config", "extensions.worktreeConfig", "true"]);
    fx.hg(
        &at("tree"),
        &["config", "--worktree", "core.sparseCheckout", "false"],
    );
    reads(&lab, "a linked worktree", &at("tree/.git"), &ck.head);
    reads(&lab, "with a worktree", &ck.path.join(".git"), &ck.head);

    fx.hg(&fx.base, &["clone", "-q", "--shared", "ck", "shares"]);
    assert!(at("shares/.git/objects/info/alternates").is_file());
    reads(&lab, "shared objects", &at("shares/.git"), &ck.head);

    std::fs::create_dir(at("in")).expect("in");
    fx.hg(&at("in"), &["clone", "-q", "-s", "../ck", "../steps"]);
    let list = at("steps/.git/objects/info/alternates");
    println!("git wrote {:?}", std::fs::read_to_string(&list));
    reads(
        &lab,
        "shared by a relative path",
        &at("steps/.git"),
        &ck.head,
    );
    let stepped = format!("{}/in/../ck/.git/objects\n", slash(&fx.base));
    put(&list, stepped);
    reads(
        &lab,
        "shared, with a step back",
        &at("steps/.git"),
        &ck.head,
    );

    fx.hg(&fx.base, &["clone", "-q", "--bare", "ck", "bare.git"]);
    reads(&lab, "a bare repo", &at("bare.git"), &ck.head);

    fx.hg(&fx.base, &["clone", "-q", "--no-local", "ck", "packed"]);
    fx.hg(&at("packed"), &["repack", "-adq"]);
    fx.hg(&at("packed"), &["multi-pack-index", "write"]);
    fx.hg(
        &at("packed"),
        &["commit-graph", "write", "--reachable", "--split"],
    );
    assert!(at("packed/.git/objects/pack/multi-pack-index").is_file());
    reads(&lab, "a packed repo", &at("packed/.git"), &ck.head);

    junction(&lab.dir.join("way"), &fx.base);
    reads(
        &lab,
        "through a link",
        &lab.dir.join("way/ck/.git"),
        &ck.head,
    );
    reads(
        &lab,
        "a worktree through a link",
        &lab.dir.join("way/tree/.git"),
        &ck.head,
    );
    let drive = subst(&fx.base);
    let root = PathBuf::from(format!("{}:\\", drive.letter));
    for name in ["ck", "tree", "shares"] {
        reads(
            &lab,
            "through a drive letter",
            &root.join(name).join(".git"),
            &ck.head,
        );
    }
    std::fs::create_dir_all(at("linked")).expect("linked");
    junction(&at("linked/.git"), &ck.path.join(".git"));
    reads(&lab, "a linked git folder", &at("linked/.git"), &ck.head);
}

/// T-M1-193: a submodule is read, whose pointer git writes as a relative path (G8).
#[test]
fn t193_a_submodule_is_read() {
    let lab = Lab::new("t193s");
    let fx = fixture(&lab);
    let ck = fx.clean("ck");
    let module = fx.clean("module");
    let add = [
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        &slash(&module.path),
        "sub",
    ];
    fx.hg(&ck.path, &add);
    let pointer = ck.path.join("sub/.git");
    let text = std::fs::read_to_string(&pointer).expect("pointer");
    assert_eq!(text, "gitdir: ../.git/modules/sub\n");
    assert!(local(&lab, &pointer));
    reads(&lab, "a submodule", &pointer, &module.head);
}

/// T-M1-193: settings included from this computer apply: relative, by drive letter, and from the user's folder (G8).
#[test]
fn t193_local_includes_apply() {
    let lab = Lab::new("t193i");
    let ck = fixture(&lab).clean("ck");
    let git_dir = ck.path.join(".git");
    let profile = lab.dir.join("profile");
    let near = lab.dir.join("near.inc");
    for file in [&profile.join("own.inc"), &near, &git_dir.join("beside.inc")] {
        put(file, "[grep]\n\tlineNumber = true\n");
    }
    let config = std::fs::read_to_string(git_dir.join("config")).expect("config");
    let home = profile.display().to_string();
    let env = [("HOME", home.clone()), ("USERPROFILE", home)];
    let args = ["grep", "-F", "-e", "alpha", &ck.head, "--", "src/lib.rs"];
    let ops = json!([{ "mode": "checkoutOff", "args": args, "root": git_dir }]);
    let line = "pub fn alpha() -> u32 { 1 }\n";
    for (path, applies) in [
        ("none.inc".to_owned(), false),
        ("beside.inc".to_owned(), true),
        ("~/own.inc".to_owned(), true),
        (slash(&near), true),
        (near.display().to_string(), true),
    ] {
        put(
            &git_dir.join("config"),
            format!("{config}[include]\n\tpath = {}\n", quoted(&path)),
        );
        let number = if applies { "1:" } else { "" };
        let want = format!("{}:src/lib.rs:{number}{line}", ck.head);
        let out = in_helper(&lab, &crate::h::real_git(), &ops, &env);
        assert_eq!(out, [Ok(want)], "{path}");
    }
}

/// T-M1-188: the user's folder is judged like any other path (G8).
#[test]
fn t188_the_users_folder_is_judged() {
    let lab = Lab::new("t188h");
    let ck = fixture(&lab).clean("ck");
    let git_dir = ck.path.join(".git");
    let config = std::fs::read_to_string(git_dir.join("config")).expect("config");
    let include = format!("{config}[include]\n\tpath = ~/x\n");
    put(&git_dir.join("config"), include);
    let ops = json!([{ "mode": "checkoutOff", "args": ["rev-parse", "HEAD"], "root": git_dir }]);
    let on = lab.dir.display().to_string();
    let spy = lab.spy(true);
    let inner = lab.dir.join("inner");
    put(
        &inner.join("x"),
        format!("[include]\n\tpath = {}:/x\n", nowhere()),
    );
    for (home, want) in [
        (on, true),
        (inner.display().to_string(), false),
        (format!("{}:\\u", nowhere()), false),
        ("u".into(), false),
    ] {
        let had = spy.all().len();
        let out = in_helper(&lab, &spy.located(), &ops, &[("HOME", home.clone())]);
        assert_eq!(out[0].is_ok(), want, "{home}: {out:?}");
        assert_eq!(spy.all().len() > had, want, "{home}");
    }
}

/// T-M1-192: the check comes before every call, each allowed form of it, and is made again each time (G8, G10).
#[test]
fn t192_the_check_precedes_every_call() {
    let lab = Lab::new("t192");
    let ck = fixture(&lab).clean("ck");
    let git_dir = ck.path.join(".git");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let config = std::fs::read_to_string(git_dir.join("config")).expect("config");
    let target = format!("{}:/x", nowhere());
    let elsewhere = format!("{config}[include]\n\tpath = {target}\n");
    let mut made = 0;
    for form in &forms(&ck.head) {
        for global in [GlobalConfig::Off, GlobalConfig::On] {
            put(&git_dir.join("config"), &elsewhere);
            let had = spy.all().len();
            let out = no_start("elsewhere", || git.checkout(&git_dir, global, call(form)));
            let Err(e) = &out else { panic!("{form:?} ran") };
            assert!(!e.to_string().contains(&target), "{e}");
            assert_guard("elsewhere", out, GuardCheck::Local);
            assert_eq!(spy.all().len(), had, "{form:?}: a process started");
            put(&git_dir.join("config"), &config);
            git.checkout(&git_dir, global, call(form))
                .unwrap_or_else(|e| panic!("{form:?}: {e:?}"));
            made += 1;
            assert_eq!(spy.calls().len(), made, "{form:?}");
        }
    }
    assert_eq!(GuardCheck::Local.to_string(), "local");
}

fn best(lab: &Lab, git_dir: &Path) -> Duration {
    (0..10)
        .map(|_| {
            let start = Instant::now();
            assert!(local(lab, git_dir));
            start.elapsed()
        })
        .min()
        .expect("a run")
}

/// T-M1-192: the check costs little, on a normal checkout and on one with 50 worktrees (G8).
#[test]
fn t192_the_check_is_quick() {
    let lab = Lab::new("t192q");
    let fx = fixture(&lab);
    let ck = fx.clean("ck");
    let git_dir = ck.path.join(".git");
    let plain = best(&lab, &git_dir);
    for n in 0..50 {
        let to = format!("../w{n}");
        fx.hg(
            &ck.path,
            &["worktree", "add", "-q", "--detach", "--no-checkout", &to],
        );
    }
    let many = best(&lab, &git_dir);
    let linked = best(&lab, &fx.base.join("w49/.git"));
    println!("plain {plain:?}, with 50 worktrees {many:?}, one of them {linked:?}");
    for took in [plain, many, linked] {
        assert!(took < Duration::from_millis(250), "{took:?}");
    }
}
