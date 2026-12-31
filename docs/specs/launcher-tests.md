# Launcher: test cases (written from the spec, before any code)

Test agent, 1 Dec 2026. Source: `docs/specs/launcher.md` on `feat/launcher` at 47d6b76 (L1 to L13, N1 to N3, LA1 to LA7). Also used: P1.0 C6 and C24 (change classes, daily run, caches), P1.1 K2 (build id), K15 (home resolution, empty `SVAPNA_HOME` counts as unset), K22 (daemon next to the client), C3 (semver and build id), S1 (pipe name per home), P1.3 K1 (Credential Manager entry, service `svapna`), P1.6 A9 and F2 (dev script, daemon outlives the window), C26 (test-seam feature never shipped). Patterns from the committed `scripts/tests/static.ps1` (`Test-Case`, `Read-Text`, `Invoke-Native`), `scripts/tests/p1.6-dev-app.ps1` (stub `pnpm.cmd` first on `PATH`, temp home, clean-up by exact path) and `scripts/tests/window-test.ps1`. No launcher implementation code was read.

## Revision 2 (1 Dec): LC1-LC22 applied, automated against 6a3382e

The spec's clarifications LC1 to LC22 answer TQ1 to TQ22 (LCn answers TQn) and are applied in place below. After that the implementation at 6a3382e was read, and the cases were automated. In summary:

- **LC1:** build-installer checks the two exes in its target folder. The installed payload is judged only by T-L-11, and the 7-Zip listing in T-L-03 is informational.
- **LC2 and LC3:** there is no NSIS cache. The launcher-change baseline is the last successful weekly full run's commit (revision 3), any lockfile or `app/package.json` change counts, and the check fails closed (T-L-19, T-L-20).
- **LC4:** LA3, LA4 and the CI part of LA5 run in the same job and gate as LA2 (`launcher-la2.ps1`). The wiring came later, in revision 3.
- **LC5 and LC6:** `update-app.ps1 -WorktreePath -TargetDir`, which the CI cases point at `%RUNNER_TEMP%`. T-L-27 judges the update by hash equality with the update build's outputs.
- **LC7 to LC11:** checked by T-L-42 (static), T-L-43, T-L-46 (stub runs check that no environment change reaches the caller), T-L-06 (no dumpbin fails the build) and T-L-47 (`<target>\setup`, deleted on a failed check).
- **LC12 and LC13:** a refusal exits 2. The pinned CLI's template (read from `cli.win32-x64-msvc.node`) inserts `NSIS_HOOK_PREINSTALL` and `NSIS_HOOK_PREUNINSTALL` before `CheckIfAppIsRunning`, so T-L-14 and T-L-15 expect exit 2 with nothing killed.
- **LC14 and LC15:** T-L-32 runs both unset and empty values, the empty ones made with `SetEnvironmentVariableW`, and expects `%LOCALAPPDATA%\svapna-dev\webview2`.
- **LC16 and LC17:** T-L-36 classifies every process-starting script as app, daemon or none, and fails on an unclassified one. T-L-37 checks that window-test stops its daemon and removes its temp folders.
- **LC18:** new case **T-L-57**.
- **LC19:** T-L-38 allows `$schema` and fixes the values. T-L-40 and T-L-55 expect `tauri.conf.json` unchanged.
- **LC20:** T-L-24 and T-L-25 compare remote-tracking refs, so a fetch would fail them.
- **LC21:** T-L-11 and T-L-17 check the five HKLM places.
- **LC22:** T-L-01, T-L-06 and T-L-03 check the test-seam string.
- **Template finding (B1, predicted, for T-L-12a):** with `/S`, Tauri's `CreateOrUpdateDesktopShortcut` overwrites any existing `$DESKTOP\svapna.lnk` with one to this install before `NSIS_HOOK_POSTINSTALL` runs, so a user's own `svapna.lnk` pointing elsewhere is replaced and then deleted. T-L-12a will fail in CI as written. A fix would be to set `$NoShortcutMode` to 1 in `NSIS_HOOK_PREINSTALL` for silent or passive installs that are not updates. That is Paril's call.

## Revision 3 (10 Dec): wired into the weekly and manual full runs (#66)

Paril's V1 Freeze plan: the [CI] cases run in the weekly full run and the manual full run (C24.1b, C24.15), never in pull request runs or the daily advisory runs; only after the full `ci.ps1` run passed; only when launcher files changed since the commit of the last successful weekly full run (a scheduled run titled "CI weekly full run"); when that baseline is empty or can't be read or diffed, they run; a failure fails the run. No NSIS cache. T-L-19 and T-L-20 are rewritten for this wiring and automated, T-L-59 is new, and the routing cases of P1.0 now expect the fourth `ci.ps1` step.

### Automation map

| Case | Where | Status |
| --- | --- | --- |
| T-L-19, 20, 30, 33, 35, 36, 38, 39, 40, 41, 42, 48, 49, 52, 53, 54, 56, 59 | `static.ps1` | automated, passing |
| T-L-01, 05 | inside `build-installer.ps1` | proved to fire by T-L-02 and T-L-06, proved right by T-L-03 and T-L-07 |
| T-L-02, 06, 09, 31, 37, 43, 44, 45, 46 (stub), 47, 55, 58 | `launcher-on-demand.ps1` | automated (T-L-58 fails: bug B2) |
| T-L-03, 04, 07, 22, 46 (real) | `launcher-on-demand.ps1 -Real -TargetDir <warm target>` | automated |
| T-L-08, 10 to 18, 21, 24 to 29, 32, 57 | `launcher-la2.ps1` | automated; runs in the weekly and manual full runs when launcher files changed (refuses off a GitHub-hosted runner, T-L-09) |
| T-L-23, 34, 50, 51 | manual | Paril |

## Conventions

### Where each case runs

| Tag | Where | What it is |
| --- | --- | --- |
| **[S]** | `scripts/tests/static.ps1`, run by `ci.ps1` on every PR and in every full run | Reads repo files only. **[S-unit]**: calls a function from `ci.ps1` on fixture input in a temp folder, as T-P1.0-89 does. |
| **[B]** | inside `scripts/build-installer.ps1`, every build (L7, L13) | The script's own LA1 and LA6 checks. Each [B] case is proved to fire by an [OD] case. |
| **[OD]** | on demand, `scripts/tests/launcher-on-demand.ps1`, before the PR and on Paril's PC | Local-safe only (rules below). **[OD-stub]**: `build-installer.ps1` runs in a temp clone with stub `pnpm.cmd` and `cargo.cmd` first on `PATH` (seconds). **[OD-real]**: a real release build in a temp clone (minutes). |
| **[CI]** | the weekly and manual full CI runs, after the full run passed, `ci.ps1 -Mode launcher`, which builds the installer and runs `scripts/tests/launcher-la2.ps1` on a GitHub-hosted runner with no svapna, only when launcher files changed since the last successful weekly full run (L13, LC3) | Installs, updates and uninstalls for real. Never runs anywhere else (T-L-09). A failure fails the run (LC4). |
| **[M]** | manual, Paril | Needs his PC, his real install or a GUI the harness can't read. |
| **[V]** | review | Checked by reading the PR. |

### Safety rules every case follows

