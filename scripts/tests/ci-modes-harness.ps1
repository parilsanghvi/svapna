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
    clean = '^clean tree$'; classTable = '^class table version check \(A2 T1\)$'; daemonCheck = '^cargo check \(svapna-daemon, as installed\)$'
    judge = '^judge results check \(A5 K1\)$'; ui = '^browser checks \(UI-4\)$'; features = '^feature checks in the browser$'; checker = '^tests of the browser checks \(UI-4\)$'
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
    # C24.26: any changed .rs file also runs the heavy targets' static scans.
    $scanPairs = @((Get-CloneList $c 'staticScans').Keys)
    $pairs = Get-RunList $r
    if ($null -eq $pairs) { "expected one 'cargo test --no-run' step for $($e.All -join ', ')"; return }
    $crates = @($pairs | ForEach-Object { ($_ -split '/', 2)[0] } | Sort-Object -Unique)
    foreach ($n in $e.All) { if ($crates -cnotcontains $n) { "C24.20: $n (changed, or a dependent) runs no binary: '$($pairs -join ', ')'" } }
    foreach ($p in $pairs) { if ($e.All -cnotcontains ($p -split '/', 2)[0] -and $scannerPairs -cnotcontains $p -and $scanPairs -cnotcontains $p) { "C24.18: $p runs, though its crate is not changed, not a dependent, no scanner and no static scan" } }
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
# Replayed older trees do not ignore scripts/node_modules, which the branch's pnpm step fills.
Add-Utf8 (Join-Path $c '.git/info/exclude') "`n/scripts/node_modules/`n"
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
            # C24.2 with C24.20, C24.26 (Q70): every target of every crate runs from one build, heavy crates included, and nothing is named as left out.
            $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
            $want = (@($meta.packages | ForEach-Object { [string]$_.name } | Sort-Object) -join ', ')
            $pairs = Get-RunList $r
            $got = if ($null -ne $pairs) { (@($pairs | ForEach-Object { ($_ -split '/', 2)[0] } | Sort-Object -Unique) -join ', ') } else { '' }
            if ($got -cne $want) { "every crate did not run from one build: '$got', expected '$want'" }
            foreach ($t in @('svapna-agent/p1_4', 'svapna-daemon/p2_2', 'svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-daemon/p2_5', 'svapna-daemon/o3')) { if (@($pairs) -cnotcontains $t) { "T-P1.0-401: $t did not run, though an unclassified file runs every target (Q70)" } }
            if ($r.Text -match '\((daily|weekly) tier' -or $r.Text -match 'daily full run, C24\.26\)') { 'T-P1.0-401: the output names a tier or a left-out target' }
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
        # C24.34: the static checks' script cases run only for a class ci change (T-P1.0-451).
        if ($k[0] -in @('T-P1.0-89a', 'T-P1.0-89b', 'T-P1.0-91', 'T-P1.0-275h')) {
            $cut = $k[0] -in @('T-P1.0-89a', 'T-P1.0-89b')
            if (($r.Skipped -ccontains 'tests of the CI scripts') -ne $cut) { "the script cases are reported as skipped=$(-not $cut), expected $cut (C24.34)" }
            if (($r.Text -cmatch '(?m)^static\.ps1: [1-9]\d* script cases skipped') -ne $cut) { "static.ps1 skipped its script cases: $(-not $cut), expected $cut (C24.34)" }
            if ($cut -and $r.Summary -notmatch 'tests of the CI scripts') { 'the summary does not name the skipped script cases (C24.34)' }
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
        # Which steps run is the question here, so static.ps1 is stubbed.
        Skip-ShimVitest
        Disable-StaticChecks $c
        Save-Seed $c
        foreach ($b in @('0123456789abcdef0123456789abcdef01234567', 'not a commit', '')) {
            $r = if ($b -eq '') { Invoke-CiMode $c @('-Mode', 'changed', '-AppBuild', 'debug') } else { Invoke-Changed $c $b }
            $name = if ($b) { "base '$b'" } else { 'no -Base' }
            if ($b -eq '') { $found = @(Assert-Mode $r $true (@('lint', 'audit', 'licences', 'types', 'deny') + $rustAny + $frontAll) @()) }
            else {
                # A2 T1: a run given a base it can't find stops at the class table check, with every step before it run.
                $found = @(Assert-Mode $r $false @('lint', 'pnpm', 'static') @() 'classTable' @([regex]::Escape("running every check (fail closed: the base commit '$b' is not available)")))
                if ($r.Skipped.Count) { $found += "skipped: $($r.Skipped -join ', ')" }
            }
            foreach ($p in $found) { "${name}: $p" }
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

# --- hook mode without tests, and heavy crates in changed mode (C24.11, C24.13, C24.26), cargo shim T5 ----------
$agentName = 'svapna-agent'
$daemonName = 'svapna-daemon'
# A shim line's cargo arguments, without the TEMP and TMP tail.
function Get-ShimArgs($T) { ($T.Line -replace '^cargo ', '' -replace ' \[TEMP=.*$', '') }
function Get-Distinct($Tests) { @($Tests | ForEach-Object { $_.Crate } | Select-Object -Unique) }
# C24.26 retires the daily tier (C24.12): no output or summary may name a tier.
$tierAny = '(?m)^--- skipped: cargo test \([^)]*\) \((daily|weekly) tier'
$tierWhyAny = '(daily|weekly) tier: runs in the (daily|weekly) full run'
# C24.26, Q71: the left-out lines of a changed-mode log: crate -> targets.
function Get-LeftOut([string]$Text) {
    $h = @{}
    foreach ($m in [regex]::Matches($Text, '(?m)^--- skipped: cargo test \(([^:()]+): ([^)]*)\) \(daily full run, C24\.26\)\s*$')) { $h[$m.Groups[1].Value] = @($m.Groups[2].Value -split ',\s*' | Where-Object { $_ }) }
    $h
}
# The clone's targets from cargo metadata: crate -> @{ Unit = lib and bin targets; Tests = integration test targets }.
function Get-CloneTargets([string]$Dir) {
    $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $Dir).Text | ConvertFrom-Json
    $h = @{}
    foreach ($p in @($meta.packages)) {
        $unit = @(); $tests = @()
        foreach ($t in @($p.targets)) {
            $kinds = @($t.kind | ForEach-Object { [string]$_ })
            if ($t.PSObject.Properties['test'] -and $t.test -eq $false) { continue }
            if ($t.PSObject.Properties['required-features'] -and @($t.'required-features' | Where-Object { $_ }).Count) { continue }
            if ($kinds -contains 'test') { $tests += [string]$t.name }
            elseif (@($kinds | Where-Object { @('lib', 'rlib', 'dylib', 'cdylib', 'staticlib', 'proc-macro', 'bin') -contains $_ }).Count) { $unit += [string]$t.name }
        }
        $h[[string]$p.name] = @{ Unit = $unit; Tests = $tests }
    }
    $h
}

if (Select-Case 'T-P1.0-261h') {
    Test-Case 'T-P1.0-261h' 'the select-all commit: hook mode runs one workspace clippy and no cargo test, whatever SVAPNA_HOOK_FULL or SVAPNA_TESTS_FULL say, and leaves a leftover svapna-hook-passes folder alone; changed mode runs every target of every crate, agent and daemon included, and names nothing as left out (C24.13, C24.26, Q24, Q70)' {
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
        foreach ($t in @('svapna-agent/p1_4', 'svapna-agent/p2_3', 'svapna-daemon/p2_2', 'svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-daemon/p2_5', 'svapna-daemon/o3')) { if ($gp -cnotcontains $t) { "269/401: $t did not run, though a workspace-wide change runs every target (Q70)" } }
        foreach ($k in @((Get-LeftOut $g.Text).Keys)) { "401/404: changed mode names $k's targets as left out after a workspace-wide change" }
        if ($g.Text -match $tierAny -or $g.Summary -match $tierWhyAny -or $g.Summary -match 'daily full run \(C24\.26\)') { '401/402: the output or summary names a tier or a left-out target' }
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

if (Select-Case 'T-P1.0-389h') {
    Test-Case 'T-P1.0-389h' 'changed mode, cargo shim T5: a daemon or agent source change runs the heavy crate''s unit targets, each static-scan module once, filtered by <module>:: after its --list check, and the dependents'' unit targets; machine 1''s log and summary name the targets left out with daily full run (C24.26); SVAPNA_TESTS_FULL does not change the selection; hook mode runs no test; a covered path of the retired tier selects nothing more (C24.26, C24.13, Q63, Q71)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: cargo shim T5 gives the artifacts and stubs'; return }
        $scans = Get-CloneList $c 'staticScans'
        $helpers = Get-CloneList $c 'helperTargets'
        $targets = Get-CloneTargets $c
        if ($scans.Count -ne 8) { "precondition: the clone's static-scan list has $($scans.Count) entries, not 8 (T-P1.0-396)" }
        $scanArgs = @{}
        foreach ($p in $scans.Keys) { $scanArgs[$p] = (@($scans[$p] | ForEach-Object { "$($_)::" }) -join ' ') }
        $kinds = @(
            @('389a/404a daemon lib', 'crates/daemon/src/lib.rs', $daemonName, @('o3', 'perf_log'), @{ 'svapna-app' = @('relay', 'a4_notify') }),
            @('389b agent lib', $agentLib, $agentName, @('p1_4', 'p2_2', 'p2_3', 'p2_8', 'perf_same'), @{ $daemonName = @('o3', 'p2_2') })
        )
        foreach ($k in $kinds) {
            Reset-Clone $c $base
            Add-Utf8 (Join-Path $c $k[1]) $realRs
            Save-Seed $c "harness: $($k[0])"
            $deps = @((Get-Expected @($k[2])).All | Where-Object { $_ -cne $k[2] })
            $first = $null
            foreach ($sw in @($null, '1', '0')) {
                $l = "$($k[0]) SVAPNA_TESTS_FULL=$(if ($null -eq $sw) { 'unset' } else { $sw })"
                Set-ShimBuild
                $n = Get-ShimLineCount
                $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $sw }
                if ($r.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $r.Text 8)"; continue }
                $runs = @(Get-ShimRuns $n)
                $pairs = @($runs | ForEach-Object { $_.Pair })
                $runArgs = Get-ShimRunArgs $n
                $lists = @(Get-ShimLists $n | ForEach-Object { $_.Pair })
                foreach ($t in @($targets[$k[2]].Unit)) { if ($pairs -cnotcontains "$($k[2])/$t") { "${l}: $($k[2])'s unit target $t did not run" } }
                foreach ($t in @($targets[$k[2]].Tests)) {
                    $p = "$($k[2])/$t"
                    if ($pairs -cnotcontains $p) { continue }
                    if (-not $scans.ContainsKey($p)) { "${l}: $p ran whole; a changed heavy crate runs only its unit targets, its static scans and its changed test files' pairs (C24.26)" }
                }
                foreach ($p in @($scans.Keys | Sort-Object)) {
                    $times = @($pairs | Where-Object { $_ -ceq $p }).Count
                    if ($times -ne 1) { "${l}: the static-scan target $p ran $times times, expected once (397)"; continue }
                    if ($runArgs[$p] -cne $scanArgs[$p]) { "${l}: $p ran with '$($runArgs[$p])', expected only the filter '$($scanArgs[$p])' (Q63)" }
                    if ($lists -cnotcontains $p) { "${l}: $p ran without its --list check (C24.26)" }
                    if ($r.Text -notmatch ('(?m)^==> test ' + [regex]::Escape($p) + ' \(static scans: ' + [regex]::Escape(($scans[$p] -join ', ')) + '\)\s*$')) { "${l}: the log does not label $p as 'test $p (static scans: ...)' (Q71)" }
                }
                foreach ($d in $deps) {
                    foreach ($t in @($targets[$d].Unit)) { if ($pairs -cnotcontains "$d/$t") { "${l}: the dependent $d's unit target $t did not run (390)" } }
                    foreach ($t in @($targets[$d].Tests)) { $p = "$d/$t"; if ($pairs -ccontains $p -and -not $scans.ContainsKey($p)) { "${l}: the dependent's integration target $p ran (390)" } }
                }
                $left = Get-LeftOut $r.Text
                foreach ($t in $k[3]) { if (@($left[$k[2]]) -cnotcontains $t) { "${l}: the log does not name $($k[2]) $t as left out with 'daily full run (C24.26)' (404)" } }
                foreach ($dc in $k[4].Keys) { foreach ($t in $k[4][$dc]) { if (@($left[$dc]) -cnotcontains $t) { "${l}: the log does not name the dependent $dc's $t as left out (404)" } } }
                foreach ($dc in @($left.Keys)) {
                    foreach ($t in @($left[$dc])) {
                        if ($scans.ContainsKey("$dc/$t")) { "${l}: $dc $t ran its static scans but is named as left out (Q71)" }
                        if (@($helpers[$dc]) -ccontains $t) { "${l}: the helper $dc $t is named as left out (Q71)" }
                        if ($pairs -ccontains "$dc/$t") { "${l}: $dc $t ran but is named as left out" }
                    }
                    if ($dc -cne $k[2] -and $deps -cnotcontains $dc) { "${l}: $dc, neither changed nor a dependent, is named (Q71)" }
                }
                foreach ($dc in @($left.Keys)) { if ($r.Summary -notmatch [regex]::Escape("cargo test (${dc}: $($left[$dc] -join ', '))")) { "${l}: the summary does not name $dc's left-out targets (404f)" } }
                if ($r.Summary -notmatch 'daily full run \(C24\.26\)') { "${l}: the summary does not say 'daily full run (C24.26)'" }
                if ((Get-CiOwnText $r.Text) -match '(?i)(daily|weekly) tier' -or $r.Summary -match '(?i)(daily|weekly) tier') { "${l}: the output or summary names a tier (402)" }
                $shape = "$((@($pairs | Sort-Object) -join ',')) | $((@($scans.Keys | Sort-Object | ForEach-Object { $runArgs[$_] }) -join ',')) | $((@($left.Keys | Sort-Object | ForEach-Object { "$($_):$($left[$_] -join '+')" }) -join ','))"
                if ($null -eq $first) { $first = $shape } elseif ($shape -cne $first) { "${l}: the selection differs from the run with SVAPNA_TESTS_FULL unset (403)" }
            }
            $n = Get-ShimLineCount
            $hk = Invoke-CiMode $c @('-Mode', 'hook', '-Base', $base) @{ SVAPNA_TESTS_FULL = $null }
            if ($hk.Code -ne 0) { "$($k[0]) hook: ci.ps1 failed: $(Get-Tail $hk.Text 8)" }
            if (@(Get-ShimTests $n).Count -or @(Get-ShimRuns $n).Count -or @(Get-ShimLists $n).Count) { "$($k[0]) hook: a cargo test, a stub or a --list call ran (406, C24.13)" }
            if ($hk.Text -match $tierAny -or $hk.Text -match 'daily full run \(C24\.26\)') { "$($k[0]) hook: the output names a tier or a left-out target" }
        }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/agent/src/workspace/mod.rs') "`n/// Harness: a change under the retired tier's covered path.`npub const HARNESS_WS: u8 = 1;`n"
        Save-Seed $c 'harness: workspace/mod.rs'
        $n = Get-ShimLineCount
        $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $null }
        $pairs = @(Get-ShimRuns $n | ForEach-Object { $_.Pair })
        if ($r.Code -ne 0) { "402b workspace/mod.rs: ci.ps1 failed: $(Get-Tail $r.Text 8)" }
        foreach ($t in @('svapna-agent/p2_2', 'svapna-agent/p2_8')) { if ($pairs -ccontains $t) { "402b: $t ran for a change under crates/agent/src/workspace/; the covered paths are retired" } }
    }
}

