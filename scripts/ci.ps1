<#
.SYNOPSIS
    svapna's single CI entry point (P1.0 M9, M9a, M9b, C14, C17, C24). GitHub
    Actions runs this script and nothing else; run it locally to reproduce CI.

.DESCRIPTION
    Runs under Windows PowerShell 5.1. Every native tool's exit code is
    checked, and the script stops at the first failure. In order:
       1. tool check (C12)
       2. lint policy: unsafe and group escapes, lint config (M2, C1, C18),
          and the Windows API dependency rule (P1.1 K28); then the fixture
          check: no key, project path or project number in any fixture
          (P1.3 F3)
       3. pnpm install --frozen-lockfile, then the test agent's static checks
       4. pnpm audit, failing on high and critical (C22)
       5. pnpm licenses of production dependencies against deny.toml's allow list (C22)
       6. Prettier and ESLint on all frontend files (C15)
       7. tsc --noEmit, Vitest
       8. vite build, before any cargo step (M9b)
       9. cargo fmt --check, clippy (pedantic, warnings denied, all targets),
          clippy again on svapna-provider with its devtools feature (the
          dev-only tools, P1.3 K5, F2), cargo test
      10. generated-types freshness against git (M10, C13)
      11. cargo deny, with the devtools feature on so the dev-only tools'
          dependencies are checked too (also in advisories mode)
      12. tauri build --no-bundle (C6), release or debug
      13. clean tree: git status --porcelain must be empty (M9a)

    Modes (C24):
      -Mode full (the default): every step above, cargo test on the whole
          workspace. A run with no parameters is a full run with the release
          app build, so a local run still checks everything.
      -Mode changed -Base <commit>: only the steps the files changed between
          <commit> and the working tree need (C24.2, C24.3). An unclassified
          file, or a diff that cannot be computed, runs everything (fail
          closed). The tool check, the npm dependency install, the static
          checks and the clean-tree check always run.
      -Mode advisories: only pnpm audit and cargo deny's advisory check, then
          the clean tree. The daily run uses it when its full run is skipped
          because main's HEAD already passed one, so new advisories still
          surface on an idle main.
      -AppBuild release (the default): the release app build always runs.
      -AppBuild debug: a debug app build, only when the changed files need it.

    When GITHUB_STEP_SUMMARY is set, a job summary (C24.5) lists what ran,
    what was skipped and why, and flags changes under .github/. There are no
    skip switches (N2): the parameters choose a mode, never a single check.

    Run locally with:
      powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1
      powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1 -Mode changed -Base origin/main -AppBuild debug
