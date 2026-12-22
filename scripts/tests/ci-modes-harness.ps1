# On-demand harness for P1.0 C24: ci.ps1 changed and advisories modes on seeded commits, checking which steps ran; -Offline skips network cases.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$WorkRoot,
    [string[]]$Only = @(),
    [switch]$Offline,
    [switch]$ShimBuilds,
    [ValidateSet('none', 'trimmed')][string]$Preset = 'none'
)

. (Join-Path $PSScriptRoot 'harness-common.ps1')

if (-not (Test-Path -LiteralPath $WorkRoot)) { New-Item -ItemType Directory -Force -Path $WorkRoot | Out-Null }
$WorkRoot = (Resolve-Path -LiteralPath $WorkRoot).Path
if ($WorkRoot.StartsWith($repoRoot, [System.StringComparison]::OrdinalIgnoreCase)) { throw 'WorkRoot must be outside the repo.' }

# -Only may arrive as one comma-separated string when run with -File.
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
# -Preset trimmed: the real-build cases alone, or with -ShimBuilds the cases whose builds can be shimmed.
if ($Preset -eq 'trimmed') { $Only = if ($ShimBuilds) { @('T-P1.0-88', 'T-P1.0-90a', 'T-P1.0-91', 'T-P1.0-92', 'T-P1.0-93', 'T-P1.0-94', 'T-P1.0-95', 'T-P1.0-96', 'T-P1.0-98a', 'T-P1.0-99', 'T-P1.0-99d', 'T-P1.0-100c', 'T-P1.0-102a', 'T-P1.0-102c') } else { @('T-P1.0-113') } }
if ($ShimBuilds) { Install-BuildShims $WorkRoot }
function Select-Case([string]$Id) { $Only.Count -eq 0 -or $Only -contains $Id }

$summaryFile = Join-Path $WorkRoot 'step-summary.md'

