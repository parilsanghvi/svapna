# On-demand CI-script harness for P1.0 (C14, C17): ci.ps1 on scratch clones against seeded failures; -Offline skips network cases.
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
if ($Preset -eq 'trimmed') { $Only = if ($ShimBuilds) { @('T-P1.0-39', 'T-P1.0-55', 'T-P1.0-75', 'T-P1.0-76', 'T-P1.0-73b', 'T-P1.0-125f') } else { @('T-P1.0-69', 'T-P1.0-30', 'T-P1.0-41', 'T-P1.0-56') } }
if ($ShimBuilds) { Install-BuildShims $WorkRoot }
function Select-Case([string]$Id) { $Only.Count -eq 0 -or $Only -contains $Id }

$ciArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/ci.ps1')

# Runs ci.ps1 with GITHUB_OUTPUT outside the clone; BuildOk is C24.4b's report.
function Invoke-Ci([string]$Dir, [hashtable]$Env = @{}) {
    $outFile = Join-Path $WorkRoot 'github-output.txt'
    Write-Utf8 $outFile ''
    $e = @{ GITHUB_OUTPUT = $outFile }
    foreach ($k in $Env.Keys) { $e[$k] = $Env[$k] }
    $r = Invoke-Cmd powershell.exe $ciArgs -WorkDir $Dir -Env $e
    Register-CiRun $r.Text
    $r | Add-Member -NotePropertyName BuildOk -NotePropertyValue ([System.IO.File]::ReadAllText($outFile) -match '(?m)^build_ok=true$')
    $r
}
function Assert-Report($r, [bool]$Want) {
    if ($Want -and -not $r.BuildOk) { 'no build_ok=true report, although the builds and tests passed (C24.4b)' }
    if (-not $Want -and $r.BuildOk) { 'a build_ok=true report although a build or test failed (C24.4b)' }
}
function Get-Steps([string]$Text) {
    @([regex]::Matches($Text, '(?m)^==> (.+?)\s*$') | ForEach-Object { $_.Groups[1].Value })
}
# ci.ps1 must fail, and the last step it started must match $Step.
function Assert-CiFails($r, [string]$Step, [string[]]$MustContain = @()) {
    $steps = @(Get-Steps $r.Text)
    $last = if ($steps.Count) { $steps[-1] } else { '<none>' }
    if ($r.Code -eq 0) { "ci.ps1 passed; expected a failure at '$Step'" ; return }
    if ($last -notmatch $Step) { "ci.ps1 failed at '$last', expected '$Step'; tail:`n      | $(Get-Tail $r.Text 15)" }
    foreach ($m in $MustContain) { if ($r.Text -notmatch $m) { "output lacks /$m/; tail:`n      | $(Get-Tail $r.Text 15)" } }
}
function Save-NoVerify([string]$Dir, [string]$Msg = 'seed') {
    $null = Invoke-Git $Dir @('add', '-A')
    $r = Invoke-Git $Dir @('commit', '--no-verify', '-q', '-m', $Msg)
    if ($r.Code -ne 0) { throw "seed commit failed: $($r.Text)" }
}
# Refreshes Cargo.lock after a manifest seed (network unless offline works).
function Update-Lock([string]$Dir) {
    $r = Invoke-Cmd cargo @('metadata', '--format-version', '1') -WorkDir $Dir
    if ($r.Code -ne 0) { throw "cargo metadata (lock update) failed: $(Get-Tail $r.Text 8)" }
}
function Add-RustDep([string]$Dir, [string]$Line) {
    $p = Join-Path $Dir 'crates/store/Cargo.toml'
    $t = [System.IO.File]::ReadAllText($p)
    if ($t -notmatch '(?m)^\[dependencies\]') { $t = $t.TrimEnd("`n") + "`n`n[dependencies]`n" }
    $t = $t -replace '(?m)^\[dependencies\]\r?\n', "[dependencies]`n$Line`n"
    Write-Utf8 $p $t
}

# --- T-P1.0-69, 73a, 74, 37, 46: a full pass on a fresh clone ---------------
if (Select-Case 'T-P1.0-69') {
    Test-Case 'T-P1.0-69' 'ci.ps1 passes on a fresh clone; frontend first; tree clean after (M9, M9a, M9b, A17, C13)' {
        $f = New-ScratchClone $WorkRoot 'ci-fresh' -NoInstall
        if (Test-Path -LiteralPath (Join-Path $f 'app/dist')) { 'precondition: app/dist exists' }
        $r = Invoke-Ci $f
        if ($r.Code -ne 0) { "ci.ps1 failed (exit $($r.Code)); tail:`n      | $(Get-Tail $r.Text 25)"; return }
        $steps = @(Get-Steps $r.Text)
        $vite = [array]::IndexOf($steps, 'vite build')
        $firstCargo = -1
        for ($i = 0; $i -lt $steps.Count; $i++) { if ($steps[$i] -match '^cargo') { $firstCargo = $i; break } }
        if ($vite -lt 0) { 'no vite build step' } elseif ($firstCargo -ge 0 -and $vite -gt $firstCargo) { 'a cargo step ran before vite build (M9b)' }
        foreach ($need in @('lint policy check', 'pnpm install --frozen-lockfile', 'pnpm audit', 'npm licences', 'prettier --check', 'eslint', 'tsc --noEmit', 'vitest run', 'vite build', 'cargo fmt --check', 'cargo clippy', 'cargo test', 'gen-types', 'cargo deny', 'tauri build --no-bundle', 'clean tree')) {
            if (-not ($steps | Where-Object { $_ -match [regex]::Escape($need) })) { "step '$need' did not run" }
        }
        # P1.0 had no generated types (T-P1.0-37); from P1.1 on there are some.
        if ($r.Text -notmatch 'types freshness: OK \(\d+ generated files') { 'freshness step did not report OK (T-P1.0-37)' }
        if ($r.Text -match '(?i)(unmet|incorrect|missing) peer') { 'pnpm reported peer dependency problems (T-P1.0-46)' }
        $st = Invoke-Git $f @('status', '--porcelain')
        if ($st.Text.Trim() -ne '') { "tree not clean after ci.ps1: $($st.Text)" }
        Assert-Report $r $true
        $ai = [array]::IndexOf($steps, 'tauri build --no-bundle')
        foreach ($d in @('pnpm audit', 'npm licences', 'cargo deny')) {
            $di = @(for ($i = 0; $i -lt $steps.Count; $i++) { if ($steps[$i].StartsWith($d)) { $i } })
            if ($di.Count -and $di[0] -lt $ai) { "'$d' ran before the app build (C24.4b)" }
        }
    }
}

