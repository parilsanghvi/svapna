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
9. `tauri build --no-bundle` (C6), release or debug. A full run then writes `build_ok=true` to `GITHUB_OUTPUT`, which the weekly and manual runs need before they save their caches (C24.4b).
10. Dependency checks, after the builds (C24.4b): `pnpm audit`, failing on high and critical (C22); `pnpm licenses` of production dependencies against deny.toml's allow list (C22); `cargo deny`, with the devtools feature on so the dev-only tools' dependencies are checked too (also in advisories mode).
11. Clean tree: `git status --porcelain` must be empty (M9a).

## Modes (C24)

- `-Mode full` (the default): every step above, `cargo test` on the whole workspace. A run with no parameters is a full run with the release app build, so a local run still checks everything.
- `-Mode changed -Base <commit>`: only the steps the files changed between `<commit>` and the working tree need (C24.2, C24.3). An unclassified file, or a diff that cannot be computed, runs everything (fail closed). The tool check, the npm dependency install, the static checks and the clean-tree check always run.
- `-Mode hook -Base <commit>`: what the pre-push hook runs, with the hook passing the merge base of the pushed commit and `origin/main`. The same selection as changed mode, without any `cargo test`, the generated-types check, the npm install, `pnpm audit`, `cargo deny`, the app build or the clean-tree check, since the hook checks the working tree as it is (C2, C24.13). Clippy covers only the changed crates and the crates that depend on them. No `-Base` runs every other check, with clippy on the whole workspace. Tests run in CI.
- `-Mode launcher -Base <commit>`: the launcher's install tests (LA2 to LA5, launcher L13, LC3). The weekly and manual full runs call it after the full run passed, with `<commit>` the last successful weekly full run's commit. When a launcher file (the installer scripts, `dev-app.ps1`, `tauri.conf.json`, the release config, the installer hooks and language files, `Cargo.lock`, `app/package.json`, `app/pnpm-lock.yaml`) changed since then, or the baseline is empty, can't be read or predates these tests, it builds the installer (`build-installer.ps1`) and runs `scripts/tests/launcher-la2.ps1`, which installs and uninstalls svapna for real and refuses to run anywhere but a GitHub-hosted runner; otherwise it reports the skip. A failure fails the run, and the next weekly run tries again.
- `-Mode advisories`: only `pnpm audit` and cargo deny's advisory check, then the clean tree. The daily scheduled run uses it every day at 02:41 UTC (the weekly full run is Monday at 18:11 UTC, 23:41 IST), and the weekly run uses it when its full run is skipped because main's HEAD already passed one, so new advisories surface within a day (C24.15).
- `-AppBuild release` (the default): the release app build always runs.
- `-AppBuild debug`: a debug app build, only when `svapna-app` is changed or depends on a changed crate through normal or build dependencies (C24.2a).

In changed and hook mode the devtools clippy pass runs only when `svapna-provider` is changed or depends on a changed crate (C24.2a). Both come from `cargo metadata`; when it fails, both run.

A changed `.rs` file whose only difference, after rustfmt, is in plain `//` or `/* */` comments runs the formatter, lint policy and static checks, and no clippy, build or test (C24.3a). Doc comments count as code.

Changes under `.github/`, `.githooks/` and `scripts/` run the static checks and no Rust build or test (C24.14). A change to `scripts/check-lint-policy.ps1`, `scripts/check-fixtures.ps1` or `scripts/gen-types.ps1` also runs the check that uses it. Whoever changes a CI script runs its harness cases (`scripts/tests/*-harness.ps1`) locally.

`ci.ps1` never changes `TEMP`. The shared git-lab roots in the agent's and daemon's integration tests put their folders under `svapna-lab` in cargo's `target/tmp`, where antivirus exclusions on the target folder cover them, unless the target folder sits inside a git checkout; then they use the system temp, so a lab never lands inside a repo (C24.11). Git Bash pins `/tmp` to the temp folder of the first Git Bash process still running, which is why `TEMP` itself stays put.

The slowest git-lab suites, the agent's `p2_2` and `p2_8` and the daemon's `p2_5`, are the weekly tier (C24.12): changed mode leaves them out and run every other test of the crate, and the summary names what was left out. They still run when a change other than formatting or comments touches `crates/agent/src/workspace/`, their own test folders or the shared lab fixture `crates/agent/tests/p1_4/fixture.rs`, and with `SVAPNA_TESTS_FULL=1` set. The daemon's `p2_5` runs whenever a file under `crates/daemon/` changes. Full mode, and so the weekly and manual runs, runs them always. When a scheduled run fails, its issue comment lists the pull requests merged since the last successful weekly full run (C24.9, C24.15).

A pull request runs CI when it is opened, reopened or pushed to. Editing it, retargeting included, runs nothing: a stacked pull request retargeted to main runs again on its next push (C24.16).

To start a full run by hand, open Actions, then CI, then "Run workflow" on `main` (C24.1b). It is the weekly run without its gate, so it always runs in full and saves the caches once the builds and tests pass. A failure on main is reported on the CI failure issue; a manual run on another branch writes no issue.

When `GITHUB_STEP_SUMMARY` is set, a job summary (C24.5) lists what ran, what was skipped and why, and flags changes under `.github/`. There are no skip switches (N2): the parameters choose a mode, never a single check.

## Running it locally

Tests run on GitHub. While building, run only the test targets you wrote or changed, for example `cargo test -p svapna-agent --locked --test p2_2`. The full run below takes about half an hour; it is for reproducing a CI failure, not for every change.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1
```

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1 -Mode changed -Base origin/main -AppBuild debug
```
