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

# --- the hook pass record, end to end (C24.6a, C24.11), cargo shim T ----------
if (Select-Case 'T-P1.0-186h') {
    Test-Case 'T-P1.0-186h' 'hook mode: one cargo test -p per crate in dependency order, every crate after a failure, the record, SVAPNA_HOOK_FULL=1, test-tmp, a clean tree; changed mode never reads the record (C24.6a, C24.11)' {
        if (-not $ShimBuilds) { 'needs -ShimBuilds: without cargo shim T every crate''s tests really run'; return }
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'scripts/harness-note.txt') "harness`n"
        Save-Seed $c 'select-all commit'
        $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
        $target = [string]$meta.target_directory
        $names = @($meta.packages | ForEach-Object { [string]$_.name } | Sort-Object)
        $deps = @{}
        foreach ($q in $meta.packages) { $deps[[string]$q.name] = @($q.dependencies | Where-Object { $names -contains $_.name } | ForEach-Object { [string]$_.name }) }
        $first = @($names | Where-Object { $deps[$_].Count -eq 0 })[0]
        $tmp = Join-Path $target 'test-tmp'
        Remove-Item -LiteralPath (Join-Path $target 'svapna-hook-passes') -Recurse -Force -ErrorAction SilentlyContinue
        $hook = { param([hashtable]$E = @{}) $n = Get-ShimLineCount; $r = Invoke-CiMode $c @('-Mode', 'hook') $E; [pscustomobject]@{ R = $r; Tests = @(Get-ShimTests $n) } }
        $crateList = { param($Run) (@($Run.Tests | ForEach-Object { $_.Crate }) -join ',') }

        Set-ShimFailures @($first)
        $a = & $hook
        $ran = @($a.Tests | ForEach-Object { $_.Crate })
        if ((@($ran | Sort-Object) -join ',') -ne ($names -join ',')) { "186: cargo test ran for '$($ran -join ', ')', expected one -p for each of '$($names -join ', ')'" }
        if (@($a.Tests | Where-Object { -not $_.Crate -or $_.Rest -notmatch '--locked' }).Count) { '186: a cargo test ran without -p or without --locked' }
        for ($i = 0; $i -lt $ran.Count; $i++) {
            foreach ($d in $deps[$ran[$i]]) { if ([array]::IndexOf($ran, $d) -gt $i) { "186: $($ran[$i]) ran before its dependency $d" } }
        }
        if ($a.R.Code -eq 0) { '188: the hook passed with a failing crate' }
        if ($a.R.Text -notmatch ('cargo test \([^)\r\n]*' + [regex]::Escape($first))) { "188: the output does not name the failed crate $first" }
        foreach ($t in $a.Tests) { if ($t.Temp -ne $tmp -or $t.Tmp -ne $tmp) { "211: cargo test -p $($t.Crate) ran with TEMP=$($t.Temp) TMP=$($t.Tmp), expected $tmp"; break } }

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
        foreach ($k in @('fmt', 'lint', 'static', 'clippy')) { if (-not (Test-Ran $d.R $S[$k])) { "190: '$k' did not run" } }

        $e = & $hook @{ SVAPNA_HOOK_FULL = '1' }
        if ($e.Tests.Count -ne $names.Count) { "192a: SVAPNA_HOOK_FULL=1 ran $($e.Tests.Count) of $($names.Count) crates" }
        $e = & $hook
        if ($e.Tests.Count) { "192b: after SVAPNA_HOOK_FULL=1 ran '$(& $crateList $e)'" }

        $st = (Invoke-Git $c @('status', '--porcelain')).Text.Trim()
        if ($st) { "196: the hook runs left changes: $st" }
        if (-not (Test-Path -LiteralPath (Join-Path $target 'svapna-hook-passes'))) { "196: no record under $target" }

        $n = Get-ShimLineCount
        $g = Invoke-Changed $c $base @{ GITHUB_ACTIONS = 'true' }
        $gt = @(Get-ShimTests $n)
        if ($g.Text -match 'hook pass record') { '197a/c: changed mode read the record' }
        if (@($gt | Where-Object { -not $_.Crate -and $_.Rest -match '--workspace' }).Count -ne 1) { "197a: changed mode did not test the whole workspace once: $(@($gt | ForEach-Object { $_.Line }) -join ' | ')" }
        foreach ($t in $gt) { if ($t.Temp -ne $env:TEMP -or $t.Tmp -ne $env:TMP) { "212: with GITHUB_ACTIONS=true cargo test ran with TEMP=$($t.Temp) TMP=$($t.Tmp)"; break } }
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