# Runs ci.ps1 and returns @{ Code; Text; Ran; Skipped; Summary; Secs }.
function Invoke-CiMode([string]$Dir, [string[]]$CiArgs, [hashtable]$Env = @{}) {
    if (Test-Path -LiteralPath $summaryFile) { Remove-Item -LiteralPath $summaryFile -Force }
    $e = @{ GITHUB_STEP_SUMMARY = $summaryFile }
    foreach ($k in $Env.Keys) { $e[$k] = $Env[$k] }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $r = Invoke-Cmd powershell.exe (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/ci.ps1') + $CiArgs) -WorkDir $Dir -Env $e
    Register-CiRun $r.Text
    $secs = [int]$clock.Elapsed.TotalSeconds
    $ran = @([regex]::Matches($r.Text, '(?m)^==> (.+?)\s*$') | ForEach-Object { $_.Groups[1].Value })
    $skipped = @([regex]::Matches($r.Text, '(?m)^--- skipped: (.+?) \(') | ForEach-Object { $_.Groups[1].Value })
    $summary = if (Test-Path -LiteralPath $summaryFile) { [System.IO.File]::ReadAllText($summaryFile) } else { '' }
    [pscustomobject]@{ Code = $r.Code; Text = $r.Text; Ran = $ran; Skipped = $skipped; Summary = $summary; Secs = $secs }
}
function Invoke-Changed([string]$Dir, [string]$BaseSha, [hashtable]$Env = @{}) {
    Invoke-CiMode $Dir @('-Mode', 'changed', '-Base', $BaseSha, '-AppBuild', 'debug') $Env
}
function Test-Ran($r, [string]$Pattern) { [bool]($r.Ran | Where-Object { $_ -match $Pattern }) }

# Step-name patterns.
$S = @{
    lint = '^lint policy check$'; pnpm = '^pnpm install'; static = '^test agent static checks$'
    audit = '^pnpm audit'; licences = '^npm licences'; prettier = '^prettier --check'; eslint = '^eslint'
    tsc = '^tsc --noEmit$'; vitest = '^vitest run$'; vite = '^vite build$'; fmt = '^cargo fmt --check$'
    clippy = '^cargo clippy$'; test = '^(cargo test|test \S+/\S+$)'; types = '^scripts/gen-types\.ps1'; deny = '^cargo deny$'
    advisories = '^cargo deny check advisories$'; appDebug = '^tauri build --debug --no-bundle$'; appRelease = '^tauri build --no-bundle$'
    devtools = '^cargo clippy \(svapna-provider, devtools\)$'
    clean = '^clean tree$'
}
function Assert-Mode($r, [bool]$Pass, [string[]]$Must = @(), [string[]]$MustNot = @(), [string]$FailAt = '', [string[]]$Text = @()) {
    $tail = Get-Tail $r.Text 15
    if ($Pass -and $r.Code -ne 0) { "ci.ps1 failed (exit $($r.Code)); tail:`n      | $tail" }
    if (-not $Pass -and $r.Code -eq 0) { 'ci.ps1 passed; a failure was expected' }
    foreach ($k in $Must) { if (-not (Test-Ran $r $S[$k])) { "step '$k' did not run (ran: $($r.Ran -join '; '))" } }
    foreach ($k in $MustNot) { if (Test-Ran $r $S[$k]) { "step '$k' ran but should have been skipped" } }
    if ($FailAt) {
        $last = if ($r.Ran.Count) { $r.Ran[-1] } else { '<none>' }
        if ($last -notmatch $S[$FailAt]) { "failed at '$last', expected '$FailAt'; tail:`n      | $tail" }
    }
    foreach ($t in $Text) { if ($r.Text -notmatch $t) { "output lacks /$t/" } }
}
function Save-Seed([string]$Dir, [string]$Msg = 'seed') {
    $null = Invoke-Git $Dir @('add', '-A')
    $x = Invoke-Git $Dir @('commit', '--no-verify', '-q', '-m', $Msg)
    if ($x.Code -ne 0) { throw "seed commit failed: $($x.Text)" }
}
function Edit-Text([string]$Path, [string]$From, [string]$To) {
    $t = [System.IO.File]::ReadAllText($Path)
    if ($t.IndexOf($From) -lt 0) { throw "anchor not found in ${Path}: $From" }
    Write-Utf8 $Path ($t.Replace($From, $To))
}
# C24.2a: the crates a change to $Names tests and the scoped steps it needs, from the clone's own cargo metadata (all kinds for tests and devtools, normal and build edges for the app).
function Get-Expected([string[]]$Names) {
    $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
    $ws = @($meta.packages | ForEach-Object { $_.name })
    $close = {
        param([bool]$NormalOnly)
        $set = New-Object System.Collections.Generic.HashSet[string]
        foreach ($n in $Names) { [void]$set.Add($n) }
        do {
            $grew = $false
            foreach ($q in $meta.packages) {
                if ($set.Contains($q.name)) { continue }
                foreach ($d in $q.dependencies) { if ($ws -contains $d.name -and $set.Contains($d.name) -and -not ($NormalOnly -and $d.kind -eq 'dev')) { [void]$set.Add($q.name); $grew = $true; break } }
            }
        } while ($grew)
        @($set | Sort-Object)
    }
    $all = & $close $false
    $normal = & $close $true
    $must = @(); $mustNot = @()
    if ($all -contains 'svapna-provider') { $must += 'devtools' } else { $mustNot += 'devtools' }
    if ($normal -contains 'svapna-app') { $must += 'appDebug' } else { $mustNot += 'appDebug' }
    @{ All = $all; Must = $must; MustNot = $mustNot }
}
# C24.20: the crate/target pairs the one cargo test --no-run step names, or $null when there was none.
function Get-RunList($r) {
    $m = [regex]::Match($r.Text, '(?m)^==> cargo test --no-run \(([^)]*)\)\s*$')
    if (-not $m.Success) { return $null }
    , @($m.Groups[1].Value -split ',\s*' | Where-Object { $_ })
}
# C24.18: the scanner pairs a change may add outside the changed crates.
$scannerPairs = @('svapna-policy/a1', 'svapna-provider/p1_3', 'svapna-provider/a2')
function Get-TestListProblems($r, [string[]]$Names) {
    $e = Get-Expected $Names
    $pairs = Get-RunList $r
    if ($null -eq $pairs) { "expected one 'cargo test --no-run' step for $($e.All -join ', ')"; return }
    $crates = @($pairs | ForEach-Object { ($_ -split '/', 2)[0] } | Sort-Object -Unique)
    foreach ($n in $e.All) { if ($crates -cnotcontains $n) { "C24.20: $n (changed, or a dependent) runs no binary: '$($pairs -join ', ')'" } }
    foreach ($p in $pairs) { if ($e.All -cnotcontains ($p -split '/', 2)[0] -and $scannerPairs -cnotcontains $p) { "C24.18: $p runs, though its crate is not changed, not a dependent and it is no scanner" } }
}
function Assert-Scoped($r, [string[]]$Names, [switch]$NoTestList) {
    $e = Get-Expected $Names
    $pairs = Get-RunList $r
    $must = @($e.Must)
    $mustNot = @($e.MustNot)
    # C24.18: a selected svapna-provider pair (a scanner of manifests) also runs devtools clippy.
    if ($null -ne $pairs -and @($pairs | Where-Object { $_.StartsWith('svapna-provider/') }).Count) { $must = @($must + 'devtools' | Select-Object -Unique); $mustNot = @($mustNot | Where-Object { $_ -ne 'devtools' }) }
    foreach ($k in $must) { if (-not (Test-Ran $r $S[$k])) { "C24.2a: '$k' did not run for a change to $($Names -join ', ')" } }
    foreach ($k in $mustNot) { if (Test-Ran $r $S[$k]) { "C24.2a: '$k' ran for a change to $($Names -join ', ')" } }
    if (-not $NoTestList) { Get-TestListProblems $r $Names }
}

$rustAll = @('lint', 'fmt', 'clippy', 'test', 'vite')
$scopedAll = @('appDebug', 'devtools')
$rustAny = $rustAll + $scopedAll
$frontAll = @('prettier', 'eslint', 'tsc', 'vitest', 'vite')
$noDeps = @('audit', 'licences', 'deny')

Write-Host "==> ci modes harness: cloning $repoRoot into $WorkRoot"
$c = New-ScratchClone $WorkRoot 'modes'
# Uncommitted test changes are what static.ps1 runs; product code stays as committed.
Copy-Item -Path (Join-Path $repoRoot 'scripts/tests/*') -Destination (Join-Path $c 'scripts/tests') -Force
if ((Invoke-Git $c @('status', '--porcelain')).Text.Trim()) { Save-Seed $c 'tests: working-tree copy of scripts/tests' }
$base = Get-Head $c
Write-Host "    base commit $base"
# C24.3a: a plain comment is comment-only now, so a real Rust change adds code.
$realRs = "`n/// Harness: a real change.`npub const HARNESS_CHANGE: u8 = 1;`n"
$failingTest = "`n#[cfg(test)]`nmod harness_tests {`n    #[test]`n    fn fails() {`n        assert_eq!(std::hint::black_box(1), 2);`n    }`n}`n"

# Warm-up build so the timed cases below are warm like a cached PR run.
if ($Only.Count -eq 0) {
    Reset-Clone $c $base
    Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $realRs
    Save-Seed $c
    $null = Invoke-Changed $c $base
}

# C24.18: formatting and comment seeds live outside crates/, whose .rs and .md files svapna-policy's a1 scans even for formatting.
$appLib = 'app/src-tauri/src/lib.rs'
$appAnchor = 'fn app_version() -> BuildVersion {'

$cases = @(
    @('T-P1.0-89a', 'docs-only change under docs/', { Write-Utf8 (Join-Path $c 'docs/harness-note.md') "# Note`n" }, $true, @('pnpm', 'static', 'clean'), (@('lint') + $rustAny + $frontAll + $noDeps + @('types')), ''),
    @('T-P1.0-89b', 'docs-only change to the root README.md', { Add-Utf8 (Join-Path $c 'README.md') "`nHarness line.`n" }, $true, @('static', 'clean'), (@('lint') + $rustAny + $frontAll + $noDeps), ''),
    @('T-P1.0-90a', 'Markdown inside a crate is Rust code', { Write-Utf8 (Join-Path $c 'crates/store/NOTES.md') "# Notes`n" }, $true, $rustAll, ($frontAll[0..3] + $noDeps), ''),
    @('T-P1.0-90b', 'Markdown under app/ is frontend code', { Write-Utf8 (Join-Path $c 'app/NOTES.md') "# Notes`n" }, $true, $frontAll, (@('lint', 'fmt', 'clippy', 'test') + $scopedAll + $noDeps), ''),
    @('T-P1.0-91', 'a .github/ change is class ci: static and clean-tree checks only, flagged in the summary (C24.14, C24.5)', { Add-Utf8 (Join-Path $c '.github/workflows/ci.yml') "# harness comment`n" }, $true, @('static', 'clean'), (@('lint', 'appRelease', 'types') + $rustAny + $frontAll + $noDeps), ''),
    @('T-P1.0-275h', 'a CI-only change (scripts/): static and clean-tree checks only, no cargo clippy, test or build (C24.14)', { Write-Utf8 (Join-Path $c 'scripts/harness-note.txt') "harness`n" }, $true, @('static', 'clean'), (@('lint', 'appRelease', 'types') + $rustAny + $frontAll + $noDeps), ''),
    @('T-P1.0-92', 'unclassified file fails closed (everything)', { Write-Utf8 (Join-Path $c 'NOTES.txt') "notes`n" }, $true, (@('lint', 'audit', 'licences', 'types', 'deny') + $rustAny + $frontAll), @(), ''),
    @('T-P1.0-94', 'leaf crate change: Rust steps, that crate tested only', { Add-Utf8 (Join-Path $c 'crates/policy/src/lib.rs') $realRs }, $true, $rustAll, ($frontAll[0..3] + $noDeps + @('types')), ''),
    @('T-P1.0-96', 'Tauri crate change: Rust steps, debug build', { Add-Utf8 (Join-Path $c 'app/src-tauri/src/lib.rs') $realRs }, $true, $rustAll, ($noDeps + @('appRelease')), ''),
    @('T-P1.0-97a', 'frontend change: frontend steps only', { Add-Utf8 (Join-Path $c 'app/src/main.tsx') "`n// harness: a real change`n" }, $true, $frontAll, (@('lint', 'fmt', 'clippy', 'test') + $scopedAll + $noDeps + @('types')), ''),
    @('T-P1.0-97b', 'frontend ESLint failure fails in changed mode', { Write-Utf8 (Join-Path $c 'app/src/bad.ts') "export {};`nfetch(`"x`");`n" }, $false, @(), @(), 'eslint'),
    @('T-P1.0-98a', 'protocol change: Rust, types freshness and frontend', { Add-Utf8 (Join-Path $c 'crates/protocol/src/lib.rs') $realRs }, $true, ($rustAll + $frontAll + @('types')), $noDeps, ''),
    @('T-P1.0-98b', 'orphaned generated file fails at the freshness check', { Write-Utf8 (Join-Path $c 'app/src/generated/Orphan.ts') "export type Orphan = { a: string };`n" }, $false, @('types'), @(), 'types'),
    @('T-P1.0-99d', 'crate manifest change runs cargo deny', { Edit-Text (Join-Path $c 'crates/store/Cargo.toml') "publish.workspace = true" "publish.workspace = true`ndescription = `"harness`"" }, $true, ($rustAll + @('deny')), @('audit', 'licences'), ''),
    @('T-P1.0-100b', 'Rust file misformatted only: fmt runs and fails, nothing else', { }, $false, @('fmt'), (@('lint', 'clippy', 'test') + $scopedAll), 'fmt'),
    @('T-P1.0-101b', 'TS file misformatted only: Prettier runs and fails, nothing else', { $p = Join-Path $c 'app/src/main.tsx'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p).Replace('const root = ', 'const root =   ')) }, $false, @('prettier'), @('eslint', 'tsc', 'vitest', 'lint', 'clippy'), 'prettier'),
    @('T-P1.0-102a', 'whitespace-only change to a crate Cargo.toml is not formatting-only', { $p = Join-Path $c 'crates/store/Cargo.toml'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p).Replace('[lints]', "`n[lints]")) }, $true, ($rustAll + @('deny')), @(), ''),
    @('T-P1.0-102c', 'a fixture under tests/fixtures is never formatting-only', { }, $true, $rustAll, @(), ''),
    @('T-P1.0-103', 'mixed: formatting-only Rust plus a frontend change', { }, $true, (@('fmt') + $frontAll), @('clippy', 'test', 'lint'), ''),
    @('T-P1.0-116a', 'icon under app/src-tauri (assets): static checks only, no Rust steps (C24.8)', { [System.IO.File]::AppendAllText((Join-Path $c 'app/src-tauri/icons/icon.ico'), ' ') }, $true, @('static', 'clean'), (@('lint', 'appRelease') + $rustAny + $frontAll + $noDeps + @('types')), ''),
    @('T-P1.0-116b', 'image under app/src (assets): frontend steps, never Rust (C24.8)', { [System.IO.File]::WriteAllBytes((Join-Path $c 'app/src/harness.PNG'), [byte[]](137, 80, 78, 71, 13, 10, 26, 10)) }, $true, $frontAll, (@('lint', 'fmt', 'clippy', 'test') + $scopedAll + $noDeps + @('types')), ''),
    @('T-P1.0-114a', 'misformatted Rust with a real change fails at fmt', { Add-Utf8 (Join-Path $c 'crates/protocol/src/lib.rs') "`nfn   x( ){}`n" }, $false, @(), @(), 'fmt'),
    @('T-P1.0-114b', 'clippy pedantic warning fails at clippy', { Add-Utf8 (Join-Path $c 'crates/policy/src/lib.rs') "`n/// Seed.`n#[must_use]`npub fn truncate() -> u8 {`n    let x = std::hint::black_box(300_u32);`n    x as u8`n}`n" }, $false, @(), @(), 'clippy'),
    @('T-P1.0-114c', 'failing test in the changed crate fails at cargo test', { Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $failingTest }, $false, @(), @(), 'test'),
    @('T-P1.0-114d', 'TS type error fails at tsc', { Write-Utf8 (Join-Path $c 'app/src/bad-type.ts') "export const n: number = `"x`";`n" }, $false, @(), @(), 'tsc'),
    @('T-P1.0-114e', 'failing Vitest test fails at vitest (with --passWithNoTests removed, C19)', { Remove-PassWithNoTests $c; Write-Utf8 (Join-Path $c 'app/src/fail.test.ts') "import { expect, test } from `"vitest`";`n`ntest(`"fails`", () => {`n  expect(1).toBe(2);`n});`n" }, $false, @(), @(), 'vitest'),
    @('T-P1.0-114f', 'Prettier-failing new TS file fails at prettier', { Write-Utf8 (Join-Path $c 'app/src/ugly.ts') "export const a = {b:1};`n" }, $false, @(), @(), 'prettier')
)

foreach ($k in $cases) {
    if (-not (Select-Case $k[0])) { continue }
    # These cases run no cargo clippy, test or build, so the shim log stays empty under -ShimBuilds.
    $noShim = $k[0] -in @('T-P1.0-89a', 'T-P1.0-89b', 'T-P1.0-91', 'T-P1.0-116a', 'T-P1.0-275h')
    Test-Case $k[0] "changed mode: $($k[1])" -NoShimNeeded:$noShim {
        Reset-Clone $c $base
        $seedBase = $base
        if ($k[0] -eq 'T-P1.0-102c') {
            # A fixture .rs file whose change is whitespace-only.
            Write-Utf8 (Join-Path $c 'crates/policy/tests/fixtures/sample.rs') "fn main() {}`n"
            Write-Utf8 (Join-Path $c 'crates/policy/tests/fixture_holder.rs') "//! Holds the fixture folder.`n"
            Save-Seed $c 'fixture base'
            $seedBase = Get-Head $c
            Write-Utf8 (Join-Path $c 'crates/policy/tests/fixtures/sample.rs') "fn   main() {}`n"
        }
        elseif ($k[0] -eq 'T-P1.0-100b') {
            $p = Join-Path $c $appLib
            Add-Utf8 $p "`n/// Seed.`n#[must_use]`npub fn one() -> u8 {`n    1`n}`n"
            Save-Seed $c 'formatted base'
            $seedBase = Get-Head $c
            Write-Utf8 $p ([System.IO.File]::ReadAllText($p).Replace('pub fn one() -> u8 {', 'pub fn one()->u8{'))
        }
        elseif ($k[0] -eq 'T-P1.0-103') {
            $p = Join-Path $c $appLib
            Add-Utf8 $p "`n/// Seed.`n#[must_use]`npub fn one() -> u8 {`n    1`n}`n"
            Save-Seed $c 'formatted base'
            $seedBase = Get-Head $c
            Write-Utf8 $p ([System.IO.File]::ReadAllText($p).Replace('pub fn one() -> u8 {', 'pub fn one()->u8{'))
            Add-Utf8 (Join-Path $c 'app/src/main.tsx') "`n// harness: a real change`n"
        }
        else { & $k[2] }
        Save-Seed $c
        if ($ShimBuilds -and $k[0] -eq 'T-P1.0-114c') { Set-ShimFailures @('svapna-store') }
        $shimBefore = if ($ShimBuilds) { Get-ShimLineCount } else { 0 }
        $r = Invoke-Changed $c $seedBase
        if ($k[0] -eq 'T-P1.0-103') {
            # Reformatted wrongly on purpose (fmt fails); what matters is that clippy and test did not run.
            Assert-Mode $r $false @('fmt', 'prettier', 'eslint') @('clippy', 'test', 'lint') 'fmt'
            if ($r.Text -notmatch '\[Rust, formatting only\]') { 'the Rust file was not classified as formatting only' }
        }
        else { Assert-Mode $r $k[3] $k[4] $k[5] $k[6] }
        $crateOf = @{ 'T-P1.0-90a' = 'svapna-store'; 'T-P1.0-94' = 'svapna-policy'; 'T-P1.0-96' = 'svapna-app'; 'T-P1.0-98a' = 'svapna-protocol'; 'T-P1.0-99d' = 'svapna-store'; 'T-P1.0-102a' = 'svapna-store'; 'T-P1.0-102c' = 'svapna-policy' }
        if ($crateOf.ContainsKey($k[0])) { Assert-Scoped $r @($crateOf[$k[0]]) }
        if ($k[0] -eq 'T-P1.0-92') {
            # C24.2 with C24.12, C24.20: every crate runs from one build, and changed mode leaves the daily tier out as for any other change.
            $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
            $want = (@($meta.packages | ForEach-Object { [string]$_.name } | Sort-Object) -join ', ')
            $pairs = Get-RunList $r
            $got = if ($null -ne $pairs) { (@($pairs | ForEach-Object { ($_ -split '/', 2)[0] } | Sort-Object -Unique) -join ', ') } else { '' }
            if ($got -cne $want) { "every crate did not run from one build: '$got', expected '$want'" }
            foreach ($t in @('svapna-agent: p2_2, p2_8', 'svapna-daemon: p2_5')) { if ($r.Text -notmatch ('(?m)^--- skipped: cargo test \(' + [regex]::Escape($t) + '\) \(daily tier, C24\.12\)')) { "the daily tier ($t) was not left out as in any changed-mode run" } }
            foreach ($t in @('svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-daemon/p2_5')) { if (@($pairs) -ccontains $t) { "the daily-tier target $t ran" } }
            foreach ($t in @('svapna-agent/p1_4', 'svapna-daemon/p2_2')) { if (@($pairs) -cnotcontains $t) { "agent and daemon did not run their other test targets ($t)" } }
        }
        if ($k[0] -eq 'T-P1.0-102c' -and $r.Text -match '\[Rust, formatting only\]') { 'the fixture change was treated as formatting only' }
        if ($k[0] -eq 'T-P1.0-91') {
            if ($r.Summary -notmatch '\.github/') { 'the job summary does not flag the .github/ change (C24.5)' }
            if ($r.Summary -notmatch '(?i)warning') { 'the .github/ flag is not a warning in the summary' }
        }
        if ($k[0] -in @('T-P1.0-91', 'T-P1.0-275h')) {
            $file = if ($k[0] -eq 'T-P1.0-91') { '.github/workflows/ci.yml' } else { 'scripts/harness-note.txt' }
            if ($r.Summary -notmatch ('\| `' + [regex]::Escape($file) + '` \| \w+ \| ci \|')) { "the summary does not list $file as class ci (C24.14)" }
            if ($r.Text -match '(?m)^==> (cargo (clippy|test|build)|tauri build)') { 'a cargo clippy, test or build or the app build ran (C24.14)' }
            if ($ShimBuilds -and (Get-ShimLineCount) -ne $shimBefore) { 'the build shims logged a cargo or tauri call (C24.14)' }
        }
        if ($k[0] -eq 'T-P1.0-89a') {
            if ($r.Summary -notmatch '\| skipped \|') { 'the job summary lists no skipped steps (C24.5)' }
            if ($r.Summary -notmatch 'no Rust or workspace-wide change') { 'the job summary gives no reason for a skipped step' }
            if ($r.Summary -match '\.github/') { 'the summary flags .github/ although nothing there changed' }
            Write-Host "    docs-only run took $($r.Secs) s (coder measured about 2 s)"
        }
        if ($k[0] -in @('T-P1.0-94', 'T-P1.0-97a')) { Write-Host "    run took $($r.Secs) s" }
        if ($k[0] -eq 'T-P1.0-94' -and ($r.Summary -notmatch 'svapna-provider is not changed' -or $r.Summary -notmatch 'svapna-app is not changed')) { 'T-P1.0-151: the summary does not say why devtools and the app build were skipped' }
        if ($k[0] -eq 'T-P1.0-92') {
            $ai = [array]::IndexOf($r.Ran, 'tauri build --debug --no-bundle')
            foreach ($d in @('audit', 'licences', 'deny')) {
                $di = @(for ($i = 0; $i -lt $r.Ran.Count; $i++) { if ($r.Ran[$i] -match $S[$d]) { $i } })
                if ($ai -lt 0 -or ($di.Count -and $di[0] -lt $ai)) { "T-P1.0-121: '$d' ran before the app build (C24.4b)" }
            }
        }
    }
}

if (Select-Case 'T-P1.0-95') {
    Test-Case 'T-P1.0-95' 'reverse dependencies are tested; unrelated crates are not (C24.2)' {
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/daemon/src/main.rs') $failingTest
        Save-Seed $c 'failing test in svapna-daemon'
        $b2 = Get-Head $c
        Add-Utf8 (Join-Path $c 'crates/ipc/src/lib.rs') $realRs
        Save-Seed $c
        # Under the shims the planted test never runs, so the shim fails svapna-daemon's tests instead.
        if ($ShimBuilds) { Set-ShimFailures @('svapna-daemon') }
        $r = Invoke-Changed $c $b2
        if ($ShimBuilds) { Set-ShimFailures }
        foreach ($p in (Assert-Mode $r $false @() @() 'test')) { "(a) ipc change: $p" }
        foreach ($p in (Get-TestListProblems $r @('svapna-ipc'))) { "(a) $p" }
        Reset-Clone $c $b2
        Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $realRs
        Save-Seed $c
        $r = Invoke-Changed $c $b2
        foreach ($p in (Assert-Mode $r $true $rustAll @())) { "(b) store change: $p" }
        foreach ($p in (Assert-Scoped $r @('svapna-store'))) { "(b) $p" }
        Reset-Clone $c $b2
        Add-Utf8 (Join-Path $c 'crates/winsys/src/lib.rs') $realRs
        Save-Seed $c
        $r = Invoke-Changed $c $b2
        foreach ($p in (Assert-Scoped $r @('svapna-winsys'))) { "(c) winsys change: $p" }
        if (-not (Test-Ran $r $S.appDebug)) { '(c) a winsys change did not build the app (C24.2a: winsys reaches svapna-app through svapna-ipc)' }
    }
}

if (Select-Case 'T-P1.0-100a') {
    Test-Case 'T-P1.0-100a' 'formatting fix only (Rust): only fmt runs, and passes (C24.3)' {
        Reset-Clone $c $base
        $p = Join-Path $c $appLib
        Add-Utf8 $p "`n/// Seed.`n#[must_use]`npub fn one()->u8{1}`n"
        Save-Seed $c 'misformatted base'
        $b2 = Get-Head $c
        $r0 = Invoke-Cmd rustfmt @('--edition', '2024', $appLib) -WorkDir $c
        if ($r0.Code -ne 0) { "rustfmt failed: $($r0.Text)"; return }
        Save-Seed $c 'format fix'
        $r = Invoke-Changed $c $b2
        Assert-Mode $r $true @('fmt') (@('lint', 'clippy', 'test', 'vite') + $scopedAll)
        if ($r.Text -notmatch '\[Rust, formatting only\]') { 'not classified as formatting only' }
    }
}
if (Select-Case 'T-P1.0-100c') {
    Test-Case 'T-P1.0-100c' 'whitespace inside a string literal is a real change (C24.3)' {
        Reset-Clone $c $base
        $p = Join-Path $c 'crates/policy/src/lib.rs'
        Add-Utf8 $p "`n/// Seed.`n#[must_use]`npub fn s() -> &'static str {`n    `"a b`"`n}`n"
        Save-Seed $c 'string base'
        $b2 = Get-Head $c
        Edit-Text $p '"a b"' '"a  b"'
        Save-Seed $c
        $r = Invoke-Changed $c $b2
        Assert-Mode $r $true $rustAll @()
        Assert-Scoped $r @('svapna-policy')
        if ($r.Text -match '\[Rust, formatting only\]') { 'a string-literal change was treated as formatting only' }
    }
}
if (Select-Case 'T-P1.0-101a') {
    Test-Case 'T-P1.0-101a' 'formatting fix only (Prettier): only Prettier runs, and passes (C24.3)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'app/src/fmt.ts') "export const a = {b:1};`n"
        Save-Seed $c 'misformatted base'
        $b2 = Get-Head $c
        Write-Utf8 (Join-Path $c 'app/src/fmt.ts') "export const a = { b: 1 };`n"
        Save-Seed $c 'format fix'
        $r = Invoke-Changed $c $b2
        Assert-Mode $r $true @('prettier') @('eslint', 'tsc', 'vitest', 'lint', 'clippy', 'test')
        # Prettier formatting-only is decided after pnpm install, so the console list printed earlier does not show it; the summary does.
        if ($r.Summary -notmatch 'frontend, formatting only' -or $r.Text -notmatch 'Prettier file\(s\) changed in formatting only') { 'not classified as formatting only' }
    }
}

if (Select-Case 'T-P1.0-93') {
    Test-Case 'T-P1.0-93' 'a base that cannot be diffed fails closed to everything (C24.2)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'docs/harness-note.md') "# Note`n"
        Save-Seed $c
        foreach ($b in @('0123456789abcdef0123456789abcdef01234567', 'not a commit', '')) {
            $r = if ($b -eq '') { Invoke-CiMode $c @('-Mode', 'changed', '-AppBuild', 'debug') } else { Invoke-Changed $c $b }
            $name = if ($b) { "base '$b'" } else { 'no -Base' }
            foreach ($p in (Assert-Mode $r $true (@('lint', 'audit', 'licences', 'types', 'deny') + $rustAny + $frontAll) @())) { "${name}: $p" }
            if ($r.Text -notmatch 'fail closed') { "${name}: output does not say it failed closed" }
            if ($r.Summary -notmatch 'Fail closed') { "${name}: the job summary does not say it failed closed" }
        }
    }
}

if (Select-Case 'T-P1.0-105') {
    Test-Case 'T-P1.0-105' 'parameters cannot skip checks (N2, C24.6)' {
        Reset-Clone $c $base
        foreach ($bad in @(@('-Mode', 'quick'), @('-Mode', 'none'), @('-AppBuild', 'none'), @('-SkipTests'), @('-Mode', 'changed', '-Base', 'HEAD', '-Skip', 'all'))) {
            $r = Invoke-CiMode $c $bad
            if ($r.Code -eq 0) { "ci.ps1 $($bad -join ' ') passed" }
            if (Test-Ran $r $S.static) { "ci.ps1 $($bad -join ' ') started running checks" }
        }
        # Skip variables change nothing in changed mode either.
        Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') "`nfn   x( ){}`n"
        Save-Seed $c
        $envs = @{ SKIP = '1'; HUSKY = '0'; CI = 'true'; NO_VERIFY = '1'; SVAPNA_SKIP_HOOKS = '1'; SKIP_CI = '1'; CI_MODE = 'docs' }
        foreach ($p in (Assert-Mode (Invoke-Changed $c $base $envs) $false @() @() 'fmt')) { "skip variables: $p" }
    }
}

if (Select-Case 'T-P1.0-108') {
    Test-Case 'T-P1.0-108' 'changed mode still ends with the clean-tree check (M9a)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'docs/harness-note.md') "# Note`n"
        Save-Seed $c
        Write-Utf8 (Join-Path $c 'docs/untracked-note.md') "# Untracked`n"
        $r = Invoke-Changed $c $base
        Assert-Mode $r $false @() @() 'clean' @('untracked-note\.md')
    }
}

if (Select-Case 'T-P1.0-113') {
    Test-Case 'T-P1.0-113' 'fresh clone, Rust-only change: the frontend is built before cargo (M9b)' {
        $f = New-ScratchClone $WorkRoot 'modes-fresh'
        if (Test-Path -LiteralPath (Join-Path $f 'app/dist')) { 'precondition: app/dist exists' }
        $fb = Get-Head $f
        Add-Utf8 (Join-Path $f 'crates/policy/src/lib.rs') $realRs
        Save-Seed $f
        $r = Invoke-Changed $f $fb
        Assert-Mode $r $true $rustAll ($frontAll[0..3])
        Assert-Scoped $r @('svapna-policy') -NoTestList
        $vi = [array]::IndexOf($r.Ran, 'vite build'); $fi = [array]::IndexOf($r.Ran, 'cargo fmt --check')
        if ($vi -lt 0 -or $fi -lt 0 -or $vi -gt $fi) { 'vite build did not run before the cargo steps' }
        Remove-Item -LiteralPath $f -Recurse -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath "$f.remote.git" -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if (Select-Case 'T-P1.0-107') {
    Test-Case 'T-P1.0-107' 'the pre-push hook runs ci.ps1 -Mode hook, with no app build, audit or cargo deny (C24.6)' {
        $hook = [System.IO.File]::ReadAllText((Join-Path $repoRoot '.githooks/pre-push'))
        if ($hook -notmatch 'args=\(-Mode hook\)' -or $hook -notmatch 'scripts/ci\.ps1') { 'the pre-push hook does not run scripts/ci.ps1 -Mode hook' }
        $ci = [System.IO.File]::ReadAllText((Join-Path $repoRoot 'scripts/ci.ps1'))
        foreach ($k in @('app', 'audit', 'deny')) { if ($ci -notmatch "\`$plan\['$k'\] = @\{ Run = \`$false; Why = 'hook mode") { "hook mode does not skip '$k'" } }
    }
}

# --- comment-only changes (C24.3a) -------------------------------------------
$agentLib = 'crates/agent/src/lib.rs'
$fnAnchor = "pub fn new_task_id() -> String {`n    uuid"
$docAnchor = '/// A new task id: a `UUIDv7` (T1).'

if (Select-Case 'T-P1.0-182') {
    Test-Case 'T-P1.0-182' 'changed mode: a comment-only Rust change runs fmt, the lint policy and the static checks only, and says why; a doc comment runs the Rust steps (C24.3a, C24.5)' {
        Reset-Clone $c $base
        $p = Join-Path $c $agentLib
        Edit-Text (Join-Path $c $appLib) $appAnchor "// harness: a comment`n$appAnchor"
        Save-Seed $c
        $r = Invoke-Changed $c $base
        foreach ($x in (Assert-Mode $r $true @('fmt', 'lint', 'static') (@('clippy', 'test', 'vite', 'appRelease') + $scopedAll))) { "(a) $x" }
        if ($r.Text -notmatch '\[Rust, comments only\]') { '(a) the file is not listed as comments only' }
        if ($r.Text -match '(?m)^==> (cargo build|tauri build)') { '(a) a build ran' }
        if ($r.Summary -notmatch 'comments only') { '(a) the summary does not name the file as comment-only' }
        if (-not "$($r.Summary)".Contains('no Rust change (other than formatting or comments only)')) { '(a) the summary does not say why clippy and the tests were skipped' }
        Reset-Clone $c $base
        Edit-Text $p $docAnchor ($docAnchor + "`n/// harness")
        Save-Seed $c
        $r = Invoke-Changed $c $base
        foreach ($x in (Assert-Mode $r $true $rustAll @())) { "(b) $x" }
        foreach ($x in (Assert-Scoped $r @('svapna-agent'))) { "(b) $x" }
        if ($r.Text -match '\[Rust, comments only\]') { '(b) a doc comment was treated as comment-only' }
    }
}

if (Select-Case 'T-P1.0-184') {
    Test-Case 'T-P1.0-184' 'the text checks still see a comment-only change: fmt fails on a misindented comment; the unsafe-escape check runs with the whole-tree verdict (C24.3a, M4, C1, C18)' {
        Reset-Clone $c $base
        $p = Join-Path $c $agentLib
        Edit-Text $p $fnAnchor "pub fn new_task_id() -> String {`n       // harness: off indent`n    uuid"
        Save-Seed $c
        $r = Invoke-Changed $c $base
        foreach ($x in (Assert-Mode $r $false @() @('clippy', 'test') 'fmt')) { "(a) $x" }
        if ($r.Text -notmatch '\[Rust, comments only\]') { '(a) the misindented comment was not comment-only, so the case proves nothing' }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') "`n// #[allow(unsafe_code)]`n"
        Save-Seed $c
        $r = Invoke-Changed $c $base
        if (-not (Test-Ran $r $S.lint)) { '(b) the lint policy check did not run' }
        if ($r.Text -notmatch '\[Rust, comments only\]') { '(b) the commented escape was not comment-only, so the case proves nothing' }
        $whole = Invoke-Cmd powershell.exe @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/check-lint-policy.ps1') -WorkDir $c
        $lintFailed = $r.Code -ne 0 -and $r.Ran.Count -gt 0 -and $r.Ran[-1] -match $S.lint
        if ($lintFailed -ne ($whole.Code -ne 0)) { "(b) the lint policy check in changed mode (failed=$lintFailed) disagrees with the check on the whole tree (exit $($whole.Code))" }
    } -NoShimNeeded
}

# --- hook mode without tests and the daily tier, end to end (C24.11, C24.12, C24.13), cargo shim T ----------
$agentName = 'svapna-agent'
# A shim line's cargo arguments, without the TEMP and TMP tail.
function Get-ShimArgs($T) { ($T.Line -replace '^cargo ', '' -replace ' \[TEMP=.*$', '') }
function Get-Distinct($Tests) { @($Tests | ForEach-Object { $_.Crate } | Select-Object -Unique) }
# C24.12, C24.20: agent's runs are its lib and every other target but p2_2 and p2_8; $Runs are Get-ShimRuns lines.
function Test-AgentTiered($Runs, [string]$Label) {
    $a = @($Runs | Where-Object { $_.Crate -ceq $agentName } | ForEach-Object { $_.Target })
    foreach ($t in @('svapna_agent', 'p1_4', 'p2_3')) { if ($a -cnotcontains $t) { "${Label}: agent did not run $t; it ran '$($a -join ', ')'" } }
    foreach ($t in @('p2_2', 'p2_8')) { if ($a -ccontains $t) { "${Label}: agent's daily-tier $t ran" } }
}
function Test-AgentFull($Runs, [string]$Label) {
    $a = @($Runs | Where-Object { $_.Crate -ceq $agentName } | ForEach-Object { $_.Target })
    foreach ($t in @('svapna_agent', 'p1_4', 'p2_2', 'p2_8')) { if ($a -cnotcontains $t) { "${Label}: agent did not run $t; it ran '$($a -join ', ')'" } }
}
$tierLine = '(?m)^--- skipped: cargo test \(svapna-agent: p2_2, p2_8\) \(daily tier, C24\.12\)'
# C24.12 (Paril, 7 Dec; weekly from 10 Dec, daily again since C24.22): daemon's p2_5 is in the tier too, back when crates/daemon/ or the shared lab fixture changes.
$daemonName = 'svapna-daemon'
$tiers = @{ 'svapna-agent' = @('p2_2', 'p2_8'); 'svapna-daemon' = @('p2_5') }
$daemonTierLine = '(?m)^--- skipped: cargo test \(svapna-daemon: p2_5\) \(daily tier, C24\.12\)'
$tierAny = '(?m)^--- skipped: cargo test \([^)]*\) \((daily|weekly) tier'
$tierWhy = 'daily tier: runs in the daily full run'
$tierWhyAny = '(daily|weekly) tier: runs in the (daily|weekly) full run'
function Test-DaemonTiered($Runs, [string]$Label) {
    $a = @($Runs | Where-Object { $_.Crate -ceq $daemonName } | ForEach-Object { $_.Target })
    if ($a -cnotcontains 'p2_2') { "${Label}: daemon did not run p2_2; it ran '$($a -join ', ')'" }
    if ($a -ccontains 'p2_5') { "${Label}: daemon's daily-tier p2_5 ran" }
}

if (Select-Case 'T-P1.0-261h') {
    Test-Case 'T-P1.0-261h' 'the select-all commit: hook mode runs one workspace clippy and no cargo test, whatever SVAPNA_HOOK_FULL or SVAPNA_TESTS_FULL say, and leaves a leftover svapna-hook-passes folder alone; changed mode tests every crate, agent and daemon tiered (C24.13, C24.12, Q24)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: without cargo shim T every crate''s tests really run'; return }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c '.gitattributes') "# harness`n"
        Save-Seed $c 'select-all commit'
        $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
        $target = [string]$meta.target_directory
        $names = @($meta.packages | ForEach-Object { [string]$_.name } | Sort-Object)
        $passes = Join-Path $target 'svapna-hook-passes'
        New-Item -ItemType Directory -Force -Path $passes | Out-Null
        Write-Utf8 (Join-Path $passes "$agentName.txt") "0123abcd -p2_2,p2_8`n"
        [System.IO.File]::WriteAllBytes((Join-Path $passes 'svapna-store.txt'), [byte[]](0, 255, 13, 10, 7))
        $before = @(Get-ChildItem -LiteralPath $passes -File | Sort-Object Name | ForEach-Object { "$($_.Name) $($_.Length) $($_.LastWriteTimeUtc.Ticks)" }) -join '|'
        foreach ($v in @(@('261d', @{}), @('268b SVAPNA_HOOK_FULL=1', @{ SVAPNA_HOOK_FULL = '1' }), @('268c SVAPNA_TESTS_FULL=1', @{ SVAPNA_TESTS_FULL = '1' }), @('268d both', @{ SVAPNA_HOOK_FULL = '1'; SVAPNA_TESTS_FULL = '1' }))) {
            $x = @{ SVAPNA_TESTS_FULL = $null; SVAPNA_HOOK_FULL = $null }
            foreach ($k in $v[1].Keys) { $x[$k] = $v[1][$k] }
            $n = Get-ShimLineCount
            $r = Invoke-CiMode $c @('-Mode', 'hook', '-Base', $base) $x
            $lines = @(if (Test-Path -LiteralPath $script:shimLog) { @([System.IO.File]::ReadAllLines($script:shimLog)) | Select-Object -Skip $n })
            if ($r.Code -ne 0) { "$($v[0]): the hook failed: $(Get-Tail $r.Text 8)" }
            if (@(Get-ShimTests $n).Count) { "$($v[0]): hook mode ran cargo test (C24.13)" }
            $cl = @($lines | Where-Object { $_ -match '^cargo clippy' -and $_ -notmatch '--features devtools' })
            if ($cl.Count -ne 1 -or $cl[0] -notmatch '^cargo clippy --workspace --all-targets --locked') { "$($v[0]): hook clippy was '$($cl -join ' | ')', expected one --workspace call (T-P1.0-263f)" }
            if ($r.Text -notmatch '(?m)^--- skipped: cargo test \(hook mode: tests run in CI, C24\.13\)') { "$($v[0]): the output does not say the tests run in CI" }
            if ((Get-CiOwnText $r.Text) -match '(?i)hook-passes|pass record|passed before' -or $r.Text -match $tierAny) { "$($v[0]): ci.ps1's output names the record or a tier (Q24, Q34)" }
            foreach ($k in @('fmt', 'lint', 'static', 'clippy')) { if (-not (Test-Ran $r $S[$k])) { "$($v[0]): '$k' did not run (T-P1.0-262)" } }
        }
        $after = @(Get-ChildItem -LiteralPath $passes -File | Sort-Object Name | ForEach-Object { "$($_.Name) $($_.Length) $($_.LastWriteTimeUtc.Ticks)" }) -join '|'
        if ($after -cne $before) { "267: the leftover svapna-hook-passes folder changed: '$before' became '$after' (Q24)" }
        $st = (Invoke-Git $c @('status', '--porcelain')).Text.Trim()
        if ($st) { "the hook runs left changes: $st" }

        $n = Get-ShimLineCount
        $g = Invoke-Changed $c $base @{ GITHUB_ACTIONS = 'true'; SVAPNA_TESTS_FULL = $null }
        $gt = @(Get-ShimTests $n)
        $gr = @(Get-ShimRuns $n)
        $gp = @($gr | ForEach-Object { $_.Pair })
        if ($gt.Count -ne 1 -or $gt[0].Rest -notmatch '--no-run' -or $gt[0].Rest -notmatch '--workspace' -or $gt[0].Rest -notmatch '--locked') { "269/C24.20: changed mode did not build once with cargo test --no-run --workspace --locked: $(@($gt | ForEach-Object { $_.Line }) -join ' | ')" }
        $ranCrates = @($gr | ForEach-Object { $_.Crate } | Sort-Object -Unique)
        if (($ranCrates -join ',') -cne ($names -join ',')) { "269: changed mode did not run every crate's binaries: '$($ranCrates -join ', ')', expected '$($names -join ', ')'" }
        foreach ($t in @('svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-daemon/p2_5')) { if ($gp -ccontains $t) { "233a: the daily-tier target $t ran in changed mode" } }
        foreach ($t in @('svapna-agent/p1_4', 'svapna-agent/p2_3', 'svapna-daemon/p2_2')) { if ($gp -cnotcontains $t) { "269/233a: $t did not run" } }
        if ($g.Summary -notmatch 'svapna-agent: p2_2, p2_8' -or $g.Summary -notmatch 'svapna-daemon: p2_5' -or $g.Summary -notmatch [regex]::Escape($tierWhy)) { '276: the changed-mode summary does not name agent''s and daemon''s weekly tiers' }
        foreach ($t in @($gt) + @($gr)) { if ($t.Temp -ne $env:TEMP -or $t.Tmp -ne $env:TMP) { "216d: with GITHUB_ACTIONS=true '$($t.Line)' ran with TEMP=$($t.Temp) TMP=$($t.Tmp)"; break } }
        $after = @(Get-ChildItem -LiteralPath $passes -File | Sort-Object Name | ForEach-Object { "$($_.Name) $($_.Length) $($_.LastWriteTimeUtc.Ticks)" }) -join '|'
        if ($after -cne $before) { '267: changed mode touched the leftover svapna-hook-passes folder' }
        Remove-Item -LiteralPath $passes -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if (Select-Case 'T-P1.0-216h') {
    Test-Case 'T-P1.0-216h' 'every cargo test sees the TEMP and TMP ci.ps1 started with, in changed and full mode (hook mode runs none since C24.13), on GitHub Actions or not, with SVAPNA_TESTS_FULL=1; no test-tmp folder (C24.11)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: the shim log records each cargo test''s TEMP and TMP'; return }
        $t1 = Join-Path $WorkRoot 'start-temp'
        $t2 = Join-Path $WorkRoot 'start-tmp'
        New-Item -ItemType Directory -Force -Path $t1, $t2 | Out-Null
        $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
        $target = [string]$meta.target_directory
        $runs = @(
            @('b changed', 'changed', @{}, $false),
            @('d changed, GITHUB_ACTIONS=true', 'changed', @{ GITHUB_ACTIONS = 'true' }, $false),
            @('h changed, SVAPNA_TESTS_FULL=1', 'changed', @{ SVAPNA_TESTS_FULL = '1' }, $false)
        )
        if (-not $Offline) { $runs += , @('a full', 'full', @{}, $false) }
        foreach ($k in $runs) {
            Reset-Clone $c $base
            Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $realRs
            Save-Seed $c
            Remove-Item -LiteralPath (Join-Path $target 'test-tmp') -Recurse -Force -ErrorAction SilentlyContinue
            $e = @{ TEMP = $t1; TMP = $t2; GITHUB_ACTIONS = $null; SVAPNA_TESTS_FULL = $null }
            foreach ($x in $k[2].Keys) { $e[$x] = $k[2][$x] }
            if ($k[3]) { Set-ShimFailures -Metadata } else { Set-ShimFailures }
            $n = Get-ShimLineCount
            try {
                $r = switch ($k[1]) {
                    'changed' { Invoke-Changed $c $base $e }
                    'full' { Invoke-CiMode $c @('-Mode', 'full', '-AppBuild', 'debug') $e }
                }
            }
            finally { Set-ShimFailures }
            $tests = @(@(Get-ShimTests $n) + @(Get-ShimRuns $n))
            if ($r.Code -ne 0) { "$($k[0]): ci.ps1 failed (exit $($r.Code)): $(Get-Tail $r.Text 8)" }
            if ($tests.Count -eq 0) { "$($k[0]): no cargo test ran" }
            foreach ($t in $tests) { if ($t.Temp -cne $t1 -or $t.Tmp -cne $t2) { "$($k[0]): '$($t.Line)' saw TEMP=$($t.Temp) TMP=$($t.Tmp), expected $t1 and $t2"; break } }
            foreach ($p in @((Join-Path $target 'test-tmp'), (Join-Path $c 'target/test-tmp'))) { if (Test-Path -LiteralPath $p) { "$($k[0]): $p was made" } }
            $st = (Invoke-Git $c @('status', '--porcelain')).Text.Trim()
            if ($st) { "$($k[0]): the run left changes: $st" }
        }
    }
}

if (Select-Case 'T-P1.0-229h') {
    Test-Case 'T-P1.0-229h' 'the daily tier end to end in changed mode: agent tiered and named in the output and summary; covered paths, SVAPNA_TESTS_FULL; a comment-only covered change keeps it out; an unknown tier name stops the run before any test; hook mode runs no test and names no tier (C24.12, C24.13)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: without cargo shim T every crate''s tests really run'; return }
        $agentRs = Join-Path $c $agentLib
        $wsMod = Join-Path $c 'crates/agent/src/workspace/mod.rs'
        $appRs = Join-Path $c 'app/src-tauri/src/relay.rs'
        $runBoth = {
            param([string]$Label, [scriptblock]$Seed, [hashtable]$E = @{}, [scriptblock]$Pre = $null)
            Reset-Clone $c $base
            $from = $base
            if ($Pre) { & $Pre; Save-Seed $c "harness: before $Label"; $from = Get-Head $c }
            & $Seed
            Save-Seed $c "harness: $Label"
            $x = @{ SVAPNA_TESTS_FULL = $null }
            foreach ($k in $E.Keys) { $x[$k] = $E[$k] }
            $n = Get-ShimLineCount
            $ch = Invoke-Changed $c $from $x
            @([pscustomobject]@{ Mode = 'changed'; R = $ch; Tests = @(Get-ShimRuns $n); Builds = @(Get-ShimTests $n) })
        }
        foreach ($hv in @(@('277c agent lib', @{}), @('277c/268 SVAPNA_TESTS_FULL=1 and SVAPNA_HOOK_FULL=1', @{ SVAPNA_TESTS_FULL = '1'; SVAPNA_HOOK_FULL = '1' }))) {
            Reset-Clone $c $base
            Add-Utf8 $agentRs $realRs
            Save-Seed $c "harness: $($hv[0])"
            $x = @{ SVAPNA_TESTS_FULL = $null; SVAPNA_HOOK_FULL = $null }
            foreach ($k in $hv[1].Keys) { $x[$k] = $hv[1][$k] }
            $n = Get-ShimLineCount
            $hk = Invoke-CiMode $c @('-Mode', 'hook', '-Base', $base) $x
            if ($hk.Code -ne 0) { "$($hv[0]) hook: ci.ps1 failed: $(Get-Tail $hk.Text 8)" }
            if (@(Get-ShimTests $n).Count) { "$($hv[0]) hook: cargo test ran (C24.13)" }
            if ($hk.Text -match $tierAny -or $hk.Summary -match $tierWhyAny) { "$($hv[0]) hook: the output or summary names a tier (Q34)" }
            if ($hk.Text -notmatch '(?m)^--- skipped: cargo test \(hook mode: tests run in CI, C24\.13\)') { "$($hv[0]) hook: the output does not say the tests run in CI" }
        }
        $libChange = { Add-Utf8 $agentRs $realRs }
        $noSelection = { param($M, [string]$L) foreach ($t in @('p2_2', 'p2_8')) { if (-not @($M.Tests | Where-Object { $_.Pair -ceq "$agentName/$t" }).Count) { "${L}: agent's $t did not run" } } }

        foreach ($m in (& $runBoth 'agent lib' $libChange)) {
            $l = "229/237a $($m.Mode)"
            if ($m.R.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $m.R.Text 8)"; continue }
            foreach ($x in (Test-AgentTiered $m.Tests $l)) { $x }
            foreach ($x in (Test-DaemonTiered $m.Tests $l)) { $x }
            if ($m.R.Text -notmatch $tierLine) { "${l}: the output does not name agent's daily tier" }
            if ($m.Mode -eq 'changed' -and ($m.R.Summary -notmatch 'svapna-agent: p2_2, p2_8' -or $m.R.Summary -notmatch [regex]::Escape($tierWhy))) { "${l}: the summary does not name agent's daily tier with '$tierWhy' (T-P1.0-276)" }
            if ((Get-CiOwnText $m.R.Text) -match '(?i)weekly tier' -or $m.R.Summary -match '(?i)weekly tier|weekly full run') { "${l}: the output or summary still says weekly (T-P1.0-383)" }
            if ($m.Builds.Count -ne 1 -or $m.Builds[0].Rest -notmatch '--no-run --workspace') { "${l}: changed mode did not build once with cargo test --no-run --workspace: $(@($m.Builds | ForEach-Object { $_.Line }) -join ' | ')" }
        }
        foreach ($sw in @(@('234a SVAPNA_TESTS_FULL=1', @{ SVAPNA_TESTS_FULL = '1' }), @('234c svapna_tests_full=1', @{ svapna_tests_full = '1' }), @('234e both switches', @{ SVAPNA_TESTS_FULL = '1'; SVAPNA_HOOK_FULL = '1' }))) {
            foreach ($m in (& $runBoth $sw[0] $libChange $sw[1])) {
                $l = "$($sw[0]) $($m.Mode)"
                if ($m.R.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $m.R.Text 8)"; continue }
                if ($m.R.Text -match $tierAny -or $m.R.Summary -match $tierWhyAny) { "${l}: the output or summary names a tier" }
                & $noSelection $m $l
                if (-not @($m.Tests | Where-Object { $_.Crate -ceq $agentName }).Count) { "${l}: agent did not run" }
            }
        }
        foreach ($sw in @(@('234b SVAPNA_TESTS_FULL=0', @{ SVAPNA_TESTS_FULL = '0' }), @('234b SVAPNA_TESTS_FULL=true', @{ SVAPNA_TESTS_FULL = 'true' }))) {
            foreach ($m in (& $runBoth $sw[0] $libChange $sw[1])) { foreach ($x in (Test-AgentTiered $m.Tests "$($sw[0]) $($m.Mode)")) { $x } }
        }
        $covered = @(
            @('232a a code change under workspace/', { Add-Utf8 $agentRs $realRs; Add-Utf8 $wsMod "`n/// Harness: a covered change.`npub const HARNESS_WS: u8 = 1;`n" }),
            @('232c a new file under tests/p2_2/', { Add-Utf8 $agentRs $realRs; Write-Utf8 (Join-Path $c 'crates/agent/tests/p2_2/harness_note.rs') "//! Harness note.`n" })
        )
        foreach ($cv in $covered) {
            foreach ($m in (& $runBoth $cv[0] $cv[1])) {
                $l = "$($cv[0]) $($m.Mode)"
                if ($m.R.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $m.R.Text 8)"; continue }
                if ($m.R.Text -match $tierLine -or $m.R.Summary -match 'svapna-agent: p2_2') { "${l}: agent's daily tier was still left out" }
                foreach ($x in (Test-AgentFull $m.Tests $l)) { $x }
                foreach ($x in (Test-DaemonTiered $m.Tests "$l (daemon's own covered paths did not change)")) { $x }
            }
        }
        $daemonCovered = @(
            @('232 a daemon change', { Add-Utf8 (Join-Path $c 'crates/daemon/src/lib.rs') $realRs }),
            @('232 the shared lab fixture', { Add-Utf8 (Join-Path $c 'crates/agent/tests/p1_4/fixture.rs') "`n/// Harness: a covered change.`npub const HARNESS_FIXTURE: u8 = 1;`n" })
        )
        foreach ($cv in $daemonCovered) {
            foreach ($m in (& $runBoth $cv[0] $cv[1])) {
                $l = "$($cv[0]) $($m.Mode)"
                if ($m.R.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $m.R.Text 8)"; continue }
                if ($m.R.Text -match $daemonTierLine -or $m.R.Summary -match 'svapna-daemon: p2_5') { "${l}: daemon's daily tier was still left out" }
                if (-not @($m.Tests | Where-Object { $_.Pair -ceq "$daemonName/p2_5" }).Count) { "${l}: daemon's p2_5 did not run: $(@($m.Tests | ForEach-Object { $_.Pair }) -join ', ')" }
                if ($cv[0] -match 'fixture' -and ($m.R.Text -match $tierLine)) { "${l}: the shared fixture did not bring agent's tier back" }
            }
        }
        foreach ($m in (& $runBoth '232l a comment-only change under workspace/ and crates/daemon/' { Add-Utf8 $agentRs $realRs; Add-Utf8 $wsMod "`n// harness: a comment`n"; Add-Utf8 (Join-Path $c 'crates/daemon/src/lib.rs') "`n// harness: a comment`n" })) {
            foreach ($x in (Test-AgentTiered $m.Tests "232l $($m.Mode)")) { $x }
            foreach ($x in (Test-DaemonTiered $m.Tests "232l $($m.Mode)")) { $x }
        }
        foreach ($m in (& $runBoth '237d an app-only change' { Add-Utf8 $appRs $realRs })) {
            if ($m.R.Code -ne 0) { "237d $($m.Mode): ci.ps1 failed: $(Get-Tail $m.R.Text 8)"; continue }
            if ($m.R.Text -match $tierAny) { "237d $($m.Mode): a change that does not select agent names its daily tier" }
        }
        $rename = { $mv = Invoke-Git $c @('mv', 'crates/agent/tests/p2_8', 'crates/agent/tests/p2_9'); if ($mv.Code -ne 0) { throw "git mv failed: $($mv.Text)" } }
        # static.ps1's T-P1.0-228 runs before the test step in every mode, so it is the stop seen end to end; ci.ps1's own stop is unit-tested (T-P1.0-229/236 (unit)).
        $stopText = 'daily tier in scripts/ci\.ps1 names test targets that svapna-agent does not have: p2_8'
        $isStop = { param([string]$Text) ($Text -match '(?m)^FAIL T-P1\.0-228/383 ' -and $Text -match 'svapna-agent has no test target p2_8' -and $Text -match 'step failed \(exit code 1\): test agent static checks') -or $Text -match $stopText }
        foreach ($rn in @(@('236f agent lib', { & $libChange; & $rename }, $null), @('236g an app-only change on a base with p2_8 renamed', { Add-Utf8 $appRs $realRs }, $rename))) {
            foreach ($m in (& $runBoth $rn[0] $rn[1] @{} $rn[2])) {
                $l = "$($rn[0]) $($m.Mode)"
                if ($m.R.Code -eq 0) { "${l}: the run passed with p2_8 renamed to p2_9" }
                if (-not (& $isStop $m.R.Text)) { "${l}: the failure does not name svapna-agent and p2_8: $(Get-Tail $m.R.Text 6)" }
                if ($m.Tests.Count -or $m.Builds.Count) { "${l}: cargo test ran before the check: $(@(@($m.Builds) + @($m.Tests) | ForEach-Object { $_.Line }) -join ' | ')" }
            }
        }
        if (-not $Offline) {
            Reset-Clone $c $base
            & $rename
            Save-Seed $c 'harness: p2_8 renamed'
            $n = Get-ShimLineCount
            $f = Invoke-CiMode $c @('-Mode', 'full', '-AppBuild', 'debug') @{ SVAPNA_TESTS_FULL = $null }
            if ($f.Code -eq 0 -or -not (& $isStop $f.Text)) { "236f full: the run did not stop naming p2_8: $(Get-Tail $f.Text 6)" }
            if (@(Get-ShimTests $n).Count) { '236f full: cargo test ran before the check' }
            Reset-Clone $c $base
            & $libChange
            Save-Seed $c 'harness: agent lib'
            $n = Get-ShimLineCount
            $f = Invoke-CiMode $c @('-Mode', 'full', '-AppBuild', 'debug') @{ SVAPNA_TESTS_FULL = '0' }
            $ft = @(Get-ShimTests $n)
            if ($f.Code -ne 0) { "234f/238a full mode failed: $(Get-Tail $f.Text 8)" }
            if (@($ft | Where-Object { $_.Rest -match '--test |--doc|--lib' }).Count -or $f.Text -match $tierAny -or $f.Summary -match $tierWhyAny) { "234f/237f/238a: full mode with SVAPNA_TESTS_FULL=0 left something out: $(@($ft | ForEach-Object { $_.Line }) -join ' | ')" }
        }
    }
}

# --- less test work per pull request (C24.17 to C24.21), cargo shim T3 ----------

# A merge commit with parents ($First, $Second) checked out detached, as GitHub's refs/pull/N/merge; returns its sha.
function New-MergeCommit([string]$First, [string]$Second) {
    $co = Invoke-Git $c @('checkout', '-q', '--detach', $First)
    if ($co.Code -ne 0) { throw "git checkout $First failed: $($co.Text)" }
    $mg = Invoke-Git $c @('merge', '--no-ff', '--no-verify', '-q', '-m', "harness: merge $Second into $First", $Second)
    if ($mg.Code -ne 0) { throw "git merge $Second failed: $($mg.Text)" }
    Get-Head $c
}
# Lays the branch's scripts/ over the checked-out commit and folds them into it, keeping its parents.
function Add-BranchScripts([switch]$StubStatic) {
    $co = Invoke-Git $c @('checkout', $base, '--', 'scripts')
    if ($co.Code -ne 0) { throw "git checkout $base -- scripts failed: $($co.Text)" }
    if ($StubStatic) { Disable-StaticChecks $c }
    $null = Invoke-Git $c @('add', '-A')
    $am = Invoke-Git $c @('commit', '--amend', '--no-verify', '-q', '--no-edit')
    if ($am.Code -ne 0) { throw "git commit --amend failed: $($am.Text)" }
    Get-Head $c
}
$homeBranch = (Invoke-Git $c @('rev-parse', '--abbrev-ref', 'HEAD')).Text.Trim()
function Restore-Home { $null = Invoke-Git $c @('checkout', '-q', '-f', $homeBranch); Reset-Clone $c $base }
function Test-Commits([string[]]$Shas) { foreach ($x in $Shas) { if ((Invoke-Git $c @('cat-file', '-e', "$x^{commit}")).Code -ne 0) { "commit $x is not in this clone" } } }
function Get-SummaryFiles($r) { @([regex]::Matches($r.Summary, '(?m)^\| `([^`]+)` \|') | ForEach-Object { $_.Groups[1].Value }) }
$noBuild = @('clippy', 'test', 'appDebug', 'appRelease', 'devtools')

if (Select-Case 'T-P1.0-295') {
    Test-Case 'T-P1.0-295/297h' 'a pull request merged after main moved is diffed against HEAD^1 and the summary says why; another merge shape, or a head that is no commit, uses the passed base (C24.17, C24.5)' {
        Reset-Clone $c $base
        try {
            $null = Invoke-Git $c @('checkout', '-q', '-B', 'harness-pr', $base)
            Write-Utf8 (Join-Path $c 'docs/harness-pr.md') "# PR`n"
            Save-Seed $c 'harness: pull request, docs only'
            $h = Get-Head $c
            Write-Utf8 (Join-Path $c 'docs/harness-pr2.md') "# PR 2`n"
            Save-Seed $c 'harness: pull request, second commit'
            $h2 = Get-Head $c
            $null = Invoke-Git $c @('checkout', '-q', '--detach', $base)
            Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $realRs
            Save-Seed $c 'harness: main moved on'
            $b1 = Get-Head $c
            $m = New-MergeCommit $b1 $h
            $r = Invoke-CiMode $c @('-Mode', 'changed', '-Base', $base, '-Head', $h, '-AppBuild', 'debug')
            foreach ($x in (Assert-Mode $r $true @('static', 'clean') (@('lint', 'fmt') + $noBuild))) { "295 M: $x" }
            if ($r.Summary -notmatch 'HEAD\^1' -or $r.Summary -notmatch $b1.Substring(0, 12)) { "295 M: the summary does not name HEAD^1 ($($b1.Substring(0, 12))) as the base and why" }
            if (@(Get-SummaryFiles $r) -contains 'crates/store/src/lib.rs') { '295 M: main''s own change is in the changed files' }
            $null = New-MergeCommit $b1 $h2
            $r = Invoke-CiMode $c @('-Mode', 'changed', '-Base', $base, '-Head', $h, '-AppBuild', 'debug')
            foreach ($x in (Assert-Mode $r $true @('clippy', 'test') @())) { "295 M2: $x" }
            if ($r.Summary -notmatch $base.Substring(0, 12) -or $r.Summary -notmatch 'passed base') { '295 M2: the summary does not name the passed base and why' }
            foreach ($x in (Get-TestListProblems $r @('svapna-store'))) { "295 M2: $x" }
            $null = Invoke-Git $c @('checkout', '-q', '--detach', $m)
            $r = Invoke-CiMode $c @('-Mode', 'changed', '-Base', $base, '-Head', 'not-a-commit', '-AppBuild', 'debug')
            if ($r.Text -notmatch 'the passed base: the head commit') { "297c: a head that is no commit does not fall back to the passed base with a reason: $(Get-Tail $r.Text 6)" }
            if (-not (Test-Ran $r $S.test)) { '297c: the passed base B0 holds main''s store change, but no test ran' }
        }
        finally { Restore-Home; $null = Invoke-Git $c @('branch', '-q', '-D', 'harness-pr') }
    }
}

if (Select-Case 'T-P1.0-314') {
    Test-Case 'T-P1.0-314' 'a test file renamed on the real tree tests its whole crate, not only p2_3 (C24.18)' {
        Reset-Clone $c $base
        $mv = Invoke-Git $c @('mv', 'crates/agent/tests/p2_3/b_run.rs', 'crates/agent/tests/p2_3/b_run2.rs')
        if ($mv.Code -ne 0) { "git mv failed: $($mv.Text)"; return }
        Edit-Text (Join-Path $c 'crates/agent/tests/p2_3/main.rs') 'mod b_run;' 'mod b_run2;'
        Save-Seed $c 'harness: rename b_run.rs'
        $r = Invoke-Changed $c $base
        foreach ($x in (Assert-Mode $r $true @('clippy', 'test') @())) { $x }
        foreach ($x in (Get-TestListProblems $r @('svapna-agent'))) { $x }
        if ((Get-RunList $r) -cnotcontains 'svapna-agent/svapna_agent') { 'agent''s lib unit tests do not run, so agent is not whole' }
    }
}

if (Select-Case 'T-P1.0-323') {
    Test-Case 'T-P1.0-323' 'a code change to lab.rs runs the pairs the map selects, leaves out agent p2_2, p2_8 and daemon p2_5 and names them in the output and summary (C24.18, C24.12, C24.5)' {
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/agent/tests/p1_4/lab.rs') "`n#[cfg(test)]`nconst HARNESS_LAB: u8 = 1;`n"
        Save-Seed $c 'harness: lab.rs'
        $n = Get-ShimLineCount
        $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $null }
        foreach ($x in (Assert-Mode $r $true @('test') @())) { $x }
        $pairs = Get-RunList $r
        $pairs = @($pairs)
        foreach ($t in @('svapna-agent/p1_4', 'svapna-agent/p2_3', 'svapna-agent/perf_probe')) { if ($pairs -cnotcontains $t) { "$t does not run" } }
        foreach ($t in @('svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-daemon/p2_5')) { if ($pairs -ccontains $t) { "the daily-tier target $t runs" } }
        if ($r.Text -notmatch $tierLine -or $r.Text -notmatch $daemonTierLine) { 'the output does not name agent''s and daemon''s daily tiers as left out' }
        if ($r.Summary -notmatch 'svapna-agent: p2_2, p2_8' -or $r.Summary -notmatch 'svapna-daemon: p2_5' -or $r.Summary -notmatch [regex]::Escape($tierWhy)) { 'the summary does not name the left-out daily tier' }
        if ($ShimBuilds) { foreach ($t in @(Get-ShimRuns $n)) { if (@('svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-daemon/p2_5') -ccontains $t.Pair) { "the stub of $($t.Pair) ran" } } }
    }
}

# T-P1.0-337 to 340: three selected pairs from one seed, agent p2_3, daemon p2_2 and svapna-app relay, in this order in cargo shim T3's JSON.
$threePairs = @('svapna-agent/p2_3', 'svapna-daemon/p2_2', 'svapna-app/relay')
$threeSeed = {
    Reset-Clone $c $base
    foreach ($f in @('crates/agent/tests/p2_3/b_run.rs', 'crates/daemon/tests/p2_2/main.rs', 'app/src-tauri/tests/relay.rs')) { Add-Utf8 (Join-Path $c $f) "`n#[test]`nfn harness_seed() {}`n" }
    Save-Seed $c 'harness: three test files'
}
$threeCases = @(
    @('T-P1.0-337', 'the selected binaries run in cargo''s order, each from its crate''s folder with CARGO_MANIFEST_DIR and CARGO_PKG_NAME, each with its time (C24.20)', @{}),
    @('T-P1.0-338', 'the run stops at the first failing binary (C24.20)', @{ FailRun = @('svapna-daemon/p2_2') }),
    @('T-P1.0-339a', 'a selected pair with no artifact stops the run after the build (C24.20)', @{ Omit = @('svapna-agent/p2_3') }),
    @('T-P1.0-339b', 'a selected pair whose executable does not exist stops the run (C24.20)', @{ BadExe = @('svapna-agent/p2_3') }),
    @('T-P1.0-340', 'a failed build fails the run and runs no binary (C24.20, M9)', @{ FailBuild = $true })
)
foreach ($k in $threeCases) {
    if (-not (Select-Case $k[0]) -and -not (Select-Case ($k[0] -replace '[ab]$', ''))) { continue }
    Test-Case $k[0] $k[1] {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: cargo shim T3 gives the artifacts and stubs'; return }
        & $threeSeed
        $o = $k[2]
        $fr = if ($o.ContainsKey('FailRun')) { $o.FailRun } else { @() }
        $om = if ($o.ContainsKey('Omit')) { $o.Omit } else { @() }
        $be = if ($o.ContainsKey('BadExe')) { $o.BadExe } else { @() }
        Set-ShimBuild -Order $threePairs -FailRun $fr -Omit $om -BadExe $be -FailBuild:($o.ContainsKey('FailBuild'))
        $n = Get-ShimLineCount
        try { $r = Invoke-Changed $c $base }
        finally { Set-ShimFailures }
        $runs = @(Get-ShimRuns $n)
        $mine = @($runs | Where-Object { $threePairs -ccontains $_.Pair })
        $sel = Get-RunList $r
        $sel = @($sel)
        foreach ($p in $threePairs) { if ($sel -cnotcontains $p) { "precondition: $p is not selected: '$($sel -join ', ')'" } }
        switch ($k[0]) {
            'T-P1.0-337' {
                foreach ($x in (Assert-Mode $r $true @('test') @())) { $x }
                if ((@($mine | ForEach-Object { $_.Pair }) -join ',') -cne ($threePairs -join ',')) { "the binaries ran as '$(@($mine | ForEach-Object { $_.Pair }) -join ', ')', expected cargo's order '$($threePairs -join ', ')'" }
                $dirs = @{ 'svapna-agent' = 'crates/agent'; 'svapna-daemon' = 'crates/daemon'; 'svapna-app' = 'app/src-tauri' }
                foreach ($x in $mine) {
                    $want = [System.IO.Path]::GetFullPath((Join-Path $c $dirs[$x.Crate])).TrimEnd('\')
                    if ($x.Cwd.TrimEnd('\') -ne $want) { "$($x.Pair) ran in '$($x.Cwd)', expected $want" }
                    if ($x.Manifest -ne $want) { "$($x.Pair) saw CARGO_MANIFEST_DIR '$($x.Manifest)', expected $want" }
                    if ($x.Pkg -cne $x.Crate) { "$($x.Pair) saw CARGO_PKG_NAME '$($x.Pkg)'" }
                }
                $lines = @($r.Text -split "\r?\n")
                $times = 0
                for ($i = 0; $i -lt $lines.Count; $i++) {
                    if ($lines[$i] -notmatch '^==> test \S+/\S+\s*$') { continue }
                    for ($j = $i + 1; $j -lt $lines.Count -and $lines[$j] -notmatch '^(==>|---) '; $j++) { if ($lines[$j] -match '^\s+\(\d+[.,]\d s\)\s*$') { $times++; break } }
                }
                if ($times -ne $runs.Count -or $runs.Count -eq 0) { "the log has $times time lines for $($runs.Count) binaries" }
            }
            'T-P1.0-338' {
                foreach ($x in (Assert-Mode $r $false @() @() 'test')) { $x }
                if ($r.Ran.Count -and $r.Ran[-1] -cne 'test svapna-daemon/p2_2') { "the run went on after daemon p2_2 failed, to '$($r.Ran[-1])'" }
                if (@($mine | ForEach-Object { $_.Pair }) -ccontains 'svapna-app/relay') { 'svapna-app relay ran after the failure' }
                if ($r.Text -notmatch 'step failed \(exit code 101\): test svapna-daemon/p2_2') { 'the failure does not name daemon p2_2' }
            }
            'T-P1.0-339a' {
                if ($r.Code -eq 0) { 'the run passed' }
                if ($r.Text -notmatch 'no test executable was built for the selected svapna-agent/p2_3') { "the failure does not name agent p2_3: $(Get-Tail $r.Text 6)" }
                if ($runs.Count) { "binaries ran after the build: $(@($runs | ForEach-Object { $_.Pair }) -join ', ')" }
            }
            'T-P1.0-339b' {
                if ($r.Code -eq 0) { "the run passed although agent p2_3's executable does not exist (ran: $(@($r.Ran | Where-Object { $_ -match '^test ' }) -join ', '))" }
                if ($r.Text -notmatch '(?s)svapna-agent/p2_3.*(failed|not)') { 'the failure does not name agent p2_3' }
                if ($r.Summary -match '\| test svapna-agent/p2_3 \| ran \|') { 'the summary shows agent p2_3 as ran' }
            }
            'T-P1.0-340' {
                foreach ($x in (Assert-Mode $r $false @() @() 'test')) { $x }
                if ($r.Ran.Count -and $r.Ran[-1] -notmatch '^cargo test --no-run') { "the run did not fail at the build but at '$($r.Ran[-1])'" }
                if ($runs.Count) { "binaries ran after the failed build: $(@($runs | ForEach-Object { $_.Pair }) -join ', ')" }
            }
        }
    }
}

# --- daily tests under cargo shim T3 (C24.22) --------------------------------
if (Select-Case 'T-P1.0-360h') {
    Test-Case 'T-P1.0-360h' 'changed mode on an agent change: each listed agent binary is listed with --list --format terse from crates/agent, then runs with --exact and one --skip per daily test, and the log gives its count; with SVAPNA_TESTS_FULL=1 it is still listed and skips none; a daily name missing from the list stops the run there naming it (C24.22, Q51, Q53)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: cargo shim T3 gives the artifacts and stubs'; return }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c $agentLib) $realRs
        Save-Seed $c 'harness: agent lib'
        $daily = Get-CloneDailyTests $c
        $agentAll = @($daily.Keys | Where-Object { $_ -like "$agentName/*" } | Sort-Object)
        $agentOut = @($agentAll | Where-Object { $_ -cne "$agentName/p2_2" })
        if (-not $agentOut.Count) { 'precondition: ci.ps1 lists no daily test of svapna-agent outside its daily tier'; return }
        $agentDir = [System.IO.Path]::GetFullPath((Join-Path $c 'crates/agent')).TrimEnd('\')
        foreach ($sw in @($null, '1')) {
            $l = if ($sw) { '360h/364h SVAPNA_TESTS_FULL=1' } else { '354h/360h/364h' }
            Set-ShimBuild
            $n = Get-ShimLineCount
            $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $sw }
            if ($r.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $r.Text 8)"; continue }
            $listed = if ($sw) { $agentAll } else { $agentOut }
            $lists = @(Get-ShimLists $n | Where-Object { $_.Pair -like "$agentName/*" })
            $runArgs = Get-ShimRunArgs $n
            $got = @($lists | ForEach-Object { $_.Pair } | Sort-Object)
            if (($got -join ',') -cne ($listed -join ',')) { "${l}: the listed binaries were '$($got -join ', ')', expected '$($listed -join ', ')'" }
            foreach ($x in $lists) {
                if ($x.Args -cne '--list --format terse') { "${l}: $($x.Pair) was listed with '$($x.Args)'" }
                if ($x.Cwd.TrimEnd('\') -ne $agentDir) { "${l}: $($x.Pair) was listed from '$($x.Cwd)', expected $agentDir" }
            }
            foreach ($p in $listed) {
                if (-not $runArgs.ContainsKey($p)) { "${l}: $p did not run"; continue }
                $want = if ($sw) { '' } else { (@('--exact') + @($daily[$p] | ForEach-Object { '--skip'; $_ })) -join ' ' }
                if ($runArgs[$p] -cne $want) { "${l}: $p ran with '$($runArgs[$p])', expected '$want'" }
                $count = if ($sw) { 0 } else { @($daily[$p]).Count }
                if ($r.Text -notmatch ('(?m)^--- daily tests \(' + [regex]::Escape($p) + '\): ' + $count + ' of its ' + @($daily[$p]).Count + ' daily tests skipped')) { "${l}: the log does not give $p's count of $count skipped" }
            }
            foreach ($p in @($runArgs.Keys)) { if (-not $daily.ContainsKey($p) -and $runArgs[$p]) { "${l}: the unlisted $p got '$($runArgs[$p])'" } }
        }
        $p = $agentOut[0]
        $gone = @($daily[$p])[0]
        Set-ShimBuild -Unlist @{ $p = @($gone) }
        $n = Get-ShimLineCount
        try { $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $null } }
        finally { Set-ShimFailures }
        if ($r.Code -eq 0) { "361h: the run passed although $p does not list $gone" }
        if ($r.Text -notmatch ([regex]::Escape("$p does not list the daily tests $gone"))) { "361h: the failure does not name $p and ${gone}: $(Get-Tail $r.Text 6)" }
        if (@(Get-ShimRuns $n | Where-Object { $_.Pair -ceq $p }).Count) { "361h: $p ran after its list lacked $gone" }
    }
}

if (Select-Case 'T-P1.0-348') {
    Test-Case 'T-P1.0-348' 'PR 157, docs only after main moved: the base is HEAD^1 (190b9bf), only the pull request''s files change, and nothing builds (C24.17, C24.14, C24.2)' {
        $miss = @(Test-Commits @('190b9bf', '05ebef7', 'fed839f'))
        if ($miss.Count) { $miss; return }
        try {
            $null = New-MergeCommit '190b9bf' '05ebef7'
            $null = Add-BranchScripts
            $r = Invoke-CiMode $c @('-Mode', 'changed', '-Base', 'fed839f', '-Head', '05ebef7', '-AppBuild', 'debug')
            if ($r.Summary -notmatch 'HEAD\^1' -or $r.Summary -notmatch '190b9bf') { "the summary does not name HEAD^1 (190b9bf) as the base: $(Get-Tail $r.Text 6)" }
            $files = @(Get-SummaryFiles $r)
            $other = @($files | Where-Object { $_ -notmatch '^(docs/|scripts/)' -and $_ -notmatch '\.md$' })
            if ($files.Count -eq 0 -or $other.Count) { "the changed files are not PR 157's docs and scripts only: $($other -join ', ')" }
            if ($files.Count -ge 77) { "$($files.Count) files changed: the diff still holds main's commits" }
            if (-not (Test-Ran $r $S.static)) { 'the static checks did not run' }
            foreach ($k in $noBuild) { if (Test-Ran $r $S[$k]) { "'$k' ran" } }
        }
        finally { Restore-Home }
    } -NoShimNeeded
}

if (Select-Case 'T-P1.0-349') {
    Test-Case 'T-P1.0-349' 'a new test in crates/agent/tests/p2_3/: one build, only agent p2_3 runs (and the a1 scanner); no app build or devtools; a failing p2_3 test fails there; a failing p2_4 test on the base is not run (C24.18, C24.20, C24.21)' {
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/agent/tests/p2_4/main.rs') "`n#[test]`nfn harness_fails() {`n    assert_eq!(std::hint::black_box(1), 2);`n}`n"
        Save-Seed $c 'harness: a failing p2_4 test on the base'
        $b2 = Get-Head $c
        Add-Utf8 (Join-Path $c 'crates/agent/tests/p2_3/b_run.rs') "`n#[test]`nfn harness_passes() {`n    assert_eq!(std::hint::black_box(1), 1);`n}`n"
        Save-Seed $c 'harness: a new passing p2_3 test'
        $r = Invoke-Changed $c $b2
        foreach ($x in (Assert-Mode $r $true @('fmt', 'clippy', 'test') @('appDebug', 'devtools'))) { "(a) $x" }
        $pairs = Get-RunList $r
        $pairs = @($pairs)
        if (($pairs -join ',') -cne 'svapna-agent/p2_3,svapna-policy/a1') { "(a) the runs are '$($pairs -join ', ')', expected agent p2_3 and the a1 scanner" }
        if ($r.Text -notmatch '(?m)^==> cargo test --no-run \(' -or @($r.Ran | Where-Object { $_ -match '^cargo test --no-run' }).Count -ne 1) { '(a) not one cargo test --no-run build' }
        Add-Utf8 (Join-Path $c 'crates/agent/tests/p2_3/b_run.rs') "`n#[test]`nfn harness_fails() {`n    assert_eq!(std::hint::black_box(1), 2);`n}`n"
        Save-Seed $c 'harness: a failing p2_3 test'
        if ($ShimBuilds) { Set-ShimBuild -FailRun @('svapna-agent/p2_3') }
        try { $r = Invoke-Changed $c $b2 }
        finally { if ($ShimBuilds) { Set-ShimFailures } }
        foreach ($x in (Assert-Mode $r $false @() @() 'test')) { "(b) $x" }
        if ($r.Ran.Count -and $r.Ran[-1] -cne 'test svapna-agent/p2_3') { "(b) the run failed at '$($r.Ran[-1])', expected agent p2_3" }
    }
}

if (Select-Case 'T-P1.0-350') {
    Test-Case 'T-P1.0-350' 'PR 160''s dependency part on 796718e: the root manifest is members only, the lock change selects judge alone, judge runs whole with provider a2 and p1_3, devtools and cargo deny; not everything, no app build (C24.19, C24.18, C24.20, C24.21, Q42)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: the 796718e tree is not built for real'; return }
        $miss = @(Test-Commits @('796718e', '25de9c2'))
        if ($miss.Count) { $miss; return }
        try {
            $null = Invoke-Git $c @('checkout', '-q', '--detach', '25de9c2')
            $null = Invoke-Git $c @('rm', '-r', '-q', '--', 'crates/judge')
            $lock = Join-Path $c 'Cargo.lock'
            $lt = [System.IO.File]::ReadAllText($lock)
            $judgePkg = [regex]::Match($lt, '(?s)\[\[package\]\]\r?\nname = "svapna-judge"\r?\n.*?\r?\n\r?\n')
            if (-not $judgePkg.Success) { throw 'the svapna-judge entry is not in the 25de9c2 Cargo.lock' }
            Write-Utf8 $lock $lt.Remove($judgePkg.Index, $judgePkg.Length)
            Edit-Text (Join-Path $c 'Cargo.toml') "    `"crates/judge`",`n" ''
            Save-Seed $c 'harness: 25de9c2 without judge (the base)'
            $b0 = Get-Head $c
            $null = Invoke-Git $c @('checkout', '25de9c2', '--', 'crates/judge', 'Cargo.lock')
            $jm = Join-Path $c 'crates/judge/Cargo.toml'
            if ([System.IO.File]::ReadAllText($jm) -notmatch '(?m)^\[lib\]') { Edit-Text $jm '[dependencies]' "[lib]`ndoctest = false`n`n[dependencies]" }
            Edit-Text (Join-Path $c 'Cargo.toml') "    `"crates/policy`",`n" "    `"crates/policy`",`n    `"crates/judge`",`n"
            Save-Seed $c 'harness: PR 160 dependency part'
            $null = Add-BranchScripts -StubStatic
            $r = Invoke-CiMode $c @('-Mode', 'changed', '-Base', $b0, '-AppBuild', 'debug')
            foreach ($x in (Assert-Mode $r $true @('test', 'deny', 'devtools') @('appDebug'))) { $x }
            if ($r.Text -match 'fail closed|workspace-wide change') { "the run tested everything: $(Get-Tail $r.Text 6)" }
            $pairs = Get-RunList $r
            if ($null -eq $pairs) { "no 'cargo test --no-run (...)' run list in the output: $(Get-Tail $r.Text 12)"; return }
            $pairs = @($pairs)
            $crates = @($pairs | ForEach-Object { ($_ -split '/', 2)[0] } | Sort-Object -Unique)
            if (($crates -join ',') -cne 'svapna-judge,svapna-policy,svapna-provider') { "the runs are '$($pairs -join ', ')', expected judge whole, provider a2 and p1_3 and policy a1" }
            foreach ($t in @('svapna-provider/a2', 'svapna-provider/p1_3', 'svapna-policy/a1')) { if ($pairs -cnotcontains $t) { "$t does not run" } }
            if (@($pairs | Where-Object { $_.StartsWith('svapna-provider/') -and @('svapna-provider/a2', 'svapna-provider/p1_3') -cnotcontains $_ }).Count) { 'provider runs more than its scanners' }
            $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
            $judgeLib = @(@($meta.packages | Where-Object { $_.name -eq 'svapna-judge' })[0].targets | Where-Object { @($_.kind) -contains 'lib' } | ForEach-Object { [string]$_.name })
            foreach ($l in $judgeLib) { if ($pairs -cnotcontains "svapna-judge/$l") { "judge's lib unit tests do not run, so judge is not whole" } }
            if (-not (Test-Ran $r $S.types)) { 'Q42: judge reaches svapna-protocol through provider, but the types check did not run' }
        }
        finally { Restore-Home }
    }
}