if (Select-Case 'T-P1.0-398h') {
    Test-Case 'T-P1.0-398h' 'a listed static module that matches no test stops the run at its --list check, naming the target and the module; statics_old::x does not count; two matching tests pass; a failing --list call stops the run (C24.26, Q52, Q63)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: cargo shim T5 answers --list'; return }
        $p = "$daemonName/o5"
        $stub = 'statics::harness_scan_stub'
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/protocol/src/lib.rs') $realRs
        Save-Seed $c 'harness: protocol lib'
        $variants = @(
            @('398a no statics:: test', @{ Unlist = @{ $p = @($stub) } }, $false),
            @('398b only statics_old::x', @{ Unlist = @{ $p = @($stub) }; List = @{ $p = @('statics_old::x') } }, $false),
            @('398c statics::a and statics::b', @{ Unlist = @{ $p = @($stub) }; List = @{ $p = @('statics::a', 'statics::b') } }, $true),
            @('398d the --list call exits 101', @{ ListFail = @($p) }, $false)
        )
        foreach ($v in $variants) {
            $o = $v[1]
            $ul = if ($o.ContainsKey('Unlist')) { $o.Unlist } else { @{} }
            $li = if ($o.ContainsKey('List')) { $o.List } else { @{} }
            $lf = if ($o.ContainsKey('ListFail')) { $o.ListFail } else { @() }
            Set-ShimBuild -Unlist $ul -List $li -ListFail $lf
            $n = Get-ShimLineCount
            try { $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $null } }
            finally { Set-ShimFailures }
            $runArgs = Get-ShimRunArgs $n
            if ($v[2]) {
                if ($r.Code -ne 0) { "$($v[0]): ci.ps1 failed: $(Get-Tail $r.Text 8)" }
                if ($runArgs[$p] -cne 'statics::') { "$($v[0]): $p ran with '$($runArgs[$p])', expected 'statics::'" }
                continue
            }
            if ($r.Code -eq 0) { "$($v[0]): the run passed" }
            if ($runArgs.ContainsKey($p)) { "$($v[0]): $p's binary ran after its --list check failed" }
            $want = if ($v[0] -match '398d') { "the test list of $p failed" } else { "$p lists no test in the static scan module statics" }
            if ($r.Text -notmatch [regex]::Escape($want)) { "$($v[0]): the failure does not say '$want': $(Get-Tail $r.Text 6)" }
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
# C24.18, C24.26, C24.27: the branch's target lists and time table name targets an older tree lacks; a replay keeps only the ones it has.
function Set-ReplayLists {
    $targets = Get-CloneTargets $c
    $have = @{}
    foreach ($crate in $targets.Keys) { foreach ($t in @($targets[$crate].Tests)) { $have["$crate/$t"] = $true } }
    $ci = Join-Path $c 'scripts/ci.ps1'
    $text = [System.IO.File]::ReadAllText($ci)
    $block = [regex]::Match($text, '(?ms)^\$staticScans = @\{\r?\n(.*?)^\}')
    if ($block.Success) {
        $kept = @($block.Groups[1].Value -split "(?<=\n)" | Where-Object { $_ -and -not ($_ -match "^\s*'([^']+)' = " -and -not $have.ContainsKey($Matches[1])) })
        $text = $text.Remove($block.Groups[1].Index, $block.Groups[1].Length).Insert($block.Groups[1].Index, ($kept -join ''))
        Write-Utf8 $ci $text
    }
    $block = [regex]::Match($text, '(?ms)^\$helperTargets = @\{\r?\n(.*?)^\}')
    if ($block.Success) {
        $kept = @($block.Groups[1].Value -split "(?<=\n)" | Where-Object { $_ } | ForEach-Object {
            if ($_ -notmatch "^\s*'([^']+)' = @\(") { return $_ }
            $crate = $Matches[1]
            [regex]::Replace($_, '(?<=@\()[^)]*', { param($m) (@([regex]::Matches($m.Value, "'([^']+)'") | Where-Object { $have.ContainsKey("$crate/$($_.Groups[1].Value)") } | ForEach-Object { $_.Value }) -join ', ') })
        })
        $text = $text.Remove($block.Groups[1].Index, $block.Groups[1].Length).Insert($block.Groups[1].Index, ($kept -join ''))
        Write-Utf8 $ci $text
    }
    $block = [regex]::Match($text, '(?ms)^\$scannerTargets = @\{\r?\n(.*?)^\}')
    if ($block.Success) {
        $crate = ''
        $kept = @($block.Groups[1].Value -split "(?<=\n)" | Where-Object { $_ } | ForEach-Object {
            if ($_ -match "^\s*'([^']+)' = @\{") { $crate = $Matches[1] }
            elseif ($_ -match "^\s*'([^']+)' = @\(" -and -not $have.ContainsKey("$crate/$($Matches[1])")) { return }
            $_
        })
        $text = $text.Remove($block.Groups[1].Index, $block.Groups[1].Length).Insert($block.Groups[1].Index, ($kept -join ''))
        Write-Utf8 $ci $text
    }
    $block = [regex]::Match($text, '(?ms)^\$dailyTests = @\{\r?\n(.*?)^\}')
    if ($block.Success) {
        $kept = [regex]::Replace($block.Groups[1].Value, "(?ms)^    '([^']+)' = @\(\r?\n.*?^    \)\r?\n", { param($m) if ($have.ContainsKey($m.Groups[1].Value) -and @([regex]::Matches($m.Value, "File = '([^']+)'") | Where-Object { -not (Test-Path -LiteralPath (Join-Path $c $_.Groups[1].Value)) }).Count -eq 0) { $m.Value } else { '' } })
        $text = $text.Remove($block.Groups[1].Index, $block.Groups[1].Length).Insert($block.Groups[1].Index, $kept)
        Write-Utf8 $ci $text
    }
    $tt = Join-Path $c 'scripts/ci-test-times.json'
    if (Test-Path -LiteralPath $tt) {
        $o = [System.IO.File]::ReadAllText($tt) | ConvertFrom-Json
        $t = [ordered]@{}
        foreach ($p in $o.PSObject.Properties) { if ($have.ContainsKey($p.Name)) { $t[$p.Name] = $p.Value } }
        Write-Utf8 $tt ((ConvertTo-Json -InputObject $t -Depth 3) + "`n")
    }
}
# Lays the branch's scripts/ over the checked-out commit and folds them into it, keeping its parents.
function Add-BranchScripts([switch]$StubStatic) {
    $co = Invoke-Git $c @('checkout', $base, '--', 'scripts')
    if ($co.Code -ne 0) { throw "git checkout $base -- scripts failed: $($co.Text)" }
    if ($StubStatic) { Disable-StaticChecks $c }
    Set-ReplayLists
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

# T-P1.0-323 is retired with the daily tier (C24.26); T-P1.0-389h covers a covered path that selects nothing more.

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
                    if ($lines[$i] -notmatch '^==> test \S+/\S+( \(static scans: [^)]*\))?\s*$') { continue }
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

# --- several machines (C24.27), cargo shim T5 ---------------------------------
# ci.ps1's share lines: the whole assignment, and this machine's share as pairs.
function Get-ShareLines($r) {
    $all = [regex]::Match($r.Text, '(?m)^ci\.ps1: test shares: (.*?)\s*$')
    $mine = [regex]::Match($r.Text, '(?m)^ci\.ps1: machine (\d+) of (\d+) runs: (.*?)\.\s*$')
    $pairs = @()
    if ($mine.Success -and $mine.Groups[3].Value -cne 'no test') { $pairs = @([regex]::Matches($mine.Groups[3].Value, '(?:^|, )(\S+/\S+) \(') | ForEach-Object { $_.Groups[1].Value }) }
    [pscustomobject]@{ All = $(if ($all.Success) { $all.Groups[1].Value } else { '' }); Has = $mine.Success; Pairs = $pairs }
}
function Invoke-Machine([string]$From, [int]$Machine, [string]$Mode = 'changed', [hashtable]$Env = @{}) {
    $a = @('-Mode', $Mode, '-AppBuild', 'debug', '-Machine', "$Machine", '-Machines', '4')
    if ($Mode -ne 'full') { $a += @('-Base', $From) }
    Invoke-CiMode $c $a $Env
}
# A base commit whose scripts/ci-test-times.json gives every integration test target $Seconds, with $Extra on top; returns its sha.
function Set-TimeTable([int]$Seconds, [hashtable]$Extra = @{}) {
    $targets = Get-CloneTargets $c
    $t = [ordered]@{}
    foreach ($crate in @($targets.Keys | Sort-Object)) { foreach ($x in @($targets[$crate].Tests | Sort-Object)) { $t["$crate/$x"] = $Seconds } }
    foreach ($k in $Extra.Keys) { $t[$k] = $Extra[$k] }
    Write-Utf8 (Join-Path $c 'scripts/ci-test-times.json') ((ConvertTo-Json -InputObject $t -Depth 3) + "`n")
    Save-Seed $c 'harness: seeded time table'
    Get-Head $c
}
# Machines 2 to 4 may run only these steps (C24.27, Q76).
$shareSteps = '^(tool check$|pnpm install|vite build$|cargo test --no-run|test \S+/\S+|clean tree$|test-map rules)'

if (Select-Case 'T-P1.0-413h') {
    Test-Case 'T-P1.0-413h' 'four machines in changed mode, cargo shim T5: each works out the same assignment and runs exactly its share; together the shares are the selection; machine 1 alone runs the other checks, every machine with tests the clean-tree check; each summary names its machine; select mode answers share; at 900 s or less machines 2 to 4 stop before any build and machine 1 runs every test; above it an empty share stops too; a failing binary stops only its machine (C24.27, C24.5, Q74, Q76)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: cargo shim T5 gives the artifacts and stubs'; return }
        $out = Join-Path $WorkRoot 'github-output.txt'
        Reset-Clone $c $base
        $from = Set-TimeTable 200
        Add-Utf8 (Join-Path $c 'crates/winsys/src/lib.rs') $realRs
        Save-Seed $c 'harness: winsys lib, over 900 s'
        $one = Invoke-Changed $c $from @{ SVAPNA_TESTS_FULL = $null }
        $selection = Get-RunList $one
        $selection = @($selection | Sort-Object)
        if ($selection.Count -eq 0) { "precondition: the single-machine run selected nothing: $(Get-Tail $one.Text 8)"; return }
        $seen = @{}
        $assignments = @()
        $byMachine = @{}
        foreach ($m in 1..4) {
            $l = "415/416 machine $m of 4"
            Set-ShimBuild
            $n = Get-ShimLineCount
            $tmp = Join-Path $WorkRoot "temp-machine-$m"
            New-Item -ItemType Directory -Force -Path $tmp | Out-Null
            $r = Invoke-Machine $from $m 'changed' @{ SVAPNA_TESTS_FULL = $null; TEMP = $tmp; TMP = $tmp }
            if ($r.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $r.Text 8)"; continue }
            $sh = Get-ShareLines $r
            if (-not $sh.Has) { "${l}: the log has no 'machine $m of 4 runs:' line" }
            $assignments += $sh.All
            if ($sh.All -notmatch 'over 900 s') { "${l}: precondition: the selection is not over 900 s: '$($sh.All)'" }
            $runs = @(Get-ShimRuns $n | ForEach-Object { $_.Pair })
            $byMachine[$m] = $runs
            if ((@($runs | Sort-Object) -join ',') -cne (@($sh.Pairs | Sort-Object) -join ',')) { "${l}: it ran '$($runs -join ', ')', but its share is '$($sh.Pairs -join ', ')'" }
            foreach ($p in $runs) { if ($seen.ContainsKey($p)) { "415: $p ran on machine $($seen[$p]) and on machine $m" } else { $seen[$p] = $m } }
            if ($m -eq 1) {
                foreach ($k in @('fmt', 'lint', 'static', 'clippy', 'clean')) { if (-not (Test-Ran $r $S[$k])) { "${l}: '$k' did not run on machine 1 (416)" } }
            }
            else {
                $extra = @($r.Ran | Where-Object { $_ -notmatch $shareSteps })
                if ($extra.Count) { "${l}: machine $m ran more than its share: $($extra -join '; ') (416)" }
                if ($runs.Count -and -not (Test-Ran $r $S.clean)) { "${l}: a machine that ran tests did not run the clean-tree check (Q76)" }
                if ((Get-LeftOut $r.Text).Count) { "${l}: a machine after the first names left-out targets (Q71)" }
            }
            if ($r.Summary -notmatch "machine $m of 4" -or $r.Summary -notmatch 'test shares') { "427 ${l}: the summary does not name the machine and the shares" }
            if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Force }
            $n = Get-ShimLineCount
            $sel = Invoke-CiMode $c @('-Mode', 'select', '-Base', $from, '-AppBuild', 'debug', '-Machine', "$m", '-Machines', '4') @{ GITHUB_OUTPUT = $out }
            $ans = if (Test-Path -LiteralPath $out) { [System.IO.File]::ReadAllText($out) } else { '' }
            $want = if ($m -eq 1 -or $sh.Pairs.Count) { 'true' } else { 'false' }
            if ($sel.Code -ne 0 -or $ans -notmatch "(?m)^share=$want\s*$") { "${l}: select mode answered '$($ans.Trim())' (exit $($sel.Code)), expected share=$want" }
            if (@(Get-ShimTests $n).Count -or @(Get-ShimRuns $n).Count -or (Get-ShimLineCount) -ne $n) { "${l}: select mode built or ran something" }
        }
        if (@($assignments | Select-Object -Unique).Count -gt 1) { "415: the machines worked out different assignments: $($assignments -join ' / ')" }
        $union = @($seen.Keys | Sort-Object)
        if (($union -join ',') -cne ($selection -join ',')) { "414/415: the machines together ran '$($union -join ', ')', but one machine selects '$($selection -join ', ')'" }
        $third = @($byMachine[3])
        if ($third.Count -ge 3) {
            Set-ShimBuild -FailRun @($third[1])
            $n = Get-ShimLineCount
            try { $r = Invoke-Machine $from 3 'changed' @{ SVAPNA_TESTS_FULL = $null } }
            finally { Set-ShimFailures }
            $ran = @(Get-ShimRuns $n | ForEach-Object { $_.Pair })
            if ($r.Code -eq 0) { "417: machine 3 passed although $($third[1]) failed" }
            if ($ran -ccontains $third[2]) { "417: machine 3 ran $($third[2]) after $($third[1]) failed" }
            if ($r.Text -notmatch [regex]::Escape("test $($third[1])")) { "417: the failure does not name $($third[1])" }
            Set-ShimBuild -FailRun @($third[1])
            try { $r2 = Invoke-Machine $from 2 'changed' @{ SVAPNA_TESTS_FULL = $null } }
            finally { Set-ShimFailures }
            if ($r2.Code -ne 0) { "417: machine 2 failed although only machine 3's binary fails: $(Get-Tail $r2.Text 6)" }
        }
        else { "417: precondition: machine 3's share holds $($third.Count) targets, fewer than 3" }

        Reset-Clone $c $base
        $from = Set-TimeTable 200
        Write-Utf8 (Join-Path $c 'crates/memory/tests/m1/gold/harness.json') "{}`n"
        Save-Seed $c 'harness: m1 data, under 900 s'
        foreach ($m in 2..4) {
            $n = Get-ShimLineCount
            $r = Invoke-Machine $from $m 'changed' @{ SVAPNA_TESTS_FULL = $null }
            if ($r.Code -ne 0) { "413d machine ${m}: ci.ps1 failed: $(Get-Tail $r.Text 8)"; continue }
            if ($r.Text -notmatch '900 s or less: machine 1 runs every test' -or $r.Text -notmatch 'nothing to do, so it stops before restoring caches or building') { "413d machine ${m}: the log does not say why it stops: $(Get-Tail $r.Text 6)" }
            if ($r.Summary -notmatch '900 s or less') { "413d machine ${m}: the summary does not say why it stops" }
            if (@(Get-ShimTests $n).Count -or @(Get-ShimRuns $n).Count -or @([System.IO.File]::ReadAllLines($script:shimLog) | Select-Object -Skip $n | Where-Object { $_ -match '^cargo (clippy|test)' }).Count) { "413d machine ${m}: a cargo build, clippy or test ran" }
        }
        $n = Get-ShimLineCount
        $r = Invoke-Machine $from 1 'changed' @{ SVAPNA_TESTS_FULL = $null }
        $ran = @(Get-ShimRuns $n | ForEach-Object { $_.Pair })
        if ($r.Code -ne 0) { "413e machine 1: ci.ps1 failed with a one-target share: $(Get-Tail $r.Text 8)" }
        if ($ran -cnotcontains 'svapna-memory/m1') { "413e machine 1: memory m1 did not run: '$($ran -join ', ')'" }

        Reset-Clone $c $base
        $from = Set-TimeTable 200 @{ 'svapna-memory/m1' = 1000 }
        Write-Utf8 (Join-Path $c 'crates/memory/tests/m1/gold/harness.json') "{}`n"
        Save-Seed $c 'harness: m1 data, one target of 1000 s'
        foreach ($m in 1..4) {
            $n = Get-ShimLineCount
            $r = Invoke-Machine $from $m 'changed' @{ SVAPNA_TESTS_FULL = $null }
            $ran = @(Get-ShimRuns $n | ForEach-Object { $_.Pair })
            if ($r.Code -ne 0) { "412c/Q74 machine ${m}: ci.ps1 failed: $(Get-Tail $r.Text 8)"; continue }
            if ($m -eq 2) { if (($ran -join ',') -cne 'svapna-memory/m1') { "412c machine 2: it ran '$($ran -join ', ')', expected memory m1" } }
            elseif ($ran.Count) { "412c machine ${m}: it ran '$($ran -join ', ')', expected no test" }
            if ($m -ge 3 -and $r.Text -notmatch 'nothing to do, so it stops before restoring caches or building') { "Q74 machine ${m}: an empty share above 900 s did not stop early" }
        }
    }
}