- No case installs, uninstalls, updates or launches anything against Paril's real profile on his PC. Every install, uninstall and `update-app.ps1` run is [CI] only, on a disposable runner, behind T-L-09's guard.
- [OD] cases set a temp `SVAPNA_HOME` and a temp `WEBVIEW2_USER_DATA_FOLDER` (both under `%TEMP%`, removed at the end) before launching any exe; they never write `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\svapna`, the Start menu or the desktop, and never run an installer or uninstaller. They only read the HKCU uninstall key (to skip when needed) and the pipe list.
- No local case reads, lists or writes `%USERPROFILE%\.svapna` or `%USERPROFILE%\.svapna-dev`, or touches the Credential Manager. Cases where `dev-app.ps1` would fall back to `.svapna-dev` run only in [CI].
- [OD] builds run in a temp `git clone` of the repo, never in `E:\svapna` itself, so they never write `E:\svapna\target` or the working tree. The only shared writes are pnpm's store and Tauri's NSIS cache in `%LOCALAPPDATA%\tauri\` (the approved N3 download).
- Clean-up stops only processes started by the case, matched by exact path.

### Shared fixtures

- **TC, temp clone.** `git clone --no-hardlinks <repo> %TEMP%\svapna-la-<id>\repo`, checked out at the commit under test; `origin` is the local repo.
- **STUB.** `pnpm.cmd` and `cargo.cmd` in a temp folder first on `PATH`. Each call appends to a record file: its arguments, working folder, and `NSIS_PATH`, `PATH`, `RUSTFLAGS`, `CARGO_INCREMENTAL`, `CARGO_TARGET_DIR`, `SVAPNA_HOME`, `WEBVIEW2_USER_DATA_FOLDER`. `cargo build -p svapna-daemon` writes a fake daemon to `<CARGO_TARGET_DIR>\release\svapna-daemon.exe`; `pnpm tauri build` writes a fake `svapna.exe` and Tauri's `bundle\nsis\svapna_<version>_x64-setup.exe`. A fake exe is a small real PE (copied from a fixture built once at automation) with a chosen string appended, so the build-id scan and dumpbin both work on it. The scenario (which hash, which imports, whether to dirty the tree) is passed in an env var. The exact output paths the stub must produce are taken from the spec's facts and confirmed at automation.
- **SNAP(folder).** Relative path, size, SHA-256 and last-write time of every file under a folder.
- **REGSNAP.** Values of `HKCU\...\Uninstall\svapna`; subkey names under HKLM `...\Uninstall` (64- and 32-bit views), `HKLM\Software\svapna`, `HKLM\Software\WOW6432Node\svapna`, `HKLM\...\App Paths`.
- **PIPE(home).** P1.1 S1's pipe name for a home, computed as `dev-app.ps1` does; "serving" means the pipe exists in `\\.\pipe\`.
- **SEED ([CI] only).** A seeded `%USERPROFILE%\.svapna` (`chats\`, `logs\daemon.log`, `daemon\`, a few files with known content), a Credential Manager entry with service `svapna` and a fake value, and `%LOCALAPPDATA%\io.github.parilsanghvi.svapna\EBWebView\marker`.

## LA1: one installer, exactly two exes, HEAD's build id

**T-L-01 build-installer checks the build id of both exes before reporting success**
- Verifies: LA1, L7 (build-id check), P1.1 K2.
- Runs in: [B], every build; proved to fire by T-L-02, proved right by T-L-03.
- Pre: a build has produced `svapna.exe` and `svapna-daemon.exe` under the script's target folder.
- Steps: the script scans both exes for HEAD's 40-character hash and for `<hash>-dirty`.
- Expected: success only when both contain the hash and neither contains `-dirty`; otherwise a non-zero exit naming the exe and what was wrong, and no success line.
- Auto: yes (part of the script).

**T-L-02 the build-id check fires**
- Verifies: LA1, L7.
- Runs in: [OD-stub].
- Pre: TC clean; STUB.
- Steps: four runs, the stub writing: (a) both exes with HEAD's hash; (b) the daemon with another 40-hex hash; (c) `svapna.exe` with `<HEAD>-dirty`; (d) `svapna.exe` with no hash.
- Expected: (a) exit 0; (b), (c), (d) non-zero, the message names the failing exe, no "success" line and no installer path printed as the result.
- Auto: yes.

**T-L-03 a real build from a clean clone**
- Verifies: LA1, L1, L3, L7.
- Runs in: [OD-real].
- Pre: TC clean at the commit under test; temp `SVAPNA_HOME` and `WEBVIEW2_USER_DATA_FOLDER` set for the run (nothing is launched, belt and braces).
- Steps: run `build-installer.ps1` in TC. Then: `git status --porcelain --untracked-files=all` in TC; scan both exes for TC's HEAD hash; list the output folder; hash Tauri's `svapna_0.1.0_x64-setup.exe` and the copy; if 7-Zip is on the machine, list the installer's payload.
- Expected: exit 0. The output prints the installer's full path, version `0.1.0` and build id equal to TC's 40-character HEAD. The output folder has `svapna-setup-0.1.0.exe`, byte-equal to Tauri's `svapna_0.1.0_x64-setup.exe`. Both exes contain TC's HEAD hash and no `-dirty`. The main exe is named `svapna.exe` (L1 `mainBinaryName`). `TC\target\release` does not exist (the build used its own target folder, default `target\installer`). TC is still clean. With 7-Zip: the payload is exactly `svapna.exe`, `svapna-daemon.exe` and `uninstall.exe` (NSIS's own `$PLUGINSDIR` entries aside); without 7-Zip that part is covered by T-L-11 (see TQ1).
- Auto: yes, on demand (several minutes).

**T-L-04 the staged sidecar is the daemon just built, and stays out of git**
- Verifies: L7 (staging), L1, `.gitignore`.
- Runs in: [OD-real], after T-L-03 in the same TC.
- Steps: hash `<target>\release\svapna-daemon.exe` and `app\src-tauri\binaries\svapna-daemon-x86_64-pc-windows-msvc.exe`; `git check-ignore` the staged file.
- Expected: equal hashes; the staged file is ignored by the `/app/src-tauri/binaries/` rule; `git status` clean.
- Auto: yes.

## LA6: no Visual C++ redistributable or WebView2Loader import

**T-L-05 build-installer checks both exes' imports before reporting success**
- Verifies: LA6, L4, L7.
- Runs in: [B], every build; proved to fire by T-L-06, proved right by T-L-07.
- Steps: the script finds `dumpbin` through `vswhere` and runs `dumpbin /dependents` on both exes, reading the normal and delay-load lists.
- Expected: fails on `vcruntime140*`, `msvcp140*`, `concrt140`, `vccorlib140` or `WebView2Loader.dll` in either list; `api-ms-win-crt-*` and `ucrtbase` pass.
- Auto: yes (part of the script).

**T-L-06 the import check fires and fails closed**
- Verifies: LA6, L7.
- Runs in: [OD-stub].
- Pre: TC clean; STUB; fixture exes built once at automation: one linked to the dynamic CRT (imports `vcruntime140.dll`), one that delay-loads `WebView2Loader.dll`.
- Steps: (a) the stub's daemon is the dynamic-CRT exe; (b) the stub's `svapna.exe` is the delay-load exe; (c) good exes, but `PATH` and the environment arranged so `vswhere` finds no VC tools (a stub `vswhere.exe` returning nothing, if the script resolves it from `PATH`; otherwise decided at automation).
- Expected: (a) and (b) non-zero, naming the exe and the DLL; (c) non-zero, saying vswhere or dumpbin was not found, never success with LA6 skipped (LC11); (d) an app carrying `test_drop_connection` fails (LC22). In each failure no setup file is left (LC10).
- Automation: (c) points `ProgramFiles(x86)` at an empty folder for the run; (d) appends the string to a good fixture.
- Auto: yes.

**T-L-07 independent import check of a real build**
- Verifies: LA6, L4.
- Runs in: [OD-real], after T-L-03.
- Steps: run `dumpbin /dependents` (found by this script's own `vswhere` call) on both exes in the build's target folder.
- Expected: no forbidden DLL in either the normal or the delay-load list; `api-ms-win-crt-*`/`ucrtbase` may appear.
- Auto: yes.

**T-L-08 the installed exes are the built exes**
- Verifies: LA6, LA1, L1.
- Runs in: [CI], after T-L-11.
- Steps: hash the installed `svapna.exe` and `svapna-daemon.exe` against the build's target folder outputs; run the T-L-07 import check on the installed files.
- Expected: equal hashes; no forbidden import.
- Auto: yes.
- Amended (10 Dec 2026, first live run): before bundling, tauri-bundler writes the NSIS marker `__TAURI_BUNDLE_TYPE_VAR_NSS` over the first `__TAURI_BUNDLE_TYPE_VAR_UNK` in `svapna.exe` (the 27-byte placeholder from tauri-utils' `platform.rs`), then puts the unpatched exe back in the target folder. So the installed `svapna.exe` rightly differs from the build output in that token alone (3 bytes, `UNK` to `NSS`, seen on the runner and in a local build and install). Expected now: the daemon's hashes are equal; `svapna.exe` has the build output's length, holds the NSIS marker where the build output's first placeholder is (the installer is NSIS, so an unpatched placeholder fails), and with the placeholder written back its hash equals the build output's, so any other differing byte fails.

## LA2: install and uninstall on a runner with no svapna

**T-L-09 the install job refuses to run outside a GitHub-hosted runner**
- Verifies: the test suite's own safety (the rules above).
- Runs in: [OD] (run locally to prove it refuses) and [CI] (passes the guard).
- Steps: run `launcher-la2.ps1` on Paril's PC with no extra environment.
- Expected: it exits 2 at once with "refused", before building, installing or reading anything (its guard is the script's first top-level statement, checked by T-L-19). Its guard requires `GITHUB_ACTIONS=true`, `RUNNER_ENVIRONMENT=github-hosted`, no `HKCU\...\Uninstall\svapna` key, no `%LOCALAPPDATA%\svapna` and no `.svapna` or `.svapna-dev` at start. Locally it is run with the variables unset, with only `GITHUB_ACTIONS=true`, and with `RUNNER_ENVIRONMENT=self-hosted`.
- Auto: yes.

**T-L-10 the installer and uninstaller ask for no elevation**
- Verifies: LA2 (manifest `asInvoker`), L1, N1.
- Runs in: [CI].
- Steps: extract the manifest from `svapna-setup-0.1.0.exe` and, after T-L-11, from `uninstall.exe` (`mt.exe -inputresource:<exe>;#1`).
- Expected: `requestedExecutionLevel level="asInvoker"` in both.
- Auto: yes.

