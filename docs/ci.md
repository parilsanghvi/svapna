# CI: scripts/ci.ps1

`scripts/ci.ps1` is svapna's single CI entry point (P1.0 M9, M9a, M9b, C14, C17, C24). GitHub Actions runs this script and nothing else; run it locally to reproduce CI. It runs under Windows PowerShell 5.1, checks every native tool's exit code, and stops at the first failure.

## Steps, in order

1. Tool check (C12).
2. Lint policy: unsafe and group escapes, lint config (M2, C1, C18), and the Windows API dependency rule (P1.1 K28); then the policy purity check: `svapna-policy`'s normal dependencies are all on the no-I/O allow list in `ci.ps1` (P2.1 N1); then the fixture check: no key, project path or project number in any fixture (P1.3 F3).
3. `pnpm install --frozen-lockfile`, then the test agent's static checks, then the installer release config's allow list (launcher L2): `app/src-tauri/tauri.release.conf.json` holds only the allowed keys and values, and no `tauri.windows.conf.json` exists.
4. Prettier and ESLint on all frontend files (C15).
5. `tsc --noEmit`, Vitest.
6. `vite build`, before any cargo step (M9b).
7. `cargo fmt --check`, clippy (pedantic, warnings denied, all targets), clippy again on svapna-provider with its devtools feature (the dev-only tools, P1.3 K5, F2), `cargo test`.
8. Generated-types freshness against git (M10, C13).
9. `tauri build --no-bundle` (C6), release or debug. A full run then writes `build_ok=true` to `GITHUB_OUTPUT`, which the daily run needs before it saves its caches (C24.4b).
10. Dependency checks, after the builds (C24.4b): `pnpm audit`, failing on high and critical (C22); `pnpm licenses` of production dependencies against deny.toml's allow list (C22); `cargo deny`, with the devtools feature on so the dev-only tools' dependencies are checked too (also in advisories mode).
11. Clean tree: `git status --porcelain` must be empty (M9a).

## Modes (C24)

- `-Mode full` (the default): every step above, `cargo test` on the whole workspace. A run with no parameters is a full run with the release app build, so a local run still checks everything.
- `-Mode changed -Base <commit>`: only the steps the files changed between `<commit>` and the working tree need (C24.2, C24.3). An unclassified file, or a diff that cannot be computed, runs everything (fail closed). The tool check, the npm dependency install, the static checks and the clean-tree check always run.
- `-Mode hook -Base <commit>`: what the pre-push hook runs, with the hook passing the merge base of the pushed commit and `origin/main`. The same selection as changed mode, without the npm install, `pnpm audit`, `cargo deny`, the app build or the clean-tree check, since the hook checks the working tree as it is (C2). No `-Base` runs every other check.
- `-Mode advisories`: only `pnpm audit` and cargo deny's advisory check, then the clean tree. The daily run uses it when its full run is skipped because main's HEAD already passed one, so new advisories still surface on an idle main.
- `-AppBuild release` (the default): the release app build always runs.
- `-AppBuild debug`: a debug app build, only when `svapna-app` is changed or depends on a changed crate through normal or build dependencies (C24.2a).

In changed and hook mode the devtools clippy pass runs only when `svapna-provider` is changed or depends on a changed crate (C24.2a). Both come from `cargo metadata`; when it fails, both run.

A changed `.rs` file whose only difference, after rustfmt, is in plain `//` or `/* */` comments runs the formatter, lint policy and static checks, and no clippy, build or test (C24.3a). Doc comments count as code.

In hook mode each selected crate's tests run as their own `cargo test -p <crate> --locked`, dependencies first, and every crate runs even after one fails (C24.6a). A crate that passed is recorded under `<target>/svapna-hook-passes/` with a hash of its inputs (C24.6b: its files and its workspace dependencies' files in the working tree, the workspace-wide files, the toolchain, cargo settings and `SVAPNA_*` variables). Next time a crate whose inputs hash the same is skipped, and the output says so. Set `SVAPNA_HOOK_FULL=1` to ignore the record. CI never reads it.

`ci.ps1` never changes `TEMP`. The shared git-lab roots in the agent's and daemon's integration tests put their folders under `svapna-lab` in cargo's `target/tmp`, where antivirus exclusions on the target folder cover them, unless the target folder sits inside a git checkout; then they use the system temp, so a lab never lands inside a repo (C24.11). Git Bash pins `/tmp` to the temp folder of the first Git Bash process still running, which is why `TEMP` itself stays put.

The slowest git-lab suites, the agent's `p2_2` and `p2_8` and the daemon's `p2_5`, are the daily tier (C24.12): changed and hook mode leave them out and run every other test of the crate, and the summary names what was left out. They still run when a change other than formatting or comments touches `crates/agent/src/workspace/`, their own test folders or the shared lab fixture `crates/agent/tests/p1_4/fixture.rs`, and with `SVAPNA_TESTS_FULL=1` set. The daemon's `p2_5` runs whenever a file under `crates/daemon/` changes. Full mode, and so the daily run, runs them always. A hook pass that left them out never counts for a run that needs them. When the daily run fails, its issue comment lists the pull requests merged since the last successful daily run (C24.9).

A pull request runs CI again when its base branch changes, for example after the pull request below it in a stack merges and GitHub retargets it to main (C24.1a). Title and body edits run nothing.

To start a full run by hand, open Actions, then CI, then "Run workflow" on `main` (C24.1b). It is the daily run without its gate, so it always runs in full and saves the caches once the builds and tests pass. A failure on main is reported on the daily failure issue; a manual run on another branch writes no issue.

When `GITHUB_STEP_SUMMARY` is set, a job summary (C24.5) lists what ran, what was skipped and why, and flags changes under `.github/`. There are no skip switches (N2): the parameters choose a mode, never a single check.

## Running it locally

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1
```

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1 -Mode changed -Base origin/main -AppBuild debug
```