if (-not $Offline -and (Select-Case 'T-P1.0-418h')) {
    Test-Case 'T-P1.0-418h' 'four machines in full mode, cargo shim T5: machine 1 builds every test target without running one and writes the build report only when its builds pass; machines 2 to 4 share every target at full strength with no --list call, each running its whole share after a failure and failing with the failed pairs; a failed build runs no binary (C24.27, C24.4b, C24.23, Q77)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: cargo shim T5 gives the artifacts and stubs'; return }
        $out = Join-Path $WorkRoot 'github-output.txt'
        Reset-Clone $c $base
        $null = Set-TimeTable 200
        $targets = Get-CloneTargets $c
        $all = @(foreach ($crate in $targets.Keys) { foreach ($t in @($targets[$crate].Unit) + @($targets[$crate].Tests)) { "$crate/$t" } }) | Sort-Object
        $union = @()
        $shares = @{}
        foreach ($m in 2..4) {
            Set-ShimBuild
            $n = Get-ShimLineCount
            $r = Invoke-Machine '' $m 'full' @{ SVAPNA_TESTS_FULL = '0' }
            if ($r.Code -ne 0) { "418a machine ${m}: ci.ps1 failed: $(Get-Tail $r.Text 8)"; continue }
            $runs = @(Get-ShimRuns $n | ForEach-Object { $_.Pair })
            $shares[$m] = $runs
            $union += $runs
            $runArgs = Get-ShimRunArgs $n
            foreach ($p in @($runArgs.Keys)) { if ($runArgs[$p]) { "418a machine ${m}: $p ran with '$($runArgs[$p])', expected no argument" } }
            if (@(Get-ShimLists $n).Count) { "418d/Q77 machine ${m}: full mode made a --list call" }
            $envs = Get-ShimEnv $n
            foreach ($p in $runs) { if ($envs[$p] -cne '1') { "418c machine ${m}: $p saw SVAPNA_TESTS_FULL='$($envs[$p])', expected 1"; break } }
            $b = @(Get-ShimTests $n)
            if ($b.Count -ne 1 -or $b[0].Rest -notmatch '--no-run --workspace --locked --message-format=json-render-diagnostics') { "418a machine ${m}: not one --no-run build: $(@($b | ForEach-Object { $_.Line }) -join ' | ')" }
            if (@($b | Where-Object { $_.Rest -match '--no-fail-fast' }).Count) { "418a machine ${m}: the single-machine cargo test --no-fail-fast ran" }
        }
        $dup = @($union | Group-Object | Where-Object { $_.Count -gt 1 } | ForEach-Object { $_.Name })
        if ($dup.Count) { "418a: these targets ran on two machines: $($dup -join ', ')" }
        if ((@($union | Sort-Object -Unique) -join ',') -cne ($all -join ',')) { "418a: machines 2 to 4 together ran '$(@($union | Sort-Object -Unique) -join ', ')', expected every target '$($all -join ', ')'" }
        $s3 = @($shares[3])
        if ($s3.Count -ge 2) {
            Set-ShimBuild -FailRun @($s3[0], $s3[-1])
            $n = Get-ShimLineCount
            try { $r = Invoke-Machine '' 3 'full' @{ SVAPNA_TESTS_FULL = $null } }
            finally { Set-ShimFailures }
            $ran = @(Get-ShimRuns $n | ForEach-Object { $_.Pair })
            if ($r.Code -eq 0) { '418b: machine 3 passed with two failing binaries' }
            if ((@($ran | Sort-Object) -join ',') -cne (@($s3 | Sort-Object) -join ',')) { "418b: machine 3 ran '$($ran -join ', ')' after a failure, expected its whole share" }
            foreach ($p in @($s3[0], $s3[-1])) { if ($r.Text -notmatch [regex]::Escape($p)) { "418b: the failure does not list $p" } }
        }
        else { "418b: precondition: machine 3's share holds $($s3.Count) targets" }
        Set-ShimBuild -FailBuild
        $n = Get-ShimLineCount
        try { $r = Invoke-Machine '' 2 'full' @{ SVAPNA_TESTS_FULL = $null } }
        finally { Set-ShimFailures }
        if ($r.Code -eq 0 -or @(Get-ShimRuns $n).Count) { "418e: machine 2 passed or ran a binary after a failed build (exit $($r.Code))" }
        foreach ($v in @(@('419b no seed', $false), @('419b a failing --no-run build', $true))) {
            if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Force }
            if ($v[1]) { Set-ShimBuild -FailBuild } else { Set-ShimBuild }
            $n = Get-ShimLineCount
            try { $r = Invoke-Machine '' 1 'full' @{ SVAPNA_TESTS_FULL = $null; GITHUB_OUTPUT = $out } }
            finally { Set-ShimFailures }
            $ans = if (Test-Path -LiteralPath $out) { [System.IO.File]::ReadAllText($out) } else { '' }
            if (@(Get-ShimRuns $n).Count) { "$($v[0]): machine 1 ran a test binary in full mode" }
            $b = @(Get-ShimTests $n | Where-Object { $_.Rest -match '--no-run' })
            if ($b.Count -ne 1 -or $b[0].Rest -notmatch '--workspace --locked') { "$($v[0]): machine 1 did not build every test target once: $(@($b | ForEach-Object { $_.Line }) -join ' | ')" }
            if ($v[1]) {
                if ($r.Code -eq 0) { "$($v[0]): machine 1 passed" }
                if ($ans -match 'build_ok=true') { "$($v[0]): the build report was written" }
            }
            else {
                if ($r.Code -ne 0) { "$($v[0]): machine 1 failed: $(Get-Tail $r.Text 8)" }
                if ($ans -notmatch '(?m)^build_ok=true\s*$') { "$($v[0]): no build report after both builds passed" }
            }
        }
    }
}

