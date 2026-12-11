# On-demand P1.3 cases T-P1.3-74 to 76, and T-A2-01 for the A2 decide fixtures, in a throwaway repo under -WorkRoot; key-shaped strings are assembled at run time, never literals.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$WorkRoot
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = (& git -C $PSScriptRoot rev-parse --show-toplevel)
$repoRoot = "$repoRoot".Trim().Replace('/', '\')
if (-not (Test-Path -LiteralPath $WorkRoot)) { New-Item -ItemType Directory -Force -Path $WorkRoot | Out-Null }
$WorkRoot = (Resolve-Path -LiteralPath $WorkRoot).Path
if (($WorkRoot.TrimEnd('\') + '\').StartsWith($repoRoot.TrimEnd('\') + '\', [System.StringComparison]::OrdinalIgnoreCase)) { throw 'WorkRoot must be outside the repo.' }

$script:failures = New-Object System.Collections.Generic.List[string]
$script:passed = 0
function Test-Case([string]$Id, [string]$Title, [scriptblock]$Body) {
    $problems = @()
    try { $problems = @(& $Body | Where-Object { $null -ne $_ -and "$_" -ne '' }) }
    catch { $problems = @("exception: $($_.Exception.Message)") }
    if ($problems.Count -eq 0) { $script:passed++; Write-Host "PASS $Id $Title" }
    else { foreach ($p in $problems) { $script:failures.Add("$Id $Title : $p") }; Write-Host "FAIL $Id $Title" }
}

function Invoke-Git([string]$Dir, [string[]]$GitArgs) {
    $out = & git -C $Dir @GitArgs 2>&1
    if ($LASTEXITCODE -ne 0) { throw "git $($GitArgs -join ' ') failed: $out" }
}

# A throwaway repo with the fixture check in it.
function New-CheckRepo {
    $d = Join-Path $WorkRoot ('f3-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Force -Path (Join-Path $d 'scripts') | Out-Null
    Copy-Item -LiteralPath (Join-Path $repoRoot 'scripts\check-fixtures.ps1') -Destination (Join-Path $d 'scripts')
    Copy-Item -LiteralPath (Join-Path $repoRoot 'scripts\common.ps1') -Destination (Join-Path $d 'scripts')
    Copy-Item -LiteralPath (Join-Path $repoRoot '.gitattributes') -Destination $d
    Invoke-Git $d @('init', '-q')
    Invoke-Git $d @('config', 'user.email', 'test@example.invalid')
    Invoke-Git $d @('config', 'user.name', 'p13-test')
    New-Item -ItemType Directory -Force -Path (Join-Path $d 'crates\x\tests\fixtures') | Out-Null
    return $d
}

function Write-Fixture([string]$Repo, [string]$Name, [string]$Text) {
    $p = Join-Path $Repo "crates\x\tests\fixtures\$Name"
    [System.IO.File]::WriteAllText($p, $Text, (New-Object System.Text.UTF8Encoding $false))
}

# Runs the check in $Repo; returns @{ Code; Out }.
function Invoke-Check([string]$Repo, [switch]$Staged) {
    $argList = @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $Repo 'scripts\check-fixtures.ps1'))
    if ($Staged) { $argList += '-Staged' }
    Push-Location -LiteralPath $Repo
    try {
        $out = & powershell.exe @argList 2>&1 | ForEach-Object { "$_" }
        $code = $LASTEXITCODE
    }
    finally { Pop-Location }
    return @{ Code = $code; Out = ($out -join "`n") }
}

$alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-'
function New-KeyShaped([int]$TailLength) {
    $rng = New-Object System.Random
    $tail = -join (1..$TailLength | ForEach-Object { $alphabet[$rng.Next($alphabet.Length)] })
    return ('AI' + 'za' + $tail)
}
$digits = '1234' + '56789012'

$bad = [ordered]@{
    'key-35'          = "{`"chunks`": [`"data: {\`"x\`":\`"$(New-KeyShaped 35)\`"}`"]}"
    'key-36'          = "{`"m`": `"$(New-KeyShaped 36)`"}"
    'key-at-start'    = "$(New-KeyShaped 35) rest"
    'key-at-end'      = "start $(New-KeyShaped 35)"
    'key-in-header'   = "{`"headers`": [[`"x-k`", `"$(New-KeyShaped 35)`"]]}"
    'project-path'    = "{`"consumer`": `"projects/$digits`"}"
    'pn-number'       = "{`"project_number`": $digits}"
    'pn-string'       = "{`"project_number`": `"$digits`"}"
    'pn-camel'        = "{`"projectNumber`": 5}"
    'pn-escaped'      = "{`"m`": `"{\`"projectNumber\`":\`"$digits\`"}`"}"
}
$good = [ordered]@{
    'key-34'          = "{`"m`": `"$(New-KeyShaped 34)`"}"
    'lowercase'       = "{`"m`": `"aiza$('x' * 35)`"}"
    'placeholders'    = "{`"consumer`": `"projects/000000000000`", `"project_number`": `"0`", `"projectNumber`": 0, `"k`": `"REDACTED_API_KEY`"}"
    'named-project'   = "{`"m`": `"projects/my-project`"}"
}

