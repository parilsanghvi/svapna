<#
.SYNOPSIS
    The fixture check (P1.3 F3, V28): fails if any recorded-response fixture
    holds a Google API key, a real-looking project path or a project number,
    since the repo is public. Run by scripts/ci.ps1 on every fixture in the
    working tree, and by the pre-commit hook (-Staged) on the staged content
    of staged fixtures.

.DESCRIPTION
    A fixture is any file under a `fixtures/` folder anywhere in the repo.
    A file fails if it contains:
      - a Google API key pattern: `AIza` followed by 35 characters from
        [0-9A-Za-z_-];
      - `projects/` followed by digits other than the placeholder
        000000000000;
      - a `project_number` or `projectNumber` value other than the
        placeholder 0 (in JSON, escaped JSON or message text).
    Only the file and line of each finding are printed, never the matching
    text (V28).

    Run locally with:
      powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-fixtures.ps1 [-Staged]
#>
[CmdletBinding()]
param(
    [switch]$Staged
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

. (Join-Path $PSScriptRoot 'common.ps1')

$top = Invoke-NativeUtf8 'git' @('rev-parse', '--show-toplevel')
if ($top.Code -ne 0) { Write-Host 'check-fixtures: not inside a git work tree.'; exit 1 }
$root = $top.Out.Trim()
Set-Location -LiteralPath $root

$fixturePath = '(^|/)fixtures/'

# The F3 patterns. Each match is checked by its rule below.
$keyPattern = 'AIza[0-9A-Za-z_-]{35}'
$projectPattern = 'projects/([0-9]+)'
$numberPattern = '(?<![A-Za-z0-9_])(?:project_number|projectNumber)["''\\]*\s*[:=]\s*\\?["'']?([^"''\\,}\]\s]*)'

function Get-LineNumber([string]$Text, [int]$Index) {
    ($Text.Substring(0, $Index) -split "`n").Count
}

# The line numbers of every finding in one file's text.
function Get-Finding([string]$Text) {
    $lines = New-Object System.Collections.Generic.List[int]
    foreach ($m in [regex]::Matches($Text, $keyPattern)) {
        $lines.Add((Get-LineNumber $Text $m.Index))
    }
    foreach ($m in [regex]::Matches($Text, $projectPattern)) {
        if ($m.Groups[1].Value -cne '000000000000') { $lines.Add((Get-LineNumber $Text $m.Index)) }
    }
    foreach ($m in [regex]::Matches($Text, $numberPattern)) {
        if ($m.Groups[1].Value -cne '0') { $lines.Add((Get-LineNumber $Text $m.Index)) }
    }
    @($lines | Sort-Object -Unique)
}

if ($Staged) {
    try { $paths = Get-GitRecords @('diff', '--cached', '--name-only', '--diff-filter=ACMR', '-z') }
    catch { Write-Host "check-fixtures: $($_.Exception.Message)"; exit 1 }
}
else {
    try { $paths = Get-GitRecords @('ls-files', '-z', '--cached', '--others', '--exclude-standard') }
    catch { Write-Host "check-fixtures: $($_.Exception.Message)"; exit 1 }
}
$paths = @($paths | Where-Object { $_ -match $fixturePath })

$problems = New-Object System.Collections.Generic.List[string]
$count = 0
foreach ($path in $paths) {
    if ($Staged) {
        # The staged content, not the working copy (V28).
        $r = Invoke-NativeUtf8 'git' @('cat-file', 'blob', ":$path")
        if ($r.Code -ne 0) { Write-Host "check-fixtures: could not read the staged content of $path."; exit 1 }
        $text = $r.Out
    }
    else {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { continue }
        $text = [System.IO.File]::ReadAllText((Join-Path $root $path))
    }
    $count++
    foreach ($line in (Get-Finding $text)) {
        $problems.Add("${path}:${line}")
    }
}

if ($problems.Count -gt 0) {
    Write-Host 'Fixture check failed (F3). These lines hold a key-shaped string, a real-looking project path or a project number; the text is not shown:'
    $problems | ForEach-Object { Write-Host "  $_" }
    Write-Host 'Re-record with svapna-record-fixture (it scrubs them) or replace them with the placeholders of P1.3 V23.'
    exit 1
}
$what = if ($Staged) { 'staged fixtures' } else { 'fixtures' }
Write-Host "fixture check: OK ($count $what)."
exit 0
