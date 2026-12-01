# Spec: launcher (svapna-setup.exe)

**Board:** #64. **Decided by Paril (1 Dec 2026):**
- "we will need to prepare a launcher which will launch the app... ps script is not a good UX."
- One file he can give to someone who runs it themselves; asked which is best long term: "I think long term wins, so installer it is" (Tauri's NSIS bundler download approved with it).
- Signing: ship unsigned for now; the recipient clicks through Windows' SmartScreen once ("a is okay for signing").
- "keep data folder and all separate. a script to update to latest code is okay"; "dev separate too".

Fable reviewed the options; its notes are folded in below.

## What it delivers

One file, `svapna-setup-<version>.exe`, that Paril can run himself or hand to anyone on Windows 10 or 11. Running it installs svapna for that user, with no admin rights, and adds svapna to the Start menu. From then on svapna opens like any app: a release build with the release CSP and no dev server. The app starts its daemon when needed, and the daemon outlives the window (P1.1 C1, C2), because an installed app has no dev job object. svapna's data never lives with the program files.

## Rules (L)

- **L1 Installer.** Tauri's bundler builds an NSIS installer, per-user (`installMode` current user, under Tauri's per-user default folder), with a Start menu entry and no desktop shortcut. It installs `svapna.exe` and `svapna-daemon.exe` side by side (P1.1 K22: the app finds the daemon beside itself, under exactly that name). The daemon is shipped as a Tauri sidecar (`externalBin`); the builder confirms live that Tauri 2.13 places it beside the app under the plain name.
- **L2 Release-only config.** Bundling settings (`bundle.active: true`, the NSIS target, `externalBin`, the version) live in a release config file passed with `--config` only by the build script, so the base `tauri.conf.json`, CI's `tauri build --no-bundle` (P1.0 C6) and every cargo step stay unchanged and never need the sidecar file to exist.
- **L3 Version.** The installer carries a real version; the first is `0.1.0`. The daemon's build id (P1.1 C3) is unchanged and still decides compatibility; the version is for people and for Windows' installed-apps list.
- **L4 Runs on a plain PC.** Release builds link the C runtime statically, so the other PC needs no Visual C++ runtime. The installer uses Tauri's WebView2 bootstrapper, so a PC without WebView2 gets it during install.
- **L5 Data apart.** Install, update and uninstall never touch svapna's data folder (`%USERPROFILE%\.svapna`), its Credential Manager entry, or logs. Uninstall removes the program files only and says the data folder stays.
- **L6 Build command.** `scripts/build-installer.ps1` builds the release daemon and app with the release config, with `CARGO_INCREMENTAL=0`, and prints the installer's full path and the build id. It refuses to build from a checkout with uncommitted changes, so a shared installer always matches a commit.
- **L7 Update to latest.** `scripts/update-app.ps1` refuses if the checkout has uncommitted changes or is not on `main`, fast-forwards `main` from `origin` (refusing anything else), builds the installer (L6), then installs it silently over the current install. Before installing it refuses, changing nothing, while the installed `svapna.exe` or `svapna-daemon.exe` is running (matched by full path), and tells Paril to use Quit daemon and close the app first, per his "close everything, update and restart" rule. It never stops a process and never discards or stashes local work.
- **L8 Dev is separate.** `scripts/dev-app.ps1` sets `SVAPNA_HOME` to `%USERPROFILE%\.svapna-dev` for the daemon it starts and for `pnpm tauri dev`, so dev runs have their own chats, logs, key entry (P1.3 K1) and pipe, and run alongside the installed app. The installed app never sets `SVAPNA_HOME`. This widens P1.1's `SVAPNA_HOME` from a test seam to also "the dev launch's home". Dev and installed share Tauri's WebView2 profile, keyed by the app identifier; the builder checks the UI keeps nothing there that matters, and if it does, dev gets its own WebView2 data folder.
- **L9 Docs.** `docs/launcher.md` covers: building and sharing the installer, the SmartScreen click-through for an unsigned file (More info, Run anyway; blocked outright where Smart App Control is on), updating (Quit daemon, close, run the update script), uninstalling (Windows' installed apps; data stays), and dev's separate data folder.

## Must nots

- **N1** No code signing, auto-updater, desktop shortcut or admin install in this package.
- **N2** No change to the daemon, the protocol or the window's behaviour, beyond `dev-app.ps1`'s home.
- **N3** No new dependency beyond the NSIS toolchain Tauri's bundler downloads (approved); it is recorded in `docs/versions.md`.

## Acceptance checks

- **LA1** `build-installer.ps1` on a clean checkout produces one installer whose install holds exactly `svapna.exe` and `svapna-daemon.exe` (plus the uninstaller), release builds matching the commit's build id.
- **LA2** Installing into a temporary user profile or test folder needs no admin rights and adds the Start menu entry; uninstalling removes them and leaves a data folder untouched.
- **LA3** The installed app starts its daemon from the install folder, and closing the window leaves the daemon running (manual for Paril on Thunderer, since it uses the real data folder).
- **LA4** `update-app.ps1` refuses, changing nothing, when the tree is dirty, not on `main`, not a fast-forward, or the installed app or daemon is running.
- **LA5** Under `dev-app.ps1` the daemon and app use `%USERPROFILE%\.svapna-dev` and a different pipe from the installed app's, so both run at once.
- **LA6** The installed binaries depend on no Visual C++ runtime DLL (checked from the PE imports).
- **LA7** No script reads or writes `%USERPROFILE%\.svapna` (static check, plus test runs with temp homes).