if (Select-Case 'T-P1.0-426h') {
    Test-Case 'T-P1.0-426h' 'machine arguments end to end: only one of the two, or a number outside 1 to the count, stops the run before any check; hook mode ignores them with a message; 1 of 1 is one machine (C24.27, Q79)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'docs/harness-note.md') "# Note`n"
        Save-Seed $c
        foreach ($v in @(
                @('-Machine 2 alone', @('-Machine', '2'), 'was given without -Machines'),
                @('-Machines 4 alone', @('-Machines', '4'), 'was given without -Machine'),
                @('machine 5 of 4', @('-Machine', '5', '-Machines', '4'), 'outside 1 to 4'),
                @('machine 0 of 4', @('-Machine', '0', '-Machines', '4'), 'outside 1 to 4'))) {
            $r = Invoke-CiMode $c (@('-Mode', 'changed', '-Base', $base, '-AppBuild', 'debug') + $v[1])
            if ($r.Code -eq 0) { "$($v[0]): the run passed" }
            if ($r.Text -notmatch [regex]::Escape($v[2])) { "$($v[0]): the stop does not say '$($v[2])': $(Get-Tail $r.Text 4)" }
            if ($r.Ran.Count) { "$($v[0]): steps ran before the stop: $($r.Ran -join '; ')" }
        }
        $r = Invoke-CiMode $c @('-Mode', 'hook', '-Base', $base, '-Machine', '2', '-Machines', '4')
        if ($r.Code -ne 0 -or $r.Text -notmatch 'ignored in hook mode') { "hook mode with machine arguments: exit $($r.Code), no 'ignored' message: $(Get-Tail $r.Text 4)" }
        $r = Invoke-CiMode $c @('-Mode', 'changed', '-Base', $base, '-AppBuild', 'debug', '-Machine', '1', '-Machines', '1')
        if ($r.Code -ne 0) { "1 of 1: the run failed: $(Get-Tail $r.Text 6)" }
        if ($r.Text -match '(?m)^ci\.ps1: test shares:') { '1 of 1: the run worked out shares, as several machines do' }
    } -NoShimNeeded
}