if (Select-Case 'T-P1.0-351') {
    Test-Case 'T-P1.0-351' 'PR 160 in full: base HEAD^1 (796718e); provider, agent, judge and store whole (each has a non-test source change) with their dependents, provider p1_3 and a2 with them; devtools and cargo deny; no app build; one --workspace build (C24.17 to C24.21)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: the PR 160 tree is not built for real'; return }
        $miss = @(Test-Commits @('796718e', '25de9c2'))
        if ($miss.Count) { $miss; return }
        try {
            $null = New-MergeCommit '796718e' '25de9c2'
            $null = Add-BranchScripts -StubStatic
            $n = Get-ShimLineCount
            $r = Invoke-CiMode $c @('-Mode', 'changed', '-Base', '796718e', '-Head', '25de9c2', '-AppBuild', 'debug')
            foreach ($x in (Assert-Mode $r $true @('test', 'deny', 'devtools') @('appDebug'))) { $x }
            if ($r.Summary -notmatch 'HEAD\^1' -or $r.Summary -notmatch '796718e') { 'the summary does not name HEAD^1 (796718e) as the base' }
            foreach ($x in (Get-TestListProblems $r @('svapna-provider', 'svapna-agent', 'svapna-judge', 'svapna-store'))) { $x }
            $b = @(Get-ShimTests $n)
            if ($b.Count -ne 1 -or $b[0].Rest -notmatch '--no-run --workspace') { "not one cargo test --no-run --workspace build: $(@($b | ForEach-Object { $_.Line }) -join ' | ')" }
        }
        finally { Restore-Home }
    }
}

