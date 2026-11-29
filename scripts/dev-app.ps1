# Runs the desktop app in development: rebuilds the workspace daemon first, then `pnpm tauri dev` (P1.6 A9, C29).
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (& git rev-parse --show-toplevel).Trim()
if ($LASTEXITCODE -ne 0) { throw 'dev-app: not inside a git work tree.' }

& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $root 'scripts\dev-rebuild-daemon.ps1')
if ($LASTEXITCODE -ne 0) { Write-Host 'dev-app: the daemon could not be rebuilt.'; exit 1 }

Set-Location -LiteralPath (Join-Path $root 'app')
& pnpm tauri dev
exit $LASTEXITCODE
