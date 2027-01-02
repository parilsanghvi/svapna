//! No call without a place (T-USE-16): what the types allow, and who may make one without the check.

use std::fs;
use std::path::{Path, PathBuf};

use svapna_store::{Looked, MeterRow, ModelCall, Pass, Place, Store, StoreError};

/// Doesn't compile when the type has the trait: then both of the two would fit.
macro_rules! never {
    ($type:ty: $($bad:path),+) => {$(
        const _: fn() = || {
            trait Fits<Which> {
                fn fits() {}
            }
            struct Has;
            impl<T: ?Sized> Fits<()> for T {}
            impl<T: ?Sized + $bad> Fits<Has> for T {}
            let _ = <$type as Fits<_>>::fits;
        };
    )+};
}

never!(Place: Clone, Copy, Default, From<Pass>);
never!(Pass: Clone, Copy, Default, From<Place>, From<Looked>);
never!(Looked: Clone, Copy, Default, From<()>);

/// A row takes its place for good, and only a pass says that room was found.
#[test]
fn t16_a_place_serves_one_row() {
    let _: fn(&Store, &ModelCall, Place) -> Result<MeterRow, StoreError> =
        Store::record_placed_call;
    let _: fn(Place) = Place::give_back;
    let _: fn(&Pass) -> Looked = Pass::looked;
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The helper's name, in two parts so that this file doesn't name it.
fn helper() -> String {
    format!("unchecked_place_{}", "for_tests")
}

/// The source without its `#[cfg(test)]` items, each of which ends at a brace in the first column.
fn without_tests(source: &str) -> String {
    let mut kept = String::new();
    let mut is_test = false;
    for line in source.lines() {
        is_test |= line == "#[cfg(test)]";
        if !is_test {
            kept.push_str(line);
            kept.push('\n');
        }
        is_test &= !(line == "}" || line.starts_with("use ") && line.ends_with(';'));
    }
    kept
}

/// Whether a file of this path may not name the helper, and does.
fn breaks(path: &str, source: &str) -> bool {
    let path = path.replace('\\', "/");
    let is_test = path.split('/').any(|part| part == "tests");
    let is_its_own = ["crates/store/src/limits.rs", "crates/store/src/lib.rs"];
    let text = without_tests(source);
    let Some(at) = text.find(&helper()) else {
        return false;
    };
    if is_test {
        return false;
    }
    let guard = "#[cfg(feature = \"test-support\")]";
    !is_its_own.contains(&path.as_str())
        || !text[..at]
            .lines()
            .rev()
            .skip(1)
            .take(2)
            .any(|line| line == guard)
        || text.matches(&helper()).count() != 1
}

fn rust_files(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "target" && name != "node_modules" {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The places made without the check are for tests alone.
#[test]
fn t16_only_tests_make_a_place_without_the_check() {
    let repo = repo();
    let mut files = Vec::new();
    for folder in ["crates", "tools", "app/src-tauri"] {
        rust_files(&repo.join(folder), &mut files);
    }
    assert!(files.len() > 300, "{}", files.len());
    for path in files {
        let name = path.strip_prefix(&repo).expect("inside").to_owned();
        let name = name.to_string_lossy();
        assert!(!breaks(&name, &read(&path)), "{name}");
    }
}

/// The check finds a planted use, in each place where one could stand.
#[test]
fn t16_a_planted_use_is_found() {
    let call = format!("fn f() {{\n    let _ = svapna_store::{}();\n}}\n", helper());
    let in_tests = format!(
        "#[cfg(test)]\nmod t {{\n    use svapna_store::{};\n}}\n",
        helper()
    );
    for path in [
        "crates/agent/src/auto.rs",
        "crates\\dream\\src\\caller.rs",
        "crates/store/src/limits.rs",
        "crates/store/src/lib.rs",
        "tools/judge-eval/src/run.rs",
    ] {
        assert!(breaks(path, &call), "{path}");
        assert!(breaks(path, &format!("{in_tests}{call}")), "{path}");
        assert!(!breaks(path, &in_tests), "{path}");
    }
    assert!(!breaks("crates/agent/tests/b6/main.rs", &call));
    let limits = read(&repo().join("crates/store/src/limits.rs"));
    let guard = "#[cfg(feature = \"test-support\")]\n";
    let open = limits.replace(guard, "");
    assert_ne!(open, limits);
    assert!(breaks("crates/store/src/limits.rs", &open));
}

/// No crate asks for the helper's feature but for its tests.
#[test]
fn t16_the_helpers_feature_is_for_tests() {
    let repo = repo();
    let mut manifests = vec![repo.join("app/src-tauri/Cargo.toml")];
    for folder in ["crates", "tools"] {
        for entry in fs::read_dir(repo.join(folder)).expect("a folder").flatten() {
            manifests.push(entry.path().join("Cargo.toml"));
        }
    }
    for path in manifests.into_iter().filter(|path| path.is_file()) {
        let text = read(&path);
        let mut table = "";
        for line in text.lines() {
            if line.starts_with('[') {
                table = line;
            }
            let asks = line.starts_with("svapna-store") && line.contains("test-support");
            assert!(
                !asks || table == "[dev-dependencies]",
                "{}: {line}",
                path.display()
            );
            let hands_on = line.contains("svapna-store/test-support");
            let is_own = line.starts_with("test-support = ");
            assert!(!hands_on || is_own, "{}: {line}", path.display());
        }
    }
}