# --- daily tests under cargo shim T3 (C24.22) --------------------------------
if (Select-Case 'T-P1.0-360h') {
    Test-Case 'T-P1.0-360h' 'changed mode with agent selected whole (a non-.rs file at its tests/ root, C24.26): each listed agent binary is listed with --list --format terse from crates/agent, then runs with --exact and one --skip per daily test, and the log gives its count; with SVAPNA_TESTS_FULL=1 it is still listed and skips none; a daily name missing from the list stops the run there naming it (C24.22, Q51, Q53)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: cargo shim T3 gives the artifacts and stubs'; return }
        Reset-Clone $c $base
        # C24.26: an agent source change runs no agent integration target whole, so the crate is made whole through its tests/ root (T-P1.0-392 g).
        Write-Utf8 (Join-Path $c 'crates/agent/tests/README.md') "# Harness note`n"
        Save-Seed $c 'harness: agent whole'
        $daily = Get-CloneDailyTests $c
        $agentAll = @($daily.Keys | Where-Object { $_ -like "$agentName/*" } | Sort-Object)
        if (-not $agentAll.Count) { 'precondition: ci.ps1 lists no daily test of svapna-agent'; return }
        $agentDir = [System.IO.Path]::GetFullPath((Join-Path $c 'crates/agent')).TrimEnd('\')
        foreach ($sw in @($null, '1')) {
            $l = if ($sw) { '360h/364h SVAPNA_TESTS_FULL=1' } else { '354h/360h/364h' }
            Set-ShimBuild
            $n = Get-ShimLineCount
            $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $sw }
            if ($r.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $r.Text 8)"; continue }
            $listed = $agentAll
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
        $p = $agentAll[0]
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
    Test-Case 'T-P1.0-349' 'a new test in crates/agent/tests/p2_3/: one build, only agent p2_3 runs whole (with the a1 scanner and the static scans); no app build or devtools; a failing p2_3 test fails there; a failing p2_4 test on the base is not run (C24.18, C24.20, C24.21, C24.26)' {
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
        $want = @(@('svapna-agent/p2_3', 'svapna-policy/a1') + @((Get-CloneList $c 'staticScans').Keys) | Sort-Object -Unique)
        if ((@($pairs | Sort-Object) -join ',') -cne ($want -join ',')) { "(a) the runs are '$($pairs -join ', ')', expected agent p2_3, the a1 scanner and the static scans" }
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
    Test-Case 'T-P1.0-350' 'PR 160''s dependency part on 796718e: the root manifest is members only, the lock change selects judge alone, judge runs whole with provider a2 and p1_3 and the static scans the tree has, devtools and cargo deny; not everything, no app build (C24.19, C24.18, C24.20, C24.21, Q42)' {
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
            # C24.26: the changed .rs files also run the static scans the replayed tree has.
            $scanPairs = @((Get-CloneList $c 'staticScans').Keys)
            foreach ($t in $scanPairs) { if ($pairs -cnotcontains $t) { "the static scan $t does not run" } }
            $crates = @($pairs | Where-Object { $scanPairs -cnotcontains $_ } | ForEach-Object { ($_ -split '/', 2)[0] } | Sort-Object -Unique)
            if (($crates -join ',') -cne 'svapna-judge,svapna-policy,svapna-provider') { "the runs are '$($pairs -join ', ')', expected judge whole, provider a2 and p1_3, policy a1 and the static scans" }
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
    Test-Case 'T-P1.0-351' 'PR 160 in full: base HEAD^1 (796718e); provider, judge and store whole, agent (heavy) its unit targets and the static scans the tree has, each with a non-test source change, their dependents'' unit targets, provider p1_3 and a2 with them; devtools and cargo deny; no app build; one --workspace build (C24.17 to C24.21, C24.26)' {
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

if ($Only -contains 'T-P1.0-392h') {
    Test-Case 'T-P1.0-392h' 'a heavy crate selected whole (a non-.rs file at its tests/ root) runs every binary a default cargo test -p builds, a new test target included, and no dependent''s integration target; there are no doc tests (C24.26, C24.20, Q64)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: the runs come from a shimmed changed run'; return }
        $outT = Join-Path $WorkRoot 'whole-target'
        $exes = {
            param([string[]]$A)
            $r = Invoke-Cmd $realCargo (@($A) + @('--no-run', '--message-format=json')) -WorkDir $c -Env @{ CARGO_TARGET_DIR = $outT }
            if ($r.Code -ne 0) { throw "cargo $($A -join ' ') --no-run failed: $(Get-Tail $r.Text 8)" }
            @($r.Text -split "`n" | Where-Object { $_.StartsWith('{') } | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable -and $_.profile.test } | ForEach-Object { [string]$_.target.name } | Sort-Object -Unique)
        }
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'crates/agent/tests/README.md') "# Harness note`n"
        Save-Seed $c
        foreach ($round in @('first', 'harness_new')) {
            if ($round -eq 'harness_new') {
                Write-Utf8 (Join-Path $c 'crates/agent/tests/harness_new.rs') "//! Harness: a new test target.`n`n#[test]`nfn runs() {`n    assert_eq!(std::hint::black_box(1), 1);`n}`n"
                Save-Seed $c 'harness: new test target'
            }
            $n = Get-ShimLineCount
            $r = Invoke-Changed $c $base @{ SVAPNA_TESTS_FULL = $null }
            $runs = @(Get-ShimRuns $n)
            $ran = @($runs | Where-Object { $_.Crate -ceq $agentName } | ForEach-Object { $_.Target } | Sort-Object -Unique)
            if ($ran.Count -eq 0) { "${round}: agent ran no binary: $(Get-Tail $r.Text 8)"; continue }
            $want = @(& $exes @('test', '-p', $agentName, '--locked'))
            if (($ran -join ',') -cne ($want -join ',')) { "${round}: agent ran '$($ran -join ', ')', expected every default target '$($want -join ', ')'" }
            if ($round -eq 'harness_new' -and $ran -cnotcontains 'harness_new') { 'harness_new did not run' }
            $scans = Get-CloneList $c 'staticScans'
            $other = @($runs | Where-Object { $_.Crate -cne $agentName -and -not $scans.ContainsKey($_.Pair) -and $_.Pair -cnotmatch '^svapna-(policy/a1|provider/p1_3|provider/a2)$' } | ForEach-Object { $_.Pair })
            if ($round -eq 'first' -and $other.Count) { "${round}: a non-.rs file selected more than agent (Q64): $($other -join ', ')" }
            if ($r.Text -match '(?m)^==> cargo test .*--doc') { "${round}: a doc-test run (every library sets doctest = false, C24.20)" }
        }
    } -NoShimNeeded
}
if ($Only -contains 'T-P1.0-407h') {
    Test-Case 'T-P1.0-407h' 'a daemon change end to end with real cargo: daemon''s unit tests, the static scans and svapna-app''s unit tests run, a failing o3 test does not and o3 is named as left out; a failing p2_4 s_static test fails the run there; a static module renamed without static in its name fails at its --list check (C24.26, C24.20, Q63)' {
        if ($ShimBuilds) { 'run without -ShimBuilds: this case compiles Rust'; return }
        $o3 = @(Get-ChildItem -LiteralPath (Join-Path $c 'crates/daemon/tests/o3') -Filter '*.rs' | Where-Object { $_.Name -ne 'main.rs' })[0].FullName
        Reset-Clone $c $base
        Add-Utf8 $o3 "`n#[test]`nfn harness_fails() {`n    assert_eq!(std::hint::black_box(1), 2);`n}`n"
        Save-Seed $c 'harness: a failing o3 test on the base'
        $b2 = Get-Head $c
        Add-Utf8 (Join-Path $c 'crates/daemon/src/lib.rs') $realRs
        Save-Seed $c 'harness: daemon lib'
        $r = Invoke-Changed $c $b2 @{ SVAPNA_TESTS_FULL = $null }
        if ($r.Code -ne 0) { "(a) the run failed: $(Get-Tail $r.Text 10)" }
        $pairs = @(Get-RunList $r)
        foreach ($p in @('svapna-daemon/svapna_daemon_lib', 'svapna-daemon/svapna-daemon', 'svapna-daemon/m3_1', 'svapna-daemon/p2_4', 'svapna-agent/o2', 'svapna-agent/a3')) { if ($pairs -cnotcontains $p) { "(a) $p did not run" } }
        if ($pairs -ccontains 'svapna-daemon/o3') { '(a) daemon o3 ran' }
        if (@((Get-LeftOut $r.Text)['svapna-daemon']) -cnotcontains 'o3') { '(a) o3 is not named as left out with daily full run (C24.26)' }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/daemon/tests/p2_4/s_static.rs') "`n#[test]`nfn harness_fails() {`n    assert_eq!(std::hint::black_box(1), 2);`n}`n"
        Save-Seed $c 'harness: a failing p2_4 s_static test on the base'
        $b3 = Get-Head $c
        Add-Utf8 (Join-Path $c 'crates/daemon/src/lib.rs') $realRs
        Save-Seed $c 'harness: daemon lib'
        $r = Invoke-Changed $c $b3 @{ SVAPNA_TESTS_FULL = $null }
        if ($r.Code -eq 0) { '(b) the run passed with a failing p2_4 s_static test' }
        if ($r.Ran.Count -and $r.Ran[-1] -notmatch '^test svapna-daemon/p2_4 \(static scans: s_static\)') { "(b) the run failed at '$($r.Ran[-1])', expected daemon p2_4's static scans" }
        Reset-Clone $c $base
        # static.ps1's T-P1.0-396 would catch the rename first; here the --list check must.
        Disable-StaticChecks $c
        Save-Seed $c 'harness: static.ps1 stubbed'
        $b4 = Get-Head $c
        $o5 = Join-Path $c 'crates/daemon/tests/o5'
        $mv = Invoke-Git $c @('mv', 'crates/daemon/tests/o5/statics.rs', 'crates/daemon/tests/o5/checks.rs')
        if ($mv.Code -ne 0) { "398e: git mv failed: $($mv.Text)"; return }
        Edit-Text (Join-Path $o5 'main.rs') 'mod statics;' 'mod checks;'
        Save-Seed $c 'harness: o5 statics renamed to checks'
        $r = Invoke-Changed $c $b4 @{ SVAPNA_TESTS_FULL = $null }
        if ($r.Code -eq 0) { '398e: the run passed with o5''s statics module renamed' }
        if ($r.Text -notmatch [regex]::Escape('svapna-daemon/o5 lists no test in the static scan module statics')) { "398e: the failure is not o5's --list check: $(Get-Tail $r.Text 6)" }
    }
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
        Add-RustDep $c 'smallvec = "=0.6.13"'
        Update-Lock $c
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
    } -NoShimNeeded
}