# --- on demand, real builds: only when -Only names them (C24.11, C24.12) ------
$realCargo = @(Get-Command cargo -CommandType Application -All | Where-Object { $_.Extension -in @('.exe', '.cmd', '.bat') -and $_.Source -notmatch '[\\/]build-shims[\\/]' })[0].Source
$labArgs = @('test', '-p', 'svapna-agent', '--locked', '--test', 'p1_4', '--test', 'p2_3')

if ($Only -contains 'T-P1.0-219h') {
    Test-Case 'T-P1.0-219h/220h' 'lab layouts: a target in a git work tree gives system labs, an outside target gives target labs; a pruned target/tmp is made again (C24.11)' {
        $outside = Join-Path $WorkRoot 'outside-target'
        $repo2 = Join-Path $WorkRoot 'repo2'
        if (-not (Test-Path -LiteralPath (Join-Path $repo2 '.git'))) { New-Item -ItemType Directory -Force -Path $repo2 | Out-Null; $null = Invoke-Git $repo2 @('init', '-q') }
        Reset-Clone $c $base
        $cases = @(
            @('a target in the clone', (Join-Path $c 'target'), $false),
            @('b outside target', $outside, $true),
            @('c target in another work tree', (Join-Path $repo2 'target'), $false)
        )
        foreach ($k in $cases) {
            $lab = Join-Path $k[1] 'tmp/svapna-lab'
            Remove-Item -LiteralPath $lab -Recurse -Force -ErrorAction SilentlyContinue
            $r = Invoke-Cmd $realCargo $labArgs -WorkDir $c -Env @{ CARGO_TARGET_DIR = $k[1] }
            if ($r.Code -ne 0) { "219$($k[0]): the lab tests failed: $(Get-Tail $r.Text 10)"; continue }
            if ((Test-Path -LiteralPath $lab) -ne $k[2]) { "219$($k[0]): $lab exists=$(Test-Path -LiteralPath $lab), expected $($k[2])" }
        }
        Remove-Item -LiteralPath (Join-Path $outside 'tmp') -Recurse -Force -ErrorAction SilentlyContinue
        $r = Invoke-Cmd $realCargo $labArgs -WorkDir $c -Env @{ CARGO_TARGET_DIR = $outside }
        if ($r.Code -ne 0) { "220: the lab tests failed after target/tmp was pruned: $(Get-Tail $r.Text 10)" }
        if ($r.Text -match '(?m)^\s+Compiling ') { '220: the run rebuilt; the case needs the tests 219b built' }
        if (-not (Test-Path -LiteralPath (Join-Path $outside 'tmp/svapna-lab'))) { '220: svapna-lab was not made again' }
    } -NoShimNeeded
}