#>
[CmdletBinding()]
param(
    [ValidateSet('full', 'changed', 'advisories')][string]$Mode = 'full',
    [string]$Base = '',
    [ValidateSet('debug', 'release')][string]$AppBuild = 'release'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$readmeHint = 'See "Building svapna" in README.md for the setup steps.'

# Invoke-NativeUtf8 and Get-GitRecords: UTF-8 tool output and unquoted,
# NUL-separated git path lists, so non-ASCII file names arrive whole.
. (Join-Path $PSScriptRoot 'common.ps1')

# Job summary state (C24.5). Each step that ran or was skipped is logged.
$script:stepLog = New-Object System.Collections.Generic.List[object]
$script:stepWhy = ''
$script:summary = @{ Mode = $Mode; Base = ''; FailClosed = ''; Records = @(); Result = '' }

function Add-StepLog([string]$Name, [string]$Status, $Seconds, [string]$Why) {
    $script:stepLog.Add([pscustomobject]@{ Name = $Name; Status = $Status; Seconds = $Seconds; Why = $Why })
}

function ConvertTo-MdCell([string]$Text) { $Text.Replace('|', '\|').Replace("`r", ' ').Replace("`n", ' ') }

# Writes the job summary when GITHUB_STEP_SUMMARY is set. Never stops the
# script itself: a summary that cannot be written is reported and ignored.
function Write-Summary {
    $path = $env:GITHUB_STEP_SUMMARY
    if (-not $path) { return }
    try {
        $s = $script:summary
        $md = New-Object System.Text.StringBuilder
        [void]$md.AppendLine('## svapna CI')
        [void]$md.AppendLine('')
        if ($s.Mode -eq 'changed') { [void]$md.AppendLine("- **Mode:** changed files against ``$($s.Base)``") }
        elseif ($s.Mode -eq 'advisories') { [void]$md.AppendLine('- **Mode:** advisories only (pnpm audit and the cargo-deny advisory check); every other check was skipped') }
        else { [void]$md.AppendLine('- **Mode:** full (every check)') }
        if ($s.FailClosed) { [void]$md.AppendLine("- **Fail closed:** $(ConvertTo-MdCell $s.FailClosed), so every check runs") }
        [void]$md.AppendLine("- **App build:** $AppBuild")
        [void]$md.AppendLine("- **Result:** $(ConvertTo-MdCell $s.Result)")
        $records = @($s.Records)
        $github = @($records | Where-Object { $_.Path -cmatch '^\.github/' })
        if ($github.Count -gt 0) {
            [void]$md.AppendLine('')
            [void]$md.AppendLine('> [!WARNING]')
            [void]$md.AppendLine('> This change touches `.github/`, which controls how CI itself runs. Review these files by hand:')
            foreach ($r in $github) { [void]$md.AppendLine("> - ``$($r.Path)`` ($($r.Status))") }
        }
        [void]$md.AppendLine('')
        [void]$md.AppendLine('### Steps')
        [void]$md.AppendLine('')
        [void]$md.AppendLine('| Step | Result | Time | Why |')
        [void]$md.AppendLine('| --- | --- | --- | --- |')
        foreach ($e in $script:stepLog) {
            $t = if ($null -ne $e.Seconds) { '{0:N0} s' -f $e.Seconds } else { '' }
            [void]$md.AppendLine("| $(ConvertTo-MdCell $e.Name) | $($e.Status) | $t | $(ConvertTo-MdCell $e.Why) |")
        }
        if ($s.Result -notmatch '^passed') {
            [void]$md.AppendLine('')
            [void]$md.AppendLine('The script stops at the first failure, so the steps after it did not run.')
        }
        if ($records.Count -gt 0) {
            [void]$md.AppendLine('')
            [void]$md.AppendLine("<details><summary>Changed files ($($records.Count))</summary>")
            [void]$md.AppendLine('')
            [void]$md.AppendLine('| File | Change | Class |')
            [void]$md.AppendLine('| --- | --- | --- |')
            foreach ($r in $records) {
                $class = $r.Class
                if ($r.FormatOnly) { $class = "$class, formatting only" }
                [void]$md.AppendLine("| ``$(ConvertTo-MdCell $r.Path)`` | $($r.Status) | $class |")
            }
            [void]$md.AppendLine('')
            [void]$md.AppendLine('</details>')
        }
        [System.IO.File]::AppendAllText($path, $md.ToString(), (New-Object System.Text.UTF8Encoding($false)))
    }
    catch { Write-Host "ci.ps1: could not write the job summary: $($_.Exception.Message)" }
}

function Stop-Ci([string]$Message) {
    Write-Host ''
    Write-Host "ci.ps1: $Message"
    Write-Host $readmeHint
    $script:summary.Result = "failed: $Message"
    Write-Summary
    exit 1
}

# Windows PowerShell 5.1 drops a bare -- before it reaches a native tool, so
# the steps below pass it quoted as '--'.

# Runs one step. Native tools report failure through $LASTEXITCODE, which is
# checked after the step; their stderr is never treated as a failure itself.
function Invoke-Step([string]$Name, [scriptblock]$Command) {
    Write-Host ''
    Write-Host "==> $Name"
    $why = $script:stepWhy
    $script:stepWhy = ''
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $global:LASTEXITCODE = 0
    $ErrorActionPreference = 'Continue'
    & $Command
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    $seconds = $clock.Elapsed.TotalSeconds
    if ($code -ne 0) {
        Add-StepLog $Name 'failed' $seconds $why
        Stop-Ci "step failed (exit code $code): $Name"
    }
    Add-StepLog $Name 'ran' $seconds $why
    Write-Host ('    ({0:N1} s)' -f $seconds)
}

# Runs a native tool and returns its stdout lines, stopping on failure.
function Get-NativeOutput([string]$What, [scriptblock]$Command) {
    $global:LASTEXITCODE = 0
    $ErrorActionPreference = 'Continue'
    $out = & $Command
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { Stop-Ci "$What failed (exit code $code)." }
    return $out
}

function Assert-Tool([string]$Tool, [string]$Hint) {
    if (-not (Get-Command $Tool -ErrorAction SilentlyContinue)) {
        Stop-Ci "'$Tool' was not found on PATH. $Hint"
    }
}

# Runs a native tool with $Stdin as its standard input and returns
# @{ Code; Bytes = <stdout, unchanged> }. Its stderr is read and dropped.
function Invoke-NativeBytes([string]$File, [string[]]$ArgumentList, [byte[]]$Stdin, [string]$WorkDir) {
    $exe = (Get-Command $File -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $exe
    $psi.Arguments = (@($ArgumentList) | ForEach-Object { ConvertTo-NativeArgument $_ }) -join ' '
    $psi.WorkingDirectory = $WorkDir
    $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $p = [System.Diagnostics.Process]::Start($psi)
    $out = New-Object System.IO.MemoryStream
    $copy = $p.StandardOutput.BaseStream.CopyToAsync($out)
    $err = $p.StandardError.ReadToEndAsync()
    if ($null -ne $Stdin -and $Stdin.Length -gt 0) { $p.StandardInput.BaseStream.Write($Stdin, 0, $Stdin.Length) }
    $p.StandardInput.Close()
    $copy.Wait()
    [void]$err.Result
    $p.WaitForExit()
    @{ Code = $p.ExitCode; Bytes = $out.ToArray() }
}

# C15: is $Path (relative to the repo root) a frontend file Prettier checks?
# Keep this filter in step with is_frontend_file in .githooks/lib.sh.
function Test-PrettierPath([string]$Path) {
    ($Path -match '^app/.+\.(ts|tsx|js|css|json|html)$') -and
    ($Path -notmatch '(^|/)node_modules/|^app/dist/|^app/src/generated/|^app/src-tauri/gen/|^app/src-tauri/target/')
}

# C15: the frontend files Prettier checks, relative to app/.
function Get-FrontendFiles {
    try { $all = Get-GitRecords @('ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', 'app') }
    catch { Stop-Ci $_.Exception.Message }
    @($all |
        Where-Object { Test-PrettierPath $_ } |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
        ForEach-Object { $_.Substring(4) })
}

# ------------------------------------------------------- change selection (C24)

# C24.2: the class of one changed path. Directory names match exactly
# (case-sensitive), so anything unexpected is unclassified and fails closed.
function Get-PathClass([string]$Path) {
    if ($Path -cmatch '^docs/' -or $Path -cmatch '^[^/]+\.md$') { return 'docs' }
    if ($Path -cmatch '^(Cargo\.toml|Cargo\.lock|deny\.toml|rust-toolchain\.toml|\.?rustfmt\.toml|\.?clippy\.toml|\.gitattributes)$' -or
        $Path -cmatch '^(\.cargo|\.github|\.githooks|scripts)/') { return 'workspace-wide' }
    # C24.8: image files under app/, before the Rust rule, so an icon under
    # app/src-tauri/ never runs the Rust steps.
    if ($Path -cmatch '^app/' -and $Path -match '\.(ico|png|svg|jpg|jpeg|webp|gif)$') { return 'assets' }
    if ($Path -cmatch '^(crates|app/src-tauri)/') { return 'Rust' }
    if ($Path -cmatch '^app/') { return 'frontend' }
    return 'unclassified'
}

# C24.3 never applies to fixtures: test data whose exact bytes may matter.
function Test-FixturePath([string]$Path) {
    $Path -match '(^|/)(fixtures?|__fixtures__|testdata|test-data|snapshots?|__snapshots__)/'
}

# The workspace crates from cargo metadata: @{ Name; Dir (repo-relative,
# ending in /); Edition; Deps (names of workspace crates it depends on, in
# any dependency kind) }. Returns $null if cargo metadata fails.
function Get-WorkspaceCrates {
    $r = Invoke-NativeUtf8 'cargo' @('metadata', '--format-version', '1', '--no-deps', '--locked')
    if ($r.Code -ne 0) { return $null }
    $meta = $r.Out | ConvertFrom-Json
    $wsRoot = ([string]$meta.workspace_root).TrimEnd('\', '/')
    $names = @($meta.packages | ForEach-Object { [string]$_.name })
    $crates = @()
    foreach ($p in @($meta.packages)) {
        $dir = [System.IO.Path]::GetDirectoryName([string]$p.manifest_path)
        if (-not $dir.StartsWith($wsRoot, [System.StringComparison]::OrdinalIgnoreCase)) { return $null }
        $rel = $dir.Substring($wsRoot.Length).TrimStart('\', '/').Replace('\', '/')
        $deps = @($p.dependencies |
            Where-Object { $_.PSObject.Properties['path'] -and $_.path -and ($names -ccontains [string]$_.name) } |
            ForEach-Object { [string]$_.name } | Sort-Object -Unique)
        $crates += @{ Name = [string]$p.name; Dir = "$rel/"; Edition = [string]$p.edition; Deps = $deps }
    }
    return , $crates
}

# The crate whose folder holds $Path (the deepest one), or $null.
function Find-Crate([string]$Path, $Crates) {
    $best = $null
    foreach ($c in @($Crates)) {
        if ($c.Dir -ne '/' -and $Path.StartsWith($c.Dir, [System.StringComparison]::OrdinalIgnoreCase)) {
            if ($null -eq $best -or $c.Dir.Length -gt $best.Dir.Length) { $best = $c }
        }
    }
    return $best
}

# $Names plus every workspace crate that depends on one of them, directly or
# not (C24.2).
function Get-WithDependents([string[]]$Names, $Crates) {
    $set = New-Object System.Collections.Generic.HashSet[string]
    $queue = New-Object System.Collections.Generic.Queue[string]
    foreach ($n in $Names) { if ($set.Add($n)) { $queue.Enqueue($n) } }
    while ($queue.Count -gt 0) {
        $n = $queue.Dequeue()
        foreach ($c in @($Crates)) {
            if ($c.Deps -ccontains $n -and $set.Add($c.Name)) { $queue.Enqueue($c.Name) }
        }
    }
    @($set | Sort-Object)
}

# C24.3: is the rustfmt output of the old and new versions byte-identical?
# Any failure (old version unreadable, either version not parseable) is no.
function Test-RustFormatOnly([string]$Path, [string]$Edition, [string]$BaseSha) {
    try {
        $old = Invoke-NativeBytes 'git' @('cat-file', 'blob', "${BaseSha}:$Path") $null $root
        if ($old.Code -ne 0) { return $false }
        $full = Join-Path $root $Path
        $new = [System.IO.File]::ReadAllBytes($full)
        $dir = [System.IO.Path]::GetDirectoryName($full)
        $a = Invoke-NativeBytes 'rustfmt' @('--edition', $Edition) $old.Bytes $dir
        if ($a.Code -ne 0) { return $false }
        $b = Invoke-NativeBytes 'rustfmt' @('--edition', $Edition) $new $dir
        if ($b.Code -ne 0) { return $false }
        return ([Convert]::ToBase64String($a.Bytes) -ceq [Convert]::ToBase64String($b.Bytes))
    }
    catch { return $false }
}

# C24.3: the subset of $Paths whose Prettier output is byte-identical for the
# old and new versions. Uses app/node_modules' Prettier through its API, with
# the same config and ignore files as the CLI. Any failure is no.
$prettierCompareJs = @'
const fs = require('fs');
const path = require('path');
const { createRequire } = require('module');
const [appDir, listFile, outFile] = process.argv.slice(2);
const prettier = createRequire(path.join(appDir, 'package.json'))('prettier');
const decode = (buf) => {
  const text = buf.toString('utf8');
  return Buffer.from(text, 'utf8').equals(buf) ? text : null;
};
(async () => {
  const same = [];
  for (const item of JSON.parse(fs.readFileSync(listFile, 'utf8'))) {
    try {
      const file = path.join(appDir, item.rel);
      const info = await prettier.getFileInfo(file, { ignorePath: [path.join(appDir, '.gitignore'), path.join(appDir, '.prettierignore')] });
      if (info.ignored || !info.inferredParser) continue;
      const options = { ...((await prettier.resolveConfig(file, { editorconfig: true })) || {}), filepath: file };
      const oldText = decode(fs.readFileSync(item.old));
      const newText = decode(fs.readFileSync(file));
      if (oldText === null || newText === null) continue;
      if ((await prettier.format(oldText, options)) === (await prettier.format(newText, options))) same.push(item.rel);
    } catch (e) {
      // Not formatting-only.
    }
  }
  fs.writeFileSync(outFile, JSON.stringify(same));
})().catch((e) => { console.error(e); process.exit(1); });
'@

function Get-PrettierFormatOnly([string[]]$Paths, [string]$BaseSha) {
    $result = New-Object System.Collections.Generic.HashSet[string]
    if ($Paths.Count -eq 0) { return , $result }
    $work = Join-Path $root ('target/ci-format-' + [guid]::NewGuid().ToString('N'))
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    try {
        [void](New-Item -ItemType Directory -Force -Path $work)
        $items = @()
        $i = 0
        foreach ($p in $Paths) {
            $old = Invoke-NativeBytes 'git' @('cat-file', 'blob', "${BaseSha}:$p") $null $root
            if ($old.Code -ne 0) { continue }
            $i++
            $oldFile = Join-Path $work "$i.old"
            [System.IO.File]::WriteAllBytes($oldFile, $old.Bytes)
            $items += @{ rel = $p.Substring(4); old = $oldFile }
        }
        if ($items.Count -eq 0) { return , $result }
        $list = Join-Path $work 'list.json'
        $out = Join-Path $work 'same.json'
        $js = Join-Path $work 'compare.cjs'
        [System.IO.File]::WriteAllText($list, (ConvertTo-Json -InputObject @($items) -Compress), $utf8)
        [System.IO.File]::WriteAllText($js, $prettierCompareJs, $utf8)
        $r = Invoke-NativeUtf8 'node' @($js, (Join-Path $root 'app'), $list, $out)
        if ($r.Code -ne 0 -or -not (Test-Path -LiteralPath $out)) { return , $result }
        # Windows PowerShell 5.1's ConvertFrom-Json returns a JSON array as one
        # object, so it is read with -InputObject and wrapped, not piped.
        $same = ConvertFrom-Json -InputObject ([System.IO.File]::ReadAllText($out, $utf8))
        foreach ($rel in @($same)) {
            if ($rel -is [string] -and $rel) { [void]$result.Add("app/$rel") }
        }
    }
    catch { $result.Clear() }
    finally {
        if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
    }
    return , $result
}

# The changed files between $BaseSha and the working tree, untracked files
# included: @{ Path; Status (A, M, D, T, ...); Class; FormatOnly }.
# Throws if the diff cannot be computed.
function Get-ChangedFiles([string]$BaseSha) {
    $records = @()
    $diff = @(Get-GitRecords @('diff', '--name-status', '-z', '--no-renames', '--no-ext-diff', $BaseSha, '--'))
    if ($diff.Count % 2 -ne 0) { throw 'git diff --name-status returned an odd record count.' }
    for ($i = 0; $i -lt $diff.Count; $i += 2) {
        $records += @{ Path = $diff[$i + 1]; Status = $diff[$i]; Class = (Get-PathClass $diff[$i + 1]); FormatOnly = '' }
    }
    foreach ($p in @(Get-GitRecords @('ls-files', '-z', '--others', '--exclude-standard'))) {
        $records += @{ Path = $p; Status = 'A'; Class = (Get-PathClass $p); FormatOnly = '' }
    }
    return , $records
}

# Turns the classified files into the reasons each group of checks must run.
# A value is the first file that needs the group (for the summary), or $null.
function Get-Selection($Records, $Crates) {
    $s = @{ All = $null; Docs = $null; Rust = $null; Fmt = $null; Prettier = $null; Frontend = $null
        Types = $null; CargoDeps = $null; NpmDeps = $null; Fixtures = $null; TestAll = $null; TestCrates = @() }
    $want = { param($Key, $Why) if ($null -eq $s[$Key]) { $s[$Key] = $Why } }
    $direct = @()
    foreach ($r in @($Records)) {
        $p = $r.Path
        # P1.3 F3: the fixture check scans every file under a fixtures/ folder.
        if ($p -match '(^|/)fixtures/') { & $want 'Fixtures' "fixture change: $p" }
        if ($r.Status -cnotmatch '^[AMDT]$') { & $want 'All' "change of unexpected kind '$($r.Status)': $p"; continue }
        if ($r.FormatOnly -eq 'rustfmt') { & $want 'Fmt' "formatting-only change: $p"; continue }
        if ($r.FormatOnly -eq 'prettier') { & $want 'Prettier' "formatting-only change: $p"; continue }
        switch ($r.Class) {
            'docs' { & $want 'Docs' "docs change: $p" }
            # C24.8: the static checks only (they always run), plus the
            # frontend steps for images the frontend build bundles.
            'assets' { if ($p -cmatch '^app/(src|public)/') { & $want 'Frontend' "frontend asset change: $p" } }
            'Rust' {
                & $want 'Rust' "Rust change: $p"
                if ($p -cmatch '^crates/protocol/') { & $want 'Types' "cross-language change: $p"; & $want 'Frontend' "cross-language change: $p" }
                if ($p -cmatch '(^|/)Cargo\.toml$') { & $want 'CargoDeps' "dependency change: $p" }
                if (Test-PrettierPath $p) {
                    & $want 'Prettier' "Prettier-covered file: $p"
                    if ($p -match '\.(ts|tsx|js)$') { & $want 'Frontend' "ESLint-covered file: $p" }
                }
                if ($null -eq $Crates) { & $want 'TestAll' 'cargo metadata failed, so every crate is tested' }
                else {
                    $c = Find-Crate $p $Crates
                    if ($null -eq $c) { & $want 'TestAll' "Rust-class file outside every workspace crate: $p" }
                    else { $direct += $c.Name }
                }
            }
            'frontend' {
                & $want 'Frontend' "frontend change: $p"
                if ($p -cmatch '^app/src/generated/') { & $want 'Types' "cross-language change: $p" }
                if ($p -cmatch '^app/(package\.json|pnpm-lock\.yaml|pnpm-workspace\.yaml)$') { & $want 'NpmDeps' "dependency change: $p" }
            }
            'workspace-wide' { & $want 'All' "workspace-wide change: $p" }
            default { & $want 'All' "unclassified change: $p" }
        }
    }
    if ($direct.Count -gt 0 -and $null -eq $s.TestAll) { $s.TestCrates = @(Get-WithDependents ($direct | Sort-Object -Unique) $Crates) }
    return $s
}

# The plan: for each step key, @{ Run; Why }. $FullWhy set means every step
# runs (full mode, or changed mode failing closed).
function Get-Plan($Sel, [string]$FullWhy) {
    $plan = @{}
    $pick = {
        param($Key, $Reasons, $SkipWhy)
        $why = @($Reasons | Where-Object { $_ }) | Select-Object -First 1
        if ($FullWhy) { $plan[$Key] = @{ Run = $true; Why = $FullWhy } }
        elseif ($why) { $plan[$Key] = @{ Run = $true; Why = $why } }
        else { $plan[$Key] = @{ Run = $false; Why = $SkipWhy } }
    }
    $a = if ($Sel) { $Sel.All } else { $null }
    $g = { param($k) if ($Sel) { $Sel[$k] } else { $null } }
    & $pick 'lint' @($a, (& $g 'Rust')) 'no Rust or workspace-wide change'
    & $pick 'fixtures' @($a, (& $g 'Fixtures')) 'no fixture or fixture-check change'
    $plan['pnpm'] = @{ Run = $true; Why = 'always runs: the static checks and every frontend step need it' }
    $plan['static'] = @{ Run = $true; Why = 'always runs: the test agent''s static checks, which are also the docs check' }
    & $pick 'npm' @($a, (& $g 'NpmDeps')) 'no change to app/package.json or app/pnpm-lock.yaml'
    $plan['audit'] = $plan['npm']
    $plan['licences'] = $plan['npm']
    & $pick 'prettier' @($a, (& $g 'Frontend'), (& $g 'Prettier')) 'no frontend change'
    & $pick 'frontend' @($a, (& $g 'Frontend')) 'no frontend change (other than formatting only)'
    & $pick 'fmt' @($a, (& $g 'Rust'), (& $g 'Fmt')) 'no Rust change'
    & $pick 'rust' @($a, (& $g 'Rust')) 'no Rust change (other than formatting only)'
    & $pick 'types' @($a, (& $g 'Types')) 'no change under crates/protocol/ or app/src/generated/'
    & $pick 'deny' @($a, (& $g 'CargoDeps')) 'no change to a Cargo.toml, Cargo.lock or deny.toml'
    if ($AppBuild -eq 'release') { $plan['app'] = @{ Run = $true; Why = 'the release build always runs (-AppBuild release)' } }
    else { & $pick 'app' @($a, (& $g 'Rust')) 'no Rust change (debug build, -AppBuild debug)' }
    # cargo test: the whole workspace (an empty list), or the changed crates
    # and every workspace crate that depends on them.
    $plan['testCrates'] = @()
    $plan['testWhy'] = $plan['rust'].Why
    if ($plan['rust'].Run -and -not $FullWhy -and -not $a) {
        $testAll = & $g 'TestAll'
        if ($testAll) { $plan['testWhy'] = "$($plan['rust'].Why); whole workspace: $testAll" }
        elseif (@($Sel.TestCrates).Count -gt 0) {
            $plan['testCrates'] = @($Sel.TestCrates)
            $plan['testWhy'] = "$($plan['rust'].Why); changed crates and their dependents (cargo metadata)"
        }
    }
    # M9b: the Tauri crate needs app/dist before any cargo build.
    if ($plan['frontend'].Run) { $plan['vite'] = $plan['frontend'] }
    elseif ($plan['rust'].Run -or $plan['app'].Run) { $plan['vite'] = @{ Run = $true; Why = 'prerequisite: the Tauri crate needs app/dist before Rust compiles (M9b)' } }
    else { $plan['vite'] = @{ Run = $false; Why = 'no frontend change and nothing that compiles Rust' } }
    return $plan
}

# The plan for advisories mode: pnpm audit and cargo deny's advisory check
# only.
function Get-AdvisoriesPlan {
    $why = 'advisories mode: only the advisory checks run'
    $plan = @{}
    foreach ($k in @('lint', 'fixtures', 'pnpm', 'static', 'npm', 'licences', 'prettier', 'frontend', 'vite', 'fmt', 'rust', 'types', 'app')) {
        $plan[$k] = @{ Run = $false; Why = $why }
    }
    $plan['audit'] = @{ Run = $true; Why = 'advisories mode: new npm advisories surface without a diff' }
    $plan['deny'] = @{ Run = $true; Why = 'advisories mode: new RustSec advisories surface without a diff' }
    $plan['testCrates'] = @()
    $plan['testWhy'] = $why
    return $plan
}

# Logs a step as skipped (with its reason) and returns $false, or sets the
# reason Invoke-Step logs and returns $true.
function Select-Step($Plan, [string]$Key, [string]$Label) {
    $p = $Plan[$Key]
    if ($p.Run) { $script:stepWhy = $p.Why; return $true }
    Write-Host ''
    Write-Host "--- skipped: $Label ($($p.Why))"
    Add-StepLog $Label 'skipped' $null $p.Why
    return $false
}

# The licence allow list lives in deny.toml only; npm licences use it too.
function Get-AllowedLicenses {
    $text = [System.IO.File]::ReadAllText((Join-Path $root 'deny.toml'))
    $text = [regex]::Replace($text, '(?m)#.*$', '')
    $m = [regex]::Match($text, '(?s)\[licenses\][^\[]*?\ballow\s*=\s*\[(.*?)\]')
    if (-not $m.Success) { Stop-Ci 'could not read [licenses] allow from deny.toml.' }
    @([regex]::Matches($m.Groups[1].Value, '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
}

# Evaluates an SPDX expression (AND, OR, WITH, parentheses) against the
# allow list. Anything it cannot parse is not allowed.
function Test-SpdxAllowed([string]$Expression, [string[]]$Allowed) {
    $tokens = @([regex]::Matches($Expression, '\(|\)|[^\s()]+') | ForEach-Object { $_.Value })
    $script:spdxPos = 0
    function Read-Or {
        $v = Read-And
        while ($script:spdxPos -lt $tokens.Count -and $tokens[$script:spdxPos] -ceq 'OR') {
            $script:spdxPos++; $r = Read-And; $v = $v -or $r
        }
        $v
    }
    function Read-And {
        $v = Read-Atom
        while ($script:spdxPos -lt $tokens.Count -and $tokens[$script:spdxPos] -ceq 'AND') {
            $script:spdxPos++; $r = Read-Atom; $v = $v -and $r
        }
        $v
    }
    function Read-Atom {
        if ($script:spdxPos -ge $tokens.Count) { throw 'unexpected end' }
        $t = $tokens[$script:spdxPos]; $script:spdxPos++
        if ($t -eq '(') {
            $v = Read-Or
            if ($script:spdxPos -ge $tokens.Count -or $tokens[$script:spdxPos] -ne ')') { throw 'missing )' }
            $script:spdxPos++
            return $v
        }
        if ($t -in @(')', 'AND', 'OR', 'WITH')) { throw "unexpected $t" }
        $id = $t
        if ($script:spdxPos -lt $tokens.Count -and $tokens[$script:spdxPos] -ceq 'WITH') {
            $script:spdxPos++
            if ($script:spdxPos -ge $tokens.Count) { throw 'missing exception' }
            $id = "$t WITH $($tokens[$script:spdxPos])"; $script:spdxPos++
        }
        return ($Allowed -ccontains $id)
    }
    try {
        $ok = Read-Or
        if ($script:spdxPos -ne $tokens.Count) { return $false }
        return [bool]$ok
    }
    catch { return $false }
}

function Test-NpmLicenses {
    $allowed = Get-AllowedLicenses
    # Read as UTF-8: package descriptions may hold non-ASCII text.
    $r = Invoke-NativeUtf8 'pnpm' @('--dir', 'app', 'licenses', 'list', '--json', '--prod')
    if ($r.Code -ne 0) { Stop-Ci "pnpm licenses list --json --prod failed (exit code $($r.Code))." }
    $text = $r.Out.Trim()
    if ($text -eq '' -or $text -eq '{}') { Write-Host 'npm licences: no production dependencies.'; return }
    $byLicense = $text | ConvertFrom-Json
    $bad = @()
    $count = 0
    foreach ($prop in $byLicense.PSObject.Properties) {
        foreach ($pkg in @($prop.Value)) {
            $count++
            if (-not (Test-SpdxAllowed $prop.Name $allowed)) {
                $bad += "$($pkg.name)@$(@($pkg.versions) -join ',') : $($prop.Name)"
            }
        }
    }
    if ($bad.Count -gt 0) {
        $bad | ForEach-Object { Write-Host "  $_" }
        Stop-Ci 'production npm dependencies with a licence outside the M11 allow list (deny.toml). Raise it; never add a licence yourself.'
    }
    Write-Host "npm licences: OK ($count production packages)."
}

# M10, C13: generate into a temporary folder and compare with the committed
# app/src/generated in git (HEAD), failing on any difference, including a
# committed file that is no longer generated.
function Test-TypesFresh {
    $fresh = Join-Path $root ('target/ts-fresh-' + [guid]::NewGuid().ToString('N'))
    try {
        Invoke-Step 'scripts/gen-types.ps1 into a temporary folder' {
            & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/gen-types.ps1') -OutDir $fresh
        }
        $want = @{}
        $base = (Resolve-Path -LiteralPath $fresh).Path.TrimEnd('\')
        foreach ($f in @(Get-ChildItem -LiteralPath $base -Recurse -File -Force)) {
            $rel = $f.FullName.Substring($base.Length + 1).Replace('\', '/')
            $repoPath = "app/src/generated/$rel"
            $hash = Get-NativeOutput 'git hash-object' { & git hash-object "--path=$repoPath" -- $f.FullName }
            $want[$repoPath] = "$hash".Trim()
        }
        $have = @{}
        try { $tree = Get-GitRecords @('ls-tree', '-r', '-z', 'HEAD', '--', 'app/src/generated') }
        catch { Stop-Ci $_.Exception.Message }
        foreach ($record in $tree) {
            if ($record -match '(?s)^\d+ blob ([0-9a-f]+)\t(.+)$') { $have[$Matches[2]] = $Matches[1] }
            else { Stop-Ci "unexpected git ls-tree entry under app/src/generated: $record" }
        }
        $problems = @()
        foreach ($p in $want.Keys) {
            if (-not $have.ContainsKey($p)) { $problems += "not committed: $p" }
            elseif ($have[$p] -ne $want[$p]) { $problems += "stale: $p" }
        }
        foreach ($p in $have.Keys) {
            if (-not $want.ContainsKey($p)) { $problems += "orphaned (no longer generated): $p" }
        }
        if ($problems.Count -gt 0) {
            $problems | Sort-Object | ForEach-Object { Write-Host "  $_" }
            Stop-Ci 'generated TypeScript types differ from the committed ones. Run scripts/gen-types.ps1 and commit app/src/generated.'
        }
        Write-Host "types freshness: OK ($($want.Count) generated files match git)."
    }
    finally {
        if (Test-Path -LiteralPath $fresh) { Remove-Item -LiteralPath $fresh -Recurse -Force }
    }
}


$global:LASTEXITCODE = 0
$root = & git rev-parse --show-toplevel
if ($LASTEXITCODE -ne 0) { Stop-Ci 'not inside a git work tree.' }
$root = "$root".Trim()
Set-Location -LiteralPath $root

# C13: ordinary test runs never write ts-rs output into the tree.
$env:TS_RS_EXPORT_DIR = Join-Path $root 'target/ts-rs-scratch'

# 1. Tools (C12).
Write-Host '==> tool check'
Assert-Tool git 'Install Git for Windows.'
Assert-Tool cargo 'Install Rust with rustup; rust-toolchain.toml selects the version.'
Assert-Tool node 'Install Node.js (see app/package.json "engines").'
Assert-Tool pnpm 'Install pnpm (the version in app/package.json "packageManager").'
if (-not (Test-Path -LiteralPath 'app/package.json')) {
    Stop-Ci 'app/package.json is missing, so the frontend checks cannot run.'
}
$global:LASTEXITCODE = 0
try { & cargo deny --version *> $null } catch { $global:LASTEXITCODE = 1 }
if ($LASTEXITCODE -ne 0) {
    Stop-Ci "'cargo-deny' was not found. Install the version listed in docs/versions.md."
}
Add-StepLog 'tool check' 'ran' $null 'always runs'

# Change selection (C24.2, C24.3). $fullWhy set means every step runs.
$records = @()
$crates = $null
$baseSha = ''
$fullWhy = ''
if ($Mode -eq 'full') {
    $fullWhy = 'full mode'
    if ($Base) { Write-Host "ci.ps1: -Base $Base is ignored in full mode." }
}
elseif ($Mode -eq 'advisories') {
    if ($Base) { Write-Host "ci.ps1: -Base $Base is ignored in advisories mode." }
}
elseif (-not $Base) { $fullWhy = 'fail closed: changed mode without a -Base commit' }
else {
    $rev = Invoke-NativeUtf8 'git' @('rev-parse', '--verify', '--quiet', "$Base^{commit}")
    if ($rev.Code -ne 0) { $fullWhy = "fail closed: the base commit '$Base' is not available" }
    else {
        $baseSha = $rev.Out.Trim()
        try { $records = Get-ChangedFiles $baseSha }
        catch {
            $records = @()
            $fullWhy = "fail closed: the diff against '$Base' could not be computed ($($_.Exception.Message))"
        }
    }
}
if ($Mode -eq 'changed') {
    $script:summary.Base = if ($baseSha) { "$Base ($($baseSha.Substring(0, 12)))" } else { $Base }
    $script:summary.FailClosed = $fullWhy
}
if ($Mode -eq 'changed' -and -not $fullWhy) {
    $crates = Get-WorkspaceCrates
    if ($null -ne $crates) {
        foreach ($r in $records) {
            if ($r.Status -ceq 'M' -and $r.Class -eq 'Rust' -and $r.Path -cmatch '\.rs$' -and -not (Test-FixturePath $r.Path)) {
                $c = Find-Crate $r.Path $crates
                if ($null -ne $c -and (Test-RustFormatOnly $r.Path $c.Edition $baseSha)) { $r.FormatOnly = 'rustfmt' }
            }
        }
    }
}
$script:summary.Records = $records
$plan = if ($Mode -eq 'advisories') { Get-AdvisoriesPlan }
elseif ($fullWhy) { Get-Plan $null $fullWhy }
else { Get-Plan (Get-Selection $records $crates) '' }

Write-Host ''
if ($Mode -eq 'advisories') { Write-Host 'ci.ps1: advisories mode: pnpm audit and the cargo-deny advisory check only.' }
elseif ($fullWhy) { Write-Host "ci.ps1: running every check ($fullWhy); app build: $AppBuild." }
else {
    Write-Host "ci.ps1: changed mode against $($script:summary.Base): $($records.Count) changed files; app build: $AppBuild."
    foreach ($r in $records) {
        $note = if ($r.FormatOnly) { ', formatting only' } else { '' }
        Write-Host "    $($r.Status) $($r.Path) [$($r.Class)$note]"
    }
}

# 2. Lint policy. Selected before the Prettier formatting-only check below
# (which needs node_modules), so it counts every Prettier-covered file.
if (Select-Step $plan 'lint' 'lint policy check') {
    Invoke-Step 'lint policy check' {
        & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/check-lint-policy.ps1')
    }
}
# P1.3 F3: no key, project path or project number in any fixture.
if (Select-Step $plan 'fixtures' 'fixture check (F3)') {
    Invoke-Step 'fixture check (F3)' {
        & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/check-fixtures.ps1')
    }
}

# 3-5. npm dependencies, and the static checks (which need node_modules).
if (Select-Step $plan 'pnpm' 'pnpm install --frozen-lockfile') {
    Invoke-Step 'pnpm install --frozen-lockfile' { & pnpm --dir app install --frozen-lockfile }
}

# C24.3 for Prettier files, now that app/node_modules exists.
if ($Mode -eq 'changed' -and -not $fullWhy) {
    $candidates = @($records | Where-Object { $_.Status -ceq 'M' -and -not $_.FormatOnly -and (Test-PrettierPath $_.Path) -and -not (Test-FixturePath $_.Path) })
    if ($candidates.Count -gt 0) {
        $same = Get-PrettierFormatOnly @($candidates | ForEach-Object { $_.Path }) $baseSha
        $found = 0
        foreach ($r in $candidates) { if ($same.Contains($r.Path)) { $r.FormatOnly = 'prettier'; $found++ } }
        if ($found -gt 0) {
            Write-Host "ci.ps1: $found Prettier file(s) changed in formatting only."
            $lintPlan = $plan['lint']
            $plan = Get-Plan (Get-Selection $records $crates) ''
            $plan['lint'] = $lintPlan
        }
    }
}

if (Select-Step $plan 'static' 'test agent static checks') {
    Invoke-Step 'test agent static checks' { & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/tests/static.ps1') }
}
if (Select-Step $plan 'audit' 'pnpm audit (high and critical)') {
    Invoke-Step 'pnpm audit (high and critical)' { & pnpm --dir app audit --audit-level high }
}
if (Select-Step $plan 'licences' 'npm licences (production)') {
    Invoke-Step 'npm licences (production)' { Test-NpmLicenses }
}

# 6-8. Frontend, built before any cargo step so the Tauri crate finds dist/.
$frontend = @()
if ($plan['prettier'].Run -or $plan['frontend'].Run) { $frontend = @(Get-FrontendFiles) }
$eslintFiles = @($frontend | Where-Object { $_ -match '\.(ts|tsx|js)$' })
if ((Select-Step $plan 'prettier' 'prettier --check') -and $frontend.Count -gt 0) {
    Invoke-Step "prettier --check ($($frontend.Count) files)" {
        & pnpm --dir app exec prettier --check '--' @frontend
    }
}
if ((Select-Step $plan 'frontend' 'eslint') -and $eslintFiles.Count -gt 0) {
    Invoke-Step "eslint ($($eslintFiles.Count) files)" {
        & pnpm --dir app exec eslint --max-warnings 0 '--' @eslintFiles
    }
}
$script:stepWhy = ''
if (Select-Step $plan 'frontend' 'tsc --noEmit') { Invoke-Step 'tsc --noEmit' { & pnpm --dir app exec tsc --noEmit } }
# C19: --passWithNoTests until the first frontend test exists.
if (Select-Step $plan 'frontend' 'vitest run') { Invoke-Step 'vitest run' { & pnpm --dir app exec vitest run --passWithNoTests } }
if (Select-Step $plan 'vite' 'vite build') { Invoke-Step 'vite build' { & pnpm --dir app exec vite build } }

# 9. Rust. cargo test covers the whole workspace, or in changed mode the
# changed crates plus every workspace crate that depends on them. The
# dev-only tools are bins of svapna-provider behind its devtools feature
# (P1.3 K5, F2), so a second clippy pass lints them with every Rust change.
if (Select-Step $plan 'fmt' 'cargo fmt --check') { Invoke-Step 'cargo fmt --check' { & cargo fmt --all --check } }
if (Select-Step $plan 'rust' 'cargo clippy') { Invoke-Step 'cargo clippy' { & cargo clippy --workspace --all-targets --locked -- -D warnings } }
if (Select-Step $plan 'rust' 'cargo clippy (svapna-provider, devtools)') { Invoke-Step 'cargo clippy (svapna-provider, devtools)' { & cargo clippy -p svapna-provider --features devtools --all-targets --locked -- -D warnings } }
$runTests = Select-Step $plan 'rust' 'cargo test'
if ($runTests) {
    $script:stepWhy = $plan['testWhy']
    $testCrates = @($plan['testCrates'])
    if ($testCrates.Count -eq 0) { Invoke-Step 'cargo test' { & cargo test --workspace --locked } }
    else {
        $testArgs = @($testCrates | ForEach-Object { '-p'; $_ })
        Invoke-Step "cargo test ($($testCrates -join ', '))" { & cargo test --locked @testArgs }
    }
}

# 10. Generated types.
if (Select-Step $plan 'types' 'types freshness') {
    Test-TypesFresh
    Add-StepLog 'types freshness (compare with git)' 'ran' $null $plan['types'].Why
}

# 11. Licences and advisories, with the devtools feature on so the dev-only
# tools' dependencies are checked too. Advisories mode checks only the
# RustSec advisories.
if ($Mode -eq 'advisories') {
    if (Select-Step $plan 'deny' 'cargo deny check advisories') { Invoke-Step 'cargo deny check advisories' { & cargo deny --locked --features svapna-provider/devtools check advisories } }
}
elseif (Select-Step $plan 'deny' 'cargo deny') { Invoke-Step 'cargo deny' { & cargo deny --locked --features svapna-provider/devtools check } }

# 12. App build without an installer: release (tauri build --no-bundle) or
# debug (tauri build --debug --no-bundle).
if ($AppBuild -eq 'release') {
    if (Select-Step $plan 'app' 'tauri build --no-bundle') {
        Invoke-Step 'tauri build --no-bundle' { & pnpm --dir app exec tauri build --no-bundle '--' --locked }
    }
}
elseif (Select-Step $plan 'app' 'tauri build --debug --no-bundle') {
    Invoke-Step 'tauri build --debug --no-bundle' { & pnpm --dir app exec tauri build --debug --no-bundle '--' --locked }
}

# 13. Clean tree (M9a), last in every mode.
Write-Host ''
Write-Host '==> clean tree'
$status = @(Get-NativeOutput 'git status' { & git status --porcelain })
if ($status.Count -gt 0) {
    $status | ForEach-Object { Write-Host "  $_" }
    Add-StepLog 'clean tree' 'failed' $null 'always runs, last (M9a)'
    Stop-Ci 'the working tree is not clean after the checks (M9a). Commit or remove the changes above.'
}
Add-StepLog 'clean tree' 'ran' $null 'always runs, last (M9a)'

$script:summary.Result = 'passed'
Write-Summary
Write-Host ''
Write-Host 'ci.ps1: all checks passed.'
exit 0