Write-Host "==> ci harness: cloning $repoRoot into $WorkRoot"
$c = New-ScratchClone $WorkRoot 'ci'
$base = Get-Head $c
$protoLib = Join-Path $c 'crates/protocol/src/lib.rs'

$pedanticFn = "`n/// Truncates a number (test seed).`n#[must_use]`npub fn truncate() -> u8 {`n    let x = std::hint::black_box(300_u32);`n    x as u8`n}`n"
$failingTest = "`n#[cfg(test)]`nmod tests {`n    #[test]`n    fn fails() {`n        assert_eq!(std::hint::black_box(1), 2);`n    }`n}`n"

function Copy-StaticScript {
    Write-Utf8 (Join-Path $c 'scripts/tests/static.ps1') ([System.IO.File]::ReadAllText((Join-Path $PSScriptRoot 'static.ps1')))
}

$seeded = @(
    @('T-P1.0-30', 'misformatted Rust file', { Add-Utf8 $protoLib "`nfn   x( ){}`n" }, '^cargo fmt --check$', @('Diff in')),
    @('T-P1.0-31', 'TS file failing ESLint (also A13: later steps never start)', { Write-Utf8 (Join-Path $c 'app/src/bad.ts') "export {};`nfetch(`"x`");`n" }, '^eslint', @('no-floating-promises')),
    @('T-P1.0-32a', 'TS file failing Prettier only', { Write-Utf8 (Join-Path $c 'app/src/ugly.ts') "export const a = {b:1};`n" }, '^prettier --check', @('ugly\.ts')),
    @('T-P1.0-32b', 'css, json and html failing Prettier', { Write-Utf8 (Join-Path $c 'app/src/x.css') "a{color:red}`n"; Write-Utf8 (Join-Path $c 'app/x.json') "{`"a`":1}`n"; Write-Utf8 (Join-Path $c 'app/x.html') "<p>  <b>x</b></p>`n" }, '^prettier --check', @('x\.css', 'x\.json', 'x\.html')),
    @('T-P1.0-32c', 'misformatted TS file with a non-ASCII name', { Write-Utf8 (Join-Path $c ('app/src/caf' + [char]0x00E9 + '.ts')) "export const a = {b:1};`n" }, '^prettier --check', @()),
    @('T-P1.0-33a', 'clippy pedantic warning', { Add-Utf8 $protoLib $pedanticFn }, '^cargo clippy$', @('cast_possible_truncation')),
    @('T-P1.0-33b', 'clippy pedantic warning in test-only code', { Add-Utf8 $protoLib "`n#[cfg(test)]`nmod tests {`n    #[test]`n    fn truncates() {`n        let x = std::hint::black_box(300_u32);`n        let _y = x as u8;`n    }`n}`n" }, '^cargo clippy$', @('cast_possible_truncation')),
    @('T-P1.0-34', 'failing Rust test', { Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $failingTest }, '^cargo test$', @('fails')),
    @('T-P1.0-35', 'TS type error', { Write-Utf8 (Join-Path $c 'app/src/bad-type.ts') "export const n: number = `"x`";`n" }, '^tsc --noEmit$', @('TS2322')),
    @('T-P1.0-36', 'failing Vitest test (with --passWithNoTests removed, C19)', { Remove-PassWithNoTests $c; Write-Utf8 (Join-Path $c 'app/src/fail.test.ts') "import { expect, test } from `"vitest`";`n`ntest(`"fails`", () => {`n  expect(1).toBe(2);`n});`n" }, '^vitest run$', @('fail\.test\.ts')),
    @('T-P1.0-38a', 'orphaned committed generated file', { Write-Utf8 (Join-Path $c 'app/src/generated/Orphan.ts') "export type Orphan = { a: string };`n" }, 'gen-types', @('orphaned \(no longer generated\): app/src/generated/Orphan\.ts')),
    @('T-P1.0-27', 'unsafe escape outside winsys (lint policy in ci.ps1)', { Add-Utf8 $protoLib "`n#[allow(unsafe_code)]`npub fn u() {}`n" }, '^lint policy check$', @('unsafe_code')),
    @('T-P1.0-66d', 'crate-level group escape (A15)', { Write-Utf8 $protoLib ("#![expect(clippy::pedantic, reason = `"x`")]`n" + [System.IO.File]::ReadAllText($protoLib)) }, '^lint policy check$', @('clippy::pedantic')),
    @('T-P1.0-72', 'crate drops [lints] workspace = true (A14)', { $p = Join-Path $c 'crates/store/Cargo.toml'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p) -replace '(?ms)^\[lints\]\s*\r?\nworkspace = true\s*', '') }, '^lint policy check$', @('lints')),
    @('T-P1.0-48a', 'package.json changed without the lockfile', { $p = Join-Path $c 'app/package.json'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p) -replace '"react": "\^', "`"left-pad`": `"^1.3.0`",`n    `"react`": `"^") }, '^pnpm install --frozen-lockfile$', @()),
    @('T-P1.0-48b', 'Cargo.toml changed without Cargo.lock', { Add-RustDep $c 'svapna-winsys = { path = "../winsys" }' }, '^lint policy check$|cargo', @('lock')),
    # P1.1 seeds; each copies in the working tree's static.ps1 so an uncommitted test-agent update applies.
    @('T-P1.1-82e', 'windows-sys added to svapna-ipc (K28)', { Copy-StaticScript; $p = Join-Path $c 'crates/ipc/Cargo.toml'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p) -replace '(?m)^\[dependencies\]\r?\n', "[dependencies]`nwindows-sys = `"0.61.2`"`n"); Update-Lock $c }, '^lint policy check$', @('windows-sys')),
    # P1.5 T4 removed StopAllTasksResult; the seed edits HelloResult instead (test fix, P1.5 test agent).
    @('T-P1.1-52', 'P1.1 protocol type changed without regenerating the types', { Copy-StaticScript; Write-Utf8 $protoLib ([System.IO.File]::ReadAllText($protoLib).Replace('/// How many tasks the daemon is running.', '/// How many tasks the daemon is running (seed).')) }, 'gen-types', @('stale: app/src/generated/HelloResult\.ts'))
)
foreach ($s in $seeded) {
    if (-not (Select-Case $s[0])) { continue }
    Test-Case $s[0] "ci.ps1 fails on: $($s[1])" {
        Reset-Clone $c $base
        & $s[2]
        Save-NoVerify $c
        $r = Invoke-Ci $c
        Assert-CiFails $r $s[3] $s[4]
        Assert-Report $r $false
    }
}
# T-P1.0-125 (f): only the app build fails; a pnpm wrapper fails 'exec tauri build' and passes everything else through.
if (Select-Case 'T-P1.0-125f') {
    Test-Case 'T-P1.0-125f' 'a failing app build writes no build report (C24.4b)' {
        Reset-Clone $c $base
        $real = (Get-Command pnpm -CommandType Application | Select-Object -First 1).Source
        $wrap = Join-Path $WorkRoot 'pnpm-wrap'
        New-Item -ItemType Directory -Force -Path $wrap | Out-Null
        [System.IO.File]::WriteAllText((Join-Path $wrap 'pnpm.cmd'), "@echo off`r`necho %* | findstr /C:`"exec tauri build`" >nul && (echo seeded app build failure & exit /b 1)`r`ncall `"$real`" %*`r`nexit /b %ERRORLEVEL%`r`n")
        $r = Invoke-Ci $c @{ PATH = "$wrap;$env:PATH" }
        Assert-CiFails $r '^tauri build' @('seeded app build failure')
        Assert-Report $r $false
    }
}

if (Select-Case 'T-P1.0-73b') {
    Test-Case 'T-P1.0-73b' 'ci.ps1 fails at the end when the tree is dirty (M9a)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'stray.txt') "stray`n"
        $r = Invoke-Ci $c
        Assert-CiFails $r '^clean tree$' @('stray\.txt')
        Assert-Report $r $true
    }
}
if (Select-Case 'T-P1.0-63') {
    Test-Case 'T-P1.0-63' 'skip variables do not skip ci.ps1 steps (N2)' {
        Reset-Clone $c $base
        Add-Utf8 $protoLib "`nfn   x( ){}`n"
        Save-NoVerify $c
        $envs = @{ SKIP = '1'; HUSKY = '0'; CI = 'true'; NO_VERIFY = '1'; SVAPNA_SKIP_HOOKS = '1'; GIT_HOOKS_SKIP = '1'; SKIP_CI = '1' }
        Assert-CiFails (Invoke-Ci $c $envs) '^cargo fmt --check$'
    }
}
if (Select-Case 'T-P1.0-15') {
    Test-Case 'T-P1.0-15' 'ci.ps1 stops at the tool check when pnpm is missing (C12)' {
        Reset-Clone $c $base
        $noPnpm = (($env:PATH -split ';') | Where-Object { $_ -and -not (Test-Path -LiteralPath (Join-Path $_ 'pnpm.cmd')) -and -not (Test-Path -LiteralPath (Join-Path $_ 'pnpm.exe')) -and -not (Test-Path -LiteralPath (Join-Path $_ 'pnpm.ps1')) }) -join ';'
        Assert-CiFails (Invoke-Ci $c @{ PATH = $noPnpm }) '^tool check$' @("'pnpm' was not found", 'README')
    }
}

# --- licences and advisories (A5, A10, M11, C9) -----------------------------
$gplCrate = Join-Path $WorkRoot 'seed-crate'
function New-SeedCrate([string]$License) {
    if (Test-Path -LiteralPath $gplCrate) { Remove-Item -LiteralPath $gplCrate -Recurse -Force }
    $lic = if ($License) { "license = `"$License`"`n" } else { '' }
    Write-Utf8 (Join-Path $gplCrate 'Cargo.toml') "[package]`nname = `"harness-seed-crate`"`nversion = `"0.1.0`"`nedition = `"2021`"`n$lic"
    Write-Utf8 (Join-Path $gplCrate 'src/lib.rs') "//! Seed crate for the licence check.`n"
}
if (Select-Case 'T-P1.0-39') {
    Test-Case 'T-P1.0-39' 'ci.ps1 fails on a dependency with a denied licence (A5, M11)' {
        Reset-Clone $c $base
        New-SeedCrate 'GPL-3.0-only'
        Add-RustDep $c "harness-seed-crate = { path = `"$($gplCrate.Replace('\', '/'))`" }"
        Update-Lock $c
        Save-NoVerify $c
        $r = Invoke-Ci $c
        Assert-CiFails $r '^cargo deny$' @('GPL-3\.0', 'harness-seed-crate')
        Assert-Report $r $true
    }
}
if (Select-Case 'T-P1.0-41') {
    Test-Case 'T-P1.0-41' 'cargo deny denies LGPL, AGPL and unlicensed crates (M11)' {
        foreach ($lic in @('LGPL-2.1-only', 'AGPL-3.0-only', '')) {
            Reset-Clone $c $base
            New-SeedCrate $lic
            Add-RustDep $c "harness-seed-crate = { path = `"$($gplCrate.Replace('\', '/'))`" }"
            Update-Lock $c
            $r = Invoke-Cmd cargo @('deny', '--locked', 'check', 'licenses') -WorkDir $c
            $name = if ($lic) { $lic } else { '(no licence)' }
            if ($r.Code -eq 0) { "${name}: cargo deny passed" }
        }
        Reset-Clone $c $base
        $r = Invoke-Cmd cargo @('deny', '--locked', 'check', 'licenses') -WorkDir $c
        if ($r.Code -ne 0) { "clean tree fails the licence check: $(Get-Tail $r.Text 8)" }
    }
}
if (-not $Offline) {
    if (Select-Case 'T-P1.0-55') {
        Test-Case 'T-P1.0-55' 'a dependency with an open vulnerability fails cargo deny (A10)' {
            # The first candidate that still resolves (yanked versions do not).
            $picked = $null
            foreach ($cand in @('smallvec = "=1.6.0"', 'smallvec = "=0.6.13"', 'time = "=0.2.22"')) {
                Reset-Clone $c $base
                Add-RustDep $c $cand
                try { Update-Lock $c; $picked = $cand; break } catch { Write-Host "    candidate $cand did not resolve" }
            }
            if (-not $picked) { 'no vulnerable candidate crate resolved'; return }
            Write-Host "    seeded $picked"
            $r = Invoke-Cmd cargo @('deny', '--locked', 'check', 'advisories') -WorkDir $c
            if ($r.Code -eq 0) { 'cargo deny check advisories passed' } elseif ($r.Text -notmatch 'RUSTSEC-\d{4}-\d{4}') { "failed without a RUSTSEC id: $(Get-Tail $r.Text 8)" }
            Disable-StaticChecks $c
            Save-NoVerify $c
            Assert-CiFails (Invoke-Ci $c) '^cargo deny$' @('RUSTSEC-')
        }
    }
    if (Select-Case 'T-P1.0-56') {
        Test-Case 'T-P1.0-56' 'unmaintained direct dependency and unsound advisory fail cargo deny (C9)' {
            foreach ($dep in @(@('ansi_term = "=0.12.1"', 'unmaintained', 'RUSTSEC-2021-0139'), @('atty = "=0.2.14"', 'unsound', 'RUSTSEC-2021-0145'))) {
                Reset-Clone $c $base
                Add-RustDep $c $dep[0]
                Update-Lock $c
                $r = Invoke-Cmd cargo @('deny', '--locked', 'check', 'advisories') -WorkDir $c
                if ($r.Code -eq 0) { "$($dep[1]) ($($dep[0])): cargo deny passed" } elseif ($r.Text -notmatch $dep[2]) { "$($dep[1]): failed without $($dep[2]): $(Get-Tail $r.Text 8)" }
            }
        }
    }
    if (Select-Case 'T-P1.0-75') {
        Test-Case 'T-P1.0-75' 'ci.ps1 fails pnpm audit on a high advisory (C22)' {
            Reset-Clone $c $base
            $r = Invoke-Cmd pnpm @('--dir', 'app', 'add', 'lodash@4.17.11') -WorkDir $c
            if ($r.Code -ne 0) { "pnpm add failed: $(Get-Tail $r.Text 8)"; return }
            Disable-StaticChecks $c
            Save-NoVerify $c
            $r = Invoke-Ci $c
            Assert-CiFails $r '^pnpm audit' @('lodash')
            Assert-Report $r $true
        }
    }
    if (Select-Case 'T-P1.0-38b') {
        Test-Case 'T-P1.0-38b' 'ci.ps1 fails on stale generated types (ts-rs, M10)' {
            Reset-Clone $c $base
            $r = Invoke-Cmd cargo @('add', 'ts-rs', '--package', 'svapna-protocol') -WorkDir $c
            if ($r.Code -ne 0) { "cargo add ts-rs failed: $(Get-Tail $r.Text 8)"; return }
            Add-Utf8 $protoLib "`n/// A seed type for the freshness check.`n#[derive(ts_rs::TS)]`n#[ts(export)]`npub struct Seed {`n    /// A field.`n    pub a: u32,`n}`n"
            $r = Invoke-Cmd powershell.exe @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/gen-types.ps1') -WorkDir $c
            if ($r.Code -ne 0) { "gen-types failed: $(Get-Tail $r.Text 10)"; return }
            $gen = Join-Path $c 'app/src/generated/Seed.ts'
            if (-not (Test-Path -LiteralPath $gen)) { "gen-types wrote no Seed.ts: $(Get-Tail $r.Text 10)"; return }
            Disable-StaticChecks $c
            Save-NoVerify $c 'seed with fresh types'
            $fresh = Get-Head $c
            # (b) hand-edit the committed file
            Add-Utf8 $gen "// edited by hand`n"
            Save-NoVerify $c 'hand edit'
            $r1 = Invoke-Ci $c
            foreach ($p in (Assert-CiFails $r1 'gen-types' @('stale: app/src/generated/Seed\.ts'))) { "(b) $p" }
            # (c) change the Rust type without regenerating
            Reset-Clone $c $fresh
            Write-Utf8 $protoLib ([System.IO.File]::ReadAllText($protoLib) -replace 'pub a: u32,', "pub a: u32,`n    /// Another field.`n    pub b: u32,")
            Save-NoVerify $c 'rust change'
            $r2 = Invoke-Ci $c
            foreach ($p in (Assert-CiFails $r2 'gen-types' @('stale: app/src/generated/Seed\.ts'))) { "(c) $p" }
        }
    }
}
if (Select-Case 'T-P1.0-76') {
    Test-Case 'T-P1.0-76' 'npm production licences are checked; dev-only is not (C22)' {
        $npmSeed = Join-Path $WorkRoot 'seed-npm'
        if (Test-Path -LiteralPath $npmSeed) { Remove-Item -LiteralPath $npmSeed -Recurse -Force }
        Write-Utf8 (Join-Path $npmSeed 'package.json') "{ `"name`": `"harness-seed-npm`", `"version`": `"1.0.0`", `"license`": `"GPL-3.0-only`", `"main`": `"index.js`" }`n"
        Write-Utf8 (Join-Path $npmSeed 'index.js') "module.exports = 1;`n"
        Reset-Clone $c $base
        $r = Invoke-Cmd pnpm @('--dir', 'app', 'add', "file:$($npmSeed.Replace('\', '/'))") -WorkDir $c
        if ($r.Code -ne 0) { "pnpm add (prod) failed: $(Get-Tail $r.Text 8)"; return }
        Disable-StaticChecks $c
        Save-NoVerify $c
        $r = Invoke-Ci $c
        foreach ($p in (Assert-CiFails $r '^npm licences' @('harness-seed-npm', 'GPL-3\.0'))) { "(b) $p" }
        foreach ($p in (Assert-Report $r $true)) { "(b) $p" }
        Reset-Clone $c $base
        $r = Invoke-Cmd pnpm @('--dir', 'app', 'add', '-D', "file:$($npmSeed.Replace('\', '/'))") -WorkDir $c
        if ($r.Code -ne 0) { "pnpm add -D failed: $(Get-Tail $r.Text 8)"; return }
        $prod = Invoke-Cmd pnpm @('--dir', 'app', 'licenses', 'list', '--json', '--prod') -WorkDir $c
        if ($prod.Text -match 'harness-seed-npm') { '(c) a devDependency shows up in the production licence list' }
        $all = Invoke-Cmd pnpm @('--dir', 'app', 'licenses', 'list', '--json') -WorkDir $c
        if ($all.Text -notmatch 'harness-seed-npm') { '(c) sanity: the seed is missing from the full licence list, so the check above proves nothing' }
        Reset-Clone $c $base
        $null = Invoke-Cmd pnpm @('--dir', 'app', 'install', '--frozen-lockfile') -WorkDir $c
    }
}

# --- static.ps1 self-tests: each mutation must make the named check fail ----
if (Select-Case 'static-self-test') {
    $staticSrc = Join-Path $PSScriptRoot 'static.ps1'
    $mutations = @(
        @('T-P1.0-28', 'runs-on windows-latest', '.github/workflows/ci.yml', 'runs-on: windows-2025-vs2026', 'runs-on: windows-latest'),
        @('T-P1.0-28', 'paths-ignore filter', '.github/workflows/ci.yml', "  pull_request:`n", "  pull_request:`n    paths-ignore: ['docs/**']`n"),
        @('T-P1.0-28', 'action pinned by tag', '.github/workflows/ci.yml', 'actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1', 'actions/checkout@v7'),
        @('T-P1.0-28', 'pwsh instead of PowerShell 5.1', '.github/workflows/ci.yml', 'run: powershell -NoProfile', 'run: pwsh -NoProfile'),
        @('T-P1.0-40', 'extra licence', 'deny.toml', '"MIT",', '"MIT",`n    "GPL-3.0-only",'),
        @('T-P1.0-40', 'clarify entry', 'deny.toml', '[licenses.private]', "[[licenses.clarify]]`ncrate = `"x`"`nexpression = `"MIT`"`nlicense-files = []`n`n[licenses.private]"),
        @('T-P1.0-40', 'Linux target', 'deny.toml', '"aarch64-pc-windows-msvc"]', '"aarch64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]'),
        @('T-P1.0-51', "'unsafe-inline' in production script-src", 'app/src-tauri/tauri.conf.json', "`"script-src`": `"'self'`",`n        `"connect-src`": `"http://ipc.localhost http://tauri.localhost`",", "`"script-src`": `"'self' 'unsafe-inline'`",`n        `"connect-src`": `"http://ipc.localhost http://tauri.localhost`","),
        @('T-P1.0-51', 'extra connect-src origin', 'app/src-tauri/tauri.conf.json', '"connect-src": "http://ipc.localhost http://tauri.localhost",', '"connect-src": "http://ipc.localhost http://tauri.localhost https://example.com",'),
        @('T-P1.6-96', 'a window permission svapna does not grant (T-P1.0-52)', 'app/src-tauri/capabilities/main.json', '"permissions": [', '"permissions": [`n    "core:default",'),
        @('T-P1.0-64', 'extra npm dependency', 'app/package.json', '"react": "^19.3.1",', '"lodash": "^4.17.21",`n    "react": "^19.3.1",'),
        @('T-P1.0-72 (static)', 'root drops pedantic', 'Cargo.toml', 'pedantic = { level = "deny", priority = -1 }', ''),
        @('T-P1.0-72 (static)', "root pedantic level 'allow'", 'Cargo.toml', 'pedantic = { level = "deny", priority = -1 }', "pedantic = { level = 'allow', priority = -1 }"),
        @('T-P1.0-23', 'noUncheckedIndexedAccess off', 'app/tsconfig.json', '"noUncheckedIndexedAccess": true', '"noUncheckedIndexedAccess": false'),
        @('T-P1.0-44', 'versions.md loses the react row', 'docs/versions.md', '| react | 19.3.1 | dependency | 2026-11-28 | |', ''),
        @('T-P1.0-03', 'Tauri lib and bin share a name', 'app/src-tauri/Cargo.toml', 'name = "svapna_app_lib"', 'name = "svapna_app"'),
        @('T-P1.0-06', '.gitattributes without eol=lf', '.gitattributes', '* text=auto eol=lf', '* text=auto'),
        @('T-P1.0-77', 'Vitest passes with no tests', 'scripts/ci.ps1', 'exec vitest run }', 'exec vitest run --passWithNoTests }'),
        @('T-P1.0-16', 'lint-staged added', 'app/package.json', '"prettier": "', '"lint-staged": "^16.0.0",`n    "prettier": "'),
        @('ESLint T-P1.0-53a jsx', 'ban rule removed', 'app/eslint.config.js', "selector: `"JSXIdentifier[name='dangerouslySetInnerHTML']`"", "selector: `"JSXIdentifier[name='notTheRealOne']`""),
        @('T-P1.0-80/250', 'workflow_dispatch with inputs (C24.1b, Q15)', '.github/workflows/ci.yml', '  workflow_dispatch:`n', '  workflow_dispatch:`n    inputs:`n      mode:`n        type: string`n'),
        @('T-P1.0-80/250', 'no workflow_dispatch trigger (C24.1b)', '.github/workflows/ci.yml', '  workflow_dispatch:`n', ''),
        @('T-P1.0-127/255/279', 'a save with always() (C24.4b)', '.github/workflows/ci.yml', '- name: Save the pnpm store`n        if: ${{ !cancelled() &&', '- name: Save the pnpm store`n        if: ${{ always() &&'),
        @('T-P1.0-127/255/279', 'a save without a status function (C24.4b)', '.github/workflows/ci.yml', '- name: Save the cargo registry`n        if: ${{ !cancelled() && ', '- name: Save the cargo registry`n        if: ${{ '),
        @('T-P1.0-154/256/283/381', 'notify with always() (C24.9)', '.github/workflows/ci.yml', "if: `${{ !cancelled() && (github.event_name == 'schedule'", "if: `${{ always() && (github.event_name == 'schedule'"),
        @('T-P1.0-154/256/283/381', 'notify on a manual run on any branch (C24.1b)', '.github/workflows/ci.yml', " && github.ref == 'refs/heads/prelive')", ')'),
        @('T-P1.0-127/255/279', 'a save on schedule only (C24.1b)', '.github/workflows/ci.yml', "- name: Save the target folder`n        if: `${{ !cancelled() && matrix.machine == 1 && github.event_name != 'pull_request'", "- name: Save the target folder`n        if: `${{ !cancelled() && matrix.machine == 1 && github.event_name == 'schedule'"),
        @('T-P1.0-127/255/279', 'a save on every machine (C24.27)', '.github/workflows/ci.yml', "- name: Save the target folder`n        if: `${{ !cancelled() && matrix.machine == 1 && ", "- name: Save the target folder`n        if: `${{ !cancelled() && "),
        @('T-P1.0-251/252/259/279/376', 'the full step on the daily full run only (C24.1b)', '.github/workflows/ci.yml', "if: (github.event_name == 'workflow_dispatch' || (github.event_name == 'schedule' && github.event.schedule == '11 18 * * *')) && needs.gate.outputs.skip != 'true'", "if: github.event_name == 'schedule' && github.event.schedule == '11 18 * * *' && needs.gate.outputs.skip != 'true'"),
        @('T-P1.0-251/252/259/279/376', 'the full step on the advisory run too (the 10 Dec form, C24.15)', '.github/workflows/ci.yml', "if: (github.event_name == 'workflow_dispatch' || (github.event_name == 'schedule' && github.event.schedule == '11 18 * * *')) && needs.gate.outputs.skip != 'true'", "if: github.event_name != 'pull_request' && needs.gate.outputs.skip != 'true'"),
        @('T-P1.0-251/252/259/279/376', 'the gate job on a manual run (C24.1b)', '.github/workflows/ci.yml', "  gate:`n    if: github.event_name == 'schedule' && github.event.schedule == '11 18 * * *'", "  gate:`n    if: github.event_name != 'pull_request'"),
        @('T-P1.0-251/252/259/279/376', 'the gate job on the advisory run too (C24.15)', '.github/workflows/ci.yml', "  gate:`n    if: github.event_name == 'schedule' && github.event.schedule == '11 18 * * *'", "  gate:`n    if: github.event_name == 'schedule'"),
        @('T-P1.0-278/375 (static)', 'no advisory run on Mondays (C24.15)', '.github/workflows/ci.yml', "- cron: '41 2 * * *'", "- cron: '41 2 * * 0,2-6'"),
        @('T-P1.0-278/375 (static)', 'the daily full run at 02:41 (C24.15)', '.github/workflows/ci.yml', "- cron: '11 18 * * *'", "- cron: '41 2 * * *'"),
        @('T-P1.0-278/375 (static)', 'the full run back on Mondays only (C24.22)', '.github/workflows/ci.yml', "- cron: '11 18 * * *'", "- cron: '11 18 * * 1'"),
        @('T-P1.0-280/377 (static)', 'the daily full run named the weekly full run (C24.22)', '.github/workflows/ci.yml', "github.event.schedule == '11 18 * * *' && 'CI daily full run'", "github.event.schedule == '11 18 * * *' && 'CI weekly full run'"),
        @('T-P1.0-85/281/378 (static)', 'the gate counts any run named CI* (C24.15)', '.github/workflows/ci.yml', "`$_.display_title -ceq 'CI daily full run' -or `$_.display_title -ceq 'CI weekly full run' })`n            if (`$full.Count -gt 0) {`n", "`$_.display_title -like 'CI*' })`n            if (`$full.Count -gt 0) {`n"),
        @('T-P1.0-85/281/378 (static)', 'the gate counts the daily name only (C24.24)', '.github/workflows/ci.yml', "`$_.display_title -ceq 'CI daily full run' -or `$_.display_title -ceq 'CI weekly full run' })`n            if (`$full.Count -gt 0) {`n", "`$_.display_title -ceq 'CI daily full run' })`n            if (`$full.Count -gt 0) {`n"),
        @('T-L-19/380', 'the launcher baseline counts the weekly name only (C24.24)', '.github/workflows/ci.yml', "`$_.display_title -ceq 'CI daily full run' -or `$_.display_title -ceq 'CI weekly full run' })`n            if (`$full.Count -gt 0) { `$base", "`$_.display_title -ceq 'CI weekly full run' })`n            if (`$full.Count -gt 0) { `$base"),
        @('T-P1.0-156/246/247/257/282/283/291..293/379/381 (unit)', 'notify bounds the list by any successful scheduled run titled CI* (C24.15, C24.9 fix)', '.github/workflows/ci.yml', "`$_.displayTitle -ceq 'CI daily full run' -or `$_.displayTitle -ceq 'CI weekly full run' }", "`$_.displayTitle -like 'CI*' }"),
        @('T-P1.0-156/246/247/257/282/283/291..293/379/381 (unit)', 'notify bounds the list by the weekly name only (C24.24)', '.github/workflows/ci.yml', "`$_.displayTitle -ceq 'CI daily full run' -or `$_.displayTitle -ceq 'CI weekly full run' }", "`$_.displayTitle -ceq 'CI weekly full run' }"),
        @('T-P1.0-156/246/247/257/282/283/291..293/379/381 (unit)', 'a --jq filter with inner double quotes back in the run list (the 6e021f5 split, C24.9 fix)', '.github/workflows/ci.yml', '--limit 100 --json headSha,displayTitle`n', '--limit 100 --json headSha,displayTitle --jq ''[.[] | select(.displayTitle == "CI weekly full run")]''`n'),
        @('T-P1.0-271 (unit)', 'CI files workspace-wide again (C24.14)', 'scripts/ci.ps1', "if (`$Path -cmatch '^(\.github|\.githooks|scripts)/') { return 'ci' }", "if (`$Path -cmatch '^(\.github|\.githooks|scripts)/') { return 'workspace-wide' }"),
        @('T-P1.0-261/263/268/269 (unit)', 'hook mode runs the types check (C24.13)', 'scripts/ci.ps1', "        `$plan['types'] = @{ Run = `$false; Why = 'hook mode: CI checks the generated types (C24.13)' }`n", ''),
        @('T-P1.0-261/263/268/269 (unit)', 'hook mode runs cargo test (C24.13)', 'scripts/ci.ps1', "if (`$Mode -eq 'hook' -and `$plan['tests'].Run) {", "if (`$false) {"),
        @('T-P1.0-261/263/268/269 (unit)', 'hook clippy on the whole workspace (C24.13)', 'scripts/ci.ps1', "if (`$Mode -eq 'hook' -and `$clippyCrates.Count -gt 0) {", "if (`$false) {"),
        @('T-P1.0-372/373/385 (unit)', 'full mode stops at the first failing test binary (C24.23)', 'scripts/ci.ps1', '& cargo test --workspace --locked --no-fail-fast }', '& cargo test --workspace --locked }'),
        @('T-P1.0-374 (static)', 'the workflow sets SVAPNA_TESTS_FULL (C24.23)', '.github/workflows/ci.yml', '  machine:`n    name:', "  machine:`n    env:`n      SVAPNA_TESTS_FULL: '1'`n    name:"),
        @('T-P1.0-374 (static)', 'the pre-push hook sets SVAPNA_TESTS_FULL (C24.23)', '.githooks/pre-push', "set -euo pipefail`n", "set -euo pipefail`nexport SVAPNA_TESTS_FULL=1`n"),
        @('T-P1.0-374 (static)', 'full mode leaves SVAPNA_TESTS_FULL set (C24.23)', 'scripts/ci.ps1', "        finally { `$env:SVAPNA_TESTS_FULL = `$savedTestsFull }`n", ''),
        @('T-P1.0-352 (static)', 'a daily test dropped from the list (C24.22)', 'scripts/ci.ps1', "        @{ Name = 'perf50_list_does_not_read_the_transcript'; File = 'crates/daemon/tests/perf_z5_seams.rs' }`n", ''),
        @('T-P1.0-353 (static)', 'a listed file with a typo (C24.22)', 'scripts/ci.ps1', "'perf64_stalled_reader_does_not_grow_the_buffer'; File = 'crates/ipc/tests/perf_buffer.rs'", "'perf64_stalled_reader_does_not_grow_the_buffer'; File = 'crates/ipc/tests/perf_bufer.rs'"),
        @('T-P1.0-153/155/248', 'notify with contents: write (C24.9)', '.github/workflows/ci.yml', '      issues: write`n', '      issues: write`n      contents: write`n'),
        @('T-P1.0-118', 'a broader target restore prefix (C24.4a)', '.github/workflows/ci.yml', "hashFiles('.cargo/config.toml', '.cargo/config') }}-`n`n", "hashFiles('.cargo/config.toml', '.cargo/config') }}-`n            cargo-target-windows-2025-vs2026-`n`n"),
        @('T-P1.0-130/224', 'prune of target/debug (C24.4c)', '.github/workflows/ci.yml', "'target/tmp'))", "'target/tmp', 'target/debug'))"),
        @('T-P1.0-120', 'build report outside full mode (C24.4b)', 'scripts/ci.ps1', "if (`$Mode -eq 'full' -and `$Machine -le 1 -and `$env:GITHUB_OUTPUT)", "if (`$Mode -ne 'hook' -and `$Machine -le 1 -and `$env:GITHUB_OUTPUT)"),
        @('T-P1.0-62', 'the build report on every machine (C24.27)', 'scripts/ci.ps1', "if (`$Mode -eq 'full' -and `$Machine -le 1 -and `$env:GITHUB_OUTPUT)", "if (`$Mode -eq 'full' -and `$env:GITHUB_OUTPUT)"),
        @('T-P1.0-135..149', 'app build over dev edges too (C24.2a)', 'scripts/ci.ps1', "`$Crates 'NormalDeps') -ccontains 'svapna-app'", "`$Crates) -ccontains 'svapna-app'"),
        @('T-P1.0-156/246/247/257/282/283/291..293/379/381 (unit)', 'notify matches the title loosely (C24.9)', '.github/workflows/ci.yml', '$_.title -ceq $title', '$_.title -match $title'),
        @('T-P1.0-251/252/259/279/376', 'the PR step also runs on workflow_dispatch (C24.1b)', '.github/workflows/ci.yml', "if: github.event_name == 'pull_request' && steps.select.outputs.share != 'false'`n        shell: cmd", "if: (github.event_name == 'pull_request' || github.event_name == 'workflow_dispatch') && steps.select.outputs.share != 'false'`n        shell: cmd"),
        @('T-P1.0-251/252/259/279/376', 'advisories step on a manual run (C24.1b, Q19)', '.github/workflows/ci.yml', "if: matrix.machine == 1 && github.event_name == 'schedule' && (github.event.schedule != '11 18 * * *' || needs.gate.outputs.skip == 'true')", "if: matrix.machine == 1 && github.event_name != 'pull_request' && needs.gate.outputs.skip != 'false'"),
        @('T-P1.0-251/252/259/279/376', 'advisories only when the gate skips (the 10 Dec form, C24.15)', '.github/workflows/ci.yml', "if: matrix.machine == 1 && github.event_name == 'schedule' && (github.event.schedule != '11 18 * * *' || needs.gate.outputs.skip == 'true')", "if: matrix.machine == 1 && github.event_name != 'pull_request' && needs.gate.outputs.skip == 'true'"),
        @('T-P1.0-251/252/259/279/376', 'advisories on every machine (C24.27)', '.github/workflows/ci.yml', "if: matrix.machine == 1 && github.event_name == 'schedule' && (github.event.schedule != '11 18 * * *' || needs.gate.outputs.skip == 'true')", "if: github.event_name == 'schedule' && (github.event.schedule != '11 18 * * *' || needs.gate.outputs.skip == 'true')"),
        @('T-P1.0-83', 'a cache restore on workflow_dispatch (C24.1b)', '.github/workflows/ci.yml', "- name: Restore the pnpm store`n        if: github.event_name == 'pull_request' && steps.select.outputs.share != 'false'", "- name: Restore the pnpm store`n        if: (github.event_name == 'schedule' || github.event_name == 'workflow_dispatch') && needs.gate.outputs.skip != 'true'"),
        @('T-P1.0-254', 'a restore on a machine with no share (C24.27)', '.github/workflows/ci.yml', "- name: Restore the cargo registry`n        if: github.event_name == 'pull_request' && steps.select.outputs.share != 'false'", "- name: Restore the cargo registry`n        if: github.event_name == 'pull_request'"),
        @('T-P1.0-408 (static)', 'fail-fast on (C24.27)', '.github/workflows/ci.yml', 'fail-fast: false', 'fail-fast: true'),
        @('T-P1.0-408 (static)', 'three machines (C24.27)', '.github/workflows/ci.yml', 'machine: [1, 2, 3, 4]', 'machine: [1, 2, 3]'),
        @('T-P1.0-82', 'the select step without the count (C24.27)', '.github/workflows/ci.yml', '-Mode select -Base %CI_BASE% -Head %CI_HEAD% -Machine %MACHINE% -Machines 4', '-Mode select -Base %CI_BASE% -Head %CI_HEAD% -Machine %MACHINE%'),
        @('T-P1.0-421 (static)', 'the machine job skipped when the gate is skipped (C24.27, Q78)', '.github/workflows/ci.yml', "    if: `${{ !cancelled() && needs.gate.result != 'failure' }}", "    if: needs.gate.result != 'failure'"),
        @('T-P1.0-422 (static)', 'the ci job runs only on success (C24.27)', '.github/workflows/ci.yml', "    needs: [machine, look]`n    if: always()", "    needs: [machine, look]`n    if: success()"),
        @('T-P1.0-435 (static)', 'promote with issues: write too (C24.31)', '.github/workflows/ci.yml', "      statuses: write`n", "      statuses: write`n      issues: write`n"),
        @('T-P1.0-436 (static)', 'promote on any branch (C24.31)', '.github/workflows/ci.yml', " && github.ref == 'refs/heads/prelive' && (github.event_name == 'workflow_dispatch'", " && (github.event_name == 'workflow_dispatch'"),
        @('T-P1.0-437/438/439 (unit)', 'a forced move of main (C24.31)', '.github/workflows/ci.yml', '-F force=false', '-F force=true'),
        @('T-P1.0-440 (static)', 'the launcher baseline read from main (C24.31)', '.github/workflows/ci.yml', '&branch=prelive&', '&branch=main&'),
        @('T-P1.0-154/256/283/381 (static)', 'notify blind to a failed promote (Q82, C24.31)', '.github/workflows/ci.yml', " && (needs.ci.result != 'success' || needs.promote.result == 'failure')", " && needs.ci.result != 'success'"),
        @('T-P1.0-266/270 (static)', 'the hook back on origin/main (C24.31)', '.githooks/pre-push', 'merge-base "$pushed" origin/prelive', 'merge-base "$pushed" origin/main'),
        @('T-P1.0-387 (static)', 'svapna-store made heavy (C24.26)', 'scripts/ci.ps1', "`$heavyCrates = @('svapna-daemon', 'svapna-agent')", "`$heavyCrates = @('svapna-daemon', 'svapna-agent', 'svapna-store')"),
        @('T-P1.0-396 (static)', 'agent a3 left off the static scan list (C24.26)', 'scripts/ci.ps1', "    'svapna-agent/a3' = @('s_static')`n", ''),
        @('T-P1.0-399 (static)', 'an unlisted static module in daemon o3 (C24.26, Q68)', 'crates/daemon/tests/o3/main.rs', "mod ", "mod s_static_new;`nmod "),
        @('T-P1.0-409 (static)', 'a time key in the wrong case (C24.27, Q72)', 'scripts/ci-test-times.json', '"svapna-daemon/o3"', '"svapna-daemon/O3"'),
        @('T-P1.0-410..413 (unit)', 'ties in culture order, not ordinal (C24.27, Q73)', 'scripts/ci.ps1', '[string]::CompareOrdinal([string]$x.Key, [string]$y.Key)', '[string]::Compare([string]$x.Key, [string]$y.Key)'),
        @('T-P1.0-425/426 (unit)', 'one machine argument accepted (C24.27, Q79)', 'scripts/ci.ps1', 'elseif ($machineArgs.Count -eq 1) { Stop-Ci', 'elseif ($false) { Stop-Ci'),
        @('T-P1.0-286..289 (static)', 'edited back in the pull_request types (the 3b3ca4d form, C24.16)', '.github/workflows/ci.yml', '    types: [opened, synchronize, reopened]', '    types: [opened, synchronize, reopened, edited]'),
        @('T-P1.0-286..289 (static)', 'an edit in a concurrency group of its own (the 3b3ca4d form, C24.16)', '.github/workflows/ci.yml', "group: `${{ github.event_name == 'pull_request' && format(", "group: `${{ github.event_name == 'pull_request' && (github.event.action != 'edited' || github.event.changes.base != null) && format("),
        @('T-P1.0-286..289 (static)', 'the ci job named and skipped on an edit (the 3b3ca4d form, C24.16)', '.github/workflows/ci.yml', '  ci:`n    needs: [machine, look]', "  ci:``n    name: `${{ (github.event.action == 'edited' && !github.event.changes.base) && 'ci (title or body edit, nothing ran)' || 'ci' }}``n    if: `${{ github.event.action != 'edited' || github.event.changes.base != null }}``n    needs: [machine, look]"),
        @('T-P1.0-447 (unit)', 'a helper with no user runs alone (C24.33)', 'scripts/ci.ps1', 'if ($found -eq 0) { return @{', 'if ($false) { return @{'),
        @('T-P1.0-451 (unit)', 'a fail-closed run skips the script cases (C24.34)', 'scripts/ci.ps1', '& $pick ''scriptCases'' @($a, (& $g ''ScriptCases''))', '& $pick ''scriptCases'' @((& $g ''ScriptCases''))'),
        @('T-P1.0-455 (static)', 'a full run compared with HEAD (C24.35, N2)', '.github/workflows/ci.yml', '-Base %FULL_BASE%', '-Base HEAD'),
        @('T-P1.0-457 (unit)', 'another checker file runs only U4-56 (C24.35)', 'scripts/ci.ps1', '$hit[0] -ceq ''scripts/tests/ui-shots.mjs''', '$hit[0] -clike ''scripts/tests/ui-*.mjs'''),
        @('T-P1.0-458 (unit)', 'a baseline from an earlier week (C24.35)', '.github/workflows/ci.yml', 'if ($created -lt $week) { break }', ''),
        @('T-P1.0-62', 'hook reads a skip variable', '.githooks/pre-push', "set -euo pipefail`n", "set -euo pipefail`n[ -n `"`${SKIP_CHECKS:-}`" ] && exit 0`n")
    )
    foreach ($m in $mutations) {
        Test-Case 'static-self-test' "$($m[0]) catches: $($m[1])" {
            Reset-Clone $c $base
            $dest = Join-Path $c 'scripts/tests/static.ps1'
            Write-Utf8 $dest ([System.IO.File]::ReadAllText($staticSrc))
            $file = Join-Path $c $m[2]
            $text = [System.IO.File]::ReadAllText($file)
            $find = $m[3] -replace '`n', "`n"
            if ($text.IndexOf($find) -lt 0) { "mutation anchor not found in $($m[2]): $find"; return }
            Write-Utf8 $file ($text.Replace($find, ($m[4] -replace '`n', "`n")))
            $r = Invoke-Cmd powershell.exe @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $dest) -WorkDir $c
            if ($r.Code -eq 0) { 'static.ps1 passed after the mutation' }
            elseif ($r.Text -notmatch ('(?m)^FAIL ' + [regex]::Escape($m[0]) + '(\s|$)')) { "static.ps1 failed, but not in $($m[0]): $((@($r.Text -split "`n") | Where-Object { $_ -match '^FAIL' }) -join '; ')" }
        }
    }
    Reset-Clone $c $base
    Test-Case 'static-self-test' 'static.ps1 passes on the unmodified clone (control)' {
        $dest = Join-Path $c 'scripts/tests/static.ps1'
        Write-Utf8 $dest ([System.IO.File]::ReadAllText((Join-Path $PSScriptRoot 'static.ps1')))
        $r = Invoke-Cmd powershell.exe @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $dest) -WorkDir $c
        if ($r.Code -ne 0) { "static.ps1 failed on the clean clone: $((@($r.Text -split "`n") | Where-Object { $_ -match '^FAIL|^\s+-' }) -join '; ')" }
        Remove-Item -LiteralPath $dest -Force
    }
}

Write-Summary 'ci-harness'
