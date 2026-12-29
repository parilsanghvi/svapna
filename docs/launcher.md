# svapna's installer

How to build, share, update and remove the svapna installer, and how development runs stay apart from it. The rules are in [specs/launcher.md](specs/launcher.md).

svapna installs for one Windows user (Windows 10 or 11, x64 only), with no admin rights. The installer puts `svapna.exe`, `svapna-daemon.exe` and the uninstaller in `%LOCALAPPDATA%\svapna` (or the folder chosen during install) and adds svapna to the Start menu. There is no desktop shortcut.

## Build the installer

From a clean checkout (nothing changed, nothing untracked), in the repo root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-installer.ps1
```

It needs the same tools as any build (see "Building svapna" in the README), plus internet the first time: Tauri downloads its own NSIS 3.13 and the `nsis_tauri_utils` plugin into `%LOCALAPPDATA%\tauri\` and checks their hashes ([versions.md](versions.md)). The build uses its own target folder, `target\installer` (or `-TargetDir <folder>`), so it never touches `target\release`. On a slow connection Tauri's downloader can time out ("failed to bundle project: timeout: global"); run the command again, and once the two downloads are cached it never needs them again.

Before it reports success it checks that both exes carry HEAD's build id (no `-dirty`), that neither needs a Visual C++ redistributable or `WebView2Loader.dll`, and that the app has no test-only command. If a check fails, the installer is deleted. On success it prints the installer's path, version and build id:

```
target\installer\setup\svapna-setup-<version>.exe
```

## Share and install it

Send that one file. The recipient double-clicks it and follows the steps.

The installer is not signed, so Windows SmartScreen warns the first time: choose **More info**, then **Run anyway**. On a PC with Smart App Control turned on, Windows blocks unsigned installers outright and there is no way past it.

If the PC has no WebView2 (rare on Windows 10 and 11), the installer downloads Microsoft's WebView2 bootstrapper and installs it for that user. That needs internet; offline, the installer stops with a message.

The installer refuses an install folder inside `%USERPROFILE%\.svapna` or `%USERPROFILE%\.svapna-dev`.

## Update to the latest code

1. Open svapna, choose **Quit daemon**, and close the window.
2. In the repo, run:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\update-app.ps1
```

It refuses, changing nothing, if svapna isn't installed (the first install is done by hand) or if the installed app or daemon is still running. Otherwise it fetches, moves its own worktree `E:\svapna-update` (`-WorktreePath`) to `origin/main`, which holds only commits that passed a full test run, without moving any branch, builds the installer there in that worktree's own target folder (`-TargetDir`), runs it silently with `/S /UPDATE`, and checks that both installed exes carry `origin/main`'s build id. Threads' work in `E:\svapna` is never touched.

## Uninstall

Use **Settings > Apps > Installed apps > svapna > Uninstall**, after quitting the daemon and closing svapna (the uninstaller refuses while either runs).

Your data stays: chats, settings and logs in `%USERPROFILE%\.svapna`, and your key in Windows Credential Manager. The uninstaller says so when it finishes. Its "Delete the browser cache only" box removes only the app's WebView2 cache in `%LOCALAPPDATA%\io.github.parilsanghvi.svapna`. To remove your data too, delete `%USERPROFILE%\.svapna` and the svapna entry in Credential Manager yourself.

## Development stays separate

`scripts\dev-app.ps1` runs svapna with its own data folder, `%USERPROFILE%\.svapna-dev`, and its own WebView2 folder, `%LOCALAPPDATA%\svapna-dev\webview2`, unless `SVAPNA_HOME` or `WEBVIEW2_USER_DATA_FOLDER` is already set. Dev runs have their own chats, logs, key entry, pipe and browser process, so dev and the installed app run side by side.

- The dev data folder starts empty: set the key again in dev.
- Chats made in dev before this change are still in `%USERPROFILE%\.svapna`, which is now the installed app's folder.
- An exe started directly (for example `target\release\svapna-app.exe`), not through `dev-app.ps1`, uses the installed app's folder unless you set `SVAPNA_HOME` first.
