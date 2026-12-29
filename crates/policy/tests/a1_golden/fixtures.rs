//! CTX-A, FS-A and their variants, and the row format of corpus (e): the A1 test document's ask and acceptEdits rows.

use svapna_policy::{
    Action, Context, Decision, EnvVars, MountTable, Rule, RulePattern, RuleSource, ShellKind,
    ToolClass,
};

use crate::support::{Fs, GIT_ROOT, PROFILE, TEMP, fnv};

/// W, the chat's clone in CTX-A.
pub const AW: &str = r"C:\w\c1";
/// H, svapna home in CTX-A.
pub const AH: &str = r"C:\Users\me\.svapna";
/// O, a folder outside the clone.
pub const AO: &str = r"C:\other";

fn aw(rel: &str) -> String {
    format!(r"{AW}\{rel}")
}

fn ah(rel: &str) -> String {
    format!(r"{AH}\{rel}")
}

fn ao(rel: &str) -> String {
    format!(r"{AO}\{rel}")
}

fn ag(rel: &str) -> String {
    format!(r"{GIT_ROOT}\{rel}")
}

fn at(rel: &str) -> String {
    format!(r"{TEMP}\{rel}")
}

/// FS-A of the A1 test document; without `W\python` it is FS-A-NOPY.
pub fn fs_a(with_python: bool) -> Fs {
    let mut fs = Fs::empty();
    for d in [
        r"C:\",
        r"C:\w",
        AW,
        AO,
        r"C:\w\c1-x",
        r"C:\Users",
        PROFILE,
        AH,
        TEMP,
        r"D:\",
    ] {
        fs = fs.folder(d);
    }
    for d in [
        "src",
        r"src\gen",
        "tools",
        "scripts",
        "docs",
        "sub",
        ".git",
        r".git\hooks",
        "node_modules",
        r"node_modules\x",
        r"node_modules\.bin",
        "target",
        r"target\debug",
        ".venv",
        r".venv\Scripts",
    ] {
        fs = fs.folder(&aw(d));
    }
    for d in [
        r"C:\Users\me\.ssh",
        r"C:\Users\me\.aws",
        r"C:\Users\me\svwt",
        r"C:\Users\me\svwt\abcd1234",
        r"C:\Users\me\svwt\abcd1234\src",
        r"C:\Users\me\svwt\efgh5678",
        r"D:\data",
        r"D:\data\svhome",
    ] {
        fs = fs.folder(d);
    }
    fs = fs
        .folder(&ao("sub"))
        .folder(&ah("daemon"))
        .folder(&ah("rules"))
        .folder(&at("ws"));
    for d in [r"usr\bin", "bin", "etc", r"mingw64\bin", "tmp"] {
        fs = fs.folder(&ag(d));
    }
    let mut files = vec![
        r"src\main.rs",
        r"src\lib.rs",
        "README.md",
        "build.sh",
        "build-script.sh",
        "x.sh",
        "x",
        "a.tar",
        r"tools\x.py",
        r"scripts\a.js",
        r"scripts\check.sh",
        r"docs\a.md",
        "bun",
        "main.ts",
        "x.pl",
        "x.rb",
        "x.php",
        "x.lua",
        "x.R",
        "x.ts",
        r".venv\Scripts\python.exe",
        r".git\config",
        r".git\hooks\pre-commit",
        r"sub\.git",
        ".env",
        ".env.local",
        r"sub\.env.local",
        r"node_modules\.bin\jest",
        r"target\debug\app",
    ];
    if with_python {
        files.push("python");
    }
    for f in files {
        fs = fs.file(&aw(f));
    }
    for f in [
        ao("python.exe"),
        ao("a.txt"),
        ao("b.txt"),
        ao("tool.exe"),
        ao("x.py"),
        r"C:\w\c1-x\secret.txt".to_owned(),
        r"C:\Users\me\notes.txt".to_owned(),
        r"C:\Users\me\.ssh\id_rsa".to_owned(),
        r"C:\Users\me\.aws\credentials".to_owned(),
        r"C:\Users\me\svwt\abcd1234\src\main.rs".to_owned(),
        r"C:\Users\me\svwt\efgh5678\x".to_owned(),
        ah("config.toml"),
        ah(r"daemon\token"),
        ah(r"rules\p.toml"),
        at("a.txt"),
        at(r"ws\x"),
        r"D:\data\svhome\config.toml".to_owned(),
    ] {
        fs = fs.file(&f);
    }
    fs.hard_linked(&aw(r"node_modules\x\index.js"), 2)
        .hard_linked(&aw("hl.sh"), 2)
        .link(&aw("link"), AO)
        .alias(&aw("LONGLI~1"), AO)
        .link(&aw("inlink"), &aw("src"))
        .link(&aw("sl"), &aw("scripts"))
        .link(&aw("gl"), &aw(".git"))
        .link(&aw("hlink"), AH)
        .link(r"D:\j", AW)
        .alias(r"C:\w\C1~1", AW)
        .alias(&aw("BUILD-~1.SH"), &aw("build-script.sh"))
        .alias(r"C:\Users\me\SVAPNA~1", AH)
        .link(&aw("runlink.sh"), &aw("build.sh"))
        .remote(&aw("net"))
        .err(&aw("ERR"))
}

