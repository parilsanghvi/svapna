# On-demand speed check of the page (UI-4 SP4, #252), on Paril's PC: about a minute, and its lines go in each pull request that touches the chat's list, the composer or the store.
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = [System.IO.Path]::GetFullPath("$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim())
if (-not (Test-Path -LiteralPath (Join-Path $root 'app\node_modules\vite') -PathType Container)) { Write-Host 'ui-speed: app/node_modules has no Vite; run pnpm install in app first.'; exit 2 }
if (-not (Test-Path -LiteralPath (Join-Path $root 'scripts\node_modules\playwright-core') -PathType Container)) { Write-Host 'ui-speed: scripts/node_modules has no playwright-core; run npm ci in scripts first.'; exit 2 }
$busy = [int](Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
Write-Host "ui-speed: the PC is $busy% busy before the run."
& node (Join-Path $PSScriptRoot 'ui-speed.mjs')
exit $LASTEXITCODE
