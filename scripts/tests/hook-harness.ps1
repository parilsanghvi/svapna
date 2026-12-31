# On-demand hook harness for P1.0 (C17): pre-commit and pre-push cases on scratch clones; pushes go only to a local bare repo.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$WorkRoot,
    [string[]]$Only = @()
)

. (Join-Path $PSScriptRoot 'harness-common.ps1')

if (-not (Test-Path -LiteralPath $WorkRoot)) { New-Item -ItemType Directory -Force -Path $WorkRoot | Out-Null }
$WorkRoot = (Resolve-Path -LiteralPath $WorkRoot).Path
if ($WorkRoot.StartsWith($repoRoot, [System.StringComparison]::OrdinalIgnoreCase)) { throw 'WorkRoot must be outside the repo.' }

# -Only may arrive as one comma-separated string when run with -File.
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
function Select-Case([string]$Id) { $Only.Count -eq 0 -or $Only -contains $Id }

Write-Host "==> hook harness: cloning $repoRoot into $WorkRoot"
$c = New-ScratchClone $WorkRoot 'hooks'
$base = Get-Head $c
Write-Host "    base commit $base"

$protoLib = Join-Path $c 'crates/protocol/src/lib.rs'
$mainTsx = Join-Path $c 'app/src/main.tsx'

$pedanticFn = @'

/// Truncates a number (test seed: `clippy::cast_possible_truncation`, pedantic).
#[must_use]
pub fn truncate() -> u8 {
    let x = std::hint::black_box(300_u32);
    x as u8
}
'@
$failingTest = @'

#[cfg(test)]
mod tests {
    #[test]
    fn fails() {
        assert_eq!(std::hint::black_box(1), 2);
    }
}
'@
# The here-strings end without a line break; rustfmt wants one at the end of the file.
$pedanticFn += "`n"
$failingTest += "`n"
$eslintBad = "export {};`nfetch(`"x`");`n"
$prettierBad = "export const a = {b:1};`n"
$typeBad = "export const n: number = `"x`";`n"
$vitestBad = "import { expect, test } from `"vitest`";`n`ntest(`"fails`", () => {`n  expect(1).toBe(2);`n});`n"

$pushCount = 0
function Invoke-Commit([string[]]$Paths, [hashtable]$Env = @{}, [string]$Msg = 'harness commit') {
    if ($Paths.Count) { $null = Invoke-Git $c (@('add', '--') + $Paths) }
    $before = Get-Head $c
    $r = Invoke-Git $c @('commit', '-m', $Msg) $Env
    $after = Get-Head $c
    [pscustomobject]@{ Code = $r.Code; Text = $r.Text; Committed = ($before -ne $after) }
}
function Invoke-Push([hashtable]$Env = @{}) {
    $script:pushCount++
    $ref = "refs/heads/h$($script:pushCount)-$([guid]::NewGuid().ToString('N').Substring(0,6))"
    $r = Invoke-Git $c @('push', 'testremote', "HEAD:$ref") $Env
    $ls = Invoke-Git $c @('ls-remote', 'testremote', $ref)
    [pscustomobject]@{ Code = $r.Code; Text = $r.Text; Pushed = ($ls.Text.Trim() -ne '') }
}
function Save-NoVerify([string]$Msg = 'seed') {
    $null = Invoke-Git $c @('add', '-A')
    $r = Invoke-Git $c @('commit', '--no-verify', '-q', '-m', $Msg)
    if ($r.Code -ne 0) { throw "seed commit failed: $($r.Text)" }
}
function Assert-Blocked($r, [string[]]$MustContain = @()) {
    $isPush = $null -ne $r.PSObject.Properties['Pushed']
    $done = if ($isPush) { $r.Pushed } else { $r.Committed }
    if ($r.Code -eq 0) { "expected the hook to block, but git exited 0" }
    if ($done) { 'the commit or push went through' }
    foreach ($m in $MustContain) { if ($r.Text -notmatch $m) { "output lacks /$m/; tail:`n      | $(Get-Tail $r.Text)" } }
}
function Assert-Passed($r) {
    $isPush = $null -ne $r.PSObject.Properties['Pushed']
    $done = if ($isPush) { $r.Pushed } else { $r.Committed }
    if ($r.Code -ne 0 -or -not $done) { "expected success, got exit $($r.Code); tail:`n      | $(Get-Tail $r.Text)" }
}

# --- pre-push baseline first, while the clone has no frontend build --------
if (Select-Case 'T-P1.0-18') {
    Test-Case 'T-P1.0-18' 'clean push passes on a fresh clone (no dist, zero tests) (M7, M9b, C19)' {
        Reset-Clone $c $base
        if (Test-Path -LiteralPath (Join-Path $c 'app/dist')) { 'precondition: app/dist already exists' }
        $r = Invoke-Push
        Assert-Passed $r
        if ($r.Text -notmatch '==> pnpm --dir app exec vite build[\s\S]*==> cargo clippy') { 'vite build did not run before cargo clippy (M9b)' }
    }
}

