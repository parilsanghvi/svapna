# CI: scripts/ci.ps1

`scripts/ci.ps1` is svapna's single CI entry point (P1.0 M9, M9a, M9b, C14, C17, C24). GitHub Actions runs this script and nothing else; run it locally to reproduce CI. It runs under Windows PowerShell 5.1, checks every native tool's exit code, and stops at the first failure.

## Steps, in order

1. Tool check (C12).
2. Lint policy: unsafe and group escapes, lint config (M2, C1, C18), and the Windows API dependency rule (P1.1 K28); then the policy purity check: `svapna-policy`'s normal dependencies are all on the no-I/O allow list in `ci.ps1` (P2.1 N1); then the test-map rules: every test target a test finds by a `starts_with("<name>-")` literal is on the helper list, the helper and scanner lists name real test targets, no `ts-rs` export appears outside `crates/protocol/src/`, and every file the daily-test list names exists (C24.18, C24.21, C24.22); then the fixture check: no key, project path or project number in any fixture (P1.3 F3).
3. `pnpm install --frozen-lockfile` in `app/` and `scripts/`, then the test agent's static checks, then the installer release config's allow list (launcher L2): `app/src-tauri/tauri.release.conf.json` holds only the allowed keys and values, and no `tauri.windows.conf.json` exists.
4. Prettier and ESLint on all frontend files (C15).
5. `tsc --noEmit`, Vitest.
6. `vite build`, before any cargo step (M9b).
7. `cargo fmt --check`, clippy (pedantic, warnings denied, all targets), clippy again on svapna-provider with its devtools feature (the dev-only tools, P1.3 K5, F2), the tests: `cargo test --workspace --locked --no-fail-fast` with `SVAPNA_TESTS_FULL=1` in full mode, one build and then the selected test binaries in changed mode (C24.20, C24.22, C24.23).
8. Generated-types freshness against git (M10, C13): `gen-types.ps1` runs `cargo test -p svapna-protocol --lib --locked export_bindings` into a temporary folder (C24.21).
9. `tauri build --no-bundle` (C6), release or debug. A full run then writes `build_ok=true` to `GITHUB_OUTPUT`, which the daily and manual full runs need before they save their caches (C24.4b).
10. Dependency checks, after the builds (C24.4b): `pnpm audit`, failing on high and critical (C22); `pnpm licenses` of production dependencies against deny.toml's allow list (C22); `cargo deny`, with the devtools feature on so the dev-only tools' dependencies are checked too (also in advisories mode).
11. Browser checks, full mode only (UI-4 BC1): `node scripts/tests/ui-checks.mjs` builds the preview page and opens every state of `app/preview/states.ts` in the runner's own Edge, in light and dark and at every size of BC4, then runs the motion checks. It fails on a page error, a layout fault, a request to anywhere else, a chance movement or 4 minutes passed, and it names the state. The shots are kept with the run for 14 days as `ui-checks`. Then, full mode only too, `node scripts/tests/ui-shots.mjs` runs the older checks of single features and fails on any fault; a page that crashed or never loaded is tried once more, alone, and named in the summary. The checker's own tests (`scripts/tests/ui-checks.test.mjs`) come last. Locally, `--only a,b` runs some states and `--out <folder>` says where the shots go; run `pnpm --dir scripts install` once first.
12. Clean tree: `git status --porcelain` must be empty (M9a).

## Modes (C24)

