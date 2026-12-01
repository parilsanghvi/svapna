# Spec: launcher (one exe to start svapna)

**Board:** #64. **Decided by Paril (1 Dec 2026):** go with Fable's picks: a release build placed in a fixed per-user folder by one command, an installer later when someone else needs to install svapna, update refuses while the daemon runs, dev and installed share one data folder with "quit the daemon before switching", and "no need for shortcuts, I should have just one exe file". Read as: one `svapna.exe` he runs; the daemon is a second file beside it that he never touches (P1.1 K22). If he meant literally one file on disk, this spec changes.

## What it delivers

Paril double-clicks `svapna.exe` to use svapna, instead of running `scripts/dev-app.ps1`. It is a release build: fast start, the release CSP, no dev server. The daemon it starts outlives the window, as P1.1 C1 and C2 intend, because a normally launched exe has no dev job object.

## Rules (L)

- **L1 One command.** `scripts/install-app.ps1` builds the release daemon (`cargo build --release -p svapna-daemon`) and the release app (`pnpm tauri build --no-bundle`), then places exactly two files in the destination: `svapna.exe` (the app, renamed if the build names it otherwise) and `svapna-daemon.exe`. It builds with `CARGO_INCREMENTAL=0` into the workspace's target folder.
- **L2 Destination.** `%LOCALAPPDATA%\Programs\svapna` by default; a `-Destination <absolute path>` parameter exists for tests. No shortcuts, no registry entries, no uninstaller, no installer (`bundle.active` stays false; P1.0 C6 unchanged).
- **L3 Refuse while running.** Before building, and again before placing, the script refuses (exit code 1, no files changed) when `svapna.exe` or `svapna-daemon.exe` from the destination is running, matched by full path. The message tells Paril to use Quit daemon in the app and close it, then run the command again. It never stops a process itself.
- **L4 Never half-installed.** Files are copied into the destination under temporary names and then renamed over the old ones; if any step fails, the previous install is left as it was and the temporary files are removed.
- **L5 Data untouched.** The script never reads, writes or deletes anything in svapna's data folder (`%USERPROFILE%\.svapna`), never sets `SVAPNA_HOME`, and never touches the Credential Manager.
- **L6 Dev and installed are separate (Paril, 1 Dec: "dev separate too").** `scripts/dev-app.ps1` sets `SVAPNA_HOME` to a dev data folder, `%USERPROFILE%\.svapna-dev`, for the daemon it starts and the app it launches, so dev runs get their own chats, logs, key entry (P1.3 K1 scopes the key by home) and pipe, and can run while the installed app runs. The installed app never sets `SVAPNA_HOME` and uses `%USERPROFILE%\.svapna`. This widens P1.1's `SVAPNA_HOME` from a test seam to a dev-script setting; the app's status-line badge (P1.2 S42) shows when dev runs use it.
- **L7 Output.** On success it prints the full path of `svapna.exe` and the build id.
- **L7a Update to latest (Paril, 1 Dec: "a script to update to latest code is okay").** `scripts/update-app.ps1` refuses if the checkout has uncommitted changes or is not on `main`, then fetches and fast-forwards `main` from `origin` (refusing anything but a fast-forward), then runs `install-app.ps1` (L3's refusal applies). It never discards or stashes local work.
- **L8 Docs.** A short `docs/launcher.md` says how to install, update (Quit daemon, close, rerun) and remove (Quit daemon, delete the folder; data stays in `%USERPROFILE%\.svapna`).

## Must nots

- **N1** No new dependency, toolchain download or installer tooling.
- **N2** No change to the app, the daemon or the protocol.

## Acceptance checks

- **LA1** After a run, the destination holds exactly `svapna.exe` and `svapna-daemon.exe`, both release builds whose build id matches the checkout.
- **LA2** Launching that `svapna.exe` starts the daemon from the same folder; closing the window leaves the daemon running (manual for Paril, since it uses the real data folder).
- **LA3** With either exe running from the destination, the script refuses and changes nothing.
- **LA4** A failure after the build (for example a destination that can't be written) leaves the previous install intact and no temporary files behind.
- **LA5** The script never touches `%USERPROFILE%\.svapna` (checked statically and with a temp destination).