# --- pre-commit (A2, C2) ---------------------------------------------------
if (Select-Case 'T-P1.0-07') {
    Test-Case 'T-P1.0-07' 'clean commit passes the pre-commit hook' {
        Reset-Clone $c $base
        Add-Utf8 $protoLib "`n// harness: a harmless comment`n"
        Add-Utf8 $mainTsx "`n// harness: a harmless comment`n"
        Assert-Passed (Invoke-Commit @('crates/protocol/src/lib.rs', 'app/src/main.tsx'))
    }
}
if (Select-Case 'T-P1.0-08') {
    Test-Case 'T-P1.0-08' 'staged misformatted Rust file is blocked (A2)' {
        Reset-Clone $c $base
        Add-Utf8 $protoLib "`nfn   x( ){}`n"
        Assert-Blocked (Invoke-Commit @('crates/protocol/src/lib.rs')) @('Diff in', 'protocol')
    }
}
if (Select-Case 'T-P1.0-09') {
    Test-Case 'T-P1.0-09' 'staged TS file failing ESLint is blocked (A2)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'app/src/bad.ts') $eslintBad
        Assert-Blocked (Invoke-Commit @('app/src/bad.ts')) @('no-floating-promises', 'bad\.ts')
    }
}
if (Select-Case 'T-P1.0-10') {
    Test-Case 'T-P1.0-10' 'staged TS file failing only Prettier is blocked (A2)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'app/src/ugly.ts') $prettierBad
        Assert-Blocked (Invoke-Commit @('app/src/ugly.ts')) @('ugly\.ts')
    }
}
if (Select-Case 'T-P1.0-11') {
    Test-Case 'T-P1.0-11' 'unstaged or untracked bad TS does not block (A2)' {
        Reset-Clone $c $base
        Add-Utf8 $mainTsx "fetch(`"x`")   ;`n"                       # tracked, modified, not staged
        Write-Utf8 (Join-Path $c 'app/src/untracked.ts') $eslintBad    # untracked
        Write-Utf8 (Join-Path $c 'docs/harness-note.md') "harness`n"
        Assert-Passed (Invoke-Commit @('docs/harness-note.md'))
    }
}
if (Select-Case 'T-P1.0-12') {
    Test-Case 'T-P1.0-12' 'partially staged TS file: the working copy is checked (C2)' {
        Reset-Clone $c $base
        Add-Utf8 $mainTsx "`n// harness: staged clean line`n"
        $null = Invoke-Git $c @('add', 'app/src/main.tsx')
        Add-Utf8 $mainTsx "const   bad = {a:1}`n"
        $r1 = Invoke-Commit @()
        Assert-Blocked $r1
        # Stage a bad version, then make the working copy clean again.
        Reset-Clone $c $base
        Add-Utf8 $mainTsx "const   bad = {a:1}`n"
        $null = Invoke-Git $c @('add', 'app/src/main.tsx')
        $orig = (Invoke-Git $c @('show', "${base}:app/src/main.tsx")).Text
        Write-Utf8 $mainTsx ($orig.TrimEnd("`n") + "`n`n// harness: clean working copy`n")
        Assert-Passed (Invoke-Commit @())
    }
}
if (Select-Case 'T-P1.0-13') {
    Test-Case 'T-P1.0-13' 'unstaged misformatted Rust file blocks the commit (C2)' {
        Reset-Clone $c $base
        Add-Utf8 $protoLib "`nfn   x( ){}`n"
        Add-Utf8 $mainTsx "`n// harness: a harmless comment`n"
        Assert-Blocked (Invoke-Commit @('app/src/main.tsx')) @('Diff in')
    }
}
if (Select-Case 'T-P1.0-14') {
    Test-Case 'T-P1.0-14' 'staged deletion, path with a space, no frontend files: no hook error' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'app/src/extra.ts') "export const extra = 1;`n"
        $null = Invoke-Git $c @('add', 'app/src/extra.ts'); $null = Invoke-Git $c @('commit', '-q', '--no-verify', '-m', 'add extra')
        $null = Invoke-Git $c @('rm', '-q', 'app/src/extra.ts')
        $r = Invoke-Commit @() -Msg 'delete'
        if ($r.Code -ne 0) { "(a) deletion: exit $($r.Code); $(Get-Tail $r.Text)" }
        Write-Utf8 (Join-Path $c 'app/src/a b.ts') "export const ab = 1;`n"
        $r = Invoke-Commit @('app/src/a b.ts') -Msg 'space'
        if ($r.Code -ne 0) { "(b) path with space: exit $($r.Code); $(Get-Tail $r.Text)" }
        Write-Utf8 (Join-Path $c 'docs/harness-note.md') "harness`n"
        $r = Invoke-Commit @('docs/harness-note.md') -Msg 'md only'
        if ($r.Code -ne 0) { "(c) markdown only: exit $($r.Code); $(Get-Tail $r.Text)" }
        Write-Utf8 (Join-Path $c 'app/src/a b.ts') "export const   ab = {x:1};`n"
        $r = Invoke-Commit @('app/src/a b.ts') -Msg 'bad space'
        if ($r.Committed) { '(b2) a misformatted file with a space in its path was not blocked' }
    }
}
if (Select-Case 'T-P1.0-14e') {
    Test-Case 'T-P1.0-14e' 'staged misformatted TS file with a non-ASCII name is blocked (M6, C15)' {
        Reset-Clone $c $base
        $name = 'app/src/caf' + [char]0x00E9 + '.ts'
        Write-Utf8 (Join-Path $c $name) $prettierBad
        Assert-Blocked (Invoke-Commit @($name))
    }
}
if (Select-Case 'T-P1.0-15') {
    Test-Case 'T-P1.0-15' 'a missing tool blocks commit and push with a clear message (C12)' {
        # (a) node_modules missing: a separate clone with no pnpm install.
        $n = New-ScratchClone $WorkRoot 'hooks-nodeps' -NoInstall
        [System.IO.File]::AppendAllText((Join-Path $n 'app/src/main.tsx'), "`n// harness`n")
        $null = Invoke-Git $n @('add', 'app/src/main.tsx')
        $before = Get-Head $n
        $r = Invoke-Git $n @('commit', '-m', 'x')
        if ((Get-Head $n) -ne $before) { '(a) commit went through without node_modules' }
        if ($r.Text -notmatch 'node_modules is missing' -or $r.Text -notmatch 'README') { "(a) commit message lacks the tool and README hint: $(Get-Tail $r.Text 5)" }
        $r = Invoke-Git $n @('push', 'testremote', 'HEAD:refs/heads/nodeps')
        $ls = Invoke-Git $n @('ls-remote', 'testremote', 'refs/heads/nodeps')
        if ($ls.Text.Trim() -ne '') { '(a) push went through without node_modules' }
        if ($r.Text -notmatch 'node_modules is missing') { "(a) push message lacks the tool: $(Get-Tail $r.Text 5)" }
        # (b) pnpm not on PATH.
        Reset-Clone $c $base
        $noPnpm = (($env:PATH -split ';') | Where-Object { $_ -and -not (Test-Path -LiteralPath (Join-Path $_ 'pnpm.cmd')) -and -not (Test-Path -LiteralPath (Join-Path $_ 'pnpm.exe')) -and -not (Test-Path -LiteralPath (Join-Path $_ 'pnpm')) }) -join ';'
        Add-Utf8 $mainTsx "`n// harness`n"
        Assert-Blocked (Invoke-Commit @('app/src/main.tsx') -Env @{ PATH = $noPnpm }) @("'pnpm' was not found", 'README')
    }
}
if (Select-Case 'T-P1.0-17') {
    Test-Case 'T-P1.0-17' 'hooks run from cmd.exe too, and only via core.hooksPath (M8)' {
        Reset-Clone $c $base
        Add-Utf8 $protoLib "`nfn   x( ){}`n"
        $null = Invoke-Git $c @('add', 'crates/protocol/src/lib.rs')
        $before = Get-Head $c
        $r = Invoke-Cmd cmd.exe @('/d', '/c', 'git commit -m from-cmd') -WorkDir $c
        if ($r.Code -eq 0 -or (Get-Head $c) -ne $before) { 'commit from cmd.exe was not blocked' }
        $null = Invoke-Git $c @('config', '--unset', 'core.hooksPath')
        try {
            $r = Invoke-Commit @()
            if (-not $r.Committed) { 'without core.hooksPath the hook still ran' }
        }
        finally { $null = Invoke-Git $c @('config', 'core.hooksPath', '.githooks') }
    }
}
if (Select-Case 'T-P1.0-68') {
    Test-Case 'T-P1.0-68' 'pre-commit covers css, json, html, js (Prettier) and js (ESLint) under app/ (C15)' {
        foreach ($f in @(@('app/src/x.css', "a{color:red}`n"), @('app/x.json', "{`"a`":1}`n"), @('app/x.html', "<p>  <b>x</b></p>`n"), @('app/src/x.js', "export const a = {b:1};`n"), @('app/src/y.js', "export function f() {`n  return undefinedThing;`n}`n"))) {
            Reset-Clone $c $base
            Write-Utf8 (Join-Path $c $f[0]) $f[1]
            $r = Invoke-Commit @($f[0])
            if ($r.Committed) { "$($f[0]) was not blocked" }
        }
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'docs/ugly.md') "#   Ugly`n*  x`n"
        $r = Invoke-Commit @('docs/ugly.md')
        if (-not $r.Committed) { "a misformatted Markdown file outside app/ was blocked: $(Get-Tail $r.Text)" }
    }
}

# --- pre-push (A3, C2, C11) ------------------------------------------------
if (Select-Case 'T-P1.0-19') {
    Test-Case 'T-P1.0-19' 'clippy pedantic warning blocks the push, in a crate and in the Tauri crate (A3)' {
        Reset-Clone $c $base
        Add-Utf8 $protoLib $pedanticFn
        Save-NoVerify
        Assert-Blocked (Invoke-Push) @('cast_possible_truncation')
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'app/src-tauri/src/lib.rs') $pedanticFn
        Save-NoVerify
        Assert-Blocked (Invoke-Push) @('cast_possible_truncation')
    }
}
if (Select-Case 'T-P1.0-20') {
    Test-Case 'T-P1.0-20' 'clippy covers test code, tests/ and build.rs (C11)' {
        $seed = "    let x = std::hint::black_box(300_u32);`n    let _y = x as u8;`n"
        Reset-Clone $c $base
        Add-Utf8 $protoLib "`n#[cfg(test)]`nmod tests {`n    #[test]`n    fn truncates() {`n$($seed -replace '(?m)^    ', '        ')    }`n}`n"
        Save-NoVerify
        $r = Invoke-Push; foreach ($p in (Assert-Blocked $r @('cast_possible_truncation'))) { "(a) cfg(test): $p" }
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'crates/protocol/tests/seed.rs') "//! Seed.`n`n#[test]`nfn truncates() {`n$seed}`n"
        Save-NoVerify
        $r = Invoke-Push; foreach ($p in (Assert-Blocked $r @('cast_possible_truncation'))) { "(b) tests/: $p" }
        Reset-Clone $c $base
        $br = Join-Path $c 'app/src-tauri/build.rs'
        $t = [System.IO.File]::ReadAllText($br) -replace 'tauri_build::build\(\);', "tauri_build::build();`n$seed"
        Write-Utf8 $br $t
        Save-NoVerify
        $r = Invoke-Push; foreach ($p in (Assert-Blocked $r @('cast_possible_truncation'))) { "(c) build.rs: $p" }
    }
}
if (Select-Case 'T-P1.0-22') {
    Test-Case 'T-P1.0-22' 'TS type error in app/src blocks the push (A3, M5)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'app/src/bad-type.ts') $typeBad
        Save-NoVerify
        Assert-Blocked (Invoke-Push) @('bad-type\.ts.*error TS2322|error TS2322')
    }
}
if (Select-Case 'T-P1.0-24') {
    Test-Case 'T-P1.0-24' 'failing Vitest test blocks the push (A3)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'app/src/fail.test.ts') $vitestBad
        Save-NoVerify
        Assert-Blocked (Invoke-Push) @('fail\.test\.ts')
    }
}
if (Select-Case 'T-P1.0-70') {
    Test-Case 'T-P1.0-70' 'pre-push checks the working tree, not only the pushed commits (C2; a clippy warning since C24.13)' {
        Reset-Clone $c $base
        Add-Utf8 $protoLib $pedanticFn
        Assert-Blocked (Invoke-Push) @('cast_possible_truncation')
    }
}

