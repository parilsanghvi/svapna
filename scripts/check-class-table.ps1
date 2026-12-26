# Class table check (A2 T1): fails when crates/judge/data/classes.toml differs from the merge base's copy without a higher version; -Current and -Previous compare two files instead.
[CmdletBinding()]
param(
    [string]$Base = 'origin/prelive',
    [string]$Current,
    [string]$Previous
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

. (Join-Path $PSScriptRoot 'common.ps1')

$tablePath = 'crates/judge/data/classes.toml'

function Get-TableVersion([string]$Text) {
    $m = [regex]::Match($Text, '(?m)^version[ \t]*=[ \t]*([0-9]+)[ \t]*(#.*)?\r?$')
    if (-not $m.Success) { return $null }
    [long]$m.Groups[1].Value
}

if ($Current -or $Previous) {
    if (-not ($Current -and $Previous)) { Write-Host 'check-class-table: -Current and -Previous go together.'; exit 1 }
    $now = [System.IO.File]::ReadAllText($Current)
    $before = [System.IO.File]::ReadAllText($Previous)
}
else {
    $top = Invoke-NativeUtf8 'git' @('rev-parse', '--show-toplevel')
    if ($top.Code -ne 0) { Write-Host 'check-class-table: not inside a git work tree.'; exit 1 }
    $root = $top.Out.Trim()
    Set-Location -LiteralPath $root
    $mb = Invoke-NativeUtf8 'git' @('merge-base', 'HEAD', $Base)
    if ($mb.Code -ne 0) { Write-Host "check-class-table: no merge base with '$Base'."; exit 1 }
    $at = $mb.Out.Trim()
    $listed = Invoke-NativeUtf8 'git' @('ls-tree', '--name-only', $at, '--', $tablePath)
    if ($listed.Code -ne 0) { Write-Host 'check-class-table: git ls-tree failed.'; exit 1 }
    if ($listed.Out.Trim() -eq '') { Write-Host 'check-class-table: OK (no class table at the merge base).'; exit 0 }
    $old = Invoke-NativeUtf8 'git' @('show', "${at}:$tablePath")
    if ($old.Code -ne 0) { Write-Host 'check-class-table: git show failed.'; exit 1 }
    $before = $old.Out
    $now = [System.IO.File]::ReadAllText((Join-Path $root $tablePath))
}

$now = $now -replace "`r`n", "`n"
$before = $before -replace "`r`n", "`n"
if ($now.TrimEnd("`n") -ceq $before.TrimEnd("`n")) { Write-Host 'check-class-table: OK (unchanged).'; exit 0 }
$newVersion = Get-TableVersion $now
$oldVersion = Get-TableVersion $before
if ($null -eq $newVersion) { Write-Host "check-class-table: $tablePath has no integer version."; exit 1 }
if ($null -ne $oldVersion -and $newVersion -le $oldVersion) {
    Write-Host "check-class-table: $tablePath changed but its version stayed $newVersion (was $oldVersion); raise it."
    exit 1
}
Write-Host "check-class-table: OK (version $oldVersion to $newVersion)."
exit 0