**T-L-11 a silent install is per-user, with a Start menu entry and no desktop shortcut**
- Verifies: LA2, L1, L3, L11, Facts.
- Runs in: [CI].
- Pre: REGSNAP; no `svapna.lnk` on the user's or public desktop; SEED done.
- Steps: `Start-Process svapna-setup-0.1.0.exe -ArgumentList '/S' -Wait -PassThru`; REGSNAP again; SNAP the install folder.
- Expected: exit 0. `%LOCALAPPDATA%\svapna` holds exactly `svapna.exe`, `svapna-daemon.exe`, `uninstall.exe`. `%APPDATA%\Microsoft\Windows\Start Menu\Programs\svapna.lnk` points at `%LOCALAPPDATA%\svapna\svapna.exe`. `HKCU\...\Uninstall\svapna` exists with `DisplayName` svapna, `DisplayVersion` 0.1.0, `Publisher` equal to the release config's `publisher`, `InstallLocation` equal to the folder (quotes stripped), `UninstallString` pointing at its `uninstall.exe`. No desktop `svapna.lnk` (user or public). Every HKLM part of REGSNAP is unchanged. `HKCU\Software\svapna\svapna` (the template's `Software\<publisher>\<product>` key that remembers the folder) holds the install folder.
- Auto: yes.
- Amended (10 Dec 2026, first live run): the folder's file list is sorted in ordinal order before it is compared. The first run sorted it culture-aware, which ignores the hyphen and puts `svapna.exe` first, and failed with the right three files.

**T-L-12 desktop shortcuts: a foreign one survives, passive mode adds none**
- Verifies: L6 (`NSIS_HOOK_POSTINSTALL` deletes only a link to this install), L1, N1.
- Runs in: [CI].
- Steps: (a) uninstall, create `$DESKTOP\svapna.lnk` pointing at `notepad.exe`, install with `/S`; (b) remove it, uninstall, install with `/P`.
- Expected: (a) the link still exists and still points at `notepad.exe`; (b) no desktop `svapna.lnk` after the passive install.
- Auto: yes.

**T-L-13 updates add no desktop shortcut and keep a custom install folder**
- Verifies: L6, L8 (`/S /UPDATE`), Facts (`/D=` and folder reuse), L11 (publisher keys the folder).
- Runs in: [CI].
- Steps: uninstall; install with `/S /D=<runner temp>\Custom svapna`; run the same installer with `/S /UPDATE` (no `/D=`).
- Expected: the files are in the custom folder and `InstallLocation` names it; after the update they are still there, rewritten (newer last-write times), nothing was created in `%LOCALAPPDATA%\svapna`, and no desktop `svapna.lnk` exists.
- Auto: yes.
- Amended (10 Dec 2026, first live run): NSIS `File` keeps each source file's timestamp, so last-write times can't show a rewrite. Before `/S /UPDATE` the test now overwrites the installed `svapna.exe` and `svapna-daemon.exe` with 16 junk bytes, keeping the hashes they had. Expected now: the update exits 0 and both files have those hashes again.

