# Runs the desktop app in development with its own data folder and WebView2 folder: rebuilds the workspace daemon, starts it outside the tauri job, then `pnpm tauri dev` (P1.6 A9, C29, F2; launcher L9).
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (& git rev-parse --show-toplevel).Trim()
if ($LASTEXITCODE -ne 0) { throw 'dev-app: not inside a git work tree.' }

# Dev data stays apart from the installed app's (launcher L9); a home or WebView2 folder already set is kept, and an empty one counts as unset (P1.1 K15).
$profileDir = [Environment]::GetFolderPath('UserProfile')
if (-not $env:SVAPNA_HOME) { $env:SVAPNA_HOME = Join-Path $profileDir '.svapna-dev' }
if (-not $env:WEBVIEW2_USER_DATA_FOLDER) { $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'svapna-dev\webview2' }
Write-Host "dev-app: data folder $env:SVAPNA_HOME, WebView2 folder $env:WEBVIEW2_USER_DATA_FOLDER"

& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $root 'scripts\dev-rebuild-daemon.ps1')
if ($LASTEXITCODE -ne 0) { Write-Host 'dev-app: the daemon could not be rebuilt.'; exit 1 }

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$daemon = [System.IO.Path]::GetFullPath((Join-Path $target 'debug\svapna-daemon.exe'))

# The daemon's pipe for the current svapna home and user (P1.1 S1, K14); symlinks in the home path are not resolved.
function Get-DaemonPipeName {
    $canonical = [System.IO.Path]::GetFullPath($env:SVAPNA_HOME).TrimEnd('\', '/').ToLowerInvariant()
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { $digest = $sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes($canonical)) } finally { $sha.Dispose() }
    $hash = -join ($digest[0..5] | ForEach-Object { $_.ToString('x2') })
    $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    "svapna-$sid-$hash"
}

function Test-DaemonServing([string]$Pipe) {
    @([System.IO.Directory]::GetFiles('\\.\pipe\') | Where-Object { [System.IO.Path]::GetFileName($_) -ieq $Pipe }).Count -gt 0
}

$pipe = Get-DaemonPipeName
if (Test-DaemonServing $pipe) {
    Write-Host 'dev-app: a daemon is already serving; the app connects to it.'
}
else {
    # Started by this script, before pnpm, so it is outside the job that `tauri dev` runs the app in and outlives the window.
    $started = Start-Process -FilePath $daemon -WorkingDirectory (Split-Path -Parent $daemon) -WindowStyle Hidden -PassThru
    Write-Host "dev-app: started $daemon (pid $($started.Id))"
    $deadline = (Get-Date).AddSeconds(10)
    while (-not (Test-DaemonServing $pipe) -and -not $started.HasExited -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 100
    }
    if (-not (Test-DaemonServing $pipe)) {
        Write-Host 'dev-app: the daemon is not serving yet; the app may start its own, which closes with the window.'
    }
}

Set-Location -LiteralPath (Join-Path $root 'app')
& pnpm tauri dev
exit $LASTEXITCODE