# --- dependency triggers (C24.2) ---------------------------------------------
if (-not $Offline -and (Select-Case 'T-P1.0-99')) {
    Test-Case 'T-P1.0-99' 'dependency changes trigger cargo deny, pnpm audit and the npm licence check (C24.2)' {
        Skip-ShimVitest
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
        Add-RustDep $c "harness-seed-crate = { path = `"$($crate.Replace('\', '/'))`" }"
        Update-Lock $c
        Disable-StaticChecks $c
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
        # static.ps1 reads the browser scripts, so both are stubbed.
        Skip-ShimVitest
        Disable-BrowserChecks $c
        Disable-StaticChecks $c
        Save-Seed $c
        $a = Invoke-CiMode $c @()
        $b = Invoke-CiMode $c @('-Mode', 'full')
        foreach ($p in (Assert-Mode $a $true (@('lint', 'pnpm', 'static', 'audit', 'licences', 'types', 'deny', 'appRelease', 'devtools', 'daemonCheck', 'judge', 'ui', 'features', 'checker', 'clean') + $frontAll + @('fmt', 'clippy', 'test')) @('appDebug', 'advisories'))) { "(no parameters) $p" }
        $ai = [array]::IndexOf($a.Ran, 'tauri build --no-bundle')
        foreach ($d in @('audit', 'licences', 'deny')) {
            $di = @(for ($i = 0; $i -lt $a.Ran.Count; $i++) { if ($a.Ran[$i] -match $S[$d]) { $i } })
            if ($di.Count -and $di[0] -lt $ai) { "(no parameters) '$d' ran before the app build (C24.4b)" }
        }
        if ($a.Text -notmatch '(?m)^==> cargo test\s*$') { 'full mode does not test the whole workspace' }
        # A2 T1: without a base there is no class table to compare with, the one step a full run skips.
        if (($a.Skipped -join ', ') -cne 'class table version check') { "full mode skipped '$($a.Skipped -join ', ')', expected only the class table version check" }
        if (($a.Ran -replace '\(\d+ files\)', '' -join '|') -ne ($b.Ran -replace '\(\d+ files\)', '' -join '|')) { "no parameters ran '$($a.Ran -join '; ')' but -Mode full ran '$($b.Ran -join '; ')'" }
        if ($b.Code -ne 0) { "-Mode full failed: $(Get-Tail $b.Text 8)" }
    }
}

Remove-Item -LiteralPath $summaryFile -Force -ErrorAction SilentlyContinue
Write-Summary 'ci-modes-harness'