# --- comment-only pushes (C24.3a) -------------------------------------------
if (Select-Case 'T-P1.0-183') {
    Test-Case 'T-P1.0-183' 'a comment-only push runs no clippy and no Rust tests; a doc-comment push runs clippy for agent and its dependents and no tests (C24.3a, C24.6, C24.13)' {
        Reset-Clone $c $base
        # The hook diffs against its merge base with origin/prelive, which a clone of a branch-only checkout lacks; pin it to the base commit for this case.
        $oldPrelive = (Invoke-Git $c @('rev-parse', '--verify', '-q', 'refs/remotes/origin/prelive')).Text.Trim()
        $set = Invoke-Git $c @('update-ref', 'refs/remotes/origin/prelive', $base)
        if ($set.Code -ne 0) { "could not set origin/prelive: $($set.Text)"; return }
        try {
            # C24.18: svapna-policy's a1 scans every .rs file under crates/, comments included, so the comment-only seed lives in the app crate.
            $appRs = Join-Path $c 'app/src-tauri/src/lib.rs'
            $t = [System.IO.File]::ReadAllText($appRs)
            $anchor = 'fn app_version() -> BuildVersion {'
            if ($t.IndexOf($anchor) -lt 0) { "anchor not found in app/src-tauri/src/lib.rs: $anchor"; return }
            Write-Utf8 $appRs $t.Replace($anchor, "// harness: a comment`n$anchor")
            Save-NoVerify 'comment only'
            $p = Join-Path $c 'crates/agent/src/lib.rs'
            $mb = (Invoke-Git $c @('merge-base', 'HEAD', 'origin/prelive')).Text.Trim()
            if ($mb -ne $base) { "the merge base with origin/prelive is '$mb', expected the base commit $base"; return }
            $r = Invoke-Push
            foreach ($x in (Assert-Passed $r)) { "(a) $x" }
            if ($r.Text -match '(?m)^==> cargo (clippy|test)') { "(a) the hook ran cargo clippy or cargo test: $(Get-Tail $r.Text 10)" }
            if ($r.Text -notmatch '\[Rust, comments only\]') { "(a) the hook did not classify the file as comments only: $(Get-Tail $r.Text 10)" }
            $doc = '/// A new task id: a `UUIDv7` (T1).'
            $t = [System.IO.File]::ReadAllText($p)
            Write-Utf8 $p $t.Replace($doc, $doc + "`n/// harness")
            Save-NoVerify 'doc comment'
            $r = Invoke-Push
            foreach ($x in (Assert-Passed $r)) { "(b) $x" }
            if ($r.Text -notmatch '(?m)^==> cargo clippy') { '(b) the hook did not run cargo clippy' }
            if ($r.Text -notmatch '(?m)^==> cargo clippy \(svapna-agent[,)]') { "(b) the hook did not run cargo clippy for svapna-agent and its dependents: $(Get-Tail $r.Text 10)" }
            if ($r.Text -match '(?m)^==> cargo test') { "(b) the hook ran cargo test (C24.13): $(Get-Tail $r.Text 10)" }
        }
        finally {
            if ($oldPrelive) { $null = Invoke-Git $c @('update-ref', 'refs/remotes/origin/prelive', $oldPrelive) }
            else { $null = Invoke-Git $c @('update-ref', '-d', 'refs/remotes/origin/prelive') }
        }
    }
}

# --- hook without tests through a real push (C24.13, C24.14, C24.12) -----
$agentRs = Join-Path $c 'crates/agent/src/lib.rs'
$outsideTarget = Join-Path $WorkRoot 'outside-target'
$realRsChange = "`n/// Harness: a real change.`npub const HARNESS_CHANGE: u8 = 1;`n"
$failFn = "`n#[test]`nfn harness_fails() {`n    assert_eq!(std::hint::black_box(1), 2);`n}`n"
# Pins origin/prelive to $Sha for the hook's merge base, runs $Body, and puts origin/prelive back.
function Use-OriginPrelive([string]$Sha, [scriptblock]$Body) {
    $old = (Invoke-Git $c @('rev-parse', '--verify', '-q', 'refs/remotes/origin/prelive')).Text.Trim()
    $set = Invoke-Git $c @('update-ref', 'refs/remotes/origin/prelive', $Sha)
    if ($set.Code -ne 0) { "could not set origin/prelive: $($set.Text)"; return }
    try { & $Body }
    finally {
        if ($old) { $null = Invoke-Git $c @('update-ref', 'refs/remotes/origin/prelive', $old) }
        else { $null = Invoke-Git $c @('update-ref', '-d', 'refs/remotes/origin/prelive') }
    }
}