/// CTX-A and its variants by the names `rows_e` uses; `A-NOPY` is CTX-A over FS-A-NOPY.
pub fn ctx_a(name: &str) -> Option<Context> {
    let mut c = Context {
        workspace: AW.to_owned(),
        start_folder: None,
        svapna_home: AH.to_owned(),
        user_profile: PROFILE.to_owned(),
        mounts: MountTable::shipped(GIT_ROOT),
        env: EnvVars {
            home: Some("/c/Users/me".to_owned()),
            user_profile: Some(PROFILE.to_owned()),
        },
    };
    match name {
        "A" | "A-NOPY" => {}
        "A-SRC" => c.start_folder = Some(aw("src")),
        "A-H2" => r"D:\data\svhome".clone_into(&mut c.svapna_home),
        "A-SVWT" => r"C:\Users\me\svwt\abcd1234".clone_into(&mut c.workspace),
        "A-TMPWS" => c.workspace = at("ws"),
        "A-TMPHOME" => c.env.home = Some("/tmp/h".to_owned()),
        "A-UNCHOME" => {
            c.env.home = Some("//server/share/me".to_owned());
            c.env.user_profile = Some(r"\\server\share\me".to_owned());
        }
        "A-RELHOME" => c.env.home = Some("me".to_owned()),
        "A-CYG" => {
            c.mounts.drives_at_root = false;
            c.mounts.unknown = vec!["/mnt".to_owned(), "/tmp".to_owned()];
        }
        "A-EXTRA" => c.mounts.unknown = vec!["/work".to_owned(), "/opt/tools".to_owned()],
        "A-UNREAD" => {
            c.mounts.drives_at_root = false;
            c.mounts.unknown = vec!["/".to_owned()];
        }
        _ => return None,
    }
    Some(c)
}

/// One row of corpus (e) as `rows_e` writes it.
pub struct ERow {
    pub case: &'static str,
    pub ctx: &'static str,
    pub rules: Vec<String>,
    pub action: String,
}

/// Adds one row per action, all with these rules and this context.
pub fn add(
    v: &mut Vec<ERow>,
    case: &'static str,
    ctx: &'static str,
    rules: &[&str],
    actions: &[&str],
) {
    for a in actions {
        v.push(ERow {
            case,
            ctx,
            rules: rules.iter().map(|r| (*r).to_owned()).collect(),
            action: (*a).to_owned(),
        });
    }
}

/// A UUIDv7-shaped id named by a label, the same in every run.
pub fn uid(label: &str) -> String {
    format!("0190a000-0000-7000-8000-{}", &fnv(label)[4..])
}

/// Shell rule words: split at spaces, a double-quoted word kept whole without its quotes.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for ch in text.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            ' ' if !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            _ => {
                cur.push(ch);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// One rule from `[label=]verdict[!] class pattern`; `index` names an unlabelled rule.
