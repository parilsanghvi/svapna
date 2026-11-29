<#
.SYNOPSIS
    On-demand check for P1.0 N1 and C14: commits whose subject starts with
    `code:` contain no Rust or TypeScript test content, and code changes are
    in commits prefixed `code:` or `tests:`.

      powershell -NoProfile -ExecutionPolicy Bypass -File scripts/tests/commits-check.ps1 [-Base main]

.DESCRIPTION
    Looks at the commits in Base..HEAD. Commits with other prefixes (for
    example `spec:`) are allowed only if they touch nothing outside docs/.
    Exits 1 on any problem.
#>
[CmdletBinding()]
param([string]$Base = 'main')

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()
Set-Location -LiteralPath $root

$problems = New-Object System.Collections.Generic.List[string]
$commits = @(& git rev-list --reverse "$Base..HEAD")
if ($LASTEXITCODE -ne 0) { Write-Host "commits-check: git rev-list $Base..HEAD failed."; exit 1 }

$testPath = '(^|/)(tests|benches|__tests__)/|\.(test|spec)\.(ts|tsx|js|jsx)$'
$testText = '(?m)^\+.*(#\[test\]|#\[cfg\(test\)\]|#\[tokio::test\]|\b(describe|it|test)\s*\(\s*["''`])'

foreach ($sha in $commits) {
    $subject = "$(& git log -1 --format=%s $sha)".Trim()
    $files = @(& git diff-tree --no-commit-id --name-only -r $sha)
    $short = $sha.Substring(0, 7)
    if ($subject -match '^code:') {
        foreach ($f in $files) { if ($f -match $testPath) { $problems.Add("${short} '$subject' adds test file $f (N1)") } }
        $code = @($files | Where-Object { $_ -match '\.(rs|ts|tsx|js|jsx)$' })
        if ($code.Count) {
            $diff = (& git show --format= $sha -- @code) -join "`n"
            foreach ($m in [regex]::Matches($diff, $testText)) { $problems.Add("${short} '$subject' adds test code: $($m.Value.Trim()) (N1)") }
        }
    }
    elseif ($subject -match '^tests:') { }
    else {
        $outside = @($files | Where-Object { $_ -notmatch '^docs/' })
        if ($outside.Count) { $problems.Add("${short} '$subject' changes $($outside -join ', ') without a code: or tests: prefix (C14)") }
    }
    Write-Host "  $short $subject ($($files.Count) files)"
}

if ($problems.Count) {
    Write-Host 'commits-check: FAIL'
    $problems | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "commits-check: OK ($($commits.Count) commits in $Base..HEAD)."
exit 0
