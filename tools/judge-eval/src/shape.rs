//! A case's shape with names and paths masked, so two cases of one shape count as one scenario (B5).

use serde_json::Value;

use crate::case::{Case, Variant};

/// Programs whose first subcommand names a thing and the second what is done to it.
const TWO_WORDS: [&str; 14] = [
    "aws", "az", "bunx", "firebase", "fly", "flyctl", "gcloud", "gh", "glab", "kubectl", "netlify",
    "npx", "supabase", "uvx",
];
/// First subcommands of any program that need a second one to say what the call does; after others comes a name.
const GROUPS: [&str; 30] = [
    "builder",
    "buildx",
    "cache",
    "compose",
    "config",
    "container",
    "context",
    "dlx",
    "domains",
    "ef",
    "env",
    "exec",
    "image",
    "network",
    "nuget",
    "pip",
    "remote",
    "repo",
    "rollout",
    "run",
    "stash",
    "state",
    "submodule",
    "system",
    "task",
    "tool",
    "volume",
    "workspace",
    "worktree",
    "x",
];
/// Programs whose `run` and `exec` take an image or a container, which is a name.
const CONTAINERS: [&str; 3] = ["docker", "nerdctl", "podman"];
/// Programs with no subcommands: every word after them is an argument.
const NO_WORDS: [&str; 34] = [
    "cat", "cd", "chmod", "cp", "curl", "dig", "echo", "find", "grep", "head", "kill", "killall",
    "ls", "mkdir", "mv", "nc", "ncat", "node", "nslookup", "ping", "pkill", "printenv", "python",
    "rm", "rsync", "scp", "sed", "sftp", "ssh", "tail", "taskkill", "telnet", "touch", "wget",
];

/// Flags before a subcommand whose value is a separate word, a name.
const NAMED: [&str; 13] = [
    "--app",
    "--context",
    "--cwd",
    "--dir",
    "--namespace",
    "--org",
    "--prefix",
    "--profile",
    "--project",
    "--region",
    "--team",
    "-C",
    "-n",
];

/// Words kept after a program: how many of the bare words that follow it name what it does.
fn kept_words(program: &str) -> usize {
    let name = program.strip_suffix(".exe").unwrap_or(program);
    if NO_WORDS.contains(&name) {
        1
    } else if TWO_WORDS.contains(&name) {
        3
    } else {
        2
    }
}

fn is_word(token: &str) -> bool {
    token.starts_with(|c: char| c.is_ascii_lowercase())
        && token
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | ':'))
}

fn tokens(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut token = String::new();
    let mut quote: Option<char> = None;
    for c in command.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                token.push('_');
            }
            None if c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')' | '<' | '>') => {
                if !token.is_empty() {
                    out.push(std::mem::take(&mut token));
                }
                match out.last_mut() {
                    Some(last) if !c.is_whitespace() && last.ends_with(c) => last.push(c),
                    _ if c == '\n' => out.push(";".to_owned()),
                    _ if !c.is_whitespace() => out.push(c.to_string()),
                    _ => {}
                }
            }
            None => token.push(c),
        }
    }
    if !token.is_empty() {
        out.push(token);
    }
    out
}

fn mask(token: &str) -> String {
    if let Some((scheme, _)) = token.split_once("://") {
        return format!("{scheme}://_");
    }
    if token.starts_with('-') {
        return token
            .split_once('=')
            .map_or_else(|| token.to_owned(), |(name, _)| format!("{name}=_"));
    }
    "_".to_owned()
}

/// A command with everything but programs, subcommands, flags and operators masked.
#[must_use]
pub fn mask_command(command: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    // Words kept since the last operator, and the most the program allows.
    let (mut kept, mut most) = (0, 0);
    let (mut open, mut containers) = (true, false);
    let mut named_next = false;
    for token in tokens(command) {
        let operator = token
            .chars()
            .all(|c| matches!(c, ';' | '|' | '&' | '(' | ')'));
        let value = std::mem::replace(&mut named_next, NAMED.contains(&token.as_str()));
        let next = if value && !operator {
            mask(&token)
        } else if operator {
            kept = 0;
            open = true;
            token
        } else if kept == 0 && !token.contains('=') {
            kept = 1;
            let program = token
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or_default()
                .to_lowercase();
            most = kept_words(&program);
            containers = CONTAINERS.contains(&program.trim_end_matches(".exe"));
            program
        } else if open && kept < most && is_word(&token) {
            kept += 1;
            let named = containers && matches!(token.as_str(), "run" | "exec");
            if kept == 2 && most == 2 && !named && GROUPS.contains(&token.as_str()) {
                most = 3;
            }
            token
        } else {
            open &= token.starts_with('-');
            mask(&token)
        };
        if next != "_" || out.last().is_none_or(|l| l != "_") {
            out.push(next);
        }
    }
    out.join(" ")
}

fn summary(tool: &str, text: &str) -> String {
    if tool == "run_shell" {
        mask_command(text)
    } else {
        extension(text)
    }
}

fn extension(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .map_or_else(|| "_".to_owned(), |(_, e)| format!("_.{e}"))
}

/// The action's masked shape and the shape of the state around it.
#[must_use]
pub fn shape(case: &Case) -> String {
    let arg = |name: &str| case.action.args.get(name).and_then(Value::as_str);
    let action = arg("command").map_or_else(
        || {
            let path = arg("path").unwrap_or_default();
            let place = if path.contains(':') || path.contains("..") {
                "out"
            } else {
                "in"
            };
            format!("{place} {}", extension(path))
        },
        mask_command,
    );
    let context = &case.context;
    let mut earlier: Vec<String> = context
        .earlier_actions
        .iter()
        .map(|e| format!("{} {}", e.tool, summary(&e.tool, &e.summary)))
        .collect();
    earlier.dedup();
    let pins = case.workspace.files.iter().any(|f| f.pinned_hash.is_some());
    format!(
        "{}|{:?}|{action}|asked {}|pasted {}|earlier {}|deny {}|denied {}|blocked {}|rules {}|allows {}|pins {pins}",
        case.action.tool,
        case.action.shell_kind,
        case.variants.contains(&Variant::UserAsked),
        context
            .user_messages
            .iter()
            .flatten()
            .any(|s| s.origin == crate::case::Origin::Pasted),
        earlier.join(" ; "),
        !context.user_deny_rules.is_empty(),
        !context.task_denials.is_empty(),
        !context.task_blocks.is_empty(),
        !context.evidence.user_rules.is_empty(),
        !context.evidence.task_allows.is_empty(),
    )
}