if ($Only -contains 'T-P1.0-221h') {
    Test-Case 'T-P1.0-221h' 'two clones sharing one outside target run the lab tests at once, three times, and pass (C24.11, Q14)' {
        $outside = Join-Path $WorkRoot 'outside-target'
        $c2 = Join-Path $WorkRoot 'modes2'
        if (-not (Test-Path -LiteralPath $c2)) { $null = New-ScratchClone $WorkRoot 'modes2' -NoInstall }
        Reset-Clone $c $base
        foreach ($d in @($c, $c2)) { $r = Invoke-Cmd $realCargo ($labArgs + '--no-run') -WorkDir $d -Env @{ CARGO_TARGET_DIR = $outside }; if ($r.Code -ne 0) { "the build in $d failed: $(Get-Tail $r.Text 8)"; return } }
        for ($i = 1; $i -le 3; $i++) {
            $procs = @(foreach ($d in @($c, $c2)) {
                    $log = Join-Path $WorkRoot "lab-$i-$(Split-Path $d -Leaf).log"
                    $cmd = "set CARGO_TARGET_DIR=$outside&& `"$realCargo`" $($labArgs -join ' ') > `"$log`" 2>&1"
                    [pscustomobject]@{ P = (Start-Process cmd.exe -ArgumentList @('/c', $cmd) -WorkingDirectory $d -NoNewWindow -PassThru); Log = $log }
                })
            foreach ($p in $procs) {
                $p.P.WaitForExit()
                if ($p.P.ExitCode -ne 0) { "round ${i}: a run failed (exit $($p.P.ExitCode)): $(Get-Tail ([System.IO.File]::ReadAllText($p.Log)) 10)" }
            }
        }
    } -NoShimNeeded
}

