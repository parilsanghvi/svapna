# svapna's single CI entry point (P1.0 M9, M9a, M9b, C14, C17, C24); steps, modes and usage are in docs/ci.md.
[CmdletBinding()]
param(
    [ValidateSet('full', 'changed', 'advisories', 'hook')][string]$Mode = 'full',
    [string]$Base = '',
    [ValidateSet('debug', 'release')][string]$AppBuild = 'release'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$readmeHint = 'See "Building svapna" in README.md for the setup steps.'

# UTF-8 tool output and NUL-separated git path lists, so non-ASCII file names arrive whole.
. (Join-Path $PSScriptRoot 'common.ps1')

# Job summary state (C24.5). Each step that ran or was skipped is logged.
$script:stepLog = New-Object System.Collections.Generic.List[object]
$script:stepWhy = ''
$script:summary = @{ Mode = $Mode; Base = ''; FailClosed = ''; Records = @(); Result = '' }
$script:cargoTargetDir = $null

function Add-StepLog([string]$Name, [string]$Status, $Seconds, [string]$Why) {
    $script:stepLog.Add([pscustomobject]@{ Name = $Name; Status = $Status; Seconds = $Seconds; Why = $Why })
}

function ConvertTo-MdCell([string]$Text) { $Text.Replace('|', '\|').Replace("`r", ' ').Replace("`n", ' ') }

# A summary that cannot be written is reported and ignored, never stopping the script.
function Write-Summary {
    $path = $env:GITHUB_STEP_SUMMARY
    if (-not $path) { return }
    try {
        $s = $script:summary
        $md = New-Object System.Text.StringBuilder
        [void]$md.AppendLine('## svapna CI')
        [void]$md.AppendLine('')
        if ($s.Mode -eq 'changed' -or $s.Mode -eq 'hook') { [void]$md.AppendLine("- **Mode:** changed files against ``$($s.Base)``") }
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
                if ($r.FormatOnly -eq 'comments') { $class = "$class, comments only" }
                elseif ($r.FormatOnly) { $class = "$class, formatting only" }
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

# Windows PowerShell 5.1 drops a bare -- before it reaches a native tool, so the steps below pass it quoted as '--'.

# Native tools report failure through $LASTEXITCODE; their stderr is never a failure itself.
function Invoke-Step([string]$Name, [scriptblock]$Command) {
    Write-Host ''
    Write-Host "==> $Name"
    $why = $script:stepWhy
    if ($why) { Write-Host "    why: $why" }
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

# Returns @{ Code; Bytes = <stdout, unchanged> }; stderr is read and dropped.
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
    # .NET Framework writes Console.InputEncoding's BOM ahead of redirected stdin, so it is set to UTF-8 without one around the start.
    $inEnc = $null
    try { $inEnc = [Console]::InputEncoding; [Console]::InputEncoding = New-Object System.Text.UTF8Encoding($false) } catch { $inEnc = $null }
    try { $p = [System.Diagnostics.Process]::Start($psi) }
    finally { if ($null -ne $inEnc) { try { [Console]::InputEncoding = $inEnc } catch { $inEnc = $null } } }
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

# C15: keep this filter in step with is_frontend_file in .githooks/lib.sh.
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

# C24.2: directory names match case-sensitively, so anything unexpected is unclassified and fails closed.
function Get-PathClass([string]$Path) {
    if ($Path -cmatch '^docs/' -or $Path -cmatch '^[^/]+\.md$') { return 'docs' }
    if ($Path -cmatch '^(Cargo\.toml|Cargo\.lock|deny\.toml|rust-toolchain\.toml|\.?rustfmt\.toml|\.?clippy\.toml|\.gitattributes)$' -or
        $Path -cmatch '^(\.cargo|\.github|\.githooks|scripts)/') { return 'workspace-wide' }
    # C24.8: before the Rust rule, so an icon under app/src-tauri/ never runs the Rust steps.
    if ($Path -cmatch '^app/' -and $Path -match '\.(ico|png|svg|jpg|jpeg|webp|gif)$') { return 'assets' }
    if ($Path -cmatch '^(crates|app/src-tauri)/') { return 'Rust' }
    if ($Path -cmatch '^app/') { return 'frontend' }
    return 'unclassified'
}

# C24.3 never applies to fixtures: test data whose exact bytes may matter.
function Test-FixturePath([string]$Path) {
    $Path -match '(^|/)(fixtures?|__fixtures__|testdata|test-data|snapshots?|__snapshots__)/'
}

# @{ Name; Dir; Edition; Deps; NormalDeps } per workspace crate, or $null if cargo metadata fails.
function Get-WorkspaceCrates {
    $r = Invoke-NativeUtf8 'cargo' @('metadata', '--format-version', '1', '--no-deps', '--locked')
    if ($r.Code -ne 0) { return $null }
    $meta = $r.Out | ConvertFrom-Json
    $script:cargoTargetDir = [string]$meta.target_directory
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
        # C24.2a: normal and build dependencies, never dev-dependencies.
        $normal = @($p.dependencies |
            Where-Object { $_.PSObject.Properties['path'] -and $_.path -and ($names -ccontains [string]$_.name) -and [string]$_.kind -cne 'dev' } |
            ForEach-Object { [string]$_.name } | Sort-Object -Unique)
        $targets = @()
        foreach ($t in @($p.targets)) {
            $kinds = @($t.kind | ForEach-Object { [string]$_ })
            $targets += @{ Name = [string]$t.name; Kinds = $kinds; Doctest = [bool]$t.doctest }
        }
        $crates += @{ Name = [string]$p.name; Dir = "$rel/"; Edition = [string]$p.edition; Deps = $deps; NormalDeps = $normal; Targets = $targets }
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

# C24.2: $Names plus every workspace crate that depends on one of them, directly or not, over the $Edges dependency lists.
function Get-WithDependents([string[]]$Names, $Crates, [string]$Edges = 'Deps') {
    $set = New-Object System.Collections.Generic.HashSet[string]
    $queue = New-Object System.Collections.Generic.Queue[string]
    foreach ($n in $Names) { if ($set.Add($n)) { $queue.Enqueue($n) } }
    while ($queue.Count -gt 0) {
        $n = $queue.Dequeue()
        foreach ($c in @($Crates)) {
            if ($c[$Edges] -ccontains $n -and $set.Add($c.Name)) { $queue.Enqueue($c.Name) }
        }
    }
    @($set | Sort-Object)
}

# C24.3: any failure (old version unreadable, either version not parseable) is no.
# C24.3a: plain // and /* */ comments become a space; anything that could be a doc comment stays; null when in doubt.
$rustCommentsCs = @'
using System;
using System.Text;
public static class SvapnaRustComments {
    static bool Ident(char c) { return char.IsLetterOrDigit(c) || c == '_'; }
    static int LineStart(string t, int i) {
        int ls = i;
        while (ls > 0 && (t[ls - 1] == ' ' || t[ls - 1] == '\t')) ls--;
        return ls == 0 || t[ls - 1] == '\n' || t[ls - 1] == '\r' ? ls : -1;
    }
    static int SkipLineBreak(string t, int k) {
        if (k < t.Length && t[k] == '\r') k++;
        if (k < t.Length && t[k] == '\n') k++;
        return k;
    }
    public static string Strip(string t) {
        var sb = new StringBuilder(t.Length);
        int n = t.Length, i = 0;
        while (i < n) {
            char c = t[i];
            char d = i + 1 < n ? t[i + 1] : '\0';
            char e = i + 2 < n ? t[i + 2] : '\0';
            if (c == '/' && d == '/') {
                int end = i;
                while (end < n && t[end] != '\n' && t[end] != '\r') end++;
                if (e == '/' || e == '!') { sb.Append(t, i, end - i); i = end; continue; }
                int ls = LineStart(t, i);
                if (ls >= 0) { sb.Length -= i - ls; i = SkipLineBreak(t, end); continue; }
                sb.Append(' ');
                i = end;
                continue;
            }
            if (c == '/' && d == '*') {
                int depth = 1, j = i + 2;
                while (j < n && depth > 0) {
                    if (t[j] == '/' && j + 1 < n && t[j + 1] == '*') { depth++; j += 2; }
                    else if (t[j] == '*' && j + 1 < n && t[j + 1] == '/') { depth--; j += 2; }
                    else j++;
                }
                if (depth != 0) return null;
                if (e == '*' || e == '!') { sb.Append(t, i, j - i); i = j; continue; }
                int bs = LineStart(t, i), r = j;
                while (r < n && (t[r] == ' ' || t[r] == '\t')) r++;
                if (bs >= 0 && (r >= n || t[r] == '\n' || t[r] == '\r')) { sb.Length -= i - bs; i = SkipLineBreak(t, r); continue; }
                sb.Append(' ');
                i = j;
                continue;
            }
            if (c == '"') {
                int j = i + 1;
                while (j < n && t[j] != '"') j += t[j] == '\\' ? 2 : 1;
                if (j >= n) return null;
                sb.Append(t, i, j + 1 - i);
                i = j + 1;
                continue;
            }
            if (c == 'r' && (i == 0 || !Ident(t[i - 1]) || ((t[i - 1] == 'b' || t[i - 1] == 'c') && (i == 1 || !Ident(t[i - 2]))))) {
                int j = i + 1, h = 0;
                while (j < n && t[j] == '#') { h++; j++; }
                if (j < n && t[j] == '"') {
                    string close = "\"" + new string('#', h);
                    int k = t.IndexOf(close, j + 1, StringComparison.Ordinal);
                    if (k < 0) return null;
                    sb.Append(t, i, k + close.Length - i);
                    i = k + close.Length;
                    continue;
                }
            }
            if (c == '\'') {
                if (d == '\\') {
                    int k = i + 3 < n ? t.IndexOf('\'', i + 3) : -1;
                    if (k < 0 || k - i > 12) return null;
                    sb.Append(t, i, k + 1 - i);
                    i = k + 1;
                    continue;
                }
                if (d != '\'' && d != '\0' && e == '\'') { sb.Append(t, i, 3); i += 3; continue; }
                if (char.IsHighSurrogate(d) && i + 3 < n && t[i + 3] == '\'') { sb.Append(t, i, 4); i += 4; continue; }
            }
            sb.Append(c);
            i++;
        }
        return sb.ToString();
    }
}
'@

# $null when the bytes are not UTF-8 or stripping is in doubt.
function Remove-RustComments([byte[]]$Bytes) {
    if (-not ('SvapnaRustComments' -as [type])) { Add-Type -TypeDefinition $rustCommentsCs -Language CSharp }
    $text = (New-Object System.Text.UTF8Encoding($false, $true)).GetString($Bytes)
    $stripped = [SvapnaRustComments]::Strip($text)
    if ($null -eq $stripped) { return $null }
    return , ([System.Text.Encoding]::UTF8.GetBytes($stripped))
}

function Test-RustFormatOnly([string]$Path, [string]$Edition, [string]$BaseSha, [switch]$StripComments) {
    try {
        $old = Invoke-NativeBytes 'git' @('cat-file', 'blob', "${BaseSha}:$Path") $null $root
        if ($old.Code -ne 0) { return $false }
        $full = Join-Path $root $Path
        $new = [System.IO.File]::ReadAllBytes($full)
        $dir = [System.IO.Path]::GetDirectoryName($full)
        $oldBytes = $old.Bytes
        if ($StripComments) {
            $oldBytes = Remove-RustComments $old.Bytes
            $new = Remove-RustComments $new
            if ($null -eq $oldBytes -or $null -eq $new) { return $false }
        }
        $a = Invoke-NativeBytes 'rustfmt' @('--edition', $Edition) $oldBytes $dir
        if ($a.Code -ne 0) { return $false }
        $b = Invoke-NativeBytes 'rustfmt' @('--edition', $Edition) $new $dir
        if ($b.Code -ne 0) { return $false }
        return ([Convert]::ToBase64String($a.Bytes) -ceq [Convert]::ToBase64String($b.Bytes))
    }
    catch { return $false }
}

# C24.3: uses app/node_modules' Prettier API with the CLI's config and ignore files; any failure is no.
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
        # Windows PowerShell 5.1's ConvertFrom-Json returns a JSON array as one object, so it is read with -InputObject and wrapped.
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

# Untracked files included; throws if the diff cannot be computed.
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

# A value is the first file that needs the group (for the summary), or $null.
function Get-Selection($Records, $Crates) {
    $s = @{ All = $null; Docs = $null; Rust = $null; Fmt = $null; Prettier = $null; Frontend = $null
        Types = $null; CargoDeps = $null; NpmDeps = $null; Fixtures = $null; TestAll = $null; TestCrates = @(); Devtools = $null; App = $null; Lint = $null }
    $want = { param($Key, $Why) if ($null -eq $s[$Key]) { $s[$Key] = $Why } }
    $direct = @()
    foreach ($r in @($Records)) {
        $p = $r.Path
        # P1.3 F3: the fixture check scans every file under a fixtures/ folder.
        if ($p -match '(^|/)fixtures/') { & $want 'Fixtures' "fixture change: $p" }
        if ($r.Status -cnotmatch '^[AMDT]$') { & $want 'All' "change of unexpected kind '$($r.Status)': $p"; continue }
        if ($r.FormatOnly -eq 'rustfmt') { & $want 'Fmt' "formatting-only change: $p"; continue }
        # C24.3a: the lint policy and static checks read source as text.
        if ($r.FormatOnly -eq 'comments') { & $want 'Fmt' "comment-only change: $p"; & $want 'Lint' "comment-only change: $p"; continue }
        if ($r.FormatOnly -eq 'prettier') { & $want 'Prettier' "formatting-only change: $p"; continue }
        switch ($r.Class) {
            'docs' { & $want 'Docs' "docs change: $p" }
            # C24.8: static checks only, plus the frontend steps for images the frontend bundles.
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
    if ($null -ne $s.TestAll) {
        & $want 'Devtools' $s.TestAll
        & $want 'App' $s.TestAll
    }
    elseif ($direct.Count -gt 0) {
        $names = @($direct | Sort-Object -Unique)
        $s.TestCrates = @(Get-WithDependents $names $Crates)
        # C24.2a: the devtools clippy pass and the debug app build run only for the crates they build.
        if ($s.TestCrates -ccontains 'svapna-provider') { & $want 'Devtools' "svapna-provider is changed or depends on a changed crate ($($names -join ', '))" }
        if (@(Get-WithDependents $names $Crates 'NormalDeps') -ccontains 'svapna-app') { & $want 'App' "svapna-app is changed or depends on a changed crate through normal or build dependencies ($($names -join ', '))" }
    }
    return $s
}

# $FullWhy set means every step runs (full mode, or changed mode failing closed).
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
    & $pick 'lint' @($a, (& $g 'Rust'), (& $g 'Lint')) 'no Rust or workspace-wide change'
    & $pick 'fixtures' @($a, (& $g 'Fixtures')) 'no fixture or fixture-check change'
    $plan['pnpm'] = @{ Run = $true; Why = 'always runs: the static checks and every frontend step need it' }
    $plan['static'] = @{ Run = $true; Why = 'always runs: the test agent''s static checks, which are also the docs check' }
    & $pick 'npm' @($a, (& $g 'NpmDeps')) 'no change to app/package.json or app/pnpm-lock.yaml'
    $plan['audit'] = $plan['npm']
    $plan['licences'] = $plan['npm']
    & $pick 'prettier' @($a, (& $g 'Frontend'), (& $g 'Prettier')) 'no frontend change'
    & $pick 'frontend' @($a, (& $g 'Frontend')) 'no frontend change (other than formatting only)'
    & $pick 'fmt' @($a, (& $g 'Rust'), (& $g 'Fmt')) 'no Rust change'
    & $pick 'rust' @($a, (& $g 'Rust')) 'no Rust change (other than formatting or comments only)'
    & $pick 'types' @($a, (& $g 'Types')) 'no change under crates/protocol/ or app/src/generated/'
    & $pick 'deny' @($a, (& $g 'CargoDeps')) 'no change to a Cargo.toml, Cargo.lock or deny.toml'
    if ($Mode -eq 'hook') { $plan['app'] = @{ Run = $false; Why = 'hook mode: no app build, CI builds it' } }
    elseif ($AppBuild -eq 'release') { $plan['app'] = @{ Run = $true; Why = 'the release build always runs (-AppBuild release)' } }
    else { & $pick 'app' @($a, (& $g 'App')) 'svapna-app is not changed and depends on no changed crate through normal or build dependencies (debug build, -AppBuild debug)' }
    & $pick 'devtools' @($a, (& $g 'Devtools')) 'svapna-provider is not changed and depends on no changed crate'
    # An empty list means the whole workspace.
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
    if ($Mode -eq 'hook') {
        $plan['pnpm'] = @{ Run = $false; Why = 'hook mode: uses the installed app/node_modules' }
        $plan['audit'] = @{ Run = $false; Why = 'hook mode: no network advisory check, CI runs it' }
        $plan['deny'] = @{ Run = $false; Why = 'hook mode: licences and advisories run in CI' }
    }
    return $plan
}

function Get-AdvisoriesPlan {
    $why = 'advisories mode: only the advisory checks run'
    $plan = @{}
    foreach ($k in @('lint', 'fixtures', 'pnpm', 'static', 'npm', 'licences', 'prettier', 'frontend', 'vite', 'fmt', 'rust', 'devtools', 'types', 'app')) {
        $plan[$k] = @{ Run = $false; Why = $why }
    }
    $plan['audit'] = @{ Run = $true; Why = 'advisories mode: new npm advisories surface without a diff' }
    $plan['deny'] = @{ Run = $true; Why = 'advisories mode: new RustSec advisories surface without a diff' }
    $plan['testCrates'] = @()
    $plan['testWhy'] = $why
    return $plan
}

# Logs a skipped step and returns $false, or sets the reason Invoke-Step logs and returns $true.
function Select-Step($Plan, [string]$Key, [string]$Label) {
    $p = $Plan[$Key]
    if ($p.Run) { $script:stepWhy = $p.Why; return $true }
    Write-Host ''
    Write-Host "--- skipped: $Label ($($p.Why))"
    Add-StepLog $Label 'skipped' $null $p.Why
    return $false
}

# ------------------------------------------------------- test runs (C24.6a, C24.6b, C24.12)

function Get-CargoTargetDir {
    if ($null -ne $script:cargoTargetDir) { return $script:cargoTargetDir }
    $script:cargoTargetDir = ''
    $r = Invoke-NativeUtf8 'cargo' @('metadata', '--format-version', '1', '--no-deps', '--locked')
    if ($r.Code -eq 0) { try { $script:cargoTargetDir = [string](($r.Out | ConvertFrom-Json).target_directory) } catch { $script:cargoTargetDir = '' } }
    return $script:cargoTargetDir
}

# C24.12: test targets that run daily, by crate, and the paths whose change brings them back in changed and hook mode.
$dailyTier = @{
    'svapna-agent' = @{ Targets = @('p2_2', 'p2_8'); Covered = @('crates/agent/src/workspace/', 'crates/agent/tests/p2_2/', 'crates/agent/tests/p2_8/', 'crates/agent/tests/p1_4/fixture.rs') }
    'svapna-daemon' = @{ Targets = @('p2_5'); Covered = @('crates/daemon/', 'crates/agent/tests/p1_4/fixture.rs') }
}

# C24.12: stops the run when a daily-tier name matches no test target of its crate.
function Test-DailyTierNames($Crates) {
    foreach ($name in @($dailyTier.Keys | Sort-Object)) {
        $c = @($Crates | Where-Object { $_.Name -ceq $name }) | Select-Object -First 1
        $tests = @()
        if ($null -ne $c -and $c.ContainsKey('Targets')) { $tests = @($c.Targets | Where-Object { $_.Kinds -ccontains 'test' } | ForEach-Object { $_.Name }) }
        $bad = @($dailyTier[$name].Targets | Where-Object { $tests -cnotcontains $_ })
        if ($null -eq $c -or $bad.Count -gt 0) { Stop-Ci "the daily tier in scripts/ci.ps1 names test targets that $name does not have: $($bad -join ', ') (C24.12)." }
    }
}

# C24.12: the daily-tier targets $Name leaves out; none in full mode, with SVAPNA_TESTS_FULL=1, when the changed paths are unknown, or when a covered path changed.
function Get-TierOut([string]$Name, $Paths) {
    if ($Mode -ne 'changed' -and $Mode -ne 'hook') { return @() }
    if ($env:SVAPNA_TESTS_FULL -eq '1') { return @() }
    if ($null -eq $Paths -or -not $dailyTier.ContainsKey($Name)) { return @() }
    foreach ($p in @($Paths)) {
        foreach ($d in @($dailyTier[$Name].Covered)) { if ([string]$p -and ([string]$p).StartsWith($d, [System.StringComparison]::OrdinalIgnoreCase)) { return @() } }
    }
    return @($dailyTier[$Name].Targets | Sort-Object)
}

# C24.12: the cargo test argument lists that run every target of $Crate except $Out, the doc tests as a run of their own.
function Get-TierRuns($Crate, [string[]]$Out) {
    $libKinds = @('lib', 'rlib', 'dylib', 'cdylib', 'staticlib', 'proc-macro')
    $base = @('test', '-p', $Crate.Name, '--locked')
    $sel = New-Object System.Collections.Generic.List[string]
    $doc = $false
    foreach ($t in @($Crate.Targets)) {
        $isLib = @($t.Kinds | Where-Object { $libKinds -ccontains $_ }).Count -gt 0
        if ($isLib) { if (-not $sel.Contains('--lib')) { $sel.Add('--lib') }; if ($t.Doctest) { $doc = $true } }
        if ($t.Kinds -ccontains 'bin' -and -not $sel.Contains('--bins')) { $sel.Add('--bins') }
        if ($t.Kinds -ccontains 'example' -and -not $sel.Contains('--examples')) { $sel.Add('--examples') }
    }
    foreach ($n in @($Crate.Targets | Where-Object { $_.Kinds -ccontains 'test' -and $Out -cnotcontains $_.Name } | ForEach-Object { $_.Name } | Sort-Object)) { $sel.Add('--test'); $sel.Add($n) }
    $runs = New-Object System.Collections.Generic.List[object]
    if ($sel.Count -gt 0) { $runs.Add([string[]]@($base + $sel.ToArray())) }
    if ($doc) { $runs.Add([string[]]@($base + '--doc')) }
    return $runs.ToArray()
}

# C24.6b: files and folders (ending in /) outside a crate's own and its dependencies' folders that its build scripts or tests read; '*' is every crate.
$keyExtraInputs = @{
    '*' = @('app/src-tauri/icons/icon.ico', 'crates/protocol/build_id.rs')
    'svapna-agent' = @('README.md', 'docs/versions.md', 'app/src/generated/')
    'svapna-daemon' = @('README.md', 'crates/', 'app/src/generated/', 'app/src-tauri/src/')
    'svapna-protocol' = @('app/src/generated/')
    'svapna-provider' = @('crates/', 'app/src-tauri/', 'docs/versions.md', 'docs/deep-dives/wake-loop.md')
    'svapna-winsys' = @('crates/agent/src/', 'crates/store/src/')
    'svapna-app' = @('crates/agent/tests/', 'crates/daemon/tests/', 'app/src/')
}

function Test-KeyExtraInput([string]$Path, [string]$Name) {
    foreach ($k in @('*', $Name)) {
        if (-not $keyExtraInputs.ContainsKey($k)) { continue }
        foreach ($e in @($keyExtraInputs[$k])) {
            if ($e.EndsWith('/')) { if ($Path.StartsWith($e, [System.StringComparison]::Ordinal)) { return $true } }
            elseif ($Path -ceq $e) { return $true }
        }
    }
    return $false
}

function Get-Sha256Hex([byte[]]$Bytes) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { return ([System.BitConverter]::ToString($sha.ComputeHash($Bytes))).Replace('-', '').ToLowerInvariant() }
    finally { $sha.Dispose() }
}

# $Name and every workspace crate it depends on, directly or not, over normal, build and dev edges.
function Get-WithDependencies([string]$Name, $Crates) {
    $byName = @{}
    foreach ($c in @($Crates)) { $byName[$c.Name] = $c }
    $set = New-Object System.Collections.Generic.HashSet[string]
    $queue = New-Object System.Collections.Generic.Queue[string]
    [void]$set.Add($Name)
    $queue.Enqueue($Name)
    while ($queue.Count -gt 0) {
        $n = $queue.Dequeue()
        if (-not $byName.ContainsKey($n)) { continue }
        foreach ($d in @($byName[$n].Deps)) { if ($set.Add($d)) { $queue.Enqueue($d) } }
    }
    @($set | Sort-Object)
}

# Dependencies first; a dev-dependency cycle keeps its members in name order.
function Get-DependencyOrder([string[]]$Names, $Crates) {
    $left = New-Object System.Collections.Generic.List[string]
    foreach ($n in @($Names | Sort-Object -Unique)) { $left.Add($n) }
    $done = New-Object System.Collections.Generic.HashSet[string]
    $order = @()
    while ($left.Count -gt 0) {
        $ready = @($left | Where-Object {
            $n = $_
            $c = @($Crates | Where-Object { $_.Name -ceq $n }) | Select-Object -First 1
            $deps = @(if ($null -ne $c) { $c.Deps | Where-Object { $left -ccontains $_ -and $_ -cne $n } })
            $deps.Count -eq 0
        })
        if ($ready.Count -eq 0) { $ready = @($left[0]) }
        foreach ($n in $ready) { $order += $n; [void]$left.Remove($n); [void]$done.Add($n) }
    }
    return $order
}

# The parts of every input key that don't depend on the crate, or $null when any can't be read.
function Get-KeyInputs($Crates) {
    try {
        $files = @(Get-GitRecords @('ls-files', '-z', '--cached', '--others', '--exclude-standard'))
        foreach ($f in $files) { if ($f.Contains("`n")) { return $null } }
        $present = @($files | Where-Object { Test-Path -LiteralPath (Join-Path $root $_) -PathType Leaf })
        $blobs = @{}
        if ($present.Count -gt 0) {
            $stdin = [System.Text.Encoding]::UTF8.GetBytes(($present -join "`n") + "`n")
            $r = Invoke-NativeBytes 'git' @('-c', 'core.quotePath=false', 'hash-object', '--no-filters', '--stdin-paths') $stdin $root
            if ($r.Code -ne 0) { return $null }
            $hashes = @([System.Text.Encoding]::ASCII.GetString($r.Bytes).Split("`n") | Where-Object { $_ -ne '' })
            if ($hashes.Count -ne $present.Count) { return $null }
            for ($i = 0; $i -lt $present.Count; $i++) { $blobs[$present[$i]] = $hashes[$i].Trim() }
        }
        $global = New-Object System.Text.StringBuilder
        foreach ($f in @($files | Sort-Object -Unique)) {
            $class = Get-PathClass $f
            $outside = $class -eq 'Rust' -and $null -eq (Find-Crate $f $Crates)
            if ($class -eq 'workspace-wide' -or $class -eq 'unclassified' -or $outside) {
                $h = if ($blobs.ContainsKey($f)) { $blobs[$f] } else { 'missing' }
                [void]$global.Append("file $f $h`n")
            }
        }
        $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
        foreach ($n in @('config.toml', 'config')) {
            $p = Join-Path $cargoHome $n
            $h = if (Test-Path -LiteralPath $p -PathType Leaf) { Get-Sha256Hex ([System.IO.File]::ReadAllBytes($p)) } else { 'absent' }
            [void]$global.Append("cargo-home $n $h`n")
        }
        foreach ($v in @(Get-ChildItem Env: | Sort-Object Name)) {
            $k = $v.Name
            $keep = ($k -eq 'RUSTFLAGS' -or $k -eq 'RUSTDOCFLAGS' -or $k -eq 'CARGO_ENCODED_RUSTFLAGS' -or $k -like 'CARGO_BUILD_*' -or $k -like 'CARGO_PROFILE_*' -or ($k -like 'SVAPNA_*' -and $k -ne 'SVAPNA_HOOK_FULL' -and $k -ne 'SVAPNA_TESTS_FULL'))
            if ($keep) { [void]$global.Append("env $($k.ToUpperInvariant())=$($v.Value)`n") }
        }
        foreach ($tool in @(@('rustc', '-vV'), @('git', '--version'))) {
            $r = Invoke-NativeUtf8 $tool[0] @($tool[1])
            if ($r.Code -ne 0) { return $null }
            [void]$global.Append("tool $($tool[0]) $($r.Out.Trim())`n")
        }
        return @{ Files = $files; Blobs = $blobs; Global = $global.ToString() }
    }
    catch { return $null }
}

# C24.6b: $null when the key can't be computed, so the crate runs.
function Get-CrateInputKey([string]$Name, $Crates, $Inputs, [string]$CargoArgs) {
    try {
        $dirs = @()
        foreach ($n in @(Get-WithDependencies $Name $Crates)) {
            $c = @($Crates | Where-Object { $_.Name -ceq $n }) | Select-Object -First 1
            if ($null -eq $c -or $c.Dir -eq '/') { return $null }
            $dirs += $c.Dir
        }
        $text = New-Object System.Text.StringBuilder
        [void]$text.Append("crate $Name`nargs $CargoArgs`n")
        [void]$text.Append($Inputs.Global)
        foreach ($f in @($Inputs.Files | Sort-Object -Unique)) {
            $in = $false
            foreach ($d in $dirs) { if ($f.StartsWith($d, [System.StringComparison]::Ordinal)) { $in = $true; break } }
            if (-not $in) { $in = Test-KeyExtraInput $f $Name }
            if ($in) {
                $h = if ($Inputs.Blobs.ContainsKey($f)) { $Inputs.Blobs[$f] } else { 'missing' }
                [void]$text.Append("file $f $h`n")
            }
        }
        return Get-Sha256Hex ([System.Text.Encoding]::UTF8.GetBytes($text.ToString()))
    }
    catch { return $null }
}

function Get-PassRecordPath([string]$Name) {
    $target = Get-CargoTargetDir
    if (-not $target) { return $null }
    return Join-Path (Join-Path $target 'svapna-hook-passes') "$Name.txt"
}

# C24.6a: a line is a key, then the daily-tier targets that run left out, if any; it covers a run that leaves out at least those.
function Get-PassRecordLine([string]$Key, [string[]]$Out) {
    $o = @($Out | Where-Object { $_ } | Sort-Object -Unique)
    if ($o.Count -eq 0) { return $Key }
    return "$Key -$($o -join ',')"
}

function Test-PassRecorded([string]$Name, [string]$Key, [string[]]$Out = @()) {
    $p = Get-PassRecordPath $Name
    if (-not $p -or -not (Test-Path -LiteralPath $p -PathType Leaf)) { return $false }
    try {
        foreach ($line in @([System.IO.File]::ReadAllLines($p))) {
            $parts = $line.Split(' ')
            if ($parts[0] -cne $Key) { continue }
            if ($parts.Count -eq 1) { return $true }
            if ($parts.Count -ne 2 -or -not $parts[1].StartsWith('-')) { continue }
            $recorded = @($parts[1].Substring(1).Split(',') | Where-Object { $_ })
            if (@($recorded | Where-Object { @($Out) -cnotcontains $_ }).Count -eq 0) { return $true }
        }
        return $false
    }
    catch { return $false }
}

# Keeps the latest 20 lines per crate, newest last.
function Add-PassRecord([string]$Name, [string]$Key, [string[]]$Out = @()) {
    $p = Get-PassRecordPath $Name
    if (-not $p) { return }
    $line = Get-PassRecordLine $Key $Out
    try {
        [void](New-Item -ItemType Directory -Force -Path ([System.IO.Path]::GetDirectoryName($p)))
        $keys = @()
        if (Test-Path -LiteralPath $p -PathType Leaf) { $keys = @([System.IO.File]::ReadAllLines($p) | Where-Object { $_ -and $_ -cne $line }) }
        $keys = @($keys + $line)
        if ($keys.Count -gt 20) { $keys = @($keys[($keys.Count - 20)..($keys.Count - 1)]) }
        [System.IO.File]::WriteAllLines($p, [string[]]$keys)
    }
    catch { Write-Host "ci.ps1: could not record the pass for ${Name}: $($_.Exception.Message)" }
}

# C24.6a: one cargo test per crate in dependency order, every crate even after a failure, skipping crates that passed with the same input key.
function Invoke-HookTests([string[]]$Names, [string]$Why, $Paths = $null) {
    $all = $crates
    if ($null -eq $all) { $all = Get-WorkspaceCrates }
    if ($null -eq $all) {
        $script:stepWhy = "$Why; cargo metadata failed, so no pass record"
        Invoke-Step 'cargo test' { & cargo test --workspace --locked }
        return
    }
    if (@($Names).Count -eq 0) { $Names = @($all | ForEach-Object { $_.Name }) }
    $useRecord = $env:SVAPNA_HOOK_FULL -ne '1'
    if (-not $useRecord) { Write-Host ''; Write-Host 'ci.ps1: SVAPNA_HOOK_FULL=1, so the hook pass record is not read.' }
    $inputs = Get-KeyInputs $all
    if ($null -eq $inputs) { Write-Host ''; Write-Host 'ci.ps1: the input keys could not be computed, so every selected crate runs and nothing is recorded.' }
    $failed = @()
    foreach ($name in @(Get-DependencyOrder $Names $all)) {
        $label = "cargo test ($name)"
        $cargoArgs = @('test', '-p', $name, '--locked')
        $out = @(Get-TierOut $name $Paths)
        $runs = @(, [string[]]$cargoArgs)
        if ($out.Count -gt 0) {
            $c = @($all | Where-Object { $_.Name -ceq $name }) | Select-Object -First 1
            $runs = @(Get-TierRuns $c $out)
        }
        $key = if ($null -ne $inputs) { Get-CrateInputKey $name $all $inputs ($cargoArgs -join ' ') } else { $null }
        if ($useRecord -and $key -and (Test-PassRecorded $name $key $out)) {
            $skipWhy = 'passed before with the same inputs (hook pass record, C24.6a)'
            Write-Host ''
            Write-Host "--- skipped: $label ($skipWhy)"
            Add-StepLog $label 'skipped' $null $skipWhy
            continue
        }
        if ($out.Count -gt 0) {
            Write-Host ''
            Write-Host "--- skipped: cargo test ($name`: $($out -join ', ')) (daily tier, C24.12)"
            Add-StepLog "cargo test ($name`: $($out -join ', '))" 'skipped' $null 'daily tier: runs in the daily full run (C24.12)'
        }
        Write-Host ''
        Write-Host "==> $label"
        Write-Host "    why: $Why"
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        $code = 0
        foreach ($run in $runs) {
            $global:LASTEXITCODE = 0
            $ErrorActionPreference = 'Continue'
            & cargo @run
            if ($LASTEXITCODE -ne 0 -and $code -eq 0) { $code = $LASTEXITCODE }
            $ErrorActionPreference = 'Stop'
        }
        $seconds = $clock.Elapsed.TotalSeconds
        if ($code -ne 0) {
            Add-StepLog $label 'failed' $seconds $Why
            Write-Host ('    failed, exit code {0} ({1:N1} s)' -f $code, $seconds)
            $failed += $name
            continue
        }
        Add-StepLog $label 'ran' $seconds $Why
        Write-Host ('    ({0:N1} s)' -f $seconds)
        if ($key) { Add-PassRecord $name $key $out }
    }
    if ($failed.Count -gt 0) { Stop-Ci "step failed: cargo test ($($failed -join ', '))" }
}

# The licence allow list lives in deny.toml only; npm licences use it too.
function Get-AllowedLicenses {
    $text = [System.IO.File]::ReadAllText((Join-Path $root 'deny.toml'))
    $text = [regex]::Replace($text, '(?m)#.*$', '')
    $m = [regex]::Match($text, '(?s)\[licenses\][^\[]*?\ballow\s*=\s*\[(.*?)\]')
    if (-not $m.Success) { Stop-Ci 'could not read [licenses] allow from deny.toml.' }
    @([regex]::Matches($m.Groups[1].Value, '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
}

# Anything it cannot parse is not allowed.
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

# P2.1 N1: svapna-policy's normal dependencies, on both Windows targets; each was read for I/O before it was listed.
$policyAllowedCrates = @(
    'svapna-policy', 'brush-parser', 'serde', 'serde_core', 'serde_derive', 'uuid',
    'ahash', 'allocator-api2', 'arrayvec', 'bon', 'bon-macros', 'cached', 'cached_proc_macro',
    'cached_proc_macro_types', 'cfg-if', 'darling', 'darling_core', 'darling_macro', 'equivalent',
    'fnv', 'foldhash', 'hashbrown', 'ident_case', 'indenter', 'lock_api', 'once_cell', 'parking_lot',
    'parking_lot_core', 'peg', 'peg-macros', 'peg-runtime', 'pin-project-lite', 'prettyplease',
    'proc-macro2', 'quote', 'scopeguard', 'smallvec', 'strsim', 'syn', 'thiserror', 'thiserror-impl',
    'tracing', 'tracing-attributes', 'tracing-core', 'unicode-ident', 'utf8-chars', 'web-time',
    'windows-link', 'zerocopy'
)

# P2.1 N1: a crate outside the allow list fails; adding one needs it read for I/O first.
function Test-PolicyPurity {
    $found = New-Object System.Collections.Generic.HashSet[string]
    foreach ($target in @('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc')) {
        $r = Invoke-NativeUtf8 'cargo' @('tree', '-p', 'svapna-policy', '-e', 'normal', '--locked', '--prefix', 'none', '--format', '{p}', '--target', $target)
        if ($r.Code -ne 0) { Stop-Ci "cargo tree -p svapna-policy --target $target failed (exit code $($r.Code))." }
        foreach ($line in ($r.Out -split "`r?`n")) {
            $name = ($line.Trim() -split '\s+')[0]
            if ($name) { [void]$found.Add($name) }
        }
    }
    if ($found.Count -eq 0) { Stop-Ci 'cargo tree listed no crates for svapna-policy.' }
    $bad = @($found | Where-Object { $policyAllowedCrates -cnotcontains $_ } | Sort-Object)
    if ($bad.Count -gt 0) {
        $bad | ForEach-Object { Write-Host "  $_" }
        Stop-Ci 'svapna-policy depends on crates outside its no-I/O allow list (P2.1 N1). Read each one for I/O before listing it in scripts/ci.ps1.'
    }
    Write-Host "policy purity: OK ($($found.Count) crates, all on the allow list)."
}

# M10, C13: compares a fresh generation with the committed app/src/generated, including files no longer generated.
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
# Launcher L2: the installer's release config holds only the allowed keys, so the release build can never change the CSP or capabilities.
function Test-ReleaseConfig {
    $dir = Join-Path $root 'app/src-tauri'
    $bad = New-Object System.Collections.Generic.List[string]
    foreach ($f in @(Get-ChildItem -LiteralPath $dir -File | Where-Object { $_.Name -imatch '^tauri\.windows\.(conf\.json5?|toml)$' })) {
        $bad.Add("$($f.Name) exists; Tauri merges it into every Windows build, so release settings belong in tauri.release.conf.json")
    }
    $conf = $null
    try { $conf = [System.IO.File]::ReadAllText((Join-Path $dir 'tauri.release.conf.json')) | ConvertFrom-Json }
    catch { $bad.Add("app/src-tauri/tauri.release.conf.json is missing or not valid JSON: $($_.Exception.Message)") }
    $get = { param($Obj, [string]$Name) $p = $Obj.PSObject.Properties[$Name]; if ($p) { , $p.Value } else { $null } }
    $only = {
        param($Obj, [string]$Where, [string[]]$Allowed)
        if ($Obj -isnot [System.Management.Automation.PSCustomObject]) { $bad.Add("$Where is not an object"); return $false }
        foreach ($p in $Obj.PSObject.Properties) { if ($Allowed -cnotcontains $p.Name) { $bad.Add("$Where.$($p.Name) is not allowed") } }
        return $true
    }
    $same = { param($Value, $Want) ($null -ne $Value) -and ($Value.GetType() -eq $Want.GetType()) -and ((ConvertTo-Json -InputObject $Value -Compress) -ceq (ConvertTo-Json -InputObject $Want -Compress)) }
    if ($null -ne $conf -and (& $only $conf 'the release config' @('$schema', 'mainBinaryName', 'bundle'))) {
        $schema = & $get $conf '$schema'
        if ($null -ne $schema -and $schema -isnot [string]) { $bad.Add('$schema is not a string') }
        if (-not (& $same (& $get $conf 'mainBinaryName') 'svapna')) { $bad.Add('mainBinaryName is not "svapna"') }
        $b = & $get $conf 'bundle'
        if (& $only $b 'bundle' @('active', 'targets', 'externalBin', 'publisher', 'windows')) {
            if (-not (& $same (& $get $b 'active') $true)) { $bad.Add('bundle.active is not true') }
            if (-not (& $same (& $get $b 'targets') ([object[]]@('nsis')))) { $bad.Add('bundle.targets is not ["nsis"]') }
            if (-not (& $same (& $get $b 'externalBin') ([object[]]@('binaries/svapna-daemon')))) { $bad.Add('bundle.externalBin is not ["binaries/svapna-daemon"]') }
            if (-not (& $same (& $get $b 'publisher') 'svapna')) { $bad.Add('bundle.publisher is not "svapna" (L11)') }
            $w = & $get $b 'windows'
            if (& $only $w 'bundle.windows' @('webviewInstallMode', 'nsis')) {
                $wv = & $get $w 'webviewInstallMode'
                if (& $only $wv 'bundle.windows.webviewInstallMode' @('type', 'silent')) {
                    if (-not (& $same (& $get $wv 'type') 'downloadBootstrapper')) { $bad.Add('webviewInstallMode.type is not "downloadBootstrapper"') }
                    if (-not (& $same (& $get $wv 'silent') $true)) { $bad.Add('webviewInstallMode.silent is not true') }
                }
                $n = & $get $w 'nsis'
                if (& $only $n 'bundle.windows.nsis' @('installMode', 'compression', 'installerHooks', 'customLanguageFiles')) {
                    if (-not (& $same (& $get $n 'installMode') 'currentUser')) { $bad.Add('nsis.installMode is not "currentUser"') }
                    if (-not (& $same (& $get $n 'compression') 'zlib')) { $bad.Add('nsis.compression is not "zlib"') }
                    if (-not (& $same (& $get $n 'installerHooks') 'installer-hooks.nsh')) { $bad.Add('nsis.installerHooks is not "installer-hooks.nsh"') }
                    $lang = & $get $n 'customLanguageFiles'
                    if (& $only $lang 'nsis.customLanguageFiles' @('English')) {
                        if (-not (& $same (& $get $lang 'English') 'installer-english.nsh')) { $bad.Add('nsis.customLanguageFiles.English is not "installer-english.nsh"') }
                    }
                }
            }
        }
    }
    if ($bad.Count -gt 0) {
        $bad | ForEach-Object { Write-Host "  $_" }
        Stop-Ci 'the installer release config breaks the launcher allow list (L2).'
    }
    Write-Host 'release config: OK (launcher L2 allow list).'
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
if ($Mode -ne 'hook') {
    try { & cargo deny --version *> $null } catch { $global:LASTEXITCODE = 1 }
}
if ($LASTEXITCODE -ne 0) {
    Stop-Ci "'cargo-deny' was not found. Install the version listed in docs/versions.md."
}
Add-StepLog 'tool check' 'ran' $null 'always runs'

# Change selection (C24.2, C24.3). $fullWhy set means every step runs.
$records = @()
$crates = $null
$baseSha = ''
$fullWhy = ''
$changed = $Mode -eq 'changed' -or $Mode -eq 'hook'
$appNote = if ($Mode -eq 'hook') { 'none (hook mode)' } else { $AppBuild }
if ($Mode -eq 'full') {
    $fullWhy = 'full mode'
    if ($Base) { Write-Host "ci.ps1: -Base $Base is ignored in full mode." }
}
elseif ($Mode -eq 'advisories') {
    if ($Base) { Write-Host "ci.ps1: -Base $Base is ignored in advisories mode." }
}
elseif (-not $Base) { $fullWhy = "fail closed: $Mode mode without a -Base commit" }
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
if ($changed) {
    $script:summary.Base = if ($baseSha) { "$Base ($($baseSha.Substring(0, 12)))" } else { $Base }
    $script:summary.FailClosed = $fullWhy
}
if ($changed -and -not $fullWhy) {
    $crates = Get-WorkspaceCrates
    if ($null -ne $crates) {
        foreach ($r in $records) {
            if ($r.Status -ceq 'M' -and $r.Class -eq 'Rust' -and $r.Path -cmatch '\.rs$' -and -not (Test-FixturePath $r.Path)) {
                $c = Find-Crate $r.Path $crates
                if ($null -eq $c) { continue }
                if (Test-RustFormatOnly $r.Path $c.Edition $baseSha) { $r.FormatOnly = 'rustfmt' }
                elseif (Test-RustFormatOnly $r.Path $c.Edition $baseSha -StripComments) { $r.FormatOnly = 'comments' }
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
elseif ($fullWhy) { Write-Host "ci.ps1: running every check ($fullWhy); app build: $appNote." }
else {
    Write-Host "ci.ps1: $Mode mode against $($script:summary.Base): $($records.Count) changed files; app build: $appNote."
    foreach ($r in $records) {
        $note = if ($r.FormatOnly -eq 'comments') { ', comments only' } elseif ($r.FormatOnly) { ', formatting only' } else { '' }
        Write-Host "    $($r.Status) $($r.Path) [$($r.Class)$note]"
    }
}

# 2. Lint policy, selected before the Prettier formatting-only check so it counts every Prettier-covered file.
if (Select-Step $plan 'lint' 'lint policy check') {
    Invoke-Step 'lint policy check' {
        & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/check-lint-policy.ps1')
    }
}
if (Select-Step $plan 'lint' 'policy purity check (P2.1 N1)') {
    Invoke-Step 'policy purity check (P2.1 N1)' { Test-PolicyPurity }
}
# P1.3 F3: no key, project path or project number in any fixture.
if (Select-Step $plan 'fixtures' 'fixture check (F3)') {
    Invoke-Step 'fixture check (F3)' {
        & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/check-fixtures.ps1')
    }
}

# 3. npm dependencies, and the static checks (which need node_modules).
if (Select-Step $plan 'pnpm' 'pnpm install --frozen-lockfile') {
    Invoke-Step 'pnpm install --frozen-lockfile' { & pnpm --dir app install --frozen-lockfile }
}

# C24.3 for Prettier files, now that app/node_modules exists.
if ($changed -and -not $fullWhy) {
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
if (Select-Step $plan 'static' 'release config allow list (launcher L2)') {
    Invoke-Step 'release config allow list (launcher L2)' { Test-ReleaseConfig }
}

# 4-6. Frontend, built before any cargo step so the Tauri crate finds dist/.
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
# C19: the frontend tests exist (P1.6), so no --passWithNoTests.
if (Select-Step $plan 'frontend' 'vitest run') { Invoke-Step 'vitest run' { & pnpm --dir app exec vitest run } }
if (Select-Step $plan 'vite' 'vite build') { Invoke-Step 'vite build' { & pnpm --dir app exec vite build } }

# 7. Rust; the second clippy pass lints the dev-only tools behind svapna-provider's devtools feature (P1.3 K5, F2).
if (Select-Step $plan 'fmt' 'cargo fmt --check') { Invoke-Step 'cargo fmt --check' { & cargo fmt --all --check } }
if (Select-Step $plan 'rust' 'cargo clippy') { Invoke-Step 'cargo clippy' { & cargo clippy --workspace --all-targets --locked -- -D warnings } }
if (Select-Step $plan 'devtools' 'cargo clippy (svapna-provider, devtools)') { Invoke-Step 'cargo clippy (svapna-provider, devtools)' { & cargo clippy -p svapna-provider --features devtools --all-targets --locked -- -D warnings } }
$runTests = Select-Step $plan 'rust' 'cargo test'
if ($runTests) {
    $testCrates = @($plan['testCrates'])
    $testPaths = if ($fullWhy) { $null } else { @($records | Where-Object { -not $_.FormatOnly } | ForEach-Object { $_.Path }) }
    $allCrates = $crates
    if ($null -eq $allCrates) { $allCrates = Get-WorkspaceCrates }
    if ($null -ne $allCrates) { Test-DailyTierNames $allCrates }
    if ($Mode -eq 'hook') { Invoke-HookTests $testCrates $plan['testWhy'] $testPaths }
    else {
        $script:stepWhy = $plan['testWhy']
        $names = @()
        if ($testCrates.Count -gt 0) { $names = $testCrates } elseif ($null -ne $allCrates) { $names = @($allCrates | ForEach-Object { $_.Name }) }
        $tiered = @($names | Where-Object { @(Get-TierOut $_ $testPaths).Count -gt 0 })
        if ($tiered.Count -eq 0 -and $testCrates.Count -eq 0) { Invoke-Step 'cargo test' { & cargo test --workspace --locked } }
        elseif ($tiered.Count -eq 0) {
            $testArgs = @($testCrates | ForEach-Object { '-p'; $_ })
            Invoke-Step "cargo test ($($testCrates -join ', '))" { & cargo test --locked @testArgs }
        }
        else {
            $rest = @($names | Where-Object { $tiered -cnotcontains $_ })
            if ($rest.Count -gt 0) {
                $testArgs = @($rest | ForEach-Object { '-p'; $_ })
                Invoke-Step "cargo test ($($rest -join ', '))" { & cargo test --locked @testArgs }
            }
            foreach ($n in $tiered) {
                $out = @(Get-TierOut $n $testPaths)
                Write-Host ''
                Write-Host "--- skipped: cargo test ($n`: $($out -join ', ')) (daily tier, C24.12)"
                Add-StepLog "cargo test ($n`: $($out -join ', '))" 'skipped' $null 'daily tier: runs in the daily full run (C24.12)'
                $c = @($allCrates | Where-Object { $_.Name -ceq $n }) | Select-Object -First 1
                foreach ($run in @(Get-TierRuns $c $out)) { Invoke-Step "cargo $($run -join ' ')" { & cargo @run } }
            }
        }
    }
}

# 8. Generated types.
if (Select-Step $plan 'types' 'types freshness') {
    Test-TypesFresh
    Add-StepLog 'types freshness (compare with git)' 'ran' $null $plan['types'].Why
}

# 9. App build without an installer.
if ($AppBuild -eq 'release') {
    if (Select-Step $plan 'app' 'tauri build --no-bundle') {
        Invoke-Step 'tauri build --no-bundle' { & pnpm --dir app exec tauri build --no-bundle '--' --locked }
    }
}
elseif (Select-Step $plan 'app' 'tauri build --debug --no-bundle') {
    Invoke-Step 'tauri build --debug --no-bundle' { & pnpm --dir app exec tauri build --debug --no-bundle '--' --locked }
}

# C24.4b: a full run reports that the builds and tests passed before the dependency checks, so the daily run can still save its caches.
if ($Mode -eq 'full' -and $env:GITHUB_OUTPUT) { [System.IO.File]::AppendAllText($env:GITHUB_OUTPUT, "build_ok=true`n") }

# 10. Dependency checks, after the builds (C24.4b); cargo deny with devtools on so the dev-only tools' dependencies are checked too.
if (Select-Step $plan 'audit' 'pnpm audit (high and critical)') {
    Invoke-Step 'pnpm audit (high and critical)' { & pnpm --dir app audit --audit-level high }
}
if (Select-Step $plan 'licences' 'npm licences (production)') {
    Invoke-Step 'npm licences (production)' { Test-NpmLicenses }
}
if ($Mode -eq 'advisories') {
    if (Select-Step $plan 'deny' 'cargo deny check advisories') { Invoke-Step 'cargo deny check advisories' { & cargo deny --locked --features svapna-provider/devtools check advisories } }
}
elseif (Select-Step $plan 'deny' 'cargo deny') { Invoke-Step 'cargo deny' { & cargo deny --locked --features svapna-provider/devtools check } }

# 11. Clean tree (M9a), last in every mode but hook, which checks the working tree as it is (C2).
if ($Mode -eq 'hook') {
    Write-Host ''
    Write-Host '--- skipped: clean tree (hook mode: the working tree may hold uncommitted changes)'
    $script:summary.Result = 'passed'
    Write-Host ''
    Write-Host 'ci.ps1: all selected checks passed.'
    exit 0
}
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