**T-L-14 install refuses while the installed daemon or app runs, changing nothing**
- Verifies: LA2, L6 (`NSIS_HOOK_PREINSTALL`, full path, message, `/S` exit code).
- Runs in: [CI].
- Pre: svapna installed (T-L-11); SNAP the install folder, REGSNAP, the Start menu link's bytes.
- Steps: (a) start `<install>\svapna-daemon.exe` with a temp `SVAPNA_HOME`; run the installer with `/S`, capturing stdout and stderr. (b) Stop it; start `<install>\svapna.exe` with a temp `SVAPNA_HOME` and `WEBVIEW2_USER_DATA_FOLDER`, wait for its window; run the installer with `/S`. Stop everything by exact path between parts.
- Expected: both runs exit 2 (LC12); the redirected output carries "Open svapna, choose Quit daemon, close it, then run this again."; SNAP, REGSNAP and the link are unchanged; the daemon in (a) and the app in (b) are still running (nothing was killed: the hook runs before Tauri's `CheckIfAppIsRunning`, LC13).
- Auto: yes.

**T-L-15 uninstall refuses while the installed daemon or app runs, changing nothing**
- Verifies: LA2, L6 (`NSIS_HOOK_PREUNINSTALL`).
- Runs in: [CI].
- Steps: as T-L-14, running `<install>\uninstall.exe /S` instead; because the uninstaller relaunches a temp copy, wait up to 60 s and judge by outcome.
- Expected: after 60 s the three files, the folder, the link and the key are all still there and unchanged; the daemon or app is still running.
- Auto: yes.

**T-L-16 a same-named process from another folder doesn't block**
- Verifies: L6 (matched by full path, never by name).
- Runs in: [CI].
- Steps: copy `svapna-daemon.exe` to `<runner temp>\elsewhere\` and start it with a temp `SVAPNA_HOME`; run the installer with `/S /UPDATE`; later, with it still running, the uninstall of T-L-17.
- Expected: the install exits 0 and the uninstall completes; the copy in `elsewhere` is still running afterwards.
- Auto: yes.

**T-L-17 silent uninstall removes exactly the program; data and key stay**
- Verifies: LA2, L5, L6 (`NSIS_HOOK_POSTUNINSTALL` with `/SD IDOK` doesn't block a silent run).
- Runs in: [CI].
- Pre: installed; SEED; SNAP of `.svapna`; the credential's value read back.
- Steps: run `<install>\uninstall.exe /S /DELETEAPPDATA`; poll up to 60 s until the install folder is gone.
- Expected: the install folder (with its three files), the Start menu link and `HKCU\...\Uninstall\svapna` are gone; no desktop link; nothing else in `%LOCALAPPDATA%` or `%APPDATA%` named svapna remains except what SEED made outside them. `.svapna`'s SNAP is identical (same files, hashes and times). The `svapna` credential still exists with the same value. `%LOCALAPPDATA%\io.github.parilsanghvi.svapna` (the app's browser cache) is removed (the template's `RmDir /r "$LOCALAPPDATA\${BUNDLEID}"` under `/DELETEAPPDATA`). HKLM is unchanged (LC21). `HKCU\Software\svapna\svapna` is removed. The other folder's daemon from T-L-16 still runs. The job doesn't hang on a message box.
- Auto: yes.

**T-L-18 the data folder is untouched through the whole job**
- Verifies: L5, LA7 (by outcome).
- Runs in: [CI], as an invariant of the LA2 job.
- Steps: SNAP `.svapna` and read the credential after SEED, then after each step: build, install, each refused run, update (T-L-27), uninstall.
- Expected: identical every time.
- Auto: yes.

**T-L-19 the workflow runs the launcher install tests only in the daily and manual full runs, on machine 1, after its full step passed**
- Verifies: L13, LC2, LC3, LC4, P1.0 C6 addendum, C24.1b, C24.15, C24.24, C24.27.
- Runs in: [S].
- Steps: read `.github/workflows/ci.yml`, `docs/specs/p1.0-bootstrap.md` and `scripts/tests/launcher-la2.ps1`; evaluate the new steps' `if:` in every run state on each of machines 1 to 4 (pull request, daily full run with the gate running or skipping, daily advisory, manual on main and on another branch; full step success, failure or skipped).
- Expected:
  - P1.0 C6 has the addendum for the conditional bundling step, naming the weekly and manual full runs.
  - Exactly two new steps, a baseline step then a launcher step, both after the full `ci.ps1` step, each with `if: matrix.machine == 1 && steps.full.outcome == 'success'` and nothing else, so they run exactly on machine 1 when its full step ran and passed (C24.27): in the daily full run whose gate said run and in every manual run; never on machines 2 to 4, in a pull request run, the daily advisory run, a daily full run whose gate skipped, or after the full step failed.
  - The baseline step has an `id`, queries this workflow's runs filtered to `event=schedule` and `status=success`, keeps only runs whose title is exactly `CI daily full run` or `CI weekly full run` (C24.24), takes the newest one's `head_sha`, writes it to `GITHUB_OUTPUT`, and writes an empty sha when the query fails or finds nothing (fail closed); it never fails the job; its token is the workflow's `GITHUB_TOKEN`.
  - The launcher step is `shell: powershell` (5.1) and reads the baseline step's sha from its environment. Its script, run in a child `powershell` with `powershell` stubbed: with an empty sha it calls `powershell -NoProfile -ExecutionPolicy Bypass -File scripts\ci.ps1 -Mode launcher` with no `-Base` at all (Windows PowerShell drops an empty native argument and cmd keeps an empty `%VAR%` literally; PR 144 review), which T-L-59 shows takes the "no passing scheduled full run" branch; with a sha it adds `-Base <sha>`; it exits with `ci.ps1`'s exit code (0, 3 and 7 tried). It has no `continue-on-error`, so a failure fails the run.
  - No step other than through `ci.ps1 -Mode launcher` names `build-installer.ps1` or `launcher-la2.ps1`; the pull request step and the advisories step never pass `-Mode launcher`.
  - The workflow caches no NSIS download (LC2): no cache path or key names `tauri`'s NSIS folder or `LOCALAPPDATA`.
  - The installer's own release build (`target/installer`, L7) is not saved in the target cache that pull requests restore: the launcher step runs after the target cache is saved, or the prune removes `target/installer` (C24.4c: the saved target holds only what pull requests reuse).
  - `launcher-la2.ps1` has its runner guard as its first top-level statement.
- Auto: yes.
- Amended (26 Dec 2026, C24.31): "manual on main" reads "on prelive"; the baseline query filters on `prelive` or on no branch, never on `main` (T-P1.0-440).

**T-L-20 the launcher-change check**
- Verifies: L13 (which files count), LC3, C24.2 (fail closed).
- Runs in: [S-unit], `ci.ps1`'s `Test-LauncherChange` loaded from its AST.
- Steps: call it with lists of changed paths.
- Expected: true for each alone: `scripts/build-installer.ps1`, `scripts/update-app.ps1`, `scripts/dev-app.ps1` (LA5 tests it; PR 144 review), `scripts/tests/launcher-la2.ps1`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/tauri.release.conf.json`, `app/src-tauri/installer-hooks.nsh`, `app/src-tauri/installer-english.nsh` and another `app/src-tauri/installer-<language>.nsh`, `Cargo.lock`, `app/package.json`, `app/pnpm-lock.yaml`; true for each in Windows form (`scripts\build-installer.ps1`, `scripts\dev-app.ps1`, `app\src-tauri\installer-hooks.nsh`); true when one launcher file is among unrelated ones. False for `docs/x.md` alone, `crates/agent/src/lib.rs` alone, the two together, an empty list, and near misses: `app/src-tauri/Cargo.toml`, `app/src-tauri/tauri.windows.conf.json`, `app/src-tauri/src/installer-hooks.nsh`, `crates/x/Cargo.lock`, `app/node_modules/x/package.json`, `scripts/tests/launcher-on-demand.ps1`, `docs/launcher.md`. True for `$null`, which means no baseline (none found, unreadable or not diffable).
- Auto: yes.

**T-L-59 `ci.ps1 -Mode launcher`**
- Verifies: L13, LC3, LC4, C24.2 (fail closed), docs/ci.md.
- Runs in: [S-unit]: reads `scripts/ci.ps1` and `docs/ci.md`, then runs `ci.ps1`'s launcher-mode block in a child `powershell` inside a scratch git repo, with `Invoke-Step`, `Add-StepLog` and `Write-Summary` stubbed to record what would run.
- Steps: scratch repo with commits R (README only, no `scripts/ci.ps1`), P (a `scripts/ci.ps1` without `Test-LauncherChange`), N (one with it), A (docs), B (docs), C (`crates/agent/src/lib.rs`), D (`Cargo.lock`); run with no `-Base`, an unknown sha, a tree sha, a string that is no revision, R, P, C, A; then add E (docs) and run with D and with HEAD.
- Expected: `-Mode` accepts `launcher`. No `-Base` ("no passing scheduled full run"), unknown, tree and no-revision baselines ("not available"), and R and P ("predates the launcher install tests", LC3 as amended in the PR 144 review) run `build-installer.ps1` then `launcher-la2.ps1`, each with a reason that says it failed closed and why; C and A run both, with a reason naming the changed launcher files; D and HEAD run neither, exit 0 and log a skip. Launcher mode never goes on into the other steps of `ci.ps1` and runs no cargo or pnpm itself. `Invoke-Step` stops `ci.ps1` on a non-zero exit code, so a failed install test fails the run. `docs/ci.md` describes the mode and its fail-closed baseline.
- Auto: yes.

## LA3: the installed app starts its daemon from the install folder; the daemon outlives the window

**T-L-21 installed app, temp home**
- Verifies: LA3, P1.1 C1, C2, K22, L1 (release build), L10.
- Runs in: [CI], after T-L-11.
- Steps: start `<install>\svapna.exe` with a temp `SVAPNA_HOME` (H) and `WEBVIEW2_USER_DATA_FOLDER` (W); wait up to 30 s for a window titled `svapna`; list `svapna-daemon` processes with paths; close the window with `CloseMainWindow`; wait 5 s.
- Expected: the window opens; exactly one new daemon runs, from `<install>\svapna-daemon.exe`, and PIPE(H) is serving with `H\daemon\token` present; the app exits with code 0 within 15 s; 5 s later the daemon is still running and PIPE(H) still serving; `H\logs\app.log` has no "will close with the app" notice (P1.6 F2); W has WebView2 data and `%LOCALAPPDATA%\io.github.parilsanghvi.svapna` was not created. Clean-up stops the daemon by exact path.
- Auto: yes.
- Amended (10 Dec 2026, first live run): every process the step starts sits in the Actions runner's job object, which refuses breakaway, so the app rightly logged that the daemon will close with the app. A user starts svapna from Explorer, outside such a job. The test now starts the app the same way, outside its own job: through WMI's `Win32_Process.Create`, in the install folder, with a normal window and the test's whole environment plus H and W (a startup environment replaces the whole block, so it can't carry only the two). First expected: the app's process id is not in the test's job (its process list); if it is, the case fails before the other checks. The app.log check is unchanged. An exit code that can't be read fails the case (see T-L-25).

**T-L-22 the same from a real build, without installing**
- Verifies: LA3 (local-safe stand-in), K22.
- Runs in: [OD-real], after T-L-03.
- Pre: copy the build's `svapna.exe` and `svapna-daemon.exe` to a temp folder; temp H and W; note whether PIPE(real home) is serving and by which process (pipe list and process list only; the real home's folder isn't read).
- Steps: as T-L-21 with the temp folder in place of the install folder.
- Expected: as T-L-21; also, PIPE(real home) is in the same state as before (same serving process, or still none).
- Auto: yes.

**T-L-23 Paril's check on Thunderer**
- Verifies: LA3.
- Runs in: [M].
- Steps: Paril installs by hand, opens svapna from the Start menu, sends a message, closes the window, checks Task Manager for `svapna-daemon.exe` from the install folder, reopens svapna.
- Expected: the daemon keeps running after the window closes; reopening connects to it with no notice.
- Auto: no.

## LA4: update to latest