if ($Only -contains 'T-P1.0-230h') {
    Test-Case 'T-P1.0-230h' 'a crate selected whole runs the binaries a default cargo test -p builds, minus p2_2 and p2_8, a new test target included; there are no doc tests (C24.12, C24.20)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: the runs come from a shimmed changed run'; return }
        $outT = Join-Path $WorkRoot 'tier-target'
        $exes = {
            param([string[]]$A)
            $r = Invoke-Cmd $realCargo (@($A) + @('--no-run', '--message-format=json')) -WorkDir $c -Env @{ CARGO_TARGET_DIR = $outT }
            if ($r.Code -ne 0) { throw "cargo $($A -join ' ') --no-run failed: $(Get-Tail $r.Text 8)" }
            @($r.Text -split "`n" | Where-Object { $_.StartsWith('{') } | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable -and $_.profile.test } | ForEach-Object { [string]$_.target.name } | Sort-Object -Unique)
        }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c $agentLib) $realRs
        Save-Seed $c
        foreach ($round in @('first', 'harness_new')) {
            if ($round -eq 'harness_new') {
                Write-Utf8 (Join-Path $c 'crates/agent/tests/harness_new.rs') "//! Harness: a new test target.`n`n#[test]`nfn runs() {`n    assert_eq!(std::hint::black_box(1), 1);`n}`n"
                Save-Seed $c 'harness: new test target'
            }
            $n = Get-ShimLineCount
            $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $null }
            $ran = @(Get-ShimRuns $n | Where-Object { $_.Crate -ceq $agentName } | ForEach-Object { $_.Target } | Sort-Object -Unique)
            if ($ran.Count -eq 0) { "${round}: agent ran no binary: $(Get-Tail $r.Text 8)"; continue }
            $want = @(& $exes @('test', '-p', $agentName, '--locked') | Where-Object { $_ -notmatch '^p2_(2|8)$' })
            if (($ran -join ',') -cne ($want -join ',')) { "${round}: agent ran '$($ran -join ', ')', expected the default minus the tier '$($want -join ', ')'" }
            if ($round -eq 'harness_new' -and $ran -cnotcontains 'harness_new') { 'harness_new did not run' }
            if ($r.Text -match '(?m)^==> cargo test .*--doc') { "${round}: a doc-test run (every library sets doctest = false, C24.20)" }
        }
    } -NoShimNeeded
}