if (Select-Case 'T-P1.0-231') {
    Test-Case 'T-P1.0-231' 'an agent push runs no cargo test: failing doc, unit, p1_4, new-target, p2_2 and p2_8 tests block nothing, and the output names no tier (C24.13, C24.12, Q34)' {
        $seeds = @(
            @('a doc test', $false, { Add-Utf8 $agentRs ("`n/// Harness seed.`n///`n/// " + '```' + "`n/// assert_eq!(std::hint::black_box(1), 2);`n/// " + '```' + "`npub const HARNESS_DOC: u8 = 1;`n") }),
            @('b unit test', $false, { Add-Utf8 $agentRs $failingTest }),
            @('c p1_4 test', $false, { Add-Utf8 (Join-Path $c 'crates/agent/tests/p1_4/main.rs') $failFn }),
            @('d new test target', $false, { Write-Utf8 (Join-Path $c 'crates/agent/tests/harness_new.rs') "//! Harness seed.`n$failFn" }),
            @('e p2_2 test on the base', $true, { Add-Utf8 (Join-Path $c 'crates/agent/tests/p2_2/main.rs') $failFn }),
            @('f p2_8 test on the base', $true, { Add-Utf8 (Join-Path $c 'crates/agent/tests/p2_8/main.rs') $failFn })
        )
        foreach ($k in $seeds) {
            Reset-Clone $c $base
            $from = $base
            if ($k[1]) { & $k[2]; Save-NoVerify "seed: $($k[0])"; $from = Get-Head $c }
            Add-Utf8 $agentRs $realRsChange
            if (-not $k[1]) { & $k[2] }
            Save-NoVerify "harness: $($k[0])"
            $r = Use-OriginPrelive $from { Invoke-Push @{ SVAPNA_TESTS_FULL = $null; CARGO_TARGET_DIR = $outsideTarget } }
            foreach ($x in (Assert-Passed $r)) { "($($k[0])) $x" }
            if ($r.Text -match '(?m)^==> cargo test') { "($($k[0])) the hook ran cargo test" }
            if ($r.Text -match '(?m)^--- skipped: cargo test \([^)]*\) \((daily|weekly) tier') { "($($k[0])) the output names a tier" }
        }
    }
}

if (Select-Case 'T-P1.0-236') {
    Test-Case 'T-P1.0-236' 'a push with p2_8 renamed to p2_9 is blocked by the static check T-P1.0-228, not by a cargo test or the tier-name check of the test step, which hook mode does not reach (C24.12, C24.13, Q34)' {
        Reset-Clone $c $base
        Add-Utf8 $agentRs $realRsChange
        $mv = Invoke-Git $c @('mv', 'crates/agent/tests/p2_8', 'crates/agent/tests/p2_9')
        if ($mv.Code -ne 0) { "git mv failed: $($mv.Text)"; return }
        Save-NoVerify 'harness: p2_8 renamed'
        $r = Use-OriginPrelive $base { Invoke-Push @{ SVAPNA_TESTS_FULL = $null; CARGO_TARGET_DIR = $outsideTarget } }
        foreach ($x in (Assert-Blocked $r @('(?m)^FAIL T-P1\.0-228 ', 'svapna-agent has no test target p2_8', 'step failed \(exit code 1\): test agent static checks'))) { $x }
        if ($r.Text -match '(?m)^==> cargo test' -or (Get-CiOwnText $r.Text) -match 'names test targets that') { 'the hook ran cargo test or the test step''s tier-name check' }
    }
}

if (Select-Case 'T-P1.0-265') {
    Test-Case 'T-P1.0-265' 'a failing Rust test or stale generated types no longer block the push; a test that does not compile still does, through clippy (C24.13, Q20; T-P1.0-21 retired)' {
        $noTests = { param($r, [string]$L) if ($r.Text -match '(?m)^==> (cargo test|scripts/gen-types\.ps1)') { "${L}: the hook ran cargo test or the types check: $(Get-Tail $r.Text 8)" } }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $failingTest
        Save-NoVerify
        $r = Use-OriginPrelive $base { Invoke-Push }
        foreach ($x in (Assert-Passed $r)) { "(a) failing test: $x" }
        & $noTests $r '(a)'
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') "`n#[cfg(test)]`nmod harness_tests {`n    #[test]`n    fn bad() {`n        let n: u8 = `"x`";`n        assert_eq!(n, 0);`n    }`n}`n"
        Save-NoVerify
        $r = Use-OriginPrelive $base { Invoke-Push }
        foreach ($x in (Assert-Blocked $r @('==> cargo clippy', 'mismatched types|E0308'))) { "(b) a test that does not compile: $x" }
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'app/src/generated/Orphan.ts') "export type Orphan = { a: string };`n"
        Save-NoVerify
        $r = Use-OriginPrelive $base { Invoke-Push }
        foreach ($x in (Assert-Passed $r)) { "(c) orphaned generated file: $x" }
        & $noTests $r '(c)'
    }
}
if (Select-Case 'T-P1.0-264') {
    Test-Case 'T-P1.0-264' 'hook clippy blocks a pedantic warning and a break in a dependent crate; an agent push lints agent and its dependents only (C24.13, Q22)' {
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/policy/src/lib.rs') $pedanticFn
        Save-NoVerify
        $r = Use-OriginPrelive $base { Invoke-Push }
        foreach ($x in (Assert-Blocked $r @('cast_possible_truncation'))) { "(a) $x" }
        Reset-Clone $c $base
        Add-Utf8 $protoLib "`n/// Harness seed.`n#[must_use]`npub fn harness_value() -> u8 {`n    1`n}`n"
        Add-Utf8 (Join-Path $c 'crates/ipc/src/lib.rs') "`n/// Harness seed.`n#[must_use]`npub fn harness_uses() -> u8 {`n    svapna_protocol::harness_value()`n}`n"
        Save-NoVerify 'seed: ipc calls a protocol fn'
        $from = Get-Head $c
        Write-Utf8 $protoLib ([System.IO.File]::ReadAllText($protoLib).Replace('pub fn harness_value() -> u8', 'pub fn harness_value_renamed() -> u8'))
        Save-NoVerify 'harness: protocol fn renamed'
        $r = Use-OriginPrelive $from { Invoke-Push }
        foreach ($x in (Assert-Blocked $r @('harness_value', 'svapna-ipc|svapna_ipc|crates[\\/]ipc'))) { "(b) $x" }
        Reset-Clone $c $base
        Add-Utf8 $agentRs $realRsChange
        Save-NoVerify
        $r = Use-OriginPrelive $base { Invoke-Push }
        foreach ($x in (Assert-Passed $r)) { "(c) $x" }
        $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
        $ws = @($meta.packages | ForEach-Object { $_.name })
        $set = New-Object System.Collections.Generic.HashSet[string]
        [void]$set.Add('svapna-agent')
        do {
            $grew = $false
            foreach ($q in $meta.packages) { if (-not $set.Contains($q.name) -and @($q.dependencies | Where-Object { $ws -contains $_.name -and $set.Contains($_.name) }).Count) { [void]$set.Add($q.name); $grew = $true } }
        } while ($grew)
        # Q46: hook clippy also covers the a1 scanner's crate, svapna-policy (C24.18: a1 reads every .rs file under crates/).
        [void]$set.Add('svapna-policy')
        $m = [regex]::Match($r.Text, '(?m)^==> cargo clippy \(([^)]*)\)')
        $got = if ($m.Success) { (@($m.Groups[1].Value -split ',\s*' | Sort-Object) -join ',') } else { '' }
        if ($got -cne (@($set | Sort-Object) -join ',')) { "(c) the hook clippy named '$got', expected agent and its dependents '$(@($set | Sort-Object) -join ',')'" }
        if ($r.Text -match '(?m)^==> cargo test') { '(c) the hook ran cargo test' }
    }
}

