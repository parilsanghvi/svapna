# On-demand check for P1.0 N1, C14: `code:` commits hold no test content, code changes are in `code:` or `tests:` commits, other prefixes touch only docs/.
[CmdletBinding()]
param([string]$Base = 'origin/prelive')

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