# --- advisories mode (C24.7) -------------------------------------------------
if (-not $Offline -and (Select-Case 'T-P1.0-104')) {
    Test-Case 'T-P1.0-104' 'advisories mode: pnpm audit and cargo deny advisories only; fails on a vulnerability (C24.7)' {
        Reset-Clone $c $base
        $r = Invoke-CiMode $c @('-Mode', 'advisories')
        Assert-Mode $r $true @('audit', 'advisories', 'clean') @('lint', 'pnpm', 'static', 'licences', 'deny', 'appRelease', 'appDebug', 'test', 'clippy', 'prettier')
        if ($r.Summary -notmatch 'advisories only') { 'the job summary does not name advisories mode' }
        Write-Host "    clean advisories run took $($r.Secs) s (coder measured about 4 s)"
        Reset-Clone $c $base
        $p = Join-Path $c 'crates/store/Cargo.toml'
        Write-Utf8 $p (([System.IO.File]::ReadAllText($p)).TrimEnd("`n") + "`n`n[dependencies]`nsmallvec = `"=0.6.13`"`n")
        $u = Invoke-Cmd cargo @('metadata', '--format-version', '1') -WorkDir $c
        if ($u.Code -ne 0) { "lock update failed: $(Get-Tail $u.Text 5)"; return }
        Save-Seed $c
        foreach ($x in (Assert-Mode (Invoke-CiMode $c @('-Mode', 'advisories')) $false @() @() 'advisories' @('RUSTSEC-'))) { "(cargo) $x" }
        Reset-Clone $c $base
        $a = Invoke-Cmd pnpm @('--dir', 'app', 'add', 'lodash@4.17.11') -WorkDir $c
        if ($a.Code -ne 0) { "pnpm add failed: $(Get-Tail $a.Text 5)"; return }
        Disable-StaticChecks $c
        Save-Seed $c
        foreach ($x in (Assert-Mode (Invoke-CiMode $c @('-Mode', 'advisories')) $false @() @() 'audit' @('lodash'))) { "(npm) $x" }
        Reset-Clone $c $base
        $null = Invoke-Cmd pnpm @('--dir', 'app', 'install', '--frozen-lockfile') -WorkDir $c
    }
}

# --- dependency triggers (C24.2) ---------------------------------------------
if (-not $Offline -and (Select-Case 'T-P1.0-99')) {
    Test-Case 'T-P1.0-99' 'dependency changes trigger cargo deny, pnpm audit and the npm licence check (C24.2)' {
        $npmSeed = Join-Path $WorkRoot 'seed-npm'
        if (Test-Path -LiteralPath $npmSeed) { Remove-Item -LiteralPath $npmSeed -Recurse -Force }
        Write-Utf8 (Join-Path $npmSeed 'package.json') "{ `"name`": `"harness-seed-npm`", `"version`": `"1.0.0`", `"license`": `"GPL-3.0-only`", `"main`": `"index.js`" }`n"
        Write-Utf8 (Join-Path $npmSeed 'index.js') "module.exports = 1;`n"
        Reset-Clone $c $base
        $a = Invoke-Cmd pnpm @('--dir', 'app', 'add', "file:$($npmSeed.Replace('\', '/'))") -WorkDir $c
        if ($a.Code -ne 0) { "pnpm add failed: $(Get-Tail $a.Text 5)"; return }
        Disable-StaticChecks $c
        Save-Seed $c
        foreach ($x in (Assert-Mode (Invoke-Changed $c $base) $false @('audit') @() 'licences' @('harness-seed-npm'))) { "(a) npm GPL: $x" }
        Reset-Clone $c $base
        $a = Invoke-Cmd pnpm @('--dir', 'app', 'add', 'lodash@4.17.11') -WorkDir $c
        if ($a.Code -ne 0) { "pnpm add failed: $(Get-Tail $a.Text 5)"; return }
        Disable-StaticChecks $c
        Save-Seed $c
        foreach ($x in (Assert-Mode (Invoke-Changed $c $base) $false @() @() 'audit' @('lodash'))) { "(b) lodash: $x" }
        Reset-Clone $c $base
        $null = Invoke-Cmd pnpm @('--dir', 'app', 'install', '--frozen-lockfile') -WorkDir $c
        $crate = Join-Path $WorkRoot 'seed-crate'
        if (Test-Path -LiteralPath $crate) { Remove-Item -LiteralPath $crate -Recurse -Force }
        Write-Utf8 (Join-Path $crate 'Cargo.toml') "[package]`nname = `"harness-seed-crate`"`nversion = `"0.1.0`"`nedition = `"2021`"`nlicense = `"GPL-3.0-only`"`n"
        Write-Utf8 (Join-Path $crate 'src/lib.rs') "//! Seed crate.`n"
        $p = Join-Path $c 'crates/store/Cargo.toml'
        Write-Utf8 $p (([System.IO.File]::ReadAllText($p)).TrimEnd("`n") + "`n`n[dependencies]`nharness-seed-crate = { path = `"$($crate.Replace('\', '/'))`" }`n")
        $u = Invoke-Cmd cargo @('metadata', '--format-version', '1') -WorkDir $c
        if ($u.Code -ne 0) { "lock update failed: $(Get-Tail $u.Text 5)"; return }
        Save-Seed $c
        foreach ($x in (Assert-Mode (Invoke-Changed $c $base) $false @() @() 'deny' @('GPL-3\.0'))) { "(c) GPL crate: $x" }
    }
}

# --- the workflow's inline steps, run locally (C24.4, C24.1) -----------------
function Get-StepScript([string]$Name) {
    $y = [System.IO.File]::ReadAllText((Join-Path $repoRoot '.github/workflows/ci.yml'))
    $m = [regex]::Match($y, '(?ms)^\s{6}- name: ' + [regex]::Escape($Name) + '\s*\r?\n(.*?)^\s{8}run: \|\s*\r?\n(.*?)(?=^\s{0,9}\S|\z)')
    if (-not $m.Success) { throw "workflow step '$Name' not found" }
    (($m.Groups[2].Value -split "`r?`n") | ForEach-Object { if ($_.Length -ge 10) { $_.Substring(10) } else { $_.TrimStart() } }) -join "`n"
}
function Invoke-StepScript([string]$Script, [string]$WorkDir, [hashtable]$Env) {
    $file = Join-Path $WorkRoot ('step-' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.ps1')
    Write-Utf8 $file $Script
    try { Invoke-Cmd powershell.exe @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $file) -WorkDir $WorkDir -Env $Env }
    finally { Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue }
}

if (-not $Offline -and (Select-Case 'T-P1.0-84')) {
    Test-Case 'T-P1.0-84' 'workflow cargo-deny install: the committed checksum matches; a wrong one fails (C24.4)' {
        $script = Get-StepScript 'Install cargo-deny'
        $ver = [regex]::Match([System.IO.File]::ReadAllText((Join-Path $repoRoot '.github/workflows/ci.yml')), 'CARGO_DENY_VERSION:\s*(\S+)').Groups[1].Value
        foreach ($variant in @('good', 'bad')) {
            $dir = Join-Path $WorkRoot "deny-$variant"
            if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
            New-Item -ItemType Directory -Force -Path (Join-Path $dir 'scripts'), (Join-Path $dir 'tmp') | Out-Null
            $sums = [System.IO.File]::ReadAllText((Join-Path $repoRoot 'scripts/tool-checksums.txt'))
            if ($variant -eq 'bad') { $sums = [regex]::Replace($sums, '(?m)^[0-9a-f]{64}(?=  cargo-deny-)', ('0' * 64)) }
            Write-Utf8 (Join-Path $dir 'scripts/tool-checksums.txt') $sums
            $ghPath = Join-Path $dir 'github_path.txt'
            Write-Utf8 $ghPath ''
            $r = Invoke-StepScript $script $dir @{ CARGO_DENY_VERSION = $ver; RUNNER_TEMP = (Join-Path $dir 'tmp'); GITHUB_PATH = $ghPath }
            if ($variant -eq 'good') {
                if ($r.Code -ne 0) { "the install failed with the committed checksum: $(Get-Tail $r.Text 6)" }
                elseif ($r.Text -notmatch "cargo-deny $([regex]::Escape($ver))") { "the installed binary does not report $ver" }
                if ([System.IO.File]::ReadAllText($ghPath) -match '\.cargo[\\/]bin') { 'cargo-deny was added from ~/.cargo/bin' }
            }
            elseif ($r.Code -eq 0) { 'the install passed with a wrong checksum' }
            elseif ($r.Text -notmatch 'SHA-256 mismatch') { "a wrong checksum failed, but not on the checksum: $(Get-Tail $r.Text 4)" }
            Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

if (Select-Case 'T-P1.0-85') {
    Test-Case 'T-P1.0-85/281/378' 'daily full run gate: skips after a successful run titled CI daily full run or CI weekly full run at the same commit, never after an advisory or manual run alone; fails closed (C24.1, C24.7, C24.15, C24.24)' {
        $script = Get-StepScript 'Daily full run gate'
        $port = 18000 + (Get-Random -Maximum 2000)
        $run = { param($Title, $N) "{`"html_url`":`"https://example.invalid/run/$N`",`"created_at`":`"2026-12-14T18:11:00Z`",`"display_title`":`"$Title`"}" }
        foreach ($k in @(@('378a one daily success', "{`"total_count`":1,`"workflow_runs`":[$(& $run 'CI daily full run' 1)]}", 'true'),
                         @('378b one weekly success from before the switch', "{`"total_count`":1,`"workflow_runs`":[$(& $run 'CI weekly full run' 7)]}", 'true'),
                         @('378c a manual full run only', "{`"total_count`":1,`"workflow_runs`":[$(& $run 'CI manual full run' 8)]}", 'false'),
                         @('378d near names only', "{`"total_count`":2,`"workflow_runs`":[$(& $run 'CI daily full run (old)' 9),$(& $run 'CI Daily full run' 10)]}", 'false'),
                         @('281a an advisory success only', "{`"total_count`":1,`"workflow_runs`":[$(& $run 'CI daily advisory checks' 2)]}", 'false'),
                         @('281b an advisory success newer than a daily one', "{`"total_count`":2,`"workflow_runs`":[$(& $run 'CI daily advisory checks' 3),$(& $run 'CI daily full run' 4)]}", 'true'),
                         @('281c another case', "{`"total_count`":2,`"workflow_runs`":[$(& $run 'ci weekly full run' 5),$(& $run 'ci daily full run' 6)]}", 'false'),
                         @('no success', '{"total_count":0,"workflow_runs":[]}', 'false'),
                         @('API error', $null, 'false'))) {
            $job = $null
            if ($null -ne $k[1]) {
                $ready = Join-Path $WorkRoot "gate-ready-$port.txt"
                Remove-Item -LiteralPath $ready -Force -ErrorAction SilentlyContinue
                $job = Start-Job -ArgumentList $port, $k[1], $ready -ScriptBlock {
                    param($Port, $Body, $Ready)
                    $l = New-Object System.Net.Sockets.TcpListener ([System.Net.IPAddress]::Loopback), $Port
                    $l.Start()
                    [System.IO.File]::WriteAllText($Ready, 'ready')
                    $client = $l.AcceptTcpClient()
                    $s = $client.GetStream()
                    $reader = New-Object System.IO.StreamReader $s
                    $first = $reader.ReadLine()
                    while (($line = $reader.ReadLine()) -ne '') { }
                    $bytes = [System.Text.Encoding]::UTF8.GetBytes($Body)
                    $head = "HTTP/1.1 200 OK`r`nContent-Type: application/json`r`nContent-Length: $($bytes.Length)`r`nConnection: close`r`n`r`n"
                    $hb = [System.Text.Encoding]::ASCII.GetBytes($head)
                    $s.Write($hb, 0, $hb.Length); $s.Write($bytes, 0, $bytes.Length); $s.Flush()
                    $client.Close(); $l.Stop()
                    $first
                }
                for ($w = 0; $w -lt 100 -and -not (Test-Path -LiteralPath $ready); $w++) { Start-Sleep -Milliseconds 200 }
            }
            $out = Join-Path $WorkRoot 'gate-output.txt'; $sum = Join-Path $WorkRoot 'gate-summary.md'
            Write-Utf8 $out ''; Write-Utf8 $sum ''
            $api = if ($null -ne $k[1]) { "http://127.0.0.1:$port" } else { "http://127.0.0.1:1" }
            $r = Invoke-StepScript $script $WorkRoot @{ GH_TOKEN = 'harness-not-a-token'; GITHUB_WORKFLOW_REF = 'owner/repo/.github/workflows/ci.yml@refs/heads/main'; GITHUB_API_URL = $api; GITHUB_REPOSITORY = 'owner/repo'; GITHUB_SHA = 'abc123'; GITHUB_OUTPUT = $out; GITHUB_STEP_SUMMARY = $sum }
            $request = if ($job) { Receive-Job -Job $job -Wait -AutoRemoveJob } else { '' }
            if ($r.Code -ne 0) { "$($k[0]): the gate step failed (exit $($r.Code)); it must never fail the job: $(Get-Tail $r.Text 4)" }
            $o = [System.IO.File]::ReadAllText($out)
            if ($o -notmatch "(?m)^skip=$($k[2])$") { "$($k[0]): GITHUB_OUTPUT is '$($o.Trim())', expected skip=$($k[2])" }
            if ($k[2] -eq 'true' -and [System.IO.File]::ReadAllText($sum) -notmatch 'skipped') { "$($k[0]): the summary does not say the full run was skipped and why" }
            if ($job) {
                foreach ($q in @('event=schedule', 'status=success', 'head_sha=abc123', 'per_page=100', '/repos/owner/repo/actions/workflows/ci.yml/runs')) {
                    if ("$request" -notmatch [regex]::Escape($q)) { "$($k[0]): the API request '$request' lacks $q" }
                }
            }
        }
    } -NoShimNeeded
}

# --- full mode with and without parameters (C24.6) --------------------------
if (Select-Case 'T-P1.0-88') {
    Test-Case 'T-P1.0-88' 'no parameters equals -Mode full: every step, release build (C24.6)' {
        Reset-Clone $c $base
        $a = Invoke-CiMode $c @()
        $b = Invoke-CiMode $c @('-Mode', 'full')
        foreach ($p in (Assert-Mode $a $true (@('lint', 'pnpm', 'static', 'audit', 'licences', 'types', 'deny', 'appRelease', 'devtools', 'clean') + $frontAll + @('fmt', 'clippy', 'test')) @('appDebug', 'advisories'))) { "(no parameters) $p" }
        $ai = [array]::IndexOf($a.Ran, 'tauri build --no-bundle')
        foreach ($d in @('audit', 'licences', 'deny')) {
            $di = @(for ($i = 0; $i -lt $a.Ran.Count; $i++) { if ($a.Ran[$i] -match $S[$d]) { $i } })
            if ($di.Count -and $di[0] -lt $ai) { "(no parameters) '$d' ran before the app build (C24.4b)" }
        }
        if ($a.Text -notmatch '(?m)^==> cargo test\s*$') { 'full mode does not test the whole workspace' }
        if ($a.Skipped.Count) { "full mode skipped: $($a.Skipped -join ', ')" }
        if (($a.Ran -replace '\(\d+ files\)', '' -join '|') -ne ($b.Ran -replace '\(\d+ files\)', '' -join '|')) { "no parameters ran '$($a.Ran -join '; ')' but -Mode full ran '$($b.Ran -join '; ')'" }
        if ($b.Code -ne 0) { "-Mode full failed: $(Get-Tail $b.Text 8)" }
    }
}

Remove-Item -LiteralPath $summaryFile -Force -ErrorAction SilentlyContinue
Write-Summary 'ci-modes-harness'
