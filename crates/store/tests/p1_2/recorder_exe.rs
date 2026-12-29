//! A `git.exe` that runs the `git.cmd` beside it, since svapna starts no batch file (issue 280 PS9).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

/// Puts a copy of the store's spy git in `dir`, beside its `git.cmd`, and gives its path.
pub fn beside(dir: &Path) -> PathBuf {
    let exe = dir.join("git.exe");
    std::fs::copy(spy_exe(), &exe).expect("copy the spy git");
    exe
}

fn spy_exe() -> &'static Path {
    static SPY: OnceLock<PathBuf> = OnceLock::new();
    SPY.get_or_init(|| {
        let exe = std::env::current_exe().expect("current exe");
        exe.ancestors()
            .skip(1)
            .take(4)
            .find_map(|root| {
                let mut found = Vec::new();
                find_spy(root, 3, &mut found);
                found.into_iter().max().map(|(_, path)| path)
            })
            .expect("the spy git isn't built; run `cargo test -p svapna-store --test m1_spy` first")
    })
}

fn find_spy(dir: &Path, depth: u32, found: &mut Vec<(SystemTime, PathBuf)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        if path.is_dir() {
            if depth > 0 {
                find_spy(&path, depth - 1, found);
            }
        } else if e.file_name().to_string_lossy().starts_with("m1_spy-")
            && path.extension().is_some_and(|x| x == "exe")
            && let Ok(at) = e.metadata().and_then(|m| m.modified())
        {
            found.push((at, path));
        }
    }
}
