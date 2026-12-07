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
    clippy = '^cargo clippy$'; test = '^cargo test'; types = '^scripts/gen-types\.ps1'; deny = '^cargo deny$'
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
# C24.2a: the test list and the scoped steps a change to $Names needs, from the clone's own cargo metadata (all kinds for tests and devtools, normal and build edges for the app).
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
    @{ Test = "cargo test ($($all -join ', '))"; Must = $must; MustNot = $mustNot }
}
function Assert-Scoped($r, [string[]]$Names, [switch]$NoTestList) {
    $e = Get-Expected $Names
    foreach ($k in $e.Must) { if (-not (Test-Ran $r $S[$k])) { "C24.2a: '$k' did not run for a change to $($Names -join ', ')" } }
    foreach ($k in $e.MustNot) { if (Test-Ran $r $S[$k]) { "C24.2a: '$k' ran for a change to $($Names -join ', ')" } }
    if (-not $NoTestList -and $r.Text -notmatch ('(?m)^==> ' + [regex]::Escape($e.Test) + '\s*$')) { "expected '$($e.Test)'" }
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

$cases = @(
    @('T-P1.0-89a', 'docs-only change under docs/', { Write-Utf8 (Join-Path $c 'docs/harness-note.md') "# Note`n" }, $true, @('pnpm', 'static', 'clean'), (@('lint') + $rustAny + $frontAll + $noDeps + @('types')), ''),
    @('T-P1.0-89b', 'docs-only change to the root README.md', { Add-Utf8 (Join-Path $c 'README.md') "`nHarness line.`n" }, $true, @('static', 'clean'), (@('lint') + $rustAny + $frontAll + $noDeps), ''),
    @('T-P1.0-90a', 'Markdown inside a crate is Rust code', { Write-Utf8 (Join-Path $c 'crates/store/NOTES.md') "# Notes`n" }, $true, $rustAll, ($frontAll[0..3] + $noDeps), ''),
    @('T-P1.0-90b', 'Markdown under app/ is frontend code', { Write-Utf8 (Join-Path $c 'app/NOTES.md') "# Notes`n" }, $true, $frontAll, (@('lint', 'fmt', 'clippy', 'test') + $scopedAll + $noDeps), ''),
    @('T-P1.0-91', 'workspace-wide change (.github/) runs everything, flagged in the summary', { Add-Utf8 (Join-Path $c '.github/workflows/ci.yml') "# harness comment`n" }, $true, (@('lint', 'audit', 'licences', 'types', 'deny') + $rustAny + $frontAll), @('appRelease'), ''),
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
    Test-Case $k[0] "changed mode: $($k[1])" {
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
            $p = Join-Path $c 'crates/policy/src/lib.rs'
            Add-Utf8 $p "`n/// Seed.`n#[must_use]`npub fn one() -> u8 {`n    1`n}`n"
            Save-Seed $c 'formatted base'
            $seedBase = Get-Head $c
            Write-Utf8 $p ([System.IO.File]::ReadAllText($p).Replace('pub fn one() -> u8 {', 'pub fn one()->u8{'))
        }
        elseif ($k[0] -eq 'T-P1.0-103') {
            $p = Join-Path $c 'crates/policy/src/lib.rs'
            Add-Utf8 $p "`n/// Seed.`n#[must_use]`npub fn one() -> u8 {`n    1`n}`n"
            Save-Seed $c 'formatted base'
            $seedBase = Get-Head $c
            Write-Utf8 $p ([System.IO.File]::ReadAllText($p).Replace('pub fn one() -> u8 {', 'pub fn one()->u8{'))
            Add-Utf8 (Join-Path $c 'app/src/main.tsx') "`n// harness: a real change`n"
        }
        else { & $k[2] }
        Save-Seed $c
        if ($ShimBuilds -and $k[0] -eq 'T-P1.0-114c') { Set-ShimFailures @('svapna-store') }
        $r = Invoke-Changed $c $seedBase
        if ($k[0] -eq 'T-P1.0-103') {
            # Reformatted wrongly on purpose (fmt fails); what matters is that clippy and test did not run.
            Assert-Mode $r $false @('fmt', 'prettier', 'eslint') @('clippy', 'test', 'lint') 'fmt'
            if ($r.Text -notmatch '\[Rust, formatting only\]') { 'the Rust file was not classified as formatting only' }
        }
        else { Assert-Mode $r $k[3] $k[4] $k[5] $k[6] }
        $crateOf = @{ 'T-P1.0-90a' = 'svapna-store'; 'T-P1.0-94' = 'svapna-policy'; 'T-P1.0-96' = 'svapna-app'; 'T-P1.0-98a' = 'svapna-protocol'; 'T-P1.0-99d' = 'svapna-store'; 'T-P1.0-102a' = 'svapna-store'; 'T-P1.0-102c' = 'svapna-policy' }
        if ($crateOf.ContainsKey($k[0])) { Assert-Scoped $r @($crateOf[$k[0]]) }
        if ($k[0] -in @('T-P1.0-91', 'T-P1.0-92') -and $r.Text -notmatch '(?m)^==> cargo test\s*$') { 'cargo test was not run on the whole workspace' }
        if ($k[0] -eq 'T-P1.0-102c' -and $r.Text -match '\[Rust, formatting only\]') { 'the fixture change was treated as formatting only' }
        if ($k[0] -eq 'T-P1.0-91') {
            if ($r.Summary -notmatch '\.github/') { 'the job summary does not flag the .github/ change (C24.5)' }
            if ($r.Summary -notmatch '(?i)warning') { 'the .github/ flag is not a warning in the summary' }
        }
        if ($k[0] -eq 'T-P1.0-89a') {
            if ($r.Summary -notmatch '\| skipped \|') { 'the job summary lists no skipped steps (C24.5)' }
            if ($r.Summary -notmatch 'no Rust or workspace-wide change') { 'the job summary gives no reason for a skipped step' }
            if ($r.Summary -match '\.github/') { 'the summary flags .github/ although nothing there changed' }
            Write-Host "    docs-only run took $($r.Secs) s (coder measured about 2 s)"
        }
        if ($k[0] -in @('T-P1.0-94', 'T-P1.0-97a')) { Write-Host "    run took $($r.Secs) s" }
        if ($k[0] -eq 'T-P1.0-94' -and ($r.Summary -notmatch 'svapna-provider is not changed' -or $r.Summary -notmatch 'svapna-app is not changed')) { 'T-P1.0-151: the summary does not say why devtools and the app build were skipped' }
        if ($k[0] -eq 'T-P1.0-91') {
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
        $e = Get-Expected @('svapna-ipc')
        if ($r.Text -notmatch ('(?m)^==> ' + [regex]::Escape($e.Test) + '\s*$')) { "(a) expected '$($e.Test)'" }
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
        $p = Join-Path $c 'crates/policy/src/lib.rs'
        Add-Utf8 $p "`n/// Seed.`n#[must_use]`npub fn one()->u8{1}`n"
        Save-Seed $c 'misformatted base'
        $b2 = Get-Head $c
        $r0 = Invoke-Cmd rustfmt @('--edition', '2024', 'crates/policy/src/lib.rs') -WorkDir $c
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
        Edit-Text $p $fnAnchor "pub fn new_task_id() -> String {`n    // harness: a comment`n    uuid"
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

# --- the hook pass record, end to end (C24.6a, C24.11, C24.12), cargo shim T ----------
$agentName = 'svapna-agent'
# A shim line's cargo arguments, without the TEMP and TMP tail.
function Get-ShimArgs($T) { ($T.Line -replace '^cargo ', '' -replace ' \[TEMP=.*$', '') }
function Get-Distinct($Tests) { @($Tests | ForEach-Object { $_.Crate } | Select-Object -Unique) }
# Agent's tiered calls: everything but p2_2 and p2_8, doc tests apart (C24.12).
function Test-AgentTiered($Tests, [string]$Label) {
    $a = @($Tests | Where-Object { $_.Crate -ceq $agentName })
    if ($a.Count -ne 2) { "${Label}: agent ran $($a.Count) calls, expected a tiered run and a --doc run: $(@($a | ForEach-Object { $_.Line }) -join ' | ')"; return }
    if ($a[0].Rest -notmatch '--locked' -or $a[0].Rest -notmatch '--lib' -or $a[0].Rest -notmatch '--test p1_4(\s|$)' -or $a[0].Rest -notmatch '--test p2_3(\s|$)') { "${Label}: agent's tiered run lacks --locked, --lib or a test target: $($a[0].Line)" }
    if ($a[1].Rest -notmatch '--locked' -or $a[1].Rest -notmatch '--doc') { "${Label}: agent's second run is not its doc tests: $($a[1].Line)" }
    foreach ($t in $a) { if ($t.Rest -match '--test p2_(2|8)(\s|$)') { "${Label}: agent's run names its daily tier: $($t.Line)" } }
}
function Test-AgentFull($Tests, [string]$Label) {
    $a = @($Tests | Where-Object { $_.Crate -ceq $agentName })
    if ($a.Count -ne 1 -or $a[0].Rest.Trim() -cne '--locked') { "${Label}: agent did not run once with no target selection: $(@($a | ForEach-Object { $_.Line }) -join ' | ')" }
}
$tierLine = '(?m)^--- skipped: cargo test \(svapna-agent: p2_2, p2_8\) \(daily tier, C24\.12\)'
# C24.12 (Paril, 7 Dec): daemon's p2_5 is daily too, back when crates/daemon/ or the shared lab fixture changes.
$daemonName = 'svapna-daemon'
$tiers = @{ 'svapna-agent' = @('p2_2', 'p2_8'); 'svapna-daemon' = @('p2_5') }
$daemonTierLine = '(?m)^--- skipped: cargo test \(svapna-daemon: p2_5\) \(daily tier, C24\.12\)'
function Test-DaemonTiered($Tests, [string]$Label) {
    $a = @($Tests | Where-Object { $_.Crate -ceq $daemonName })
    if ($a.Count -eq 0) { "${Label}: daemon did not run tiered"; return }
    if ($a[0].Rest -notmatch '--locked' -or $a[0].Rest -notmatch '--lib' -or $a[0].Rest -notmatch '--bins' -or $a[0].Rest -notmatch '--test p2_2(\s|$)') { "${Label}: daemon's tiered run lacks --locked, --lib, --bins or p2_2: $($a[0].Line)" }
    foreach ($t in $a) { if ($t.Rest -match '--test p2_5(\s|$)') { "${Label}: daemon's run names its daily tier: $($t.Line)" } }
}

if (Select-Case 'T-P1.0-186h') {
    Test-Case 'T-P1.0-186h' 'hook mode: one cargo test -p per crate in dependency order (agent tiered), every crate after a failure, the record, SVAPNA_HOOK_FULL=1, SVAPNA_TESTS_FULL=1, the outer temp, a clean tree; changed mode never reads the record (C24.6a, C24.11, C24.12)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: without cargo shim T every crate''s tests really run'; return }
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'scripts/harness-note.txt') "harness`n"
        Save-Seed $c 'select-all commit'
        $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
        $target = [string]$meta.target_directory
        $names = @($meta.packages | ForEach-Object { [string]$_.name } | Sort-Object)
        $deps = @{}
        foreach ($q in $meta.packages) { $deps[[string]$q.name] = @($q.dependencies | Where-Object { $names -contains $_.name } | ForEach-Object { [string]$_.name }) }
        $first = @($names | Where-Object { $deps[$_].Count -eq 0 -and -not $tiers.ContainsKey($_) })[0]
        Remove-Item -LiteralPath (Join-Path $target 'svapna-hook-passes') -Recurse -Force -ErrorAction SilentlyContinue
        $hook = { param([hashtable]$E = @{}) $x = @{ SVAPNA_TESTS_FULL = $null; SVAPNA_HOOK_FULL = $null }; foreach ($k in $E.Keys) { $x[$k] = $E[$k] }; $n = Get-ShimLineCount; $r = Invoke-CiMode $c @('-Mode', 'hook') $x; [pscustomobject]@{ R = $r; Tests = @(Get-ShimTests $n) } }
        $crateList = { param($Run) ((Get-Distinct $Run.Tests) -join ',') }

        Set-ShimFailures @($first)
        $a = & $hook
        $ran = @(Get-Distinct $a.Tests)
        if ((@($ran | Sort-Object) -join ',') -ne ($names -join ',')) { "186: cargo test ran for '$($ran -join ', ')', expected each of '$($names -join ', ')'" }
        if (@($a.Tests | Where-Object { -not $_.Crate -or $_.Rest -notmatch '--locked' }).Count) { '186: a cargo test ran without -p or without --locked' }
        foreach ($t in @($a.Tests | Where-Object { -not $tiers.ContainsKey($_.Crate) })) { if ($t.Rest.Trim() -cne '--locked') { "186: $($t.Crate), with no daily tier, ran with a target selection: $($t.Line)" } }
        foreach ($x in (Test-AgentTiered $a.Tests '186/229/233b select-all commit')) { $x }
        foreach ($x in (Test-DaemonTiered $a.Tests '186/229/233b select-all commit')) { $x }
        if ($a.R.Text -notmatch $tierLine -or $a.R.Text -notmatch $daemonTierLine) { '237a: the hook output does not name agent''s and daemon''s daily tiers' }
        for ($i = 0; $i -lt $ran.Count; $i++) {
            foreach ($d in $deps[$ran[$i]]) { if ([array]::IndexOf($ran, $d) -gt $i) { "186: $($ran[$i]) ran before its dependency $d" } }
        }
        if ($a.R.Code -eq 0) { '188: the hook passed with a failing crate' }
        if ($a.R.Text -notmatch ('cargo test \([^)\r\n]*' + [regex]::Escape($first))) { "188: the output does not name the failed crate $first" }
        foreach ($t in $a.Tests) { if ($t.Temp -ne $env:TEMP -or $t.Tmp -ne $env:TMP) { "216: cargo test -p $($t.Crate) ran with TEMP=$($t.Temp) TMP=$($t.Tmp), expected the outer $env:TEMP"; break } }

        $b = & $hook
        if ((& $crateList $b) -ne $first -or $b.R.Code -eq 0) { "189a: with nothing changed ran '$(& $crateList $b)' (exit $($b.R.Code)), expected only $first, failing again" }
        Set-ShimFailures
        $b = & $hook
        if ((& $crateList $b) -ne $first -or $b.R.Code -ne 0) { "189b: after the fix ran '$(& $crateList $b)' (exit $($b.R.Code)), expected only $first, passing" }

        $d = & $hook
        if ($d.Tests.Count) { "190: with every key recorded ran '$(& $crateList $d)'" }
        if ($d.R.Code -ne 0) { "190: the run failed: $(Get-Tail $d.R.Text 8)" }
        $skipped = @([regex]::Matches($d.R.Text, '(?m)^--- skipped: cargo test \(([^)]+)\) \(passed before') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
        if (($skipped -join ',') -ne ($names -join ',')) { "190: the output names '$($skipped -join ', ')' as skipped" }
        if ($d.R.Text -match 'daily tier') { '237e: a crate skipped by the record still names its daily tier' }
        foreach ($k in @('fmt', 'lint', 'static', 'clippy')) { if (-not (Test-Ran $d.R $S[$k])) { "190: '$k' did not run" } }

        $e = & $hook @{ SVAPNA_HOOK_FULL = '1' }
        if ((Get-Distinct $e.Tests).Count -ne $names.Count) { "192a: SVAPNA_HOOK_FULL=1 ran $((Get-Distinct $e.Tests).Count) of $($names.Count) crates" }
        foreach ($x in (Test-AgentTiered $e.Tests '234d SVAPNA_HOOK_FULL=1')) { $x }
        foreach ($x in (Test-DaemonTiered $e.Tests '234d SVAPNA_HOOK_FULL=1')) { $x }
        $e = & $hook
        if ($e.Tests.Count) { "192b: after SVAPNA_HOOK_FULL=1 ran '$(& $crateList $e)'" }
        $e = & $hook @{ SVAPNA_TESTS_FULL = '1' }
        if ((@(Get-Distinct $e.Tests | Sort-Object) -join ',') -cne "$agentName,$daemonName") { "241b: SVAPNA_TESTS_FULL=1 after a tiered pass ran '$(& $crateList $e)', expected only the tiered crates $agentName and $daemonName" }
        foreach ($x in (Test-AgentFull $e.Tests '241b')) { $x }
        if ($e.R.Text -match 'daily tier') { '237c: SVAPNA_TESTS_FULL=1 still names a daily tier' }
        $e = & $hook
        if ($e.Tests.Count) { "241c: after the full pass ran '$(& $crateList $e)'" }

        $st = (Invoke-Git $c @('status', '--porcelain')).Text.Trim()
        if ($st) { "196: the hook runs left changes: $st" }
        if (-not (Test-Path -LiteralPath (Join-Path $target 'svapna-hook-passes'))) { "196: no record under $target" }

        $n = Get-ShimLineCount
        $g = Invoke-Changed $c $base @{ GITHUB_ACTIONS = 'true'; SVAPNA_TESTS_FULL = $null }
        $gt = @(Get-ShimTests $n)
        if ($g.Text -match 'hook pass record') { '197a/c: changed mode read the record' }
        if (@($gt | Where-Object { $_.Rest -match '--workspace' }).Count) { "197a/233b: changed mode tested the whole workspace, so agent's daily tier ran: $(@($gt | ForEach-Object { $_.Line }) -join ' | ')" }
        $rest = @($gt | Where-Object { -not $_.Crate })
        $want = @($names | Where-Object { -not $tiers.ContainsKey($_) })
        $got = if ($rest.Count -eq 1) { @([regex]::Matches($rest[0].Rest, '-p (\S+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object) } else { @() }
        if ($rest.Count -ne 1 -or ($got -join ',') -cne ($want -join ',') -or $rest[0].Rest -notmatch '--locked') { "197a: changed mode did not test every other crate in one -p list: $(@($gt | ForEach-Object { $_.Line }) -join ' | ')" }
        foreach ($x in (Test-AgentTiered $gt '197a/233b changed mode')) { $x }
        foreach ($x in (Test-DaemonTiered $gt '197a/233b changed mode')) { $x }
        if ($g.Summary -notmatch 'svapna-agent: p2_2, p2_8' -or $g.Summary -notmatch 'svapna-daemon: p2_5' -or $g.Summary -notmatch 'daily tier') { '237a: the changed-mode summary does not name agent''s and daemon''s daily tiers' }
        foreach ($t in $gt) { if ($t.Temp -ne $env:TEMP -or $t.Tmp -ne $env:TMP) { "216d: with GITHUB_ACTIONS=true cargo test ran with TEMP=$($t.Temp) TMP=$($t.Tmp)"; break } }
    }
}

# Points origin/main at $Sha so hook mode diffs against it; returns the old value to restore.
function Set-OriginMain([string]$Sha) {
    $old = (Invoke-Git $c @('rev-parse', '--verify', '-q', 'refs/remotes/origin/main')).Text.Trim()
    $set = Invoke-Git $c @('update-ref', 'refs/remotes/origin/main', $Sha)
    if ($set.Code -ne 0) { throw "could not set origin/main: $($set.Text)" }
    $old
}
function Restore-OriginMain([string]$Old) {
    if ($Old) { $null = Invoke-Git $c @('update-ref', 'refs/remotes/origin/main', $Old) } else { $null = Invoke-Git $c @('update-ref', '-d', 'refs/remotes/origin/main') }
}

if (Select-Case 'T-P1.0-216h') {
    Test-Case 'T-P1.0-216h' 'every cargo test sees the TEMP and TMP ci.ps1 started with, in changed, hook and full mode, on GitHub Actions or not, with cargo metadata failing, with SVAPNA_TESTS_FULL=1; no test-tmp folder (C24.11)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: the shim log records each cargo test''s TEMP and TMP'; return }
        $t1 = Join-Path $WorkRoot 'start-temp'
        $t2 = Join-Path $WorkRoot 'start-tmp'
        New-Item -ItemType Directory -Force -Path $t1, $t2 | Out-Null
        $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
        $target = [string]$meta.target_directory
        $runs = @(
            @('b changed', 'changed', @{}, $false),
            @('d changed, GITHUB_ACTIONS=true', 'changed', @{ GITHUB_ACTIONS = 'true' }, $false),
            @('g changed, cargo metadata failing', 'changed', @{}, $true),
            @('c hook', 'hook', @{ SVAPNA_HOOK_FULL = '1' }, $false),
            @('d hook, GITHUB_ACTIONS=true', 'hook', @{ SVAPNA_HOOK_FULL = '1'; GITHUB_ACTIONS = 'true' }, $false),
            @('g hook, cargo metadata failing', 'hook', @{ SVAPNA_HOOK_FULL = '1' }, $true),
            @('h hook, SVAPNA_TESTS_FULL=1', 'hook', @{ SVAPNA_HOOK_FULL = '1'; SVAPNA_TESTS_FULL = '1' }, $false)
        )
        if (-not $Offline) { $runs += , @('a full', 'full', @{}, $false) }
        foreach ($k in $runs) {
            Reset-Clone $c $base
            if ($k[1] -eq 'hook') { Write-Utf8 (Join-Path $c 'scripts/harness-note.txt') "harness`n" } else { Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $realRs }
            Save-Seed $c
            Remove-Item -LiteralPath (Join-Path $target 'test-tmp') -Recurse -Force -ErrorAction SilentlyContinue
            $e = @{ TEMP = $t1; TMP = $t2; GITHUB_ACTIONS = $null; SVAPNA_TESTS_FULL = $null; SVAPNA_HOOK_FULL = $null }
            foreach ($x in $k[2].Keys) { $e[$x] = $k[2][$x] }
            if ($k[3]) { Set-ShimFailures -Metadata } else { Set-ShimFailures }
            $n = Get-ShimLineCount
            try {
                $r = switch ($k[1]) {
                    'changed' { Invoke-Changed $c $base $e }
                    'hook' { Invoke-CiMode $c @('-Mode', 'hook') $e }
                    'full' { Invoke-CiMode $c @('-Mode', 'full', '-AppBuild', 'debug') $e }
                }
            }
            finally { Set-ShimFailures }
            $tests = @(Get-ShimTests $n)
            if ($r.Code -ne 0) { "$($k[0]): ci.ps1 failed (exit $($r.Code)): $(Get-Tail $r.Text 8)" }
            if ($tests.Count -eq 0) { "$($k[0]): no cargo test ran" }
            foreach ($t in $tests) { if ($t.Temp -cne $t1 -or $t.Tmp -cne $t2) { "$($k[0]): '$(Get-ShimArgs $t)' saw TEMP=$($t.Temp) TMP=$($t.Tmp), expected $t1 and $t2"; break } }
            foreach ($p in @((Join-Path $target 'test-tmp'), (Join-Path $c 'target/test-tmp'))) { if (Test-Path -LiteralPath $p) { "$($k[0]): $p was made" } }
            $st = (Invoke-Git $c @('status', '--porcelain')).Text.Trim()
            if ($st) { "$($k[0]): the run left changes: $st" }
        }
    }
}

if (Select-Case 'T-P1.0-229h') {
    Test-Case 'T-P1.0-229h' 'the daily tier end to end: agent tiered in changed and hook mode and named in the output and summary; covered paths, SVAPNA_TESTS_FULL and SVAPNA_HOOK_FULL; a comment-only covered change keeps it out; an unknown tier name stops the run before any test (C24.12)' {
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
            $x = @{ SVAPNA_TESTS_FULL = $null; SVAPNA_HOOK_FULL = '1' }
            foreach ($k in $E.Keys) { $x[$k] = $E[$k] }
            $n = Get-ShimLineCount
            $ch = Invoke-Changed $c $from $x
            $chT = @(Get-ShimTests $n)
            $old = Set-OriginMain $from
            try {
                $n = Get-ShimLineCount
                $hk = Invoke-CiMode $c @('-Mode', 'hook') $x
                $hkT = @(Get-ShimTests $n)
            }
            finally { Restore-OriginMain $old }
            @([pscustomobject]@{ Mode = 'changed'; R = $ch; Tests = $chT }, [pscustomobject]@{ Mode = 'hook'; R = $hk; Tests = $hkT })
        }
        $libChange = { Add-Utf8 $agentRs $realRs }
        $noSelection = { param($M, [string]$L) if (@($M.Tests | Where-Object { $_.Rest -match '--test |--doc|--lib' }).Count) { "${L}: a run has a target selection: $(@($M.Tests | ForEach-Object { $_.Line }) -join ' | ')" } }

        foreach ($m in (& $runBoth 'agent lib' $libChange)) {
            $l = "229/237a $($m.Mode)"
            if ($m.R.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $m.R.Text 8)"; continue }
            foreach ($x in (Test-AgentTiered $m.Tests $l)) { $x }
            foreach ($x in (Test-DaemonTiered $m.Tests $l)) { $x }
            if ($m.R.Text -notmatch $tierLine) { "${l}: the output does not name agent's daily tier" }
            if ($m.Mode -eq 'changed' -and ($m.R.Summary -notmatch 'svapna-agent: p2_2, p2_8' -or $m.R.Summary -notmatch 'daily tier')) { "${l}: the summary does not name agent's daily tier" }
            foreach ($t in @($m.Tests | Where-Object { -not $tiers.ContainsKey($_.Crate) })) { if ($t.Rest -match '--test |--lib|--doc') { "${l}: a crate with no daily tier ran with a target selection: $($t.Line)" } }
            if (@($m.Tests | Where-Object { -not $_.Crate -and $_.Rest -match "-p $agentName(\s|$)" }).Count) { "${l}: agent also ran in the untiered list" }
        }
        foreach ($sw in @(@('234a SVAPNA_TESTS_FULL=1', @{ SVAPNA_TESTS_FULL = '1' }), @('234c svapna_tests_full=1', @{ svapna_tests_full = '1' }), @('234e both switches', @{ SVAPNA_TESTS_FULL = '1'; SVAPNA_HOOK_FULL = '1' }))) {
            foreach ($m in (& $runBoth $sw[0] $libChange $sw[1])) {
                $l = "$($sw[0]) $($m.Mode)"
                if ($m.R.Code -ne 0) { "${l}: ci.ps1 failed: $(Get-Tail $m.R.Text 8)"; continue }
                if ($m.R.Text -match 'daily tier' -or $m.R.Summary -match 'daily tier') { "${l}: the output or summary names a daily tier" }
                & $noSelection $m $l
                if (-not @($m.Tests | Where-Object { $_.Crate -ceq $agentName -or $_.Rest -match "-p $agentName(\s|$)" }).Count) { "${l}: agent did not run" }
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
                $dt = @($m.Tests | Where-Object { $_.Crate -ceq $daemonName -or ((-not $_.Crate) -and $_.Rest -match "-p $daemonName(\s|$)") })
                if ($dt.Count -eq 0 -or @($dt | Where-Object { $_.Rest -match '--test |--lib|--doc' }).Count) { "${l}: daemon did not run with every target: $(@($dt | ForEach-Object { $_.Line }) -join ' | ')" }
                if ($cv[0] -match 'fixture' -and ($m.R.Text -match $tierLine)) { "${l}: the shared fixture did not bring agent's tier back" }
            }
        }
        foreach ($m in (& $runBoth '232l a comment-only change under workspace/ and crates/daemon/' { Add-Utf8 $agentRs $realRs; Add-Utf8 $wsMod "`n// harness: a comment`n"; Add-Utf8 (Join-Path $c 'crates/daemon/src/lib.rs') "`n// harness: a comment`n" })) {
            foreach ($x in (Test-AgentTiered $m.Tests "232l $($m.Mode)")) { $x }
            foreach ($x in (Test-DaemonTiered $m.Tests "232l $($m.Mode)")) { $x }
        }
        foreach ($m in (& $runBoth '237d an app-only change' { Add-Utf8 $appRs $realRs })) {
            if ($m.R.Code -ne 0) { "237d $($m.Mode): ci.ps1 failed: $(Get-Tail $m.R.Text 8)"; continue }
            if ($m.R.Text -match 'daily tier') { "237d $($m.Mode): a change that does not select agent names its daily tier" }
        }
        $rename = { $mv = Invoke-Git $c @('mv', 'crates/agent/tests/p2_8', 'crates/agent/tests/p2_9'); if ($mv.Code -ne 0) { throw "git mv failed: $($mv.Text)" } }
        $stopText = 'daily tier in scripts/ci\.ps1 names test targets that svapna-agent does not have: p2_8'
        foreach ($rn in @(@('236f agent lib', { & $libChange; & $rename }, $null), @('236g an app-only change on a base with p2_8 renamed', { Add-Utf8 $appRs $realRs }, $rename))) {
            foreach ($m in (& $runBoth $rn[0] $rn[1] @{} $rn[2])) {
                $l = "$($rn[0]) $($m.Mode)"
                if ($m.R.Code -eq 0) { "${l}: the run passed with p2_8 renamed to p2_9" }
                if ($m.R.Text -notmatch $stopText) { "${l}: the failure does not name svapna-agent and p2_8: $(Get-Tail $m.R.Text 6)" }
                if ($m.Tests.Count) { "${l}: cargo test ran before the check: $(@($m.Tests | ForEach-Object { $_.Line }) -join ' | ')" }
            }
        }
        if (-not $Offline) {
            Reset-Clone $c $base
            & $rename
            Save-Seed $c 'harness: p2_8 renamed'
            $n = Get-ShimLineCount
            $f = Invoke-CiMode $c @('-Mode', 'full', '-AppBuild', 'debug') @{ SVAPNA_TESTS_FULL = $null }
            if ($f.Code -eq 0 -or $f.Text -notmatch $stopText) { "236f full: the run did not stop naming p2_8: $(Get-Tail $f.Text 6)" }
            if (@(Get-ShimTests $n).Count) { '236f full: cargo test ran before the check' }
            Reset-Clone $c $base
            & $libChange
            Save-Seed $c 'harness: agent lib'
            $n = Get-ShimLineCount
            $f = Invoke-CiMode $c @('-Mode', 'full', '-AppBuild', 'debug') @{ SVAPNA_TESTS_FULL = '0' }
            $ft = @(Get-ShimTests $n)
            if ($f.Code -ne 0) { "234f/238a full mode failed: $(Get-Tail $f.Text 8)" }
            if (@($ft | Where-Object { $_.Rest -match '--test |--doc|--lib' }).Count -or $f.Text -match 'daily tier' -or $f.Summary -match 'daily tier') { "234f/237f/238a: full mode with SVAPNA_TESTS_FULL=0 left something out: $(@($ft | ForEach-Object { $_.Line }) -join ' | ')" }
        }
    }
}

if (Select-Case 'T-P1.0-241h') {
    Test-Case 'T-P1.0-241h' 'the pass record with the daily tier: what a pass records, which pass covers which, a narrower pass never undoes a wider one, old lines and failures, SVAPNA_TESTS_FULL out of the key (C24.6a, C24.6b, C24.12)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: without cargo shim T every crate''s tests really run'; return }
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'scripts/harness-note.txt') "harness`n"
        Save-Seed $c 'select-all commit'
        $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
        $passes = Join-Path ([string]$meta.target_directory) 'svapna-hook-passes'
        $names = @($meta.packages | ForEach-Object { [string]$_.name } | Sort-Object)
        $agentRec = Join-Path $passes "$agentName.txt"
        $hook = { param([hashtable]$E = @{}) $x = @{ SVAPNA_TESTS_FULL = $null; SVAPNA_HOOK_FULL = $null }; foreach ($k in $E.Keys) { $x[$k] = $E[$k] }; $n = Get-ShimLineCount; $r = Invoke-CiMode $c @('-Mode', 'hook') $x; [pscustomobject]@{ R = $r; Tests = @(Get-ShimTests $n) } }
        $lines = { param([string]$Name) $p = Join-Path $passes "$Name.txt"; if (Test-Path -LiteralPath $p) { @([System.IO.File]::ReadAllLines($p) | Where-Object { $_ }) } else { @() } }
        $all = { param($Run, [string]$Label) $d = @(Get-Distinct $Run.Tests | Sort-Object); if (($d -join ',') -cne ($names -join ',')) { "${Label}: ran '$($d -join ', ')', expected every crate" } }
        $none = { param($Run, [string]$Label) if ($Run.Tests.Count) { "${Label}: ran '$((Get-Distinct $Run.Tests) -join ', ')', expected every crate skipped" }; if ($Run.R.Code -ne 0) { "${Label}: the run failed: $(Get-Tail $Run.R.Text 6)" } }

        Remove-Item -LiteralPath $passes -Recurse -Force -ErrorAction SilentlyContinue
        $r = & $hook
        & $all $r '241a'
        foreach ($x in (Test-AgentTiered $r.Tests '241a')) { $x }
        $al = @(& $lines $agentName)
        if ($al.Count -ne 1 -or $al[0] -notmatch '^\S+ -p2_2,p2_8$') { "239a: agent's record is '$($al -join ' | ')', expected '<key> -p2_2,p2_8'" }
        $key = if ($al.Count) { ($al[0] -split ' ')[0] } else { '' }
        $dl = @(& $lines $daemonName)
        if ($dl.Count -ne 1 -or $dl[0] -notmatch '^\S+ -p2_5$') { "239a: daemon's record is '$($dl -join ' | ')', expected '<key> -p2_5'" }
        foreach ($n in @($names | Where-Object { -not $tiers.ContainsKey($_) })) { $nl = @(& $lines $n); if ($nl.Count -ne 1 -or $nl[0] -match ' ') { "239a: ${n}'s record is '$($nl -join ' | ')', expected one '<key>' line" } }
        $r = & $hook @{ SVAPNA_TESTS_FULL = '1' }
        if ((@(Get-Distinct $r.Tests | Sort-Object) -join ',') -cne "$agentName,$daemonName") { "241b: ran '$((Get-Distinct $r.Tests) -join ', ')', expected only the tiered crates $agentName and $daemonName" }
        foreach ($x in (Test-AgentFull $r.Tests '241b')) { $x }
        if ((@(& $lines $agentName) -join ' | ') -cne "$key -p2_2,p2_8 | $key") { "239b: agent's record is '$(@(& $lines $agentName) -join ' | ')', expected the tiered and the full pass" }
        & $none (& $hook) '241c'

        Remove-Item -LiteralPath $passes -Recurse -Force -ErrorAction SilentlyContinue
        $r = & $hook @{ SVAPNA_TESTS_FULL = '1' }
        & $all $r '241d'
        foreach ($x in (Test-AgentFull $r.Tests '241d')) { $x }
        & $none (& $hook) '241e'
        foreach ($v in @(@('245a SVAPNA_TESTS_FULL=0', @{ SVAPNA_TESTS_FULL = '0' }), @('245b SVAPNA_TESTS_FULL=true', @{ SVAPNA_TESTS_FULL = 'true' }), @('245c svapna_tests_full=0', @{ svapna_tests_full = '0' }))) { & $none (& $hook $v[1]) $v[0] }
        $r = & $hook @{ SVAPNA_HOOK_FULL = '1' }
        & $all $r '242a'
        foreach ($x in (Test-AgentTiered $r.Tests '242a')) { $x }
        & $none (& $hook @{ SVAPNA_TESTS_FULL = '1' }) '242b'
        foreach ($v in @(@('245d SVAPNA_TESTS_FULLX=1', @{ SVAPNA_TESTS_FULLX = '1' }), @('245e SVAPNA_TESTS=1', @{ SVAPNA_TESTS = '1' }))) { & $all (& $hook $v[1]) $v[0] }

        [System.IO.File]::WriteAllLines($agentRec, [string[]]@($key))
        & $none (& $hook @{ SVAPNA_TESTS_FULL = '1' }) '243a a 6 Dec line (a key alone) is a full pass'
        [System.IO.File]::WriteAllLines($agentRec, [string[]]@("$key -p2_2,p2_8"))
        Set-ShimFailures @($agentName)
        try {
            $r = & $hook @{ SVAPNA_TESTS_FULL = '1' }
            if (((Get-Distinct $r.Tests) -join ',') -cne $agentName -or $r.R.Code -eq 0) { "243b: the full run after a tiered pass ran '$((Get-Distinct $r.Tests) -join ', ')' (exit $($r.R.Code)), expected agent alone, failing" }
            if ((@(& $lines $agentName) -join ' | ') -cne "$key -p2_2,p2_8") { "243b: a failed run changed agent's record: '$(@(& $lines $agentName) -join ' | ')'" }
            & $none (& $hook) '243c'
            $r = & $hook @{ SVAPNA_TESTS_FULL = '1' }
            if (((Get-Distinct $r.Tests) -join ',') -cne $agentName -or $r.R.Code -eq 0) { "243d: the full run did not run again and fail: '$((Get-Distinct $r.Tests) -join ', ')' (exit $($r.R.Code))" }
        }
        finally { Set-ShimFailures }

        $old = Set-OriginMain $base
        try {
            Remove-Item -LiteralPath $passes -Recurse -Force -ErrorAction SilentlyContinue
            Reset-Clone $c $base
            Add-Utf8 (Join-Path $c 'crates/agent/src/workspace/mod.rs') "`n/// Harness: a covered change.`npub const HARNESS_WS: u8 = 1;`n"
            Save-Seed $c 'harness: workspace change'
            $r = & $hook
            foreach ($x in (Test-AgentFull $r.Tests '241f first run')) { $x }
            foreach ($x in (Test-DaemonTiered $r.Tests '241f first run, daemon')) { $x }
            $r = & $hook
            if (@($r.Tests | Where-Object { $_.Crate -ceq $agentName }).Count) { '241f: the second run did not skip agent' }
        }
        finally { Restore-OriginMain $old }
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
    Test-Case 'T-P1.0-230h' 'the tiered runs build what a default cargo test builds minus p2_2 and p2_8, a new test target included, and run the doc tests (C24.12)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: the tiered arguments come from a shimmed changed run'; return }
        $outT = Join-Path $WorkRoot 'tier-target'
        $exes = {
            param([string[]]$A)
            $r = Invoke-Cmd $realCargo (@($A) + @('--no-run', '--message-format=json')) -WorkDir $c -Env @{ CARGO_TARGET_DIR = $outT }
            if ($r.Code -ne 0) { throw "cargo $($A -join ' ') --no-run failed: $(Get-Tail $r.Text 8)" }
            @($r.Text -split "`n" | Where-Object { $_.StartsWith('{') } | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable -and $_.profile.test } | ForEach-Object { "$(@($_.target.kind) -join '+'):$($_.target.name)" } | Sort-Object -Unique)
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
            $agent = @(Get-ShimTests $n | Where-Object { $_.Crate -ceq $agentName })
            if ($agent.Count -eq 0) { "${round}: agent's tiered runs were not found: $(Get-Tail $r.Text 8)"; continue }
            if (-not @($agent | Where-Object { $_.Rest -match '--doc' }).Count) { "${round}: no doc-test run" }
            $tiered = @(foreach ($t in @($agent | Where-Object { $_.Rest -notmatch '--doc' })) { & $exes @((Get-ShimArgs $t) -split ' ' | Where-Object { $_ }) })
            $tiered = @($tiered | Sort-Object -Unique)
            $default = @(& $exes @('test', '-p', $agentName, '--locked'))
            $want = @($default | Where-Object { $_ -notmatch ':p2_(2|8)$' })
            if (($tiered -join ',') -cne ($want -join ',')) { "${round}: the tiered runs build '$($tiered -join ', ')', expected the default minus the tier '$($want -join ', ')'" }
            if ($round -eq 'harness_new' -and $tiered -notcontains 'test:harness_new') { 'harness_new is not in the tiered set' }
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
    Test-Case 'T-P1.0-85' 'daily gate: skips after a successful scheduled run of the same commit; fails closed (C24.1, C24.7)' {
        $script = Get-StepScript 'Daily run gate'
        $port = 18000 + (Get-Random -Maximum 2000)
        foreach ($k in @(@('one success', '{"total_count":1,"workflow_runs":[{"html_url":"https://example.invalid/run/1","created_at":"2026-11-28T02:41:00Z"}]}', 'true'),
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
                foreach ($q in @('event=schedule', 'status=success', 'head_sha=abc123', '/repos/owner/repo/actions/workflows/ci.yml/runs')) {
                    if ("$request" -notmatch [regex]::Escape($q)) { "$($k[0]): the API request '$request' lacks $q" }
                }
            }
        }
    }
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
