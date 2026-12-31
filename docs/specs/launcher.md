# Spec: launcher (svapna installer)

**Board:** #64. **Decided by Paril (1 Dec 2026):**
- "we will need to prepare a launcher which will launch the app... ps script is not a good UX."
- One file he can give to someone who runs it themselves; asked which is best long term: "I think long term wins, so installer it is" (Tauri's NSIS bundler download approved with it).
- Signing: ship unsigned for now; the recipient clicks through Windows' SmartScreen once ("a is okay for signing").
- "keep data folder and all separate. a script to update to latest code is okay"; "dev separate too".

Reviewed by Opus at max effort (12 fixes, folded in) and Fable (rulings on where checks run, the update checkout and compression). **[Paril]** marks what waits on him.

## What it delivers

One installer file that Paril can run himself or hand to anyone on Windows 10 or 11 (x64). It installs svapna for that user, with no admin rights, and adds svapna to the Start menu. From then on svapna opens like any app: a release build with the release CSP and no dev server. The app starts its daemon when needed, and the daemon outlives the window (P1.1 C1, C2), because an installed app has no dev job object. svapna's data never lives with the program files.

## Facts confirmed for Tauri 2.13 (from the pinned CLI's NSIS template and bundler source)

The sidecar `binaries/svapna-daemon-x86_64-pc-windows-msvc.exe` installs as `$INSTDIR\svapna-daemon.exe`, beside the app. The default folder is `%LOCALAPPDATA%\svapna`; a previous install's folder is reused, `/D=` overrides it, and the GUI lets the user change it. The Start menu entry is `%APPDATA%\Microsoft\Windows\Start Menu\Programs\svapna.lnk`. The installer runs with `RequestExecutionLevel user`.

## Rules (L)

- **L1 Installer.** Tauri's bundler builds one NSIS installer, per-user, target `nsis` only (no MSI, so no WiX download), with a Start menu entry and no desktop shortcut. It installs exactly `svapna.exe` and `svapna-daemon.exe` side by side, plus the uninstaller (P1.1 K22). The release config sets `"mainBinaryName": "svapna"`. The script copies Tauri's `svapna_<version>_x64-setup.exe` to `svapna-setup-<version>.exe` in its output folder.
- **L2 Release-only config.** `app/src-tauri/tauri.release.conf.json` (never `tauri.windows.conf.json`, which Tauri merges into every Windows build) is passed with `--config` only by the build script. It may set only `mainBinaryName` and `bundle` keys: `active`, `targets: ["nsis"]`, `externalBin`, `publisher`, and `windows.nsis` (`installMode: "currentUser"`, `compression: "zlib"`, `installerHooks`, the pictures of B1 IN1 and IN2 (`installerIcon`, `uninstallerIcon`, `headerImage`, `sidebarImage`, each its one file in `icons/`), `customLanguageFiles`), and `windows.webviewInstallMode` `downloadBootstrapper` (silent). No `resources`, `fileAssociations` or security keys. A static check in `ci.ps1` enforces this allow list, so the release build can never change the CSP or capabilities.
- **L3 Version.** `[workspace.package] version` becomes `0.1.0` (Cargo.lock updated in the same commit), so the installer, Installed apps, the handshake's semver (C3) and the status line (S12) all show one number. The build id still decides compatibility.
- **L4 Runs on a plain PC.** Neither exe needs a Visual C++ redistributable: both release builds use `RUSTFLAGS=-C target-feature=+crt-static` alongside tauri-build's `staticVCRuntime`; the UCRT (part of Windows 10 and 11) stays dynamic. WebView2 uses the silent download bootstrapper: needs internet only when WebView2 is missing, installs it per-user without admin; offline with no WebView2, the installer stops with a message.
- **L5 Data apart.** Install, update and uninstall never touch `%USERPROFILE%\.svapna`, its Credential Manager entry or logs. The uninstaller's "delete application data" box is relabelled to say it removes only the app's browser cache, and after uninstalling (except under `/UPDATE`) a message says the data folder and key stay.
- **L6 Installer hooks.** `app/src-tauri/installer-hooks.nsh`, set only in the release config:
  - `NSIS_HOOK_PREINSTALL` and `NSIS_HOOK_PREUNINSTALL` refuse, changing nothing, while `$INSTDIR\svapna.exe` or `$INSTDIR\svapna-daemon.exe` is running, matched by full path, never by name (dev's daemon has the same name). Message: "Open svapna, choose Quit daemon, close it, then run this again." Under `/S` it goes to the console with a non-zero exit.
  - `NSIS_HOOK_PREFINISHPAGE` removes the finish page's desktop-shortcut box; `NSIS_HOOK_POSTINSTALL` deletes `$DESKTOP\svapna.lnk` when it points at this install, under `/S` or `/P` without `/UPDATE`. A pre-existing `$DESKTOP\svapna.lnk` (the user's own) is backed up in PREINSTALL and restored in POSTINSTALL, so it survives unchanged; `$NoShortcutMode` is not used because it also drops the Start menu entry.
  - `NSIS_HOOK_POSTUNINSTALL` shows L5's message (`/SD IDOK`).
- **L7 Build command.** `scripts/build-installer.ps1`:
  - refuses unless the checkout passes P1.1 K2's clean test (no changes, untracked files included) before and after the build;
  - clears `NSIS_PATH` and drops any PATH entry holding `makensis.exe` for its own process, so Tauri always uses its own hash-checked NSIS download;
  - runs `pnpm install --frozen-lockfile`, then `cargo build --release --locked -p svapna-daemon` and `pnpm tauri build --config tauri.release.conf.json -- --locked`, with `CARGO_INCREMENTAL=0`, L4's `RUSTFLAGS`, and its own `CARGO_TARGET_DIR` (default `target\installer`) so it never rebuilds over `target\release` or renames the exe `scripts/tests/window-test.ps1` launches;
  - stages the sidecar in a git-ignored folder (`/app/src-tauri/binaries/` added to `.gitignore`);
  - then checks, before reporting success: both exes contain the 40-character HEAD hash and no `-dirty` (LA1), and neither imports or delay-imports `vcruntime140*`, `msvcp140*`, `concrt140`, `vccorlib140` or `WebView2Loader.dll` (`api-ms-win-crt-*` and `ucrtbase` allowed; `dumpbin /dependents` found with vswhere) (LA6);
  - prints the installer's full path, version and build id.
- **L8 Update to latest.** `scripts/update-app.ps1` builds in its own persistent worktree (`E:\svapna-update`, detached at `origin/main` after a fetch, never moving a branch) with its own persistent target folder, so it never touches threads' work in `E:\svapna`. It:
  - reads the install folder from HKCU `Software\Microsoft\Windows\CurrentVersion\Uninstall\svapna` `InstallLocation` (quotes stripped) and refuses if svapna is not installed (the first install is done by hand);
  - refuses, changing nothing, while the installed `svapna.exe` or `svapna-daemon.exe` is running (by full path), at the start and again right before installing;
  - fetches, moves the worktree to `origin/main` (HEAD must equal `origin/main`), runs L7 there, then runs the installer with `/S /UPDATE` via `Start-Process -Wait -PassThru`, failing on a non-zero exit code;
  - checks both installed exes carry the new build id.
- **L9 Dev is separate.** `scripts/dev-app.ps1` sets, only when not already set, `SVAPNA_HOME` to `%USERPROFILE%\.svapna-dev` (P1.1 K15) and `WEBVIEW2_USER_DATA_FOLDER` to a dev folder outside any svapna home, for the daemon it starts and for `pnpm tauri dev`. Dev runs get their own chats, logs, key entry (P1.3 K1), pipe and browser process, and run alongside the installed app. This widens P1.1's `SVAPNA_HOME` from a test seam to also "the dev launch's home" (addendum in P1.1).
- **L10 Every launcher of the app is isolated.** Any script that launches the app or a daemon sets a temp or dev `SVAPNA_HOME` and `WEBVIEW2_USER_DATA_FOLDER`; `scripts/tests/window-test.ps1` is fixed to do so, so no test ever connects to or replaces the installed daemon.
- **L11 Publisher (Paril, 1 Dec: "Keep it as svapna").** The release config's `publisher` is "svapna" (shown in Installed apps; it keys the remembered install folder, `HKCU\Software\svapna\svapna`).
- **L12 Docs.** `docs/launcher.md`: build and share the installer; the SmartScreen click-through for an unsigned file (More info, Run anyway; blocked outright where Smart App Control is on); update (Quit daemon, close, run update-app); uninstall (Installed apps; data stays); dev's separate data (starts empty, key set again; chats made in dev before this change stay in `.svapna`); running a built exe directly instead of through dev-app.ps1 uses the installed app's home; x64 only.
- **L13 CI.** LA1 and LA6 run inside L7 on every build. LA2 runs in the weekly full CI run and the manual full run (C24.1b), after the full `ci.ps1` run passed, only when launcher files changed (the launcher scripts, `dev-app.ps1` included since LA5 tests it, `tauri.conf.json`, the release config, the hooks and language files, the Tauri and bundler pins); a one-line addendum to P1.0 C6 records this conditional bundling step. The NSIS download is not cached (LC2). Daily runs carry only the advisory checks since 10 Dec (C24.15), so the daily run of the first draft became the weekly one (#66, 10 Dec).

## Must nots

- **N1** No code signing, auto-updater, desktop shortcut, MSI or admin install in this package.
- **N2** No change to the daemon, the protocol or the window's behaviour.
- **N3** No new dependency beyond Tauri's pinned NSIS 3.13 and nsis_tauri_utils downloads (approved), recorded in `docs/versions.md` with version, URL, hash and algorithm, cache folder (`%LOCALAPPDATA%\tauri\`), "pinned by the CLI", and licences (NSIS zlib/libpng; nsis_tauri_utils Apache-2.0 or MIT). zlib compression, so no CPL-1.0 module is embedded.

## Acceptance checks

- **LA1** On a clean checkout, `build-installer.ps1` produces one installer whose payload is exactly `svapna.exe`, `svapna-daemon.exe` and the uninstaller; both exes carry HEAD's build id with no `-dirty`.
- **LA2** (weekly and manual full CI runs, on a runner with no svapna): installing needs no admin (manifest `asInvoker`, no HKLM key written) and adds the Start menu entry and the uninstall key, with no desktop shortcut; install and uninstall each refuse while a daemon runs from the install folder; uninstall (`/S /DELETEAPPDATA`) removes exactly the two exes, the uninstaller, the folder, the Start menu entry and the uninstall key, and a seeded `%USERPROFILE%\.svapna` survives (judged by outcome, since the uninstaller relaunches a temp copy of itself).
- **LA3** The installed app run with a temp `SVAPNA_HOME` and WebView2 folder starts its daemon from the install folder, and closing the window leaves it running (automatable; Paril also checks once on Thunderer).
- **LA4** `update-app.ps1` refuses, changing nothing, when svapna isn't installed or the installed app or daemon is running; after a successful run both installed exes carry `origin/main`'s build id.
- **LA5** Under `dev-app.ps1` the daemon and app use `%USERPROFILE%\.svapna-dev`, a different pipe and a different WebView2 folder from the installed app's, and both windows open at once; an already-set `SVAPNA_HOME` is kept (T-P1.6-189 still passes).
- **LA6** Neither installed exe imports a Visual C++ redistributable DLL or `WebView2Loader.dll`.
- **LA7** `build-installer.ps1`, `update-app.ps1` and `dev-app.ps1` never read or write `%USERPROFILE%\.svapna` (static check); every app-launching script sets an isolated home (L10).

## Clarifications (from the test agent's TQ1-TQ22)

These override earlier wording where they differ.

- **LC1** `build-installer.ps1` checks the two exes in its target folder (build ids, imports, no test seam); the installed payload is judged by the LA2 job's install.
- **LC2** No NSIS cache: the download is small and hash-checked, and the weekly full run restores no caches (C24.4).
- **LC3** "Launcher files changed" is judged against the commit of the last successful weekly full run (a scheduled run titled "CI weekly full run"), as the weekly gate reads it, so a failed LA2 runs again the next week; any change to `Cargo.lock`, `app/package.json` or `app/pnpm-lock.yaml` counts as a pin change; when the baseline can't be computed, or predates these tests (its `ci.ps1` has no launcher mode, so they never ran there), LA2 runs (fail closed; PR 144 review, 10 Dec).
- **LC4** LA3, LA4 and LA5's parts that need a real install or write `.svapna-dev` run in the same job and gate as LA2, and a failure fails the run (#66, 10 Dec).
- **LC5** `update-app.ps1` takes `-WorktreePath` and `-TargetDir`, defaulting to `E:\svapna-update` and its own target folder; the worktree is made from the repo the script runs from.
- **LC6** For LA4 in CI it is enough that the installed exes were replaced by the update build's outputs (same hashes).
- **LC7** `build-installer.ps1` and `update-app.ps1` run their work in a child `powershell` process, so no environment change leaks into the caller's session.
- **LC8** The build always uses `target\installer` unless `-TargetDir` is given; an inherited `CARGO_TARGET_DIR` is ignored.
- **LC9** `-C target-feature=+crt-static` is appended to any inherited `RUSTFLAGS`.
- **LC10** The output folder is `<target dir>\setup\` (under the git-ignored target); when an LA1 or LA6 check fails, the setup file is deleted.
- **LC11** No `dumpbin` found: the script fails (fail closed).
- **LC12** A refusal under `/S` exits with code 2 (NSIS's abort code) and writes the message to the parent console when one is attached; a non-zero exit and the message on redirected output are enough for tests.
- **LC13** `NSIS_HOOK_PREINSTALL` and `NSIS_HOOK_PREUNINSTALL` run before Tauri's own running-app check, so a running installed svapna is refused, never killed.
- **LC14** `dev-app.ps1` treats an empty `SVAPNA_HOME` or `WEBVIEW2_USER_DATA_FOLDER` as unset.
- **LC15** Dev's WebView2 folder is `%LOCALAPPDATA%\svapna-dev\webview2`.
- **LC16** Only scripts that launch the app must set `WEBVIEW2_USER_DATA_FOLDER`; daemon-only scripts set `SVAPNA_HOME`. Rust test harnesses already use temp homes and are out of scope.
- **LC17** `window-test.ps1` stops the daemon it caused by full path and removes its temp folders at the end.
- **LC18** The installer refuses an install folder equal to or inside `%USERPROFILE%\.svapna` or `%USERPROFILE%\.svapna-dev`.
- **LC19** The release config may carry `$schema`; its values are fixed as listed in L2 (`externalBin: ["binaries/svapna-daemon"]`, one hooks file, English only); `tauri.conf.json` does not change in this package.
- **LC20** `update-app.ps1`'s "not installed" and "running" checks come before `git fetch`.
- **LC21** In CI, `asInvoker` plus no HKLM key written is enough (runners run elevated); the HKLM places checked are both Uninstall views, `Software\svapna`, `Software\WOW6432Node\svapna` and App Paths. Paril's own install is the real no-admin proof.
- **LC22** The installer build enables no cargo features, and L7 also checks the shipped `svapna.exe` contains no `test_drop_connection` string (P1.6 C26).