- `-Mode full` (the default): every step above, `cargo test` on the whole workspace, every daily test and the daily tier included, at full strength (C24.22, C24.23). A run with no parameters is a full run with the release app build, so a local run still checks everything.
- `-Mode changed -Base <commit> -Head <commit>`: only the steps the files changed between the base and the working tree need (C24.2, C24.3). The base is `HEAD^1` when `HEAD` is a merge commit with exactly two parents whose second parent is the `-Head` commit (GitHub's `refs/pull/N/merge`), and `-Base` otherwise; the summary names the base used and why (C24.17). The workflow passes the pull request's base and head commits. An unclassified file, or a diff that cannot be computed, runs everything (fail closed). The tool check, the npm dependency install, the static checks and the clean-tree check always run.
- `-Mode hook -Base <commit>`: what the pre-push hook runs, with the hook passing the merge base of the pushed commit and `origin/main`. The same selection as changed mode, without any `cargo test`, the generated-types check, the npm install, `pnpm audit`, `cargo deny`, the app build or the clean-tree check, since the hook checks the working tree as it is (C2, C24.13). Clippy covers only the changed crates, the crates that depend on them and the crates of the test targets the test-file map selects. No `-Base` runs every other check, with clippy on the whole workspace. Tests run in CI.
- `-Mode launcher -Base <commit>`: the launcher's install tests (LA2 to LA5, launcher L13, LC3). The daily and manual full runs call it after the full run passed, with `<commit>` the commit of the last successful scheduled run named "CI daily full run" or "CI weekly full run" (C24.24). When a launcher file (the installer scripts, `dev-app.ps1`, `tauri.conf.json`, the release config, the installer hooks and language files, `Cargo.lock`, `app/package.json`, `app/pnpm-lock.yaml`) changed since then, or the baseline is empty, can't be read or predates these tests, it builds the installer (`build-installer.ps1`) and runs `scripts/tests/launcher-la2.ps1`, which installs and uninstalls svapna for real and refuses to run anywhere but a GitHub-hosted runner; otherwise it reports the skip. A failure fails the run, and the next daily full run tries again.
- `-Mode advisories`: only `pnpm audit` and cargo deny's advisory check, then the clean tree. The advisory run uses it every day at 02:41 UTC, and the daily full run (every day at 18:11 UTC, 23:41 IST, named "CI daily full run") uses it when its full run is skipped because main's HEAD already passed a successful daily or weekly full run, so new advisories surface within a day even when the full run fails before its dependency checks (C24.15, C24.24).
- `-AppBuild release` (the default): the release app build always runs.
- `-AppBuild debug`: a debug app build, only when `svapna-app` is changed or depends on a changed crate through normal or build dependencies (C24.2a).

In changed and hook mode the devtools clippy pass runs only when `svapna-provider` is changed or depends on a changed crate, or a `svapna-provider` test target is selected (C24.2a, C24.18). Both come from `cargo metadata`; when it fails, both run. A change only to test files changes no crate, so it skips the debug app build (C24.21).

A changed `.rs` file whose only difference, after rustfmt, is in plain `//` or `/* */` comments runs the formatter, lint policy and static checks, and no clippy, build or test (C24.3a). Doc comments count as code.

Changes under `.github/`, `.githooks/` and `scripts/` run the static checks and no Rust build or test (C24.14). A change to `scripts/check-lint-policy.ps1`, `scripts/check-fixtures.ps1` or `scripts/gen-types.ps1` also runs the check that uses it. Whoever changes a CI script runs its harness cases (`scripts/tests/*-harness.ps1`) locally.

`ci.ps1` never changes `TEMP`. The shared git-lab roots in the agent's and daemon's integration tests put their folders under `svapna-lab` in cargo's `target/tmp`, where antivirus exclusions on the target folder cover them, unless the target folder sits inside a git checkout; then they use the system temp, so a lab never lands inside a repo (C24.11). Git Bash pins `/tmp` to the temp folder of the first Git Bash process still running, which is why `TEMP` itself stays put.

The slowest git-lab suites, the agent's `p2_2` and `p2_8` and the daemon's `p2_5`, are the daily tier (`$dailyTier`, C24.12, C24.24): changed mode leaves them out, also when the test-file map selects them, and runs every other selected test, and the summary names each as "daily tier: runs in the daily full run". They still run when a change other than formatting or comments touches `crates/agent/src/workspace/`, their own test folders or the shared lab fixture `crates/agent/tests/p1_4/fixture.rs`, and with `SVAPNA_TESTS_FULL=1` set. The daemon's `p2_5` runs whenever a file under `crates/daemon/` changes. Full mode, and so the daily and manual full runs, runs them always. When a scheduled run fails, its comment on the "Daily CI run failed" issue lists the pull requests merged since the last successful daily or weekly full run, so at most one day of merges (C24.9, C24.15, C24.24).

## Daily tests (C24.22)

`$dailyTests` in `ci.ps1` lists single tests that check only call counts, timing, log lines or 1,000-file scale, by `crate/target`, each with its name inside the target (`perf_dirs::seams::perf112_one_create_per_distinct_parent`, or a bare name in a single-file target) and the file that defines it. They run in full mode, so in the daily and manual full runs. Tests about permissions, Auto, pipe security or losing data are never listed.

- In changed mode, each selected binary of a listed target runs with `--exact` and one `--skip <name>` per listed test, so the match is exact.
- A listed test still runs when the change touches its own file, other than by formatting or comments, so a new or edited daily test is checked before it merges. An edit to a shared helper or macro does not count; the daily full run catches it.
- Nothing is skipped in full mode, with `SVAPNA_TESTS_FULL=1`, or when the changed paths are unknown: a diff that cannot be computed, `cargo metadata` failing, or an unclassified file. A select-everything change such as `.gitattributes` skips them as usual.
- Before each selected listed target runs, `ci.ps1` runs its binary with `--list --format terse` and no other argument, with the switch on or off. The run stops, naming the target, when that call fails, lists no test, or lacks a listed name, so a pull request that renames a listed test stops on itself.
- The log and the summary give, per listed target, how many daily tests it skipped, 0 included. A target whose tests are all listed (`perf_same`) runs with every `--skip`, runs none, and says so.
- The test-map rules fail when a listed file does not exist.

## Test strength (C24.23)

`SVAPNA_TESTS_FULL` is the switch, on only when exactly `1`. With it off a run uses pull request strength: a few timing tests check their outcome and any lower time bound but not their upper time limit, and random-scenario tests run the first part of their fixed seeds (the judge's `t39_property_whole_cap` runs 200 of its 2,000 cases), so a pull request failure repeats in the daily full run. Hang guards of 20 s and more are unchanged. Full mode sets it to `1` for its `cargo test` step only and restores the earlier value, unset included, after it. Changed mode reads it and never sets it: with `1` it skips no daily test and runs the daily tier. The workflow and the pre-push hook never set it.

A pull request runs CI when it is opened, reopened or pushed to. Editing it, retargeting included, runs nothing: a stacked pull request retargeted to main runs again on its next push (C24.16).

To start a full run by hand, open Actions, then CI, then "Run workflow" on `main` (C24.1b). It is the daily full run without its gate, so it always runs in full and saves the caches once the builds and tests pass. A failure on main is reported on the CI failure issue; a manual run on another branch writes no issue.

When `GITHUB_STEP_SUMMARY` is set, a job summary (C24.5) lists what ran, what was skipped and why, and flags changes under `.github/`. There are no skip switches (N2): the parameters choose a mode, never a single check.

## Test-file map (C24.18)

A test file is a `.rs` file under a workspace crate's `tests/` folder. `ci.ps1` walks the module tree of every target `cargo metadata` reports (`mod` by Rust's rules, `#[path]`, and `include!`, `include_str!` and `include_bytes!` with a string literal). A changed test file reached only by integration test targets runs exactly those targets, in any crate, and pulls in no dependents. It counts as a change to its crate (all its targets and its dependents run) when it is reached by no target or by a library, binary or build script, was deleted, lies in a helper's tree, or when any target is unmappable (a file module that resolves to no file, or one declared inside a block).

- **Helpers** (`$helperTargets` in `ci.ps1`): test targets other tests find by name at run time. A change in a helper's tree counts as a change to its crate.
- **Scanners** (`$scannerTargets`): test targets that read other test files, `Cargo.lock` or manifests as text. A changed file under a scanner's paths (a folder prefix, an exact file, or a `*` pattern) runs that scanner target only. Formatting-only and comment-only changes select no scanner; the daily full run covers them.

## Dependency files (C24.19)

`Cargo.lock` and the root `Cargo.toml` run `cargo deny` and the lint and purity checks. `ci.ps1` compares the base and head lock files: a workspace member counts as changed when its own `[[package]]` entry or one in its transitive dependencies was added, removed or changed; a member that is `svapna-protocol` or depends on it also runs the generated-types check and the frontend steps. A difference outside the `[[package]]` entries, an unknown lock version, a dependency reference that names no single entry, or a read failure runs everything. A root `Cargo.toml` that differs only in `[workspace]`'s `members` array selects nothing itself (the added members' files select them); any other difference runs everything. `Cargo.lock` is still a launcher file.

## One build, then the selected binaries (C24.20)

In changed mode one `cargo test --no-run --workspace --locked --message-format=json-render-diagnostics` builds every test target, so dependency features match the cache of the full run and only what changed compiles. `ci.ps1` then runs only the selected test executables from cargo's JSON output, in cargo's order, each from its crate's folder with `CARGO_MANIFEST_DIR` and `CARGO_PKG_NAME` set, and stops at the first failure; the log and the summary give each binary's time. A selected target with no executable stops the run. Full mode runs `cargo test --workspace --locked --no-fail-fast`, so a failed run reports every failing binary; it still fails, stops after the test step and saves no caches (C24.24, C24.4b). Every workspace library sets `doctest = false`.

## Running it locally

Tests run on GitHub. While building, run only the test targets you wrote or changed, for example `cargo test -p svapna-agent --locked --test p2_2`. The full run below takes about half an hour; it is for reproducing a CI failure, not for every change.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1
```

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1 -Mode changed -Base origin/main -AppBuild debug
```

Without `-Head`, changed mode diffs against `-Base`.
