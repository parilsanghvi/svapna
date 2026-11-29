<#
.SYNOPSIS
    On-demand P1.2 cases that do not fit in scripts/ci.ps1
    (docs/specs/p1.2-storage-tests.md, P1.0 C17):

      T-P1.2-01 (b)        the real svapna home is unchanged by the P1.2 test suites
      T-P1.2-10, 41, 94,   the kill sweeps at 200 iterations (CI runs 20)
      101

      powershell -NoProfile -ExecutionPolicy Bypass -File scripts/tests/p1.2-on-demand.ps1 [-Iterations 200] [-Only T-P1.2-01,T-P1.2-sweeps]

.DESCRIPTION
    The tests themselves use temp svapna homes only; T-P1.2-01 (b) reads the
    real home's top level (names and last-write times) before and after, and
    never writes to it.
#>
[CmdletBinding()]
param(
    [int]$Iterations = 200,
    [string[]]$Only = @()
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
function Select-Case([string]$Id) { $Only.Count -eq 0 -or $Only -contains $Id }
$failures = New-Object System.Collections.Generic.List[string]

function Get-RealHomeState {
    $h = Join-Path $env:USERPROFILE '.svapna'
    if (-not (Test-Path -LiteralPath $h)) { return @('absent') }
    $items = @(Get-Item -LiteralPath $h) + @(Get-ChildItem -LiteralPath $h -Force -ErrorAction SilentlyContinue)
    foreach ($sub in @('chats', 'usage', 'projects')) {
        $p = Join-Path $h $sub
        if (Test-Path -LiteralPath $p) { $items += @(Get-ChildItem -LiteralPath $p -Force -ErrorAction SilentlyContinue) }
    }
    @($items | ForEach-Object { '{0}|{1}' -f $_.FullName, $_.LastWriteTimeUtc.Ticks } | Sort-Object)
}

function Invoke-Cargo([string[]]$CargoArgs) {
    Push-Location $repoRoot
    try {
        & cargo @CargoArgs
        return $LASTEXITCODE
    } finally { Pop-Location }
}

if (Select-Case 'T-P1.2-01') {
    Write-Host '== T-P1.2-01 (b): real svapna home unchanged by the P1.2 suites'
    $before = Get-RealHomeState
    $code = Invoke-Cargo @('test', '-p', 'svapna-store', '--test', 'p1_2')
    $code2 = Invoke-Cargo @('test', '-p', 'svapna-daemon', '--test', 'p1_2')
    $after = Get-RealHomeState
    if ($code -ne 0 -or $code2 -ne 0) { $failures.Add('T-P1.2-01 (b): a P1.2 suite failed') }
    $diff = Compare-Object -ReferenceObject $before -DifferenceObject $after
    if ($diff) { $failures.Add("T-P1.2-01 (b): the real home changed: $($diff | Out-String)") }
}

if (Select-Case 'T-P1.2-sweeps') {
    Write-Host "== T-P1.2-10, 41, 94, 101: kill sweeps at $Iterations iterations"
    $env:SVAPNA_P12_SWEEP = "$Iterations"
    try {
        $code = Invoke-Cargo @('test', '-p', 'svapna-store', '--test', 'p1_2', '--', 'crash::t94', 'crash::t41', 'crash::t101', '--test-threads=1')
    } finally { Remove-Item Env:SVAPNA_P12_SWEEP -ErrorAction SilentlyContinue }
    if ($code -ne 0) { $failures.Add('T-P1.2 kill sweeps failed') }
}

if ($failures.Count -gt 0) {
    Write-Host "p1.2-on-demand.ps1: $($failures.Count) failed:"
    $failures | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host 'p1.2-on-demand.ps1: all selected cases passed.'
exit 0