All [CI], on the runner from LA2, with the worktree path given to the script (TQ5).

**T-L-24 refuses when svapna isn't installed, changing nothing**
- Verifies: LA4, L8.
- Pre: no `HKCU\...\Uninstall\svapna`; record `git for-each-ref`, `git worktree list`, the remote-tracking refs.
- Steps: run `update-app.ps1`.
- Expected: non-zero exit, a message that svapna isn't installed and the first install is done by hand; refs (remote-tracking ones included), worktrees and the update folder unchanged (nothing fetched, LC20); nothing installed.
- Auto: yes.
- Amended (10 Dec 2026, first live run): an exit code that can't be read fails the case (see T-L-25).

**T-L-25 refuses at the start while the installed app or daemon runs**
- Verifies: LA4, L8 (first running check, full path).
- Pre: installed; SNAP of the install folder; refs and worktrees recorded.
- Steps: (a) start the installed daemon (temp home) and run `update-app.ps1`; (b) the same with the installed app (temp home and WebView2 folder).
- Expected: non-zero; nothing fetched, built or installed; SNAP, refs and worktrees unchanged; the process still running.
- Auto: yes.
- Amended (10 Dec 2026, first live run): Windows PowerShell 5.1's `Start-Process -PassThru` without `-Wait` gives a null `ExitCode` unless the process handle is read right after the start, and null is not 0, so the first run's refusal checks passed without a real exit code. The test now reads the handle at the start, and an exit code that can't be read fails the case.

**T-L-26 refuses when the daemon starts after the first check**
- Verifies: L8 (second running check, right before installing).
- Steps: run `update-app.ps1`; once its build has started (the update target folder appears), start the installed daemon with a temp home.
- Expected: non-zero; the installer was never run (install folder SNAP unchanged, the key unchanged); the daemon still running.
- Auto: yes (timing-tolerant: the daemon starts long before the build ends).
- Amended (10 Dec 2026, first live run): the exit code is read as in T-L-25; one that can't be read fails the case, where the first run passed on a null.

**T-L-27 a successful update**
- Verifies: LA4, L8, L7 run in the worktree.
- Pre: installed (custom folder from T-L-13, so `InstallLocation` is used); record the main checkout's HEAD, branch, index and `git status`; `git for-each-ref refs/heads`; the install folder's SNAP.
- Steps: run `update-app.ps1`.
- Expected: exit 0. The update worktree exists, is detached, and its HEAD equals `origin/main`. No branch ref moved; the main checkout's HEAD, index, status and `target` folder are unchanged. The build used the worktree's own target folder. Both installed exes in the custom folder contain `origin/main`'s 40-character hash and no `-dirty`, and equal the update build's outputs (LC6). The key's `DisplayVersion` is still 0.1.0.
- Auto: yes.
- Amended (10 Dec 2026, first live run): the first run failed on an empty exit code after a successful update; it is now read as in T-L-25, and one that can't be read fails the case. "Equal the update build's outputs" now means as in T-L-08: the daemon by hash, `svapna.exe` identical but for the bundle-type token, which must hold the NSIS marker.
- Amended (26 Dec 2026, C24.31): `origin/main` is the local copy's (T-L-60), so the worktree's HEAD and both exes' hash must also equal the tested commit.

