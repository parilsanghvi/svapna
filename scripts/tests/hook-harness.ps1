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
if (Select-Case 'T-P1.0-21') {
    Test-Case 'T-P1.0-21' 'failing Rust test blocks the push (A3)' {
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $failingTest
        Save-NoVerify
        Assert-Blocked (Invoke-Push) @('fails', 'test result: FAILED|FAILED')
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
    Test-Case 'T-P1.0-70' 'pre-push checks the working tree, not only the pushed commits (C2)' {
        Reset-Clone $c $base
        Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $failingTest   # uncommitted
        Assert-Blocked (Invoke-Push) @('fails')
    }
}

# --- comment-only pushes (C24.3a) -------------------------------------------
if (Select-Case 'T-P1.0-183') {
    Test-Case 'T-P1.0-183' 'a comment-only push runs no clippy and no Rust tests; a doc-comment push runs them for agent and its dependents (C24.3a, C24.6)' {
        Reset-Clone $c $base
        # The hook diffs against its merge base with origin/main, which a clone of a branch-only checkout lacks; pin it to the base commit for this case.
        $oldMain = (Invoke-Git $c @('rev-parse', '--verify', '-q', 'refs/remotes/origin/main')).Text.Trim()
        $set = Invoke-Git $c @('update-ref', 'refs/remotes/origin/main', $base)
        if ($set.Code -ne 0) { "could not set origin/main: $($set.Text)"; return }
        try {
            $p = Join-Path $c 'crates/agent/src/lib.rs'
            $t = [System.IO.File]::ReadAllText($p)
            $anchor = "pub fn new_task_id() -> String {`n    uuid"
            if ($t.IndexOf($anchor) -lt 0) { "anchor not found in crates/agent/src/lib.rs: $anchor"; return }
            Write-Utf8 $p $t.Replace($anchor, "pub fn new_task_id() -> String {`n    // harness: a comment`n    uuid")
            Save-NoVerify 'comment only'
            $mb = (Invoke-Git $c @('merge-base', 'HEAD', 'origin/main')).Text.Trim()
            if ($mb -ne $base) { "the merge base with origin/main is '$mb', expected the base commit $base"; return }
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
            if ($r.Text -notmatch '(?m)^==> cargo test \(svapna-agent\)') { "(b) the hook did not run cargo test for svapna-agent: $(Get-Tail $r.Text 10)" }
        }
        finally {
            if ($oldMain) { $null = Invoke-Git $c @('update-ref', 'refs/remotes/origin/main', $oldMain) }
            else { $null = Invoke-Git $c @('update-ref', '-d', 'refs/remotes/origin/main') }
        }
    }
}

# --- lab folders and the daily tier through a real push (C24.11, C24.12) -----
$agentRs = Join-Path $c 'crates/agent/src/lib.rs'
$outsideTarget = Join-Path $WorkRoot 'outside-target'
$realRsChange = "`n/// Harness: a real change.`npub const HARNESS_CHANGE: u8 = 1;`n"
$failFn = "`n#[test]`nfn harness_fails() {`n    assert_eq!(std::hint::black_box(1), 2);`n}`n"
# Pins origin/main to $Sha for the hook's merge base, runs $Body, and puts origin/main back.
function Use-OriginMain([string]$Sha, [scriptblock]$Body) {
    $old = (Invoke-Git $c @('rev-parse', '--verify', '-q', 'refs/remotes/origin/main')).Text.Trim()
    $set = Invoke-Git $c @('update-ref', 'refs/remotes/origin/main', $Sha)
    if ($set.Code -ne 0) { "could not set origin/main: $($set.Text)"; return }
    try { & $Body }
    finally {
        if ($old) { $null = Invoke-Git $c @('update-ref', 'refs/remotes/origin/main', $old) }
        else { $null = Invoke-Git $c @('update-ref', '-d', 'refs/remotes/origin/main') }
    }
}

if (Select-Case 'T-P1.0-223') {
    Test-Case 'T-P1.0-223' 'with an outside target, every crate''s tests pass from the pre-push hook, Git Bash''s /tmp tests in p2_3 included (C24.11)' {
        Reset-Clone $c $base
        Write-Utf8 (Join-Path $c 'scripts/harness-note.txt') "harness`n"
        Save-NoVerify 'select-all commit'
        $r = Use-OriginMain $base { Invoke-Push @{ SVAPNA_HOOK_FULL = '1'; SVAPNA_TESTS_FULL = $null; CARGO_TARGET_DIR = $outsideTarget } }
        foreach ($x in (Assert-Passed $r)) { $x }
        if ($r.Text -notmatch 'Running tests[\\/]p2_3[\\/]main\.rs') { "the p2_3 tests did not run: $(Get-Tail $r.Text 10)" }
    }
}

if (Select-Case 'T-P1.0-231') {
    Test-Case 'T-P1.0-231' 'a tiered push: failing doc, unit, p1_4 and new-target tests block it; failing p2_2 and p2_8 tests already on the base do not, and the output names the daily tier (C24.12)' {
        $seeds = @(
            @('a doc test', $false, { Add-Utf8 $agentRs "`n/// Harness seed.`n///`n/// ``````n/// assert_eq!(std::hint::black_box(1), 2);`n/// ``````npub const HARNESS_DOC: u8 = 1;`n" }),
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
            $r = Use-OriginMain $from { Invoke-Push @{ SVAPNA_HOOK_FULL = '1'; SVAPNA_TESTS_FULL = $null; CARGO_TARGET_DIR = $outsideTarget } }
            if ($k[1]) {
                foreach ($x in (Assert-Passed $r)) { "($($k[0])) $x" }
                if ($r.Text -notmatch '--- skipped: cargo test \(svapna-agent: p2_2, p2_8\) \(daily tier, C24\.12\)') { "($($k[0])) the output does not name the daily tier" }
            }
            else { foreach ($x in (Assert-Blocked $r @('cargo test \(svapna-agent'))) { "($($k[0])) $x" } }
        }
    }
}

if (Select-Case 'T-P1.0-236') {
    Test-Case 'T-P1.0-236' 'a push with p2_8 renamed to p2_9 is blocked naming svapna-agent and p2_8, before any test runs (C24.12)' {
        Reset-Clone $c $base
        Add-Utf8 $agentRs $realRsChange
        $mv = Invoke-Git $c @('mv', 'crates/agent/tests/p2_8', 'crates/agent/tests/p2_9')
        if ($mv.Code -ne 0) { "git mv failed: $($mv.Text)"; return }
        Save-NoVerify 'harness: p2_8 renamed'
        $r = Use-OriginMain $base { Invoke-Push @{ SVAPNA_HOOK_FULL = '1'; SVAPNA_TESTS_FULL = $null; CARGO_TARGET_DIR = $outsideTarget } }
        foreach ($x in (Assert-Blocked $r @('names test targets that svapna-agent does not have: p2_8'))) { $x }
        if ($r.Text -match '(?m)^==> cargo test') { 'a cargo test ran before the check' }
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
        Add-Utf8 (Join-Path $c 'crates/store/src/lib.rs') $failingTest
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

Write-Summary 'hook-harness'
