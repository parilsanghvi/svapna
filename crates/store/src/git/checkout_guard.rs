//! The guard set every daemon git call in a user's checkout carries, defined once (I187 G, H2, H3, H5, H6, H8).

use svapna_winsys::command::JobCommand;

/// H2's environment, set after inherited `GIT_*` is cleared and before any call-specific variable.
pub const ENV: [(&str, &str); 3] = [
    ("GIT_NO_LAZY_FETCH", "1"),
    ("GIT_NO_REPLACE_OBJECTS", "1"),
    ("GIT_ALLOW_PROTOCOL", "none"),
];

/// H3's `-c` overrides, placed after every other `-c` pair, with one protocol line per scheme.
pub const OVERRIDES: [&str; 13] = [
    "core.fsmonitor=false",
    "core.pager=cat",
    "core.hooksPath=NUL",
    "submodule.recurse=false",
    "diff.submodule=short",
    "core.alternateRefsCommand=",
    "protocol.allow=never",
    "protocol.ext.allow=never",
    "protocol.file.allow=never",
    "protocol.ssh.allow=never",
    "protocol.git.allow=never",
    "protocol.http.allow=never",
    "protocol.https.allow=never",
];

/// The most filter drivers a content read blanks; with more it is refused, never cut short (I187 H6).
pub const MAX_FILTER_DRIVERS: usize = 256;

/// H6's blank for each field of every configured filter driver.
pub const FILTER_BLANKS: [(&str, &str); 4] = [
    ("clean", ""),
    ("smudge", ""),
    ("process", ""),
    ("required", "false"),
];

/// Adds H2's environment and `--no-pager`, then H3's overrides unless the call is a `git config` read (H5).
pub fn apply(cmd: &mut JobCommand, config_read: bool) {
    for (name, value) in ENV {
        cmd.env(name, value);
    }
    cmd.arg("--no-pager");
    if !config_read {
        for pair in OVERRIDES {
            cmd.arg("-c").arg(pair);
        }
    }
}

/// H6's `GIT_CONFIG_COUNT` environment blanking each named driver exactly as given; empty with no drivers.
#[must_use]
pub fn filter_blanks<S: AsRef<str>>(drivers: &[S]) -> Vec<(String, String)> {
    let mut env = Vec::new();
    let mut n = 0usize;
    for driver in drivers {
        for (field, value) in FILTER_BLANKS {
            env.push((
                format!("GIT_CONFIG_KEY_{n}"),
                format!("filter.{}.{field}", driver.as_ref()),
            ));
            env.push((format!("GIT_CONFIG_VALUE_{n}"), value.to_owned()));
            n += 1;
        }
    }
    if n > 0 {
        env.push(("GIT_CONFIG_COUNT".to_owned(), n.to_string()));
    }
    env
}