**T-L-28 a second update reuses the worktree and target folder**
- Verifies: L8 (persistent worktree and target).
- Steps: run `update-app.ps1` again.
- Expected: exit 0; `git worktree list` still shows exactly one update worktree, same path; the target folder is the same one (it already held the first build's outputs).
- Auto: yes.
- Amended (10 Dec 2026, first live run): the exit code is read as in T-L-25. The daemon's and app's build scripts (`crates/protocol/build_id.rs`) rerun when the worktree's HEAD or index changes, which update-app's checkout rewrites, so `svapna-daemon` and `svapna-app` recompile on every update; K33 accepts that best effort. The first run's check named `svapna-daemon`, so it failed on that, and it missed third-party crates. Expected now: the output's `Compiling` lines name only `svapna-daemon` and `svapna-app`; any other crate, third-party or svapna, fails the case.

**T-L-29 a dirty update worktree stops the update**
- Verifies: L8 with L7's clean test.
- Steps: add an untracked file to the update worktree; run `update-app.ps1`.
- Expected: non-zero from L7's clean check; nothing installed (SNAP unchanged).
- Auto: yes.
- Amended (10 Dec 2026, first live run): the exit code is read as in T-L-25; one that can't be read fails the case, where the first run passed on a null.

**T-L-30 update-app's shape**
- Verifies: L8.
- Runs in: [S].
- Steps: read `scripts/update-app.ps1`.
- Expected: reads `InstallLocation` from `HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\svapna` (never HKLM) and strips quotes; matches running processes by full path, never by name alone; `git fetch` and a detached checkout of `origin/main` in the update worktree, with no `git branch -f`, `git reset` on a branch, `git checkout <branch>`, `git push` or any git command against the main checkout's working tree; runs `build-installer.ps1` in the worktree; runs the installer with `Start-Process -Wait -PassThru` and `/S /UPDATE` and fails on a non-zero `ExitCode`; checks both installed exes' build ids afterwards.
- Auto: yes. The installer's exit-code handling is also [V].

**T-L-60 the update tests run against a local copy whose main is the tested commit**
- Verifies: C24.31 ("point their checkout's `origin` at a local copy whose `main` is the tested commit"), LA4.
- Runs in: [CI], before T-L-24; its shape in [S].
- Steps: before the first `update-app.ps1`, make a local copy of the checkout with `refs/heads/main` at the checkout's HEAD, and point the checkout's `origin` at it.
- Expected: `git ls-remote origin refs/heads/main` answers the checkout's HEAD, whatever the real `main` is. The copy and the new URL are in place before any refs are recorded, so T-L-24, T-L-25 and T-L-27 still compare only what `update-app.ps1` did. Nothing is pushed to GitHub, and no branch of the checkout moves. `origin` is GitHub's URL again at the end of the job.
- Auto: yes.

## LA5: dev is separate

**T-L-31 dev-app keeps a preset home and WebView2 folder**
- Verifies: LA5, L9 ("only when not already set"), T-P1.6-189 still passes.
- Runs in: [OD], extending `p1.6-dev-app.ps1`'s harness.
- Pre: temp `SVAPNA_HOME` (H) and `WEBVIEW2_USER_DATA_FOLDER` (W) set; the stub `pnpm.cmd` also records those two variables; skipped as T-P1.6-189 is when a workspace daemon runs.
- Steps: run `scripts/dev-app.ps1`; then run `p1.6-dev-app.ps1` unchanged.
- Expected: the stub saw `SVAPNA_HOME`=H and `WEBVIEW2_USER_DATA_FOLDER`=W exactly; the daemon it started serves H (`H\daemon\token`); T-P1.6-189 passes.
- Auto: yes.

**T-L-32 with nothing set, dev uses `.svapna-dev` and its own WebView2 folder**
- Verifies: LA5, L9, P1.1 K15, S1.
- Runs in: [CI] (it writes `%USERPROFILE%\.svapna-dev`), in the LA2 job, with the stub `pnpm.cmd`.
- Pre: SEED's `.svapna` SNAP.
- Steps: (a) `SVAPNA_HOME` and `WEBVIEW2_USER_DATA_FOLDER` unset; run `dev-app.ps1`. (b) both set to empty strings; run again (working reading, TQ14).
- Expected: the stub saw `SVAPNA_HOME` = `<profile>\.svapna-dev` (profile from the Known Folder API) and a `WEBVIEW2_USER_DATA_FOLDER` that is not inside `.svapna`, `.svapna-dev` or the install folder and is not `%LOCALAPPDATA%\io.github.parilsanghvi.svapna`; the daemon serves PIPE(`.svapna-dev`), which differs from PIPE(`.svapna`); PIPE(`.svapna`) was not created; `.svapna`'s SNAP unchanged. (c) With the installed daemon started on the runner's default home, both pipes serve at once and each daemon keeps running when the other stops.
- Auto: yes.

**T-L-33 dev-app's shape**
- Verifies: L9, LA7, replaces T-P1.6-188's "never sets SVAPNA_HOME" rule.
- Runs in: [S].
- Expected: `dev-app.ps1` sets `$env:SVAPNA_HOME` only inside a guard for unset (or empty) and only to `.svapna-dev` under the profile; sets `$env:WEBVIEW2_USER_DATA_FOLDER` only inside a guard; both before the daemon start and before `& pnpm tauri dev`; the pipe computation reads the variable after it is set; T-P1.6-188's remaining rules (one hidden `Start-Process` of `$daemon`, order rebuild, serving check, start, pnpm) still hold.
- Auto: yes.

**T-L-34 installed and dev windows at once**
- Verifies: LA5, L12 (dev starts empty, key set again).
- Runs in: [M], Paril.
- Steps: open the installed svapna; run `scripts/dev-app.ps1`; use both.
- Expected: both windows open and work; dev shows no chats from the installed app and asks for the key; quitting one daemon doesn't affect the other.
- Auto: no.

## LA7 and L10: no script touches the real home; every launcher is isolated

**T-L-35 the three scripts and the hooks never name the real data folder or the key**
- Verifies: LA7, L5.
- Runs in: [S].
- Steps: read `build-installer.ps1`, `update-app.ps1`, `dev-app.ps1`, `installer-hooks.nsh`.
- Expected: no `.svapna` not followed by `-dev` (the regex `(?<![\w.])\.svapna[\w-]*`, so `.svapna-dev` and `io.github.parilsanghvi.svapna` don't match it); no use of the profile path (`$PROFILE`, `$env:USERPROFILE`, `GetFolderPath('UserProfile')`) except `dev-app.ps1`'s join with `.svapna-dev`; no `cmdkey`, `CredRead`, `CredWrite`, `CredDelete`, `Credential`, `keyring`, `vaultcmd`. The hooks name `.svapna` only in `!define` messages, the LC18 `SVAPNA_INSIDE` refusal and the after-uninstall `MessageBox`; their only `Delete` is of `$DESKTOP\${PRODUCTNAME}.lnk`; they write no registry.
- Auto: yes.

**T-L-36 every script that launches the app or a daemon isolates it**
- Verifies: L10, LA7.
- Runs in: [S].
- Steps: find every `.ps1` under `scripts/` that starts `svapna.exe`, `svapna-app.exe`, `svapna-daemon.exe` or `pnpm tauri dev` (by `Start-Process`, `&` or a `ProcessStartInfo`).
- Expected: each sets `$env:SVAPNA_HOME` to a temp or `.svapna-dev` path and `$env:WEBVIEW2_USER_DATA_FOLDER` to a temp or dev folder before the launch; daemon-only scripts set only `SVAPNA_HOME` (LC16); a script that starts processes but isn't classified fails the case; `window-test.ps1` is among them and stops its daemon by full path and removes its temp folders (LC17). A script that launches through the shared library `scripts/tests/e2e-lib.ps1` loads it and sets none of these variables itself; the library sets them to the run's own folders before the launch, and the case holds it to that.
- Auto: yes.

**T-L-37 window-test.ps1 no longer reaches the real home**
- Verifies: L10.
- Runs in: [OD].
- Pre: a built `svapna-app.exe`; note PIPE(real home)'s state (pipe and process lists only).
- Steps: run `scripts/tests/window-test.ps1`.
- Expected: PASS T-P1.0-49; the daemon the app started served a temp home, not the real one; PIPE(real home) in the same state as before; no daemon from the exe's folder left running if window-test stops it (TQ17).
- Auto: yes.

## Rules that need their own cases

**T-L-38 the release config's allow list (L2)**
- Verifies: L2, L1, L4, L11, N1, N3 (zlib).
- Runs in: [S].
- Steps: parse `app/src-tauri/tauri.release.conf.json`.
- Expected: top-level keys only `$schema`, `mainBinaryName` and `bundle` (LC19); `mainBinaryName` = `svapna`; `bundle` keys only `active` (true), `targets` (exactly `["nsis"]`), `externalBin` (exactly `["binaries/svapna-daemon"]`), `publisher`, `windows`; `windows` keys only `nsis` and `webviewInstallMode`; `nsis` keys only `installMode` (`currentUser`), `compression` (`zlib`), `installerHooks` (the hooks file), `installerIcon` and `uninstallerIcon` (`icons/icon.ico`), `headerImage` (`icons/installer-header.bmp`), `sidebarImage` (`icons/installer-side.bmp`) (B1 IN1, IN2), `customLanguageFiles` (exactly `{ "English": "installer-english.nsh" }`); `webviewInstallMode` = `{ "type": "downloadBootstrapper", "silent": true }`; the named hooks and language files exist.
- Auto: yes.

**T-L-39 ci.ps1's allow-list check rejects what L2 forbids**
- Verifies: L2 ("a static check in `ci.ps1`").
- Runs in: [S-unit].
- Steps: run the check on the committed file, then on temp copies with one change each: `app.security.csp`; `bundle.resources`; `bundle.fileAssociations`; `targets: ["nsis","msi"]`; `installMode: "perMachine"` and `"both"`; `compression: "lzma"`; `nsis.template`; `windows.signCommand`; `windows.certificateThumbprint`; `createUpdaterArtifacts`; `plugins`; `identifier`; `build.beforeBuildCommand`; `webviewInstallMode.type: "embedBootstrapper"`; `mainBinaryName: "other"`; `active: "true"` as a string; a second `externalBin`; another hooks file; a second language; an empty publisher; `version`; a missing or invalid file; a `tauri.windows.conf.json`, `.json5` or `Tauri.windows.toml` beside it.
- Expected: the committed file passes; every variant fails, naming the key.
- Auto: yes.

**T-L-40 release-only: no Windows-merged config, one caller, base config unchanged**
- Verifies: L2, L1, L7 (`.gitignore`).
- Runs in: [S].
- Expected: no `tauri.windows.conf.json`, `.json5` or `Tauri.windows.toml` under `app/src-tauri/`; among scripts and the workflow only `build-installer.ps1` names `tauri.release.conf.json`; `tauri.conf.json`'s `bundle` is still `active: false` with only `icon`, and its `productName` and `identifier` are unchanged (LC19; T-P1.0-51 and T-P1.6-96 cover its security); `.gitignore` has `/app/src-tauri/binaries/`.
- Auto: yes.

**T-L-41 one version, 0.1.0 (L3)**
- Verifies: L3.
- Runs in: [S]; the installed side in T-L-11.
- Expected: `[workspace.package] version = "0.1.0"`; every workspace package in `Cargo.lock` is at 0.1.0; neither Tauri config sets `version`; `app/package.json`'s `version`, if any, is 0.1.0 or unused by the bundler (decided at automation).
- Auto: yes.

**T-L-42 the build environment (L4, L7)**
- Verifies: L4, L7, P1.6 C26.
- Runs in: [S].
- Expected: `build-installer.ps1` sets `RUSTFLAGS` containing `-C target-feature=+crt-static` and `CARGO_INCREMENTAL=0` before both cargo builds; never sets `STATIC_VCRUNTIME` to false; passes no `--features`, `test-seam`, `--debug`, `--no-bundle` or `--bundles`; uses `--frozen-lockfile` and `--locked` on every install and build; `app/src-tauri/build.rs` doesn't turn tauri-build's static VC runtime off.
- Auto: yes.

**T-L-43 build-installer's commands, order and environment (L7)**
- Verifies: L7, L4.
- Runs in: [OD-stub].
- Pre: TC clean; STUB; inherited `RUSTFLAGS=-C debuginfo=1`, `CARGO_TARGET_DIR=<temp>\inherited-target`, `CARGO_INCREMENTAL=1`; no `-TargetDir`.
- Steps: run `build-installer.ps1`; read the record.
- Expected: in order: `pnpm install --frozen-lockfile` (in `app`); `cargo build --release --locked -p svapna-daemon`; `pnpm tauri build --config tauri.release.conf.json -- --locked` (in `app`). Each call saw `CARGO_INCREMENTAL=0`, `RUSTFLAGS=-C debuginfo=1 -C target-feature=+crt-static` (LC9) and `CARGO_TARGET_DIR` = `<TC>\target\installer` (LC8: the inherited one is ignored and never created). The sidecar was staged, equal to the built daemon, before `tauri build`. The caller's environment is unchanged after the script returns (LC7). The actual commands are `pnpm --dir app install --frozen-lockfile` and `pnpm --dir app exec tauri build --config <TC>\app\src-tauri\tauri.release.conf.json -- --locked`, run from TC's root.
- Auto: yes.

**T-L-44 refuses a dirty checkout before building (L7, K2)**
- Verifies: L7.
- Runs in: [OD-stub].
- Steps: three runs on TC: an untracked file; a modified tracked file; a staged change.
- Expected: each exits non-zero with the clean-test message; the stub record is empty (nothing ran); no installer in the output folder.
- Auto: yes.

**T-L-45 refuses when the build dirtied the checkout (L7)**
- Verifies: L7 (clean test after the build).
- Runs in: [OD-stub].
- Steps: the stub's `tauri build` (a) modifies a tracked file, (b) creates an untracked, non-ignored file; otherwise good exes.
- Expected: non-zero, naming the changed file; no success line.
- Auto: yes.

**T-L-46 Tauri always uses its own NSIS (L7, N3)**
- Verifies: L7 (`NSIS_PATH`, `PATH`), N3.
- Runs in: [OD-stub] and [OD-real].
- Pre: `NSIS_PATH` set to a temp folder holding a fake `makensis.exe` that records being run; a second temp folder with the same fake, put on `PATH`.
- Steps: (stub) run `build-installer.ps1`; (real) the same during T-L-03.
- Expected: (stub) every pnpm/cargo call saw `NSIS_PATH` unset or empty and no `PATH` entry containing `makensis.exe`; the other `PATH` entries were kept in order. (real) the fake `makensis.exe` never ran; Tauri's cache under `%LOCALAPPDATA%\tauri\` holds NSIS 3.13. The caller's environment after the script is unchanged (LC7).
- Auto: yes.

**T-L-47 the copied installer name and the success report (L1, L7)**
- Verifies: L1, L7.
- Runs in: [OD-stub].
- Steps: run with good stub exes; then with a failing build-id scenario.
- Expected: good run: `svapna-setup-0.1.0.exe` in the output folder, byte-equal to the stub's `svapna_0.1.0_x64-setup.exe`; the output prints its full path, `0.1.0` and TC's HEAD hash. The copy is in `<target>\setup\` (LC10). Failing run in the same target: non-zero, no success report, the earlier `svapna-setup-*.exe` removed and Tauri's setup deleted (LC10).
- Auto: yes.

**T-L-48 the installer hooks (L6)**
- Verifies: L6, L5, N1.
- Runs in: [S].
- Steps: read `app/src-tauri/installer-hooks.nsh`.
- Expected: defines `NSIS_HOOK_PREINSTALL`, `NSIS_HOOK_PREUNINSTALL`, `NSIS_HOOK_PREFINISHPAGE`, `NSIS_HOOK_POSTINSTALL`, `NSIS_HOOK_POSTUNINSTALL`. Both PRE hooks check `$INSTDIR\svapna.exe` and `$INSTDIR\svapna-daemon.exe` by full path (no name-only `FindProcess`), show the exact message, and under `/S` write it to the console and quit with a non-zero code. No `KillProcess` or `taskkill` anywhere. POSTINSTALL deletes `$DESKTOP\svapna.lnk` only after checking its target is this install, only when silent or passive and not `/UPDATE`. POSTUNINSTALL's `MessageBox` has `/SD IDOK` and is skipped under `/UPDATE`.
- Auto: yes.

**T-L-49 the relabelled box and the after-uninstall message (L5)**
- Verifies: L5.
- Runs in: [S]; the wording also [V].
- Expected: the custom language file overrides the "delete application data" label with text saying it removes only the app's browser cache; the POSTUNINSTALL text says the data folder (`.svapna`) and the key stay.
- Auto: yes, presence; wording by review.

**T-L-50 the GUI install and uninstall**
- Verifies: L5, L6 (finish page), L12 (SmartScreen steps), L1.
- Runs in: [M], Paril's first install by hand.
- Steps: run the installer from Explorer; follow `docs/launcher.md` through SmartScreen; finish; later uninstall from Installed apps.
- Expected: no admin prompt; SmartScreen's More info, Run anyway works as documented; the finish page has no desktop-shortcut box; svapna is in the Start menu; the uninstall dialog shows the relabelled box; afterwards the message says the data folder and key stay, and `.svapna` and the key are intact.
- Auto: no.

**T-L-51 WebView2 missing (L4)**
- Verifies: L4 (silent bootstrapper; offline stop).
- Runs in: [M] on a clean VM if one is available, otherwise [V] of T-L-38's setting.
- Expected: online, the installer installs WebView2 per-user with no admin prompt; offline, it stops with a message and installs nothing.
- Auto: no.

**T-L-52 the publisher (L11)**
- Verifies: L11.
- Runs in: [S]; the installed side in T-L-11.
- Expected: `bundle.publisher` is non-empty, not `github` (any case), and is Paril's choice `svapna` (948cc39).
- Auto: yes.

**T-L-53 the launcher guide (L12)**
- Verifies: L12.
- Runs in: [S] for presence, [V] for content.
- Expected: `docs/launcher.md` covers `build-installer.ps1` and the `svapna-setup-` file, SmartScreen (More info, Run anyway, Smart App Control), update (Quit daemon, close, `update-app.ps1`), uninstall (Installed apps, data stays), dev's `.svapna-dev` (starts empty, key set again, older dev chats stay in `.svapna`), a built exe run directly uses the installed app's home, x64 only.
- Auto: yes, presence.

**T-L-54 no signing, updater, MSI or admin install (N1)**
- Verifies: N1.
- Runs in: [S].
- Expected: no `signCommand`, `certificateThumbprint`, `timestampUrl`, `signtool`, `createUpdaterArtifacts`, `updater`, `msi`, `wix`, `perMachine` in the Tauri configs, the hooks or the launcher scripts; T-L-11 shows no desktop shortcut.
- Auto: yes.

**T-L-55 the package changes no daemon, protocol or window code and adds no dependency (N2, N3)**
- Verifies: N2, N3.
- Runs in: [OD], against the merge base with `main`; judged with [V].
- Expected: no change under `crates/`, `app/src/`, `app/src-tauri/src/`, `app/src-tauri/capabilities/`, `app/src-tauri/permissions/`; `Cargo.lock` changes are only the workspace packages' version; `app/pnpm-lock.yaml` unchanged; `scripts/tests/window-test.ps1` changed only for L10.
- Auto: yes.

**T-L-56 the NSIS downloads are recorded (N3)**
- Verifies: N3.
- Runs in: [S].
- Expected: `docs/versions.md` has rows for NSIS 3.13 and nsis_tauri_utils, each with version, URL, hash and algorithm, the cache folder `%LOCALAPPDATA%\tauri\`, "pinned by the CLI", and the licence (NSIS zlib/libpng; nsis_tauri_utils Apache-2.0 or MIT).
- Auto: yes.

**T-L-58 build-installer survives stderr output when its own output is captured**
- Verifies: L7 (the build reports success or a real failure, whatever the caller does with its output).
- Runs in: [OD-stub].
- Pre: TC clean; STUB, with the stub tools writing a `Compiling ...` line to stderr, as cargo does.
- Steps: run `build-installer.ps1` in-process with its output captured (`*>&1`), as `.\scripts\build-installer.ps1 2>&1 | Tee-Object build.log` would.
- Expected: exit 0 and the success report.
- Auto: yes. **Fails at 6a3382e/948cc39 (bug B2):** the relaunch `& powershell @childArgs` (line 15) runs under `$ErrorActionPreference = 'Stop'`, so the first stderr line becomes a terminating `NativeCommandError` and the build dies. Found when the first real run (T-L-03) died at cargo's "Compiling svapna-protocol".

**T-L-57 the installer refuses an install folder in a svapna data folder**
- Verifies: LC18, L5.
- Runs in: [CI].
- Pre: not installed; SEED.
- Steps: run the installer with `/S /D=<profile>\.svapna\app`, `/S /D=<profile>\.svapna` and `/S /D=<profile>\.svapna-dev\app`.
- Expected: each exits 2; no uninstall key; no exe in the folder; `.svapna`'s files unchanged (Section Install's `SetOutPath` may leave an empty folder, which the hook doesn't remove; the case removes it).
- Auto: yes.

## Existing cases this package changes

- **T-P1.6-188** (updated): it no longer fails on `dev-app.ps1` assigning `SVAPNA_HOME` or `WEBVIEW2_USER_DATA_FOLDER` (T-L-33 checks those guards); it still fails on any other environment change or `Remove-Item env:`, and its serving check must hash `$env:SVAPNA_HOME`.
- **T-P1.6-189** must keep passing (LA5); T-L-31 reruns it.
- **T-P1.0-49** (`window-test.ps1`) now runs with a temp home and WebView2 folder (L10, T-L-37).
- **T-P1.0-83** (cache paths and keys): there is no NSIS cache (LC2); T-L-19 checks none is added.
- **T-P1.0-28, T-P1.0-82, T-P1.0-251/252/259/279 and the `-Mode` parameter check** (revision 3): the workflow has a fourth `ci.ps1` step, `-Mode launcher`, guarded by `steps.full.outcome == 'success'`, and `-Mode` accepts `launcher`. The routing checks require exactly one launcher step in each state where the full step ran and passed, and none elsewhere.
- **T-P1.0-44** (versions.md) must accept or require the two N3 rows (T-L-56).
- **T-P1.0-48** (`--locked`, `--frozen-lockfile`) should cover the new scripts (T-L-42).
- **T-P1.0-89..105** (classification): the new files must classify; `installer-hooks.nsh` and the language files under `app/src-tauri/` fall in the Rust class unless C24.2 says otherwise.

## Counts

| Layer | Cases |
| --- | --- |
| [S] static (including 3 [S-unit]: T-L-20, 39, 59) | 18: T-L-19, 20, 30, 33, 35, 36, 38, 39, 40, 41, 42, 48, 49, 52, 53, 54, 56, 59 |
| [B] build-time in build-installer.ps1 | 2: T-L-01, 05 |
| [OD] on demand, local-safe | 16: T-L-02, 03, 04, 06, 07, 09, 22, 31, 37, 43, 44, 45, 46, 47, 55, 58 |
| [CI] weekly and manual full runs, `ci.ps1 -Mode launcher` | 19: T-L-08, 10, 11, 12, 13, 14, 15, 16, 17, 18, 21, 24, 25, 26, 27, 28, 29, 32, 57 |
| [M] manual | 4: T-L-23, 34, 50, 51 |
| Total | 59 |

## Spec questions

All answered by the spec's LC1 to LC22 (1 Dec); kept for the record.

- **TQ1 (LA1, L7).** How does `build-installer.ps1` verify that the payload is exactly `svapna.exe`, `svapna-daemon.exe` and the uninstaller without installing? 7-Zip isn't a pinned tool, and a trial install writes the HKCU key. Or is the payload part of LA1 judged only by the LA2 job's install (T-L-11)?
- **TQ2 (L13, C24.4).** The daily run restores no cache and PRs never build the installer, so an NSIS cache saved by the daily run is never restored. Should the daily run restore the NSIS cache (an exception to C24.1's "no caches"), or is the cache dropped?
- **TQ3 (L13).** "Only when launcher files changed": changed relative to what, in a full daily run (the last successful scheduled run's commit, the previous day's main, HEAD~1)? What counts as "the Tauri and bundler pins": any change to `Cargo.lock` and `app/package.json`, or only the lines for `tauri`, `tauri-build`, `tauri-bundler` and `@tauri-apps/cli`? When the baseline can't be computed, does LA2 run (fail closed, as C24.2)?
- **TQ4 (L13).** Only LA2 is placed in the daily run. LA3, LA4 and LA5's unset-home part need an installed svapna or write `.svapna-dev`, so they can't run on Paril's PC. My reading: they run in the same daily job and gate as LA2. Confirm.
- **TQ5 (L8).** `E:\svapna-update` is fixed, and GitHub runners have no E: drive. May `update-app.ps1` take the worktree path (and its target folder) as a parameter, defaulting to `E:\svapna-update`, so LA4 can run in CI? Is the worktree made from the repo the script runs from?
- **TQ6 (LA4).** On the daily run the installed build and `origin/main` are the same commit, so "both installed exes carry origin/main's build id" is true before the update too. Is it enough to also check the installed files were replaced (newer, equal to the update build's outputs), or should the job first install from a different commit (a second release build)?
- **TQ7 (L7).** "For its own process": run as `.\scripts\build-installer.ps1` from Paril's PowerShell session, the script shares that session's process, so clearing `NSIS_PATH` and editing `PATH`, `RUSTFLAGS`, `CARGO_TARGET_DIR` and `CARGO_INCREMENTAL` would persist in his terminal. Should the script restore them on exit, or relaunch itself in a child `powershell`?
- **TQ8 (L7).** If the caller already has `CARGO_TARGET_DIR` set, does the script use it or always use `target\installer` (unless given a parameter)? Using an inherited one could build over that folder's release exe, which L7 means to avoid.
- **TQ9 (L4, L7).** Does the script replace an inherited `RUSTFLAGS` or append `-C target-feature=+crt-static` to it?
- **TQ10 (L7).** Where is "its output folder", and is it git-ignored? When an LA1 or LA6 check fails, is `svapna-setup-<version>.exe` deleted, or left there?
- **TQ11 (L7, LA6).** When `vswhere` finds no `dumpbin` (no VC tools), does the script fail (my reading: fail closed, since the checks run "before reporting success") or skip LA6?
- **TQ12 (L6).** "Under `/S` it goes to the console": the NSIS installer is a GUI-subsystem exe with no console of its own. Is the message expected on the parent's console (AttachConsole), or are a non-zero exit code and the message on redirected stdout enough? Which exit code?
- **TQ13 (L6).** Tauri's template has its own running-app check that matches the main binary by name and, in silent mode, kills it. Does `NSIS_HOOK_PREINSTALL` always run before it, so a running installed `svapna.exe` is refused and never killed? T-L-14 expects refused, still running. Same for the uninstaller.
- **TQ14 (L9, K15).** K15 treats an empty `SVAPNA_HOME` as unset, so with `SVAPNA_HOME=""` the dev daemon would use `.svapna`. Should `dev-app.ps1` treat empty as unset too (my reading: yes, it sets `.svapna-dev`)? Same for an empty `WEBVIEW2_USER_DATA_FOLDER`.
- **TQ15 (L9).** What is the dev WebView2 folder's exact path? It must not be `%LOCALAPPDATA%\io.github.parilsanghvi.svapna` (the installed app's) and should not be under `%LOCALAPPDATA%\svapna` (the default install folder, which uninstall removes).
- **TQ16 (L10).** Scripts that start only a daemon (`p1.1-on-demand.ps1`, `p1.6-dev-app.ps1`) never use WebView2. Must they also set `WEBVIEW2_USER_DATA_FOLDER`, or only `SVAPNA_HOME`? Does L10 cover Rust test harnesses that spawn daemons, or only scripts?
- **TQ17 (L10).** The app `window-test.ps1` launches starts a daemon on the temp home that outlives the window. Should `window-test.ps1` stop that daemon by full path and remove its temp folders at the end?
- **TQ18 (L5).** With `/D=%USERPROFILE%\.svapna\app` (or the home itself), uninstall removes an install folder inside the data folder. Should the installer refuse an install folder inside or equal to `.svapna`?
- **TQ19 (L2).** May the release config carry `$schema`? Are the values fixed as T-L-38 assumes (`active: true`, `externalBin: ["binaries/svapna-daemon"]`, `installerHooks` the one hooks file, `customLanguageFiles` English only)? May `tauri.conf.json` change at all in this package? T-L-40 expects its `bundle` and `security` unchanged.
- **TQ20 (L8).** "Refuses, changing nothing" when not installed or running at the start: do those checks come before `git fetch`, which changes remote-tracking refs? T-L-24 and T-L-25 expect nothing fetched.
- **TQ21 (LA2).** GitHub runners run elevated, so an install there can't show that a standard user can install. Is the `asInvoker` manifest plus no HKLM key enough, with Paril's own install as the real proof? Which HKLM places count (T-L-11 uses Uninstall in both views, `Software\svapna`, `Software\WOW6432Node\svapna`, App Paths)?
- **TQ22 (P1.6 C26).** Nothing in the spec says the installer build must not enable the `test-seam` feature ("never in a shipped build"). T-L-42 expects no `--features` in the build commands. Should L7 also check that the shipped `svapna.exe` has no `test_drop_connection` command string?
