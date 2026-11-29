# Stops the daemon built in this workspace (matched by its exact path; cut-off tasks resume, fine in development) and rebuilds it (P1.6 A9, C29).
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (& git rev-parse --show-toplevel).Trim()
if ($LASTEXITCODE -ne 0) { throw 'dev-rebuild-daemon: not inside a git work tree.' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$daemon = [System.IO.Path]::GetFullPath((Join-Path $target 'debug\svapna-daemon.exe'))

$running = @(Get-Process -Name 'svapna-daemon' -ErrorAction SilentlyContinue | Where-Object {
        $_.Path -and ([System.IO.Path]::GetFullPath($_.Path) -ieq $daemon)
    })
foreach ($p in $running) {
    Write-Host "dev-rebuild-daemon: stopping $daemon (pid $($p.Id))"
    Stop-Process -Id $p.Id -Force
    $p.WaitForExit(10000) | Out-Null
}

Set-Location -LiteralPath $root
& cargo build -p svapna-daemon
if ($LASTEXITCODE -ne 0) { Write-Host 'dev-rebuild-daemon: cargo build failed.'; exit 1 }
Write-Host "dev-rebuild-daemon: built $daemon"
exit 0