Test-Case 'T-P1.3-74' 'the F3 patterns' {
    foreach ($name in $bad.Keys) {
        $repo = New-CheckRepo
        Write-Fixture $repo "synthetic-$name.json" $bad[$name]
        $r = Invoke-Check $repo
        if ($r.Code -ne 1) { "$name : expected a failure, got exit $($r.Code): $($r.Out)" }
    }
    foreach ($name in $good.Keys) {
        $repo = New-CheckRepo
        Write-Fixture $repo "synthetic-$name.json" $good[$name]
        $r = Invoke-Check $repo
        if ($r.Code -ne 0) { "$name : expected a pass, got exit $($r.Code): $($r.Out)" }
    }
}

Test-Case 'T-P1.3-75' 'check-fixtures names only file and line, and passes when clean' {
    $repo = New-CheckRepo
    $key = New-KeyShaped 35
    Write-Fixture $repo 'synthetic-clean.json' "{`"a`": 1}"
    $r = Invoke-Check $repo
    if ($r.Code -ne 0) { "clean set failed: $($r.Out)" }
    Write-Fixture $repo 'synthetic-bad.json' "line one`n{`"k`": `"$key`"}`n"
    $r = Invoke-Check $repo
    if ($r.Code -ne 1) { "bad set passed: $($r.Out)" }
    if ($r.Out -notmatch 'crates/x/tests/fixtures/synthetic-bad\.json:2') { "no file:line in: $($r.Out)" }
    if ($r.Out.Contains($key) -or $r.Out.Contains($key.Substring(4))) { 'the matching text was printed (V28)' }
    $ci = [System.IO.File]::ReadAllText((Join-Path $repoRoot 'scripts\ci.ps1'))
    if ($ci -notmatch 'check-fixtures\.ps1') { 'ci.ps1 does not run check-fixtures.ps1' }
}

Test-Case 'T-P1.3-76' 'the staged form checks staged content (V28)' {
    $repo = New-CheckRepo
    $key = New-KeyShaped 35
    $name = 'synthetic-staged.json'
    # Bad staged blob, clean working copy: blocked.
    Write-Fixture $repo $name "{`"k`": `"$key`"}"
    Invoke-Git $repo @('add', '--', "crates/x/tests/fixtures/$name")
    Write-Fixture $repo $name '{"k": "clean"}'
    $r = Invoke-Check $repo -Staged
    if ($r.Code -ne 1) { "bad staged blob passed: $($r.Out)" }
    # Clean staged blob, bad working copy: allowed.
    Invoke-Git $repo @('add', '--', "crates/x/tests/fixtures/$name")
    Write-Fixture $repo $name "{`"k`": `"$key`"}"
    $r = Invoke-Check $repo -Staged
    if ($r.Code -ne 0) { "clean staged blob failed: $($r.Out)" }
    $hook = [System.IO.File]::ReadAllText((Join-Path $repoRoot '.githooks\pre-commit'))
    if ($hook -notmatch 'check-fixtures\.ps1 -Staged') { 'the pre-commit hook does not run check-fixtures.ps1 -Staged' }
    # The fixture is -text in the throwaway repo too (F4).
    $attr = & git -C $repo check-attr text -- "crates/x/tests/fixtures/$name"
    if ("$attr" -notmatch 'text: unset') { "not -text: $attr" }
}

Test-Case 'T-A2-01' 'the F3 check covers crates/provider/tests/a2/fixtures/: the recorded A2 files pass, a planted key or project number in a body or a header value fails, naming file and line only (A2 F1)' {
    $a2 = 'crates\provider\tests\a2\fixtures'
    $src = Join-Path $repoRoot $a2
    $key = New-KeyShaped 35
    foreach ($name in @('decide-recorded-a0.json', 'strong-recorded-a0.json', 'synthetic-decide-401.json')) {
        $text = [System.IO.File]::ReadAllText((Join-Path $src $name))
        $plants = [ordered]@{
            'as recorded'           = @($text, 0)
            'a key in the body'     = @($text.Replace('"chunks": [', "`"chunks`": [`n      `"$key`","), 1)
            'a project in the body' = @($text.Replace('"chunks": [', "`"chunks`": [`n      `"projects/$digits`","), 1)
            'a key in a header'     = @(($text -replace '"headers": \[[^\]]*\]', "`"headers`": [[`"content-type`", `"$key`"]]"), 1)
        }
        foreach ($label in $plants.Keys) {
            $body = $plants[$label][0]
            $want = $plants[$label][1]
            if ($label -ne 'as recorded' -and $body -ceq $text) { "${name} ${label}: the plant changed nothing"; continue }
            $repo = New-CheckRepo
            $dir = Join-Path $repo $a2
            New-Item -ItemType Directory -Force -Path $dir | Out-Null
            [System.IO.File]::WriteAllText((Join-Path $dir $name), $body, (New-Object System.Text.UTF8Encoding $false))
            $r = Invoke-Check $repo
            if ($r.Code -ne $want) { "${name} ${label}: exit $($r.Code), expected ${want}: $($r.Out)" }
            if ($want -eq 1 -and $r.Out -notmatch ('crates/provider/tests/a2/fixtures/' + [regex]::Escape($name) + ':\d+')) { "${name} ${label}: no file:line in: $($r.Out)" }
            if ($r.Out.Contains($key) -or $r.Out.Contains($digits)) { "${name} ${label}: the matching text was printed (V28)" }
        }
    }
}

Write-Host ''
Write-Host "p1.3-on-demand: $script:passed passed, $($script:failures.Count) failed."
foreach ($f in $script:failures) { Write-Host "  $f" }
if ($script:failures.Count -gt 0) { exit 1 }
exit 0