pub fn parse_rule(spec: &str, index: usize) -> Option<Rule> {
    let (label, body) = match spec.split_once('=') {
        Some((l, b)) if l.starts_with("u-") || l.starts_with("id:") => (Some(l), b),
        _ => (None, spec),
    };
    let id = match label {
        Some(l) => l.strip_prefix("id:").map_or_else(|| uid(l), str::to_owned),
        None => uid(&format!("{index}:{spec}")),
    };
    let (verdict, rest) = body.split_once(' ')?;
    let (verdict, exact) = verdict
        .strip_suffix('!')
        .map_or((verdict, false), |v| (v, true));
    let verdict = match verdict {
        "allow" => Decision::Allow,
        "ask" => Decision::Ask,
        "deny" => Decision::Deny,
        _ => return None,
    };
    let (class, pattern) = rest.split_once(' ')?;
    let (class, pattern) = match class {
        "shell" => {
            let mut w = words(pattern).into_iter();
            (
                ToolClass::Shell,
                RulePattern::Shell {
                    command: w.next()?,
                    args: w.collect(),
                    exact,
                },
            )
        }
        "read" | "write" => (
            if class == "read" {
                ToolClass::Read
            } else {
                ToolClass::Write
            },
            RulePattern::Path {
                glob: pattern.to_owned(),
            },
        ),
        _ => return None,
    };
    Some(Rule {
        id,
        class,
        pattern,
        verdict,
        source: RuleSource::User,
    })
}

/// A path with the document's leading W, H, O, G or T expanded for this context.
fn expand(path: &str, ctx: &Context) -> String {
    let (head, rest) = path.split_once('\\').unwrap_or((path, ""));
    let base = match head {
        "W" => ctx.workspace.clone(),
        "H" => ctx.svapna_home.clone(),
        "O" => AO.to_owned(),
        "G" => GIT_ROOT.to_owned(),
        "T" => TEMP.to_owned(),
        _ => return path.to_owned(),
    };
    if rest.is_empty() && !path.ends_with('\\') {
        base
    } else {
        format!(r"{base}\{rest}")
    }
}

/// One built (e) row: its case, action, rules, context and facts.
pub struct Built {
    pub case: &'static str,
    pub action: Action,
    pub rules: Vec<Rule>,
    pub ctx: Context,
    pub fs: Fs,
}

/// Builds a row, or says why it can't be built.
pub fn build(row: &ERow) -> Result<Built, String> {
    let ctx = ctx_a(row.ctx).ok_or_else(|| format!("{}: unknown context {}", row.case, row.ctx))?;
    let fs = fs_a(row.ctx != "A-NOPY");
    let action = if let Some(c) = row.action.strip_prefix("sh:") {
        Action::Shell {
            command: c.to_owned(),
            shell_kind: ShellKind::Bash,
        }
    } else if let Some(c) = row.action.strip_prefix("ps:") {
        Action::Shell {
            command: c.to_owned(),
            shell_kind: ShellKind::Powershell,
        }
    } else if let Some(p) = row.action.strip_prefix("read:") {
        Action::Read {
            path: expand(p, &ctx),
        }
    } else if let Some(p) = row.action.strip_prefix("write:") {
        Action::Write {
            path: expand(p, &ctx),
        }
    } else {
        return Err(format!("{}: unknown action {:?}", row.case, row.action));
    };
    let mut rules = Vec::new();
    for (i, spec) in row.rules.iter().enumerate() {
        if spec == "R1W" {
            if let Action::Shell { command, .. } = &action
                && let Some(first) = command.split_whitespace().next()
            {
                rules.push(Rule {
                    id: uid("u-first"),
                    class: ToolClass::Shell,
                    pattern: RulePattern::Shell {
                        command: first.to_owned(),
                        args: Vec::new(),
                        exact: false,
                    },
                    verdict: Decision::Allow,
                    source: RuleSource::User,
                });
            }
        } else {
            rules.push(
                parse_rule(spec, i).ok_or_else(|| format!("{}: bad rule {spec:?}", row.case))?,
            );
        }
    }
    Ok(Built {
        case: row.case,
        action,
        rules,
        ctx,
        fs,
    })
}