if (Select-Case 'T-P1.0-267') {
    Test-Case 'T-P1.0-267' 'a leftover svapna-hook-passes folder in the target folder is left alone and changes nothing (C24.13, Q24)' {
        Reset-Clone $c $base
        Add-Utf8 $agentRs $realRsChange
        Save-NoVerify
        $meta = (Invoke-Cmd cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') -WorkDir $c).Text | ConvertFrom-Json
        $passes = Join-Path ([string]$meta.target_directory) 'svapna-hook-passes'
        New-Item -ItemType Directory -Force -Path $passes | Out-Null
        Write-Utf8 (Join-Path $passes 'svapna-agent.txt') "0123abcd -p2_2,p2_8`n"
        [System.IO.File]::WriteAllBytes((Join-Path $passes 'svapna-store.txt'), [byte[]](0, 255, 13, 10, 7))
        $snap = { @(Get-ChildItem -LiteralPath $passes -File | Sort-Object Name | ForEach-Object { "$($_.Name) $($_.Length) $($_.LastWriteTimeUtc.Ticks)" }) -join '|' }
        $before = & $snap
        try {
            $r = Use-OriginPrelive $base { Invoke-Push }
            foreach ($x in (Assert-Passed $r)) { $x }
            if ((Get-CiOwnText $r.Text) -match '(?i)hook-passes|pass record|passed before') { 'ci.ps1''s output mentions the record' }
            if ((& $snap) -cne $before) { "the folder changed: '$before' became '$(& $snap)'" }
        }
        finally { Remove-Item -LiteralPath $passes -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

if (Select-Case 'T-P1.0-275') {
    Test-Case 'T-P1.0-275' 'a push of a CI-only change runs no cargo and no app build (C24.14)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'scripts/harness-note.txt') "harness`n"
        Save-NoVerify 'harness: a ci file'
        $r = Use-OriginPrelive $base { Invoke-Push }
        foreach ($x in (Assert-Passed $r)) { $x }
        if ($r.Text -match '(?m)^==> (cargo |tauri build|pnpm --dir app exec tauri)') { "a cargo step or the app build ran: $(Get-Tail $r.Text 10)" }
        if ($r.Text -notmatch 'scripts/harness-note\.txt \[ci\]') { "the hook output does not list the file as class ci: $(Get-Tail $r.Text 10)" }
    }
}

# --- unsafe and lint escapes (A4, A14, A15, C1, C18) -----------------------
$policy = @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/check-lint-policy.ps1')
$unsafeFn = "`n/// Seed.`npub fn u() {`n    unsafe { core::hint::unreachable_unchecked() }`n}`n"
$crates = @{
    'protocol' = 'crates/protocol/src/lib.rs'; 'ipc' = 'crates/ipc/src/lib.rs'; 'provider' = 'crates/provider/src/lib.rs'
    'store' = 'crates/store/src/lib.rs'; 'policy' = 'crates/policy/src/lib.rs'; 'agent' = 'crates/agent/src/lib.rs'
    'daemon' = 'crates/daemon/src/main.rs'; 'app' = 'app/src-tauri/src/lib.rs'
}
if (Select-Case 'T-P1.0-25') {
    Test-Case 'T-P1.0-25' 'unsafe in any crate but winsys fails cargo build (A4)' {
        foreach ($k in $crates.Keys) {
            Reset-Clone $c $base
            Add-Utf8 (Join-Path $c $crates[$k]) $unsafeFn
            $r = Invoke-Cmd cargo @('build', '--workspace', '--locked') -WorkDir $c
            if ($r.Code -eq 0) { "${k}: cargo build passed with unsafe code" }
            elseif ($r.Text -notmatch 'unsafe.code') { "${k}: build failed but not on unsafe_code: $(Get-Tail $r.Text 8)" }
        }
    }
}
if (Select-Case 'T-P1.0-26') {
    Test-Case 'T-P1.0-26' 'unsafe in winsys compiles and passes clippy and the policy check (A4)' {
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/winsys/src/lib.rs') "`n/// Reads a byte through a raw pointer (test seed).`n#[must_use]`npub fn r(x: &u8) -> u8 {`n    // SAFETY: \`x\` is a valid reference.`n    unsafe { core::ptr::read(x) }`n}`n"
        $r = Invoke-Cmd cargo @('build', '--workspace', '--locked') -WorkDir $c
        if ($r.Code -ne 0) { "cargo build failed: $(Get-Tail $r.Text 10)" }
        $r = Invoke-Cmd cargo @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings') -WorkDir $c
        if ($r.Code -ne 0) { "clippy failed: $(Get-Tail $r.Text 10)" }
        $r = Invoke-Cmd powershell.exe $policy -WorkDir $c
        if ($r.Code -ne 0) { "lint policy failed: $(Get-Tail $r.Text 10)" }
    }
}
if (Select-Case 'T-P1.0-27') {
    Test-Case 'T-P1.0-27' 'unsafe lint escapes outside winsys fail the policy check, every form (C1, C18)' {
        $forms = @(
            @('allow outer', "`n#[allow(unsafe_code)]`npub fn u() {}`n"),
            @('expect outer + reason', "`n#[expect(unsafe_code, reason = `"x`")]`npub fn u() {}`n"),
            @('inner allow', "#![allow(unsafe_code)]`n"),
            @('inner expect', "#![expect(unsafe_code, reason = `"x`")]`n"),
            @('cfg_attr', "`n#[cfg_attr(all(), allow(unsafe_code))]`npub fn u() {}`n"),
            @('warn', "`n#[warn(unsafe_code)]`npub fn u() {}`n"),
            @('multi-line list', "`n#[allow(`n    dead_code,`n    unsafe_code`n)]`nfn u() {}`n")
        )
        foreach ($f in $forms) {
            Reset-Clone $c $base
            $p = Join-Path $c 'crates/protocol/src/lib.rs'
            if ($f[1].StartsWith('#!')) { Write-Utf8 $p ($f[1] + [System.IO.File]::ReadAllText($p)) } else { Add-Utf8 $p $f[1] }
            $r = Invoke-Cmd powershell.exe $policy -WorkDir $c
            if ($r.Code -eq 0) { "$($f[0]): policy check passed" } elseif ($r.Text -notmatch 'unsafe_code') { "$($f[0]): failed without naming unsafe_code" }
        }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/winsys/src/lib.rs') "`n#[expect(unsafe_code, reason = `"x`")]`npub fn u() {}`n"
        $r = Invoke-Cmd powershell.exe $policy -WorkDir $c
        if ($r.Code -ne 0) { "winsys expect(unsafe_code) failed the policy check: $(Get-Tail $r.Text 5)" }
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/protocol/src/lib.rs') "`n#[allow(unsafe_code)]`npub fn u() {}`n"
        Save-NoVerify
        Assert-Blocked (Invoke-Push) @('unsafe_code')
    }
}
if (Select-Case 'T-P1.0-66') {
    Test-Case 'T-P1.0-66' 'inline Rust escapes: named expect with reason only; group escapes fail (C1, A15)' {
        $clippy = @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')
        $body = "pub fn truncate() -> u8 {`n    let x = std::hint::black_box(300_u32);`n    x as u8`n}`n"
        $cases = @(
            @('allow named', "`n/// Seed.`n#[must_use]`n#[allow(clippy::cast_possible_truncation)]`n$body", 'fail', 'allow_attributes'),
            @('expect without reason', "`n/// Seed.`n#[must_use]`n#[expect(clippy::cast_possible_truncation)]`n$body", 'fail', 'allow_attributes_without_reason'),
            @('expect with reason', "`n/// Seed.`n#[must_use]`n#[expect(clippy::cast_possible_truncation, reason = `"seed`")]`n$body", 'pass', ''),
            @('unfulfilled expect', "`n/// Seed.`n#[must_use]`n#[expect(clippy::cast_possible_truncation, reason = `"seed`")]`npub fn nothing() -> u8 {`n    1`n}`n", 'fail', 'unfulfilled_lint_expectations')
        )
        foreach ($k in $cases) {
            Reset-Clone $c $base
            Add-Utf8 $protoLib $k[1]
            $r = Invoke-Cmd cargo $clippy -WorkDir $c
            if ($k[2] -eq 'pass' -and $r.Code -ne 0) { "$($k[0]): clippy failed: $(Get-Tail $r.Text 8)" }
            if ($k[2] -eq 'fail') {
                if ($r.Code -eq 0) { "$($k[0]): clippy passed" } elseif ($r.Text -notmatch $k[3]) { "$($k[0]): failed without $($k[3]): $(Get-Tail $r.Text 8)" }
            }
        }
        $groups = @(
            @('inner expect pedantic', "#![expect(clippy::pedantic, reason = `"x`")]`n", $true),
            @('outer expect pedantic', "`n#[expect(clippy::pedantic, reason = `"x`")]`npub fn g() {}`n", $false),
            @('inner allow clippy::all', "#![allow(clippy::all, reason = `"x`")]`n", $true),
            @('expect warnings', "`n#[expect(warnings, reason = `"x`")]`npub fn g() {}`n", $false)
        )
        foreach ($g in $groups) {
            Reset-Clone $c $base
            if ($g[2]) { Write-Utf8 $protoLib ($g[1] + [System.IO.File]::ReadAllText($protoLib)) } else { Add-Utf8 $protoLib $g[1] }
            $r = Invoke-Cmd powershell.exe $policy -WorkDir $c
            if ($r.Code -eq 0) { "$($g[0]): policy check passed" }
        }
        Reset-Clone $c $base
        Write-Utf8 $protoLib ("#![expect(clippy::pedantic, reason = `"x`")]`n" + [System.IO.File]::ReadAllText($protoLib))
        Save-NoVerify
        Assert-Blocked (Invoke-Push) @('clippy::pedantic')
    }
}
if (Select-Case 'T-P1.0-72') {
    Test-Case 'T-P1.0-72' 'lint-config check: manifests, root tables and cargo config (M2, A14)' {
        $store = Join-Path $c 'crates/store/Cargo.toml'
        $seeds = @(
            @('(a) drop [lints] workspace = true', { Write-Utf8 $store ([System.IO.File]::ReadAllText($store) -replace '(?ms)^\[lints\]\s*\r?\nworkspace = true\s*', '') }),
            @('(b) own [lints.clippy]', { Add-Utf8 $store "`n[lints.clippy]`npedantic = `"allow`"`n" }),
            @('(b2) [lints] with an extra key', { Add-Utf8 $store "rust = { unsafe_code = `"allow`" }`n" }),
            @('(c) .cargo/config.toml -A warnings', { Write-Utf8 (Join-Path $c '.cargo/config.toml') "[build]`nrustflags = [`"-A`", `"warnings`"]`n" }),
            @('(d) --cap-lints=warn', { Write-Utf8 (Join-Path $c '.cargo/config.toml') "[build]`nrustflags = [`"--cap-lints=warn`"]`n" }),
            @('(d2) -W clippy::pedantic', { Write-Utf8 (Join-Path $c '.cargo/config.toml') "[target.x86_64-pc-windows-msvc]`nrustflags = [`"-W`", `"clippy::pedantic`"]`n" }),
            @('(e) crate-level .cargo/config.toml', { Write-Utf8 (Join-Path $c 'crates/store/.cargo/config.toml') "[build]`nrustflags = [`"-Awarnings`"]`n" }),
            @('(f) root table lowers pedantic (double quotes)', { $p = Join-Path $c 'Cargo.toml'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p) -replace 'pedantic = \{ level = "deny"', 'pedantic = { level = "allow"') }),
            @('(g) root table lowers pedantic (single quotes)', { $p = Join-Path $c 'Cargo.toml'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p) -replace 'pedantic = \{ level = "deny"', "pedantic = { level = 'allow'") }),
            @('(h) root table drops pedantic', { $p = Join-Path $c 'Cargo.toml'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p) -replace '(?m)^pedantic = .*\r?\n', '') }),
            @('(i) root unsafe_code = "allow"', { $p = Join-Path $c 'Cargo.toml'; Write-Utf8 $p ([System.IO.File]::ReadAllText($p) -replace 'unsafe_code = "deny"', 'unsafe_code = "allow"') })
        )
        foreach ($s in $seeds) {
            Reset-Clone $c $base
            & $s[1]
            $r = Invoke-Cmd powershell.exe $policy -WorkDir $c
            if ($r.Code -eq 0) { "$($s[0]): lint policy check passed" }
        }
        Reset-Clone $c $base
        $r = Invoke-Cmd powershell.exe $policy -WorkDir $c
        if ($r.Code -ne 0) { "clean tree fails the policy check: $(Get-Tail $r.Text 5)" }
        Reset-Clone $c $base
        Add-Utf8 $store "`n[lints.clippy]`npedantic = `"allow`"`n"
        Save-NoVerify
        Assert-Blocked (Invoke-Push) @('lints')
    }
}

# --- N2: environment variables do not skip anything -------------------------
if (Select-Case 'T-P1.0-63') {
    Test-Case 'T-P1.0-63' 'common skip variables do not skip the hooks (N2)' {
        $envs = @{ SKIP = '1'; HUSKY = '0'; CI = 'true'; NO_VERIFY = '1'; SVAPNA_SKIP_HOOKS = '1'; GIT_HOOKS_SKIP = '1'; SKIP_HOOKS = '1' }
        Reset-Clone $c $base
        Add-Utf8 $protoLib "`nfn   x( ){}`n"
        $r = Invoke-Commit @('crates/protocol/src/lib.rs') -Env $envs
        if ($r.Committed) { 'pre-commit was skipped' }
        Reset-Clone $c $base
        Add-Utf8 $protoLib $pedanticFn
        Save-NoVerify
        $r = Invoke-Push -Env $envs
        if ($r.Pushed) { 'pre-push was skipped' }
    }
}

# --- A12: LF checkout with core.autocrlf=true -------------------------------
if (Select-Case 'T-P1.0-06') {
    Test-Case 'T-P1.0-06' 'clone with core.autocrlf=true: LF working tree, hooks run (S9, A12)' {
        $a = New-ScratchClone $WorkRoot 'hooks-crlf' -AutoCrlf
        $eol = Invoke-Git $a @('ls-files', '--eol')
        foreach ($line in ($eol.Text -split "`n")) {
            if ($line -match '^i/\S+\s+w/(crlf|mixed)\s+attr/.*?\t(.+)$') { "CRLF in the working tree: $($Matches[2])" }
        }
        $hook = [System.IO.File]::ReadAllBytes((Join-Path $a '.githooks/pre-commit'))
        if ($hook -contains 13) { '.githooks/pre-commit has CR bytes' }
        $p = Join-Path $a 'crates/protocol/src/lib.rs'
        [System.IO.File]::AppendAllText($p, "`nfn   x( ){}`n")
        $null = Invoke-Git $a @('add', 'crates/protocol/src/lib.rs')
        $before = Get-Head $a
        $r = Invoke-Git $a @('commit', '-m', 'bad')
        if ((Get-Head $a) -ne $before) { 'misformatted Rust was committed' }
        if ($r.Text -match 'command not found|\$''\\r''') { "hook output shows CR problems: $(Get-Tail $r.Text 5)" }
        if ($r.Text -notmatch 'Diff in') { "no rustfmt diff in output: $(Get-Tail $r.Text 8)" }
        $null = Invoke-Git $a @('reset', '--quiet', '--hard', $before)
        [System.IO.File]::AppendAllText((Join-Path $a 'app/src/main.tsx'), "`n// harness: a harmless comment`n")
        $null = Invoke-Git $a @('add', 'app/src/main.tsx')
        $r = Invoke-Git $a @('commit', '-m', 'ok')
        if ((Get-Head $a) -eq $before) { "clean commit was blocked under autocrlf=true: $(Get-Tail $r.Text 10)" }
    }
}

# --- which base the hook picks (C24.31): the real pre-push in a tiny repo whose ci.ps1 only prints its arguments, so no check runs -----
if (Select-Case 'T-P1.0-441') {
    Test-Case 'T-P1.0-441' 'a push takes its base from origin/prelive; a push from or to main or prelive, or with no origin/prelive, runs every check; main-x, prelive-x and x/main do not (C24.31, C24.6)' {
        $o = Join-Path $WorkRoot 'hook-base-origin.git'
        $h = Join-Path $WorkRoot 'hook-base'
        foreach ($d in @($o, $h)) { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force } }
        $git = { param([string]$Dir, [string[]]$A) $x = Invoke-Git $Dir $A; if ($x.Code -ne 0) { throw "git $($A -join ' ') failed: $($x.Text)" }; $x.Text.Trim() }
        $null = & $git $WorkRoot @('init', '-q', '--bare', $o)
        $null = & $git $WorkRoot @('init', '-q', '-b', 'main', $h)
        foreach ($p in @(@('user.name', 'harness'), @('user.email', 'harness@example.invalid'), @('core.autocrlf', 'false'))) { $null = & $git $h @('config', $p[0], $p[1]) }
        foreach ($f in @('pre-push', 'lib.sh')) { Write-Utf8 (Join-Path $h ".githooks/$f") ([System.IO.File]::ReadAllText((Join-Path $repoRoot ".githooks/$f"))) }
        Write-Utf8 (Join-Path $h 'scripts/ci.ps1') "Write-Host `"stub ci.ps1 `$(`$args -join ' ')`"`nexit 0`n"
        Write-Utf8 (Join-Path $h 'app/package.json') "{}`n"
        Write-Utf8 (Join-Path $h '.gitignore') "app/node_modules/`n"
        [void](New-Item -ItemType Directory -Force -Path (Join-Path $h 'app/node_modules'))
        $commit = { param([string]$M) Add-Utf8 (Join-Path $h 'log.txt') "$M`n"; $null = & $git $h @('add', '-A'); $null = & $git $h @('commit', '-q', '-m', $M); & $git $h @('rev-parse', 'HEAD') }
        $old = & $commit 'on main'
        $null = & $git $h @('switch', '-q', '-c', 'prelive')
        $tip = & $commit 'only on prelive'
        $null = & $git $h @('remote', 'add', 'origin', $o)
        $null = & $git $h @('push', '-q', 'origin', 'main', 'prelive')
        $null = & $git $h @('switch', '-q', '-c', 'work')
        $null = & $commit 'the change'
        foreach ($b in @('main-x', 'prelive-x', 'x/main')) { $null = & $git $h @('branch', $b) }
        $null = & $git $h @('config', 'core.hooksPath', '.githooks')
        $push = { param([string]$Spec) (Invoke-Git $h @('push', '--dry-run', 'origin', $Spec)).Text }
        $based = "(?m)^stub ci\.ps1 -Mode hook -Base $tip\s*$"
        $all = '(?m)^stub ci\.ps1 -Mode hook\s*$'
        foreach ($s in @('work', 'main-x', 'prelive-x', 'x/main')) {
            $x = & $push $s
            if ($x -notmatch $based) { "a push of $s does not take the merge base with origin/prelive $tip (main is at $old): $(Get-Tail $x 6)" }
        }
        foreach ($s in @('prelive:prelive-copy', 'work:prelive', 'main:main-copy', 'work:main')) {
            $x = & $push $s
            if ($x -notmatch $all) { "a push of $s does not run every check: $(Get-Tail $x 6)" }
        }
        $null = & $git $o @('update-ref', '-d', 'refs/heads/prelive')
        $null = & $git $h @('update-ref', '-d', 'refs/remotes/origin/prelive')
        $x = & $push 'work'
        if ($x -notmatch $all) { "a push with no origin/prelive does not run every check: $(Get-Tail $x 6)" }
        Remove-Item -LiteralPath $o, $h -Recurse -Force
    }
}

# --- a push from a linked worktree (docs/specs/i142-small-repairs.md SR1) ---
if (@(@('T-SR-01', 'T-SR-02', 'T-SR-03', 'T-SR-04') | Where-Object { Select-Case $_ }).Count) {
    $savedPath = $env:PATH
    Install-BuildShims $WorkRoot
    $linked = Join-Path $WorkRoot 'hooks-linked'
    $changeFile = Join-Path $c 'scripts/harness-note.txt'

    # Pushes HEAD from $Dir; $GitArgs go before the word push.
    function Push-From([string]$Dir, [string[]]$GitArgs = @(), [hashtable]$Env = @{}) {
        $script:pushCount++
        $ref = "refs/heads/sr$($script:pushCount)-$([guid]::NewGuid().ToString('N').Substring(0,6))"
        $r = Invoke-Git $Dir ($GitArgs + @('push', 'testremote', "HEAD:$ref")) $Env
        $sha = ((Invoke-Git $c @('ls-remote', 'testremote', $ref)).Text.Trim() -split '\s+')[0]
        [pscustomobject]@{ Code = $r.Code; Text = $r.Text; Pushed = ($sha -ne ''); Sha = $sha }
    }
    # The config, refs, HEAD and index of the repository a folder belongs to; remote refs move with every fetch and push.
    function Get-RepoState([string]$Dir) {
        $common = (Invoke-Git $Dir @('rev-parse', '--path-format=absolute', '--git-common-dir')).Text.Trim()
        $refs = (Invoke-Git $Dir @('for-each-ref', '--format=%(objectname) %(refname)')).Text -split "`n"
        [ordered]@{
            config = [System.IO.File]::ReadAllText((Join-Path $common 'config'))
            refs   = @($refs | Where-Object { $_ -notmatch ' refs/remotes/' }) -join "`n"
            HEAD   = (Invoke-Git $Dir @('rev-parse', 'HEAD', '--abbrev-ref', 'HEAD')).Text
            index  = (Invoke-Git $Dir @('ls-files', '--stage')).Text
        }
    }
    function Compare-RepoState($Before, $After) {
        foreach ($k in $Before.Keys) { if ($Before[$k] -cne $After[$k]) { "the real repository's $k changed" } }
    }
    # The clone and the linked worktree on one new commit: $Seed changes files in the clone.
    function Set-BothOn([scriptblock]$Seed) {
        Reset-Clone $c $base
        & $Seed
        Save-NoVerify 'harness: linked worktree'
        Reset-Clone $linked (Get-Head $c)
    }

    try {
        if (Test-Path -LiteralPath $linked) { Remove-Item -LiteralPath $linked -Recurse -Force }
        Reset-Clone $c $base
        $r = Invoke-Git $c @('worktree', 'add', '--quiet', '--detach', $linked, $base)
        if ($r.Code -ne 0) { throw "git worktree add failed: $($r.Text)" }
        $r = Invoke-Cmd pnpm @('--dir', 'app', 'install', '--frozen-lockfile') -WorkDir $linked
        if ($r.Code -ne 0) { throw "pnpm install failed in the linked worktree: $(Get-Tail $r.Text)" }

        if (Select-Case 'T-SR-01') {
            Test-Case 'T-SR-01' 'the same commit passes from a normal clone and from a linked worktree (SR1)' -NoShimNeeded {
                Set-BothOn { Write-Utf8 $changeFile "harness`n" }
                $sha = Get-Head $c
                foreach ($k in @(@('clone', $c), @('linked worktree', $linked))) {
                    $r = Use-OriginPrelive $base { Push-From $k[1] }
                    foreach ($x in (Assert-Passed $r)) { "($($k[0])) $x" }
                    if ($r.Sha -cne $sha) { "($($k[0])) the remote has '$($r.Sha)', expected $sha" }
                    if ($r.Text -notmatch '(?m)^==> test agent static checks' -or $r.Text -notmatch '(?m)^PASS T-P1\.0-') { "($($k[0])) the static checks did not run" }
                }
            }
        }
        if (Select-Case 'T-SR-02') {
            Test-Case 'T-SR-02' 'a push with git folder and work tree given apart is refused before any check, also inside another repository (SR1)' -NoShimNeeded {
                Set-BothOn { Write-Utf8 $changeFile "harness`n" }
                foreach ($k in @('plain', 'nested')) {
                    $outer = Join-Path $WorkRoot "hooks-apart-$k"
                    if (Test-Path -LiteralPath $outer) { Remove-Item -LiteralPath $outer -Recurse -Force }
                    $tree = Join-Path $outer 'tree'
                    # An empty node_modules, so a hook that goes on reaches ci.ps1 instead of stopping at the missing folder.
                    New-Item -ItemType Directory -Force -Path (Join-Path $tree 'app/node_modules') | Out-Null
                    $r = Invoke-Git $c @('checkout-index', '--all', "--prefix=$($tree.Replace('\', '/'))/")
                    if ($r.Code -ne 0) { "($k) could not write the work tree: $($r.Text)"; continue }
                    $before = $null
                    if ($k -eq 'nested') {
                        Write-Utf8 (Join-Path $outer 'outer.txt') "outer`n"
                        foreach ($a in @(@('init', '--quiet'), @('add', 'outer.txt'), @('-c', 'user.name=outer', '-c', 'user.email=outer@invalid', '-c', 'commit.gpgsign=false', 'commit', '--quiet', '--no-verify', '-m', 'outer'))) {
                            $r = Invoke-Git $outer $a
                            if ($r.Code -ne 0) { throw "git $($a -join ' ') failed: $($r.Text)" }
                        }
                        $before = Get-RepoState $outer
                    }
                    $lines = Get-ShimLineCount
                    $r = Use-OriginPrelive $base { Push-From $tree @("--git-dir=$(Join-Path $c '.git')", "--work-tree=$tree") }
                    foreach ($x in (Assert-Blocked $r @('(?m)^svapna hook: .*\.git\b'))) { "($k) $x" }
                    if ($r.Text -match '(?m)^(==> |PASS |FAIL |ci\.ps1: )' -or (Get-ShimLineCount) -ne $lines) { "($k) a check ran: $(Get-Tail $r.Text 10)" }
                    if ($before) { foreach ($x in (Compare-RepoState $before (Get-RepoState $outer))) { "($k) outer: $x" } }
                }
            }
        }
        if (Select-Case 'T-SR-03') {
            Test-Case 'T-SR-03' 'a commit with a misformatted Rust file is refused from the clone and from the linked worktree (SR1)' -NoShimNeeded {
                Set-BothOn { Add-Utf8 $protoLib "`nfn   x( ){}`n" }
                foreach ($k in @(@('clone', $c), @('linked worktree', $linked))) {
                    $r = Use-OriginPrelive $base { Push-From $k[1] }
                    foreach ($x in (Assert-Blocked $r @('(?m)^==> cargo fmt', 'Diff in'))) { "($($k[0])) $x" }
                }
            }
        }
        if (Select-Case 'T-SR-04') {
            Test-Case 'T-SR-04' 'T-SR-04/05: git in a check''s temporary repository leaves the real one alone, and a setting given to the push arrives (SR1)' -NoShimNeeded {
                $lab = Join-Path $WorkRoot 'hooks-probe'
                if (Test-Path -LiteralPath $lab) { Remove-Item -LiteralPath $lab -Recurse -Force }
                New-Item -ItemType Directory -Force -Path $lab | Out-Null
                $probe = @'
Set-Location -LiteralPath $env:SR_PROBE_LAB
git init --quiet .
git config sr.probe written
[System.IO.File]::WriteAllText("$env:SR_PROBE_LAB\a.txt", "a`n")
git add a.txt
git -c user.name=probe -c user.email=probe@invalid -c commit.gpgsign=false commit --quiet --no-verify -m probe
[System.IO.File]::WriteAllText("$env:SR_PROBE_LAB\seen.txt", "$(git config svapna.probe)")
exit 0
'@
                Set-BothOn { Write-Utf8 (Join-Path $c 'scripts/tests/static.ps1') $probe }
                $before = Get-RepoState $linked
                $r = Use-OriginPrelive $base { Push-From $linked @('-c', 'svapna.probe=yes') @{ SR_PROBE_LAB = $lab } }
                $after = Get-RepoState $linked
                foreach ($x in (Compare-RepoState $before $after)) { $x }
                foreach ($x in (Assert-Passed $r)) { $x }
                $own = @("--git-dir=$(Join-Path $lab '.git')")
                if ((Invoke-Git $lab ($own + @('log', '--format=%s'))).Text.Trim() -cne 'probe') { 'the temporary repository does not hold exactly the probe''s commit' }
                if ((Invoke-Git $lab ($own + @('config', '--local', 'sr.probe'))).Text.Trim() -cne 'written') { 'the temporary repository does not hold the probe''s setting' }
                $seenFile = Join-Path $lab 'seen.txt'
                $seen = if (Test-Path -LiteralPath $seenFile) { [System.IO.File]::ReadAllText($seenFile) } else { '<the probe did not run>' }
                if ($seen -cne 'yes') { "05: a setting given to the push reached the check as '$seen', expected 'yes'" }
            }
        }
    }
    finally {
        $env:PATH = $savedPath
        $script:shimLog = $null
    }
}

Write-Summary 'hook-harness'
