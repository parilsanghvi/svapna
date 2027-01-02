# svapna's single CI entry point (P1.0 M9, M9a, M9b, C14, C17, C24); steps, modes and usage are in docs/ci.md.
[CmdletBinding()]
param(
    [ValidateSet('full', 'changed', 'advisories', 'hook', 'launcher', 'select')][string]$Mode = 'full',
    [string]$Base = '',
    [string]$Head = '',
    [ValidateSet('debug', 'release')][string]$AppBuild = 'release',
    [int]$Machine = 0,
    [int]$Machines = 0
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$readmeHint = 'See "Building svapna" in README.md for the setup steps.'

# UTF-8 tool output and NUL-separated git path lists, so non-ASCII file names arrive whole.
. (Join-Path $PSScriptRoot 'common.ps1')

# Job summary state (C24.5). Each step that ran or was skipped is logged.
$script:stepLog = New-Object System.Collections.Generic.List[object]
$script:stepWhy = ''
$script:lastStepFailed = $false
$script:summary = @{ Mode = $Mode; Base = ''; BaseWhy = ''; FailClosed = ''; Machine = ''; Records = @(); Result = '' }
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
        if ($s.Mode -eq 'changed' -or $s.Mode -eq 'hook' -or $s.Mode -eq 'select') {
            [void]$md.AppendLine("- **Mode:** changed files against ``$($s.Base)``")
            if ($s.BaseWhy) { [void]$md.AppendLine("- **Base:** $(ConvertTo-MdCell $s.BaseWhy)") }
        }
        elseif ($s.Mode -eq 'launcher') { [void]$md.AppendLine("- **Mode:** launcher install tests (LA2 to LA5), launcher files against ``$($s.Base)``") }
        elseif ($s.Mode -eq 'advisories') { [void]$md.AppendLine('- **Mode:** advisories only (pnpm audit and the cargo-deny advisory check); every other check was skipped') }
        else { [void]$md.AppendLine('- **Mode:** full (every check)') }
        if ($s.Mode -eq 'select') { [void]$md.AppendLine('- **Selection only:** this step works out the selection and this machine''s share, and runs no check (C24.27)') }
        if ($s.Machine) { [void]$md.AppendLine("- **Machine:** $(ConvertTo-MdCell $s.Machine)") }
        if ($s.FailClosed) { [void]$md.AppendLine("- **Fail closed:** $(ConvertTo-MdCell $s.FailClosed), so every check runs") }
        if ($s.Mode -ne 'select') { [void]$md.AppendLine("- **App build:** $(if ($Machine -gt 1) { 'none (machine 1 builds the app, C24.27)' } else { $AppBuild })") }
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

# Native tools report failure through $LASTEXITCODE; their stderr is never a failure itself. -KeepGoing records a failure in $script:lastStepFailed instead of stopping.
# cmd.exe, which starts pnpm, takes at most 8,191 characters, so a long list goes in parts; every part runs, and one that fails fails the step.
function Invoke-InParts([string[]]$Files, [scriptblock]$Command) {
    $worst = 0
    for ($next = 0; $next -lt $Files.Count;) {
        $part = @()
        $length = 0
        do { $part += $Files[$next]; $length += $Files[$next].Length + 3; $next++ } while ($next -lt $Files.Count -and $length + $Files[$next].Length + 3 -le 6000)
        & $Command @part
        if ($LASTEXITCODE -ne 0) { $worst = $LASTEXITCODE }
    }
    $global:LASTEXITCODE = $worst
}

function Invoke-Step([string]$Name, [scriptblock]$Command, [switch]$KeepGoing) {
    Write-Host ''
    Write-Host "==> $Name"
    $why = $script:stepWhy
    if ($why) { Write-Host "    why: $why" }
    $script:stepWhy = ''
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $global:LASTEXITCODE = 0
    $ErrorActionPreference = 'Continue'
    $errorsBefore = $global:Error.Count
    & $Command
    $code = $LASTEXITCODE
    # A command that does not exist (a missing test executable, C24.20) leaves LASTEXITCODE at 0.
    if ($code -eq 0 -and @($global:Error | Select-Object -First ([Math]::Max(0, $global:Error.Count - $errorsBefore)) | Where-Object { $_.Exception -is [System.Management.Automation.CommandNotFoundException] }).Count -gt 0) { $code = 1 }
    $ErrorActionPreference = 'Stop'
    $seconds = $clock.Elapsed.TotalSeconds
    $script:lastStepFailed = $false
    if ($code -ne 0) {
        Add-StepLog $Name 'failed' $seconds $why
        if ($KeepGoing) {
            $script:lastStepFailed = $true
            Write-Host ('    failed (exit code {0}, {1:N1} s); the other binaries still run' -f $code, $seconds)
            return
        }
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
    # C24.19: the root manifest and the lock file select by what changed in them.
    if ($Path -cmatch '^(Cargo\.toml|Cargo\.lock)$') { return 'dependencies' }
    if ($Path -cmatch '^(deny\.toml|rust-toolchain\.toml|\.?rustfmt\.toml|\.?clippy\.toml|\.gitattributes)$' -or
        $Path -cmatch '^\.cargo/') { return 'workspace-wide' }
    # C24.14: CI files run the static checks and the check that uses them, no Rust.
    if ($Path -cmatch '^(\.github|\.githooks|scripts)/') { return 'ci' }
    # C24.8: before the Rust rule, so an icon under app/src-tauri/ never runs the Rust steps.
    if ($Path -cmatch '^app/' -and $Path -match '\.(ico|png|svg|jpg|jpeg|webp|gif)$') { return 'assets' }
    if ($Path -cmatch '^(crates|app/src-tauri)/') { return 'Rust' }
    if ($Path -cmatch '^app/') { return 'frontend' }
    # C24.26: the judge's evaluation data, and the root .gitignore, which selects no Rust test.
    if ($Path -cmatch '^evals/judge/') { return 'judge' }
    if ($Path -ceq '.gitignore') { return 'gitignore' }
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
            # C24.18: the module walk starts at src_path, repo-relative; $null when it lies outside the workspace.
            $src = $null
            if ($t.PSObject.Properties['src_path'] -and $t.src_path) {
                $full = [string]$t.src_path
                if ($full.StartsWith($wsRoot, [System.StringComparison]::OrdinalIgnoreCase)) { $src = $full.Substring($wsRoot.Length).TrimStart('\', '/').Replace('\', '/') }
            }
            $tested = if ($t.PSObject.Properties['test']) { [bool]$t.test } else { $true }
            $features = @()
            if ($t.PSObject.Properties['required-features']) { $features = @($t.'required-features' | Where-Object { $_ } | ForEach-Object { [string]$_ }) }
            $targets += @{ Name = [string]$t.name; Kinds = $kinds; Doctest = [bool]$t.doctest; SrcPath = $src; Test = $tested; RequiredFeatures = $features }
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

# C24.18: loads the C# that tells Rust code from strings, comments and char literals.
function Import-RustScan {
    if ('SvapnaRustScan' -as [type]) { return }
    Add-Type -Language CSharp -TypeDefinition @'
using System;
public static class SvapnaRustScan {
    static bool Ident(char c) { return char.IsLetterOrDigit(c) || c == '_'; }
    static void Blank(char[] m, int from, int to) { for (int k = from; k < to; k++) m[k] = ' '; }
    public static string Mask(string t) {
        char[] m = t.ToCharArray();
        int n = t.Length, i = 0;
        while (i < n) {
            char c = t[i];
            char d = i + 1 < n ? t[i + 1] : '\0';
            char e = i + 2 < n ? t[i + 2] : '\0';
            if (c == '/' && d == '/') {
                int end = i;
                while (end < n && t[end] != '\n') end++;
                Blank(m, i, end);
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
                Blank(m, i, j);
                i = j;
                continue;
            }
            if (c == '"') {
                int j = i + 1;
                while (j < n && t[j] != '"') j += t[j] == '\\' ? 2 : 1;
                if (j >= n) return null;
                Blank(m, i + 1, j);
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
                    Blank(m, j + 1, k);
                    i = k + close.Length;
                    continue;
                }
            }
            if (c == '\'') {
                if (d == '\\') {
                    int k = i + 3 < n ? t.IndexOf('\'', i + 3) : -1;
                    if (k < 0 || k - i > 12) return null;
                    Blank(m, i, k + 1);
                    i = k + 1;
                    continue;
                }
                if (d != '\'' && d != '\0' && e == '\'') { Blank(m, i, i + 3); i += 3; continue; }
                if (char.IsHighSurrogate(d) && i + 3 < n && t[i + 3] == '\'') { Blank(m, i, i + 4); i += 4; continue; }
            }
            i++;
        }
        return new string(m);
    }
    public static bool Balanced(string m) {
        int depth = 0;
        foreach (char c in m) {
            if (c == '{') depth++;
            else if (c == '}' && --depth < 0) return false;
        }
        return depth == 0;
    }
    public static int Depth(string m, int pos) {
        int depth = 0;
        for (int k = 0; k < pos; k++) { if (m[k] == '{') depth++; else if (m[k] == '}') depth--; }
        return depth;
    }
}
'@
}

# C24.18: $Rel joined to the repo-relative folder $Dir, with . and .. resolved; $null when it is absolute, escapes or leaves the repo.
function Join-RepoPath([string]$Dir, [string]$Rel) {
    if ($Rel -match '^([A-Za-z]:|[\\/])' -or $Rel.Contains('\')) { return $null }
    $parts = New-Object System.Collections.Generic.List[string]
    foreach ($seg in @(("$Dir/$Rel") -split '/')) {
        if ($seg -eq '' -or $seg -eq '.') { continue }
        if ($seg -eq '..') {
            if ($parts.Count -eq 0) { return $null }
            $parts.RemoveAt($parts.Count - 1)
        }
        else { $parts.Add($seg) }
    }
    if ($parts.Count -eq 0) { return $null }
    return ($parts -join '/')
}

# C24.18: @{ Files = every file the module tree of the target rooted at $RootPath reaches; Error = why the target is unmappable, or '' }. $Reader returns a repo-relative file's text, or $null when there is no such file.
function Get-TargetFiles([string]$RootPath, [scriptblock]$Reader) {
    Import-RustScan
    $modRe = '(?<attrs>(?:#\s*\[[^\]]*\]\s*)*)(?:pub\s*(?:\([^)]*\)\s*)?)?(?:unsafe\s+)?(?<![A-Za-z0-9_])(?<kw>mod)\s+(?:r#)?(?<name>[A-Za-z_][A-Za-z0-9_]*)\s*(?<end>[;{])'
    $incRe = '(?<![A-Za-z0-9_])(?<mac>include(?:_str|_bytes)?)\s*!\s*\(\s*"(?<lit>[^"]*)"\s*,?\s*\)'
    $pathRe = '#\s*\[\s*path\s*=\s*"(?<lit>[^"]*)"\s*\]'
    $files = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    $seen = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    $queue = New-Object System.Collections.Generic.Queue[object]
    $fail = { param($Why) @{ Files = @(); Error = $Why } }
    if (-not $RootPath) { return (& $fail 'no source path inside the workspace') }
    $queue.Enqueue(@{ Path = $RootPath; ModRs = $true; Included = $false })
    while ($queue.Count -gt 0) {
        $item = $queue.Dequeue()
        if (-not $seen.Add("$($item.Path)|$($item.ModRs)|$($item.Included)")) { continue }
        $text = & $Reader $item.Path
        if ($null -eq $text) { return (& $fail "$($item.Path) does not exist") }
        [void]$files.Add($item.Path)
        $text = [string]$text
        $mask = [SvapnaRustScan]::Mask($text)
        if ($null -eq $mask -or -not [SvapnaRustScan]::Balanced($mask)) { return (& $fail "$($item.Path): code could not be told from strings and comments") }
        $slash = $item.Path.LastIndexOf('/')
        $dir = if ($slash -ge 0) { $item.Path.Substring(0, $slash) } else { '' }
        $childDir = if ($item.ModRs) { $dir } else { $item.Path.Substring(0, $item.Path.Length - 3) }
        foreach ($m in [regex]::Matches($mask, $modRe)) {
            if ($m.Groups['end'].Value -ceq '{') { continue }
            $name = $m.Groups['name'].Value
            if ($item.Included) { return (& $fail "$($item.Path) is included with include! and declares the file module $name") }
            if ([SvapnaRustScan]::Depth($mask, $m.Groups['kw'].Index) -ne 0) { return (& $fail "$($item.Path) declares the file module $name inside a block") }
            $attrs = $m.Groups['attrs']
            $paths = @([regex]::Matches($attrs.Value, $pathRe))
            if (@([regex]::Matches($attrs.Value, '\bpath\b')).Count -ne $paths.Count -or $paths.Count -gt 1) { return (& $fail "$($item.Path): mod $name has a path attribute the walk cannot read") }
            if ($paths.Count -eq 1) {
                $g = $paths[0].Groups['lit']
                $lit = $text.Substring($attrs.Index + $g.Index, $g.Length)
                $target = Join-RepoPath $dir $lit
                if ($null -eq $target -or $null -eq (& $Reader $target)) { return (& $fail "$($item.Path): #[path = `"$lit`"] on mod $name resolves to no file") }
                $queue.Enqueue(@{ Path = $target; ModRs = $true; Included = $false })
                continue
            }
            $found = 0
            foreach ($cand in @(@{ Path = "$childDir/$name.rs"; ModRs = $false }, @{ Path = "$childDir/$name/mod.rs"; ModRs = $true })) {
                $cp = $cand.Path.TrimStart('/')
                if ($null -ne (& $Reader $cp)) { $found++; $queue.Enqueue(@{ Path = $cp; ModRs = $cand.ModRs; Included = $false }) }
            }
            if ($found -eq 0) { return (& $fail "$($item.Path): mod $name resolves to no file") }
        }
        if (@([regex]::Matches($mask, '(?<![A-Za-z0-9_])include(?:_str|_bytes)?\s*!')).Count -ne @([regex]::Matches($mask, $incRe)).Count) { return (& $fail "$($item.Path): an include macro without a plain string literal") }
        foreach ($m in [regex]::Matches($mask, $incRe)) {
            $g = $m.Groups['lit']
            $lit = $text.Substring($g.Index, $g.Length)
            $target = Join-RepoPath $dir $lit
            if ($null -eq $target -or $null -eq (& $Reader $target)) { return (& $fail "$($item.Path): $($m.Groups['mac'].Value)!(`"$lit`") reaches no file") }
            if ($m.Groups['mac'].Value -ceq 'include' -and $target -cmatch '\.rs$') { $queue.Enqueue(@{ Path = $target; ModRs = $true; Included = $true }) }
            else { [void]$files.Add($target) }
        }
        # Matching is textual: a declaration or include in a comment or string only adds the files it names.
        foreach ($m in [regex]::Matches($text, $modRe)) {
            if ($mask[$m.Groups['kw'].Index] -ceq 'm' -or $m.Groups['end'].Value -ceq '{') { continue }
            $name = $m.Groups['name'].Value
            $lits = @([regex]::Matches($m.Groups['attrs'].Value, $pathRe) | ForEach-Object { Join-RepoPath $dir $_.Groups['lit'].Value })
            foreach ($cp in @($lits + @("$childDir/$name.rs".TrimStart('/'), "$childDir/$name/mod.rs".TrimStart('/')))) {
                if ($cp -and $null -ne (& $Reader $cp)) { [void]$files.Add($cp) }
            }
        }
        foreach ($m in [regex]::Matches($text, $incRe)) {
            if ($mask[$m.Index] -ceq 'i') { continue }
            $cp = Join-RepoPath $dir $m.Groups['lit'].Value
            if ($cp -and $null -ne (& $Reader $cp)) { [void]$files.Add($cp) }
        }
    }
    return @{ Files = @($files | Sort-Object); Error = '' }
}

# C24.18: walks every target of every workspace crate. Returns @{ Reach = path -> @(@{ Crate; Target; Kinds }); Unmappable = 'crate/target: why' lines; Helpers; Scanners }.
function Get-TestFileMap($Crates, [scriptblock]$Reader, $Helpers, $Scanners) {
    $reach = @{}
    $bad = New-Object System.Collections.Generic.List[string]
    $cache = @{}
    $dirs = @{}
    foreach ($c in @($Crates)) { $dirs[$c.Name] = [string]$c.Dir }
    $read = { param([string]$P) if (-not $cache.ContainsKey($P)) { $cache[$P] = & $Reader $P }; $cache[$P] }.GetNewClosure()
    foreach ($c in @($Crates)) {
        foreach ($t in @($c.Targets)) {
            $src = if ($t.ContainsKey('SrcPath')) { $t.SrcPath } else { $null }
            try { $r = Get-TargetFiles $src $read }
            catch { $r = @{ Files = @(); Error = "the walk failed: $($_.Exception.Message)" } }
            if ($r.Error) { $bad.Add("$($c.Name)/$($t.Name): $($r.Error)"); continue }
            foreach ($f in @($r.Files)) {
                if (-not $reach.ContainsKey($f)) { $reach[$f] = New-Object System.Collections.Generic.List[object] }
                $reach[$f].Add(@{ Crate = $c.Name; Target = $t.Name; Kinds = @($t.Kinds) })
            }
        }
    }
    return @{ Reach = $reach; Unmappable = $bad.ToArray(); Helpers = $Helpers; Scanners = $Scanners; Texts = $cache; Dirs = $dirs }
}

# C24.19: a Cargo.lock as @{ Version; Outside = the text outside [[package]] entries; Entries = key -> @{ Name; Version; Source; Deps; Text } }; throws when it cannot be read.
function ConvertFrom-CargoLock([string]$Text) {
    $lines = @($Text.Replace("`r`n", "`n").Split([char]10))
    $outside = New-Object System.Collections.Generic.List[string]
    $blocks = New-Object System.Collections.Generic.List[object]
    $cur = $null
    foreach ($l in $lines) {
        if ($l -cmatch '^\s*\[') {
            if ($l.Trim() -ceq '[[package]]') { $cur = New-Object System.Collections.Generic.List[string]; $blocks.Add($cur); continue }
            $cur = $null
        }
        if ($null -ne $cur) { $cur.Add($l) } else { $outside.Add($l) }
    }
    $outsideText = ($outside -join "`n").Trim()
    $v = [regex]::Match($outsideText, '(?m)^version\s*=\s*(\d+)\s*$')
    if (-not $v.Success -or @('3', '4') -notcontains $v.Groups[1].Value) { throw 'unknown lock file version' }
    $entries = New-Object 'System.Collections.Generic.Dictionary[string,object]' ([System.StringComparer]::Ordinal)
    $byName = New-Object 'System.Collections.Generic.Dictionary[string,object]' ([System.StringComparer]::Ordinal)
    foreach ($b in $blocks) {
        $text = ($b -join "`n").Trim()
        $e = @{ Name = $null; Version = $null; Source = ''; Deps = @(); Text = $text }
        $inDeps = $false
        foreach ($l in @($text.Split([char]10))) {
            $t = $l.Trim()
            if ($inDeps) {
                if ($t -ceq ']') { $inDeps = $false }
                elseif ($t -cmatch '^"([^"]+)",?$') { $e.Deps += $Matches[1] }
                else { throw "unexpected dependency line '$t'" }
                continue
            }
            if ($t -eq '') { continue }
            if ($t -cmatch '^(name|version|source|checksum)\s*=\s*"([^"]*)"$') {
                if ($Matches[1] -ceq 'name') { $e.Name = $Matches[2] }
                elseif ($Matches[1] -ceq 'version') { $e.Version = $Matches[2] }
                elseif ($Matches[1] -ceq 'source') { $e.Source = $Matches[2] }
            }
            elseif ($t -cmatch '^dependencies\s*=\s*\[$') { $inDeps = $true }
            elseif ($t -cmatch '^dependencies\s*=\s*\[\s*\]$') { }
            else { throw "unexpected line '$t' in a [[package]] entry" }
        }
        if ($inDeps -or -not $e.Name -or -not $e.Version) { throw 'a [[package]] entry without a name, a version or a closed dependency list' }
        $key = "$($e.Name) $($e.Version) $($e.Source)"
        if ($entries.ContainsKey($key)) { throw "two [[package]] entries for $key" }
        $entries[$key] = $e
        if (-not $byName.ContainsKey($e.Name)) { $byName[$e.Name] = New-Object System.Collections.Generic.List[string] }
        $byName[$e.Name].Add($key)
    }
    return @{ Version = $v.Groups[1].Value; Outside = $outsideText; Entries = $entries; ByName = $byName }
}

# C24.19: the one entry key a dependency reference ("name", "name version" or "name version (source)") names; throws otherwise.
function Resolve-LockRef($Lock, [string]$Ref) {
    if ($Ref -cnotmatch '^(\S+)(?: (\S+)(?: \((.+)\))?)?$') { throw "unreadable dependency reference '$Ref'" }
    $name = $Matches[1]
    $version = $Matches[2]
    $source = $Matches[3]
    $hits = @()
    if ($Lock.ByName.ContainsKey($name)) {
        $hits = @($Lock.ByName[$name] | Where-Object {
                $e = $Lock.Entries[$_]
                (-not $version -or $e.Version -ceq $version) -and (-not $source -or $e.Source -ceq $source)
            })
    }
    if ($hits.Count -ne 1) { throw "the dependency reference '$Ref' names $($hits.Count) entries" }
    return $hits[0]
}

# C24.19: @{ All = why everything is tested, or ''; Crates = the members whose own entry or transitive dependencies changed }; $BaseText or $HeadText $null means unreadable.
function Get-LockAffected([string]$BaseText, [string]$HeadText, [string[]]$Members) {
    if ($null -eq $BaseText -or $null -eq $HeadText -or $BaseText -eq '' -or $HeadText -eq '') { return @{ All = 'a lock file could not be read'; Crates = @() } }
    try {
        $base = ConvertFrom-CargoLock $BaseText
        $head = ConvertFrom-CargoLock $HeadText
        if ($base.Outside -cne $head.Outside) { return @{ All = 'it changed outside its [[package]] entries'; Crates = @() } }
        $affected = New-Object System.Collections.Generic.HashSet[string]
        foreach ($side in @(@{ Lock = $head; Other = $base }, @{ Lock = $base; Other = $head })) {
            $lock = $side.Lock
            $changed = New-Object System.Collections.Generic.HashSet[string]
            foreach ($k in @($lock.Entries.Keys)) {
                if (-not $side.Other.Entries.ContainsKey($k) -or $side.Other.Entries[$k].Text -cne $lock.Entries[$k].Text) { [void]$changed.Add($k) }
            }
            $edges = New-Object 'System.Collections.Generic.Dictionary[string,object]' ([System.StringComparer]::Ordinal)
            foreach ($k in @($lock.Entries.Keys)) { $edges[$k] = @($lock.Entries[$k].Deps | ForEach-Object { Resolve-LockRef $lock $_ }) }
            foreach ($k in @($lock.Entries.Keys)) {
                $e = $lock.Entries[$k]
                if ($e.Source -or @($Members) -cnotcontains $e.Name) { continue }
                $seen = New-Object System.Collections.Generic.HashSet[string]
                $queue = New-Object System.Collections.Generic.Queue[string]
                [void]$seen.Add($k)
                $queue.Enqueue($k)
                while ($queue.Count -gt 0) {
                    $n = $queue.Dequeue()
                    if ($changed.Contains($n)) { [void]$affected.Add($e.Name); break }
                    foreach ($d in @($edges[$n])) { if ($seen.Add($d)) { $queue.Enqueue($d) } }
                }
            }
        }
        return @{ All = ''; Crates = @($affected | Sort-Object) }
    }
    catch { return @{ All = "it could not be read ($($_.Exception.Message))"; Crates = @() } }
}

# C24.19: the root manifest without [workspace]'s members array, or $null when it has no [workspace] table or more than one members array.
function Remove-WorkspaceMembers([string]$Text) {
    $t = $Text.Replace("`r`n", "`n")
    $ws = [regex]::Match($t, '(?m)^\[workspace\][ \t]*(#[^\n]*)?$')
    if (-not $ws.Success) { return $null }
    $start = $ws.Index + $ws.Length
    $next = [regex]::Match($t.Substring($start), '(?m)^[ \t]*\[')
    $end = if ($next.Success) { $start + $next.Index } else { $t.Length }
    $members = [regex]::Matches($t.Substring($start, $end - $start), '(?m)^[ \t]*members[ \t]*=[ \t]*\[[^\]]*\][ \t]*(#[^\n]*)?\n?')
    if ($members.Count -gt 1) { return $null }
    if ($members.Count -eq 0) { return $t }
    return $t.Remove($start + $members[0].Index, $members[0].Length)
}

# C24.19: whether the root manifest changed only in [workspace]'s members array.
function Test-RootManifestMembersOnly([string]$BaseText, [string]$HeadText) {
    if (-not $BaseText -or -not $HeadText) { return $false }
    $a = Remove-WorkspaceMembers $BaseText
    $b = Remove-WorkspaceMembers $HeadText
    return ($null -ne $a -and $null -ne $b -and $a -ceq $b)
}

# C24.17: @{ Sha; Why }: HEAD's first parent when HEAD is GitHub's merge of $HeadSha (exactly two parents, the second $HeadSha), otherwise $BaseSha.
function Get-RealBase([string]$BaseSha, [string]$HeadSha, [string[]]$Parents) {
    $short = { param($s) if ($s.Length -gt 12) { $s.Substring(0, 12) } else { $s } }
    $p = @($Parents | Where-Object { $_ })
    if (-not $HeadSha) { return @{ Sha = $BaseSha; Why = 'the passed base: no pull request head commit was given' } }
    if ($p.Count -ne 2) { return @{ Sha = $BaseSha; Why = "the passed base: HEAD has $($p.Count) parent$(if ($p.Count -ne 1) { 's' }), so it is not GitHub's merge commit" } }
    if ($p[1] -cne $HeadSha) { return @{ Sha = $BaseSha; Why = "the passed base: HEAD's second parent $(& $short $p[1]) is not the pull request head $(& $short $HeadSha)" } }
    return @{ Sha = $p[0]; Why = "HEAD^1: HEAD is GitHub's merge of the pull request head $(& $short $HeadSha) into $(& $short $p[0]), the base it was merged with (C24.17)" }
}

# C24.18, C24.21, C24.22, C24.26, C24.27: problems with the helper, scanner and static-scan lists, the heavy targets' static modules, the ts-rs exports, the daily tests' files and the test times' keys, from $Sources (repo-relative .rs path -> text); $Times $null skips the times.
function Get-TestMapRuleProblems($Crates, $Sources, $Helpers, $Scanners, $Daily = @{}, $Scans = @{}, [string[]]$Heavy = @(), $Times = $null) {
    $problems = New-Object System.Collections.Generic.List[string]
    $testsOf = @{}
    $targetsOf = @{}
    foreach ($c in @($Crates)) {
        $testsOf[$c.Name] = @($c.Targets | Where-Object { $_.Kinds -ccontains 'test' } | ForEach-Object { $_.Name })
        # C24.27: a time key names a target cargo test runs: a library, binary or integration test target.
        $targetsOf[$c.Name] = @(Get-TestableTargets $c | ForEach-Object { $_.Name })
    }
    foreach ($pair in @($Scans.Keys | Sort-Object)) {
        $crate, $target = $pair -split '/', 2
        if (@($Heavy) -cnotcontains $crate) { $problems.Add("the static scan list names $pair, whose crate is not heavy (C24.26)") }
        if (-not $testsOf.ContainsKey($crate) -or $testsOf[$crate] -cnotcontains $target) { $problems.Add("the static scan list names $pair, which is no test target (C24.26)") }
    }
    foreach ($c in @($Crates | Where-Object { @($Heavy) -ccontains $_.Name })) {
        $prefix = "$($c.Dir)tests/"
        foreach ($path in @($Sources.Keys | Where-Object { $_.StartsWith($prefix, [System.StringComparison]::Ordinal) } | Sort-Object)) {
            $text = [string]$Sources[$path]
            $rest = $path.Substring($prefix.Length)
            $target = if ($rest.Contains('/')) { $rest.Substring(0, $rest.IndexOf('/')) } else { $rest -replace '\.rs$', '' }
            foreach ($m in [regex]::Matches($text, '(?<![A-Za-z0-9_])mod\s+(?:r#)?([A-Za-z_][A-Za-z0-9_]*)\s*[;{]')) {
                $name = $m.Groups[1].Value
                if ($name -cnotmatch 'static') { continue }
                $pair = "$($c.Name)/$target"
                $listed = @()
                if ($Scans.ContainsKey($pair)) { $listed = @($Scans[$pair] | Where-Object { ([string]$_ -split '::')[-1] -ceq $name }) }
                if ($listed.Count -eq 0) { $problems.Add("${path} declares the module $name in the heavy target $pair, which the static scan list in scripts/ci.ps1 does not name (C24.26)") }
            }
        }
    }
    if ($null -ne $Times) {
        foreach ($key in @($Times.Keys | Sort-Object)) {
            $crate, $target = ([string]$key) -split '/', 2
            if (-not $targetsOf.ContainsKey($crate) -or $targetsOf[$crate] -cnotcontains $target) { $problems.Add("scripts/ci-test-times.json names $key, which is no test target (C24.27)") }
        }
    }
    foreach ($crate in @($Helpers.Keys | Sort-Object)) {
        foreach ($t in @($Helpers[$crate])) { if (-not $testsOf.ContainsKey($crate) -or $testsOf[$crate] -cnotcontains $t) { $problems.Add("the helper list names $crate/$t, which is no test target") } }
    }
    foreach ($crate in @($Scanners.Keys | Sort-Object)) {
        foreach ($t in @($Scanners[$crate].Keys | Sort-Object)) { if (-not $testsOf.ContainsKey($crate) -or $testsOf[$crate] -cnotcontains $t) { $problems.Add("the scanner list names $crate/$t, which is no test target") } }
    }
    foreach ($pair in @($Daily.Keys | Sort-Object)) {
        foreach ($file in @($Daily[$pair] | ForEach-Object { $_.File } | Sort-Object -Unique)) { if (-not $Sources.ContainsKey($file)) { $problems.Add("the daily tests of $pair name the file $file, which does not exist (C24.22)") } }
    }
    foreach ($path in @($Sources.Keys | Sort-Object)) {
        $text = [string]$Sources[$path]
        foreach ($m in [regex]::Matches($text, 'starts_with\(\s*"([A-Za-z0-9_-]+)-"\s*\)')) {
            $name = $m.Groups[1].Value.Replace('-', '_')
            foreach ($crate in @($testsOf.Keys | Sort-Object)) {
                $hit = @($testsOf[$crate] | Where-Object { $_.Replace('-', '_') -ceq $name })
                if ($hit.Count -gt 0 -and -not ($Helpers.ContainsKey($crate) -and @($Helpers[$crate]) -ccontains $hit[0])) { $problems.Add("${path} finds the test binary $crate/$($hit[0]) by name, but the helper list in scripts/ci.ps1 does not name it (C24.18)") }
            }
        }
        if (-not $path.StartsWith('crates/protocol/src/', [System.StringComparison]::Ordinal)) {
            $export = [regex]::Match($text, '\bts\s*\([^)\]]*\bexport(_to)?\b')
            if (-not $export.Success -and $text -cmatch '\bts_rs\b') { $export = [regex]::Match($text, '(::|\.)\s*export(_all)?(_to)?\s*\(') }
            if ($export.Success) { $problems.Add("${path} exports ts-rs bindings ($($export.Value)); only crates/protocol/src/ may (C24.21)") }
        }
    }
    return $problems.ToArray()
}

# C24.18, C24.21: runs with the lint checks.
function Test-TestMapRules {
    $all = $script:crates
    if ($null -eq $all) { $all = Get-WorkspaceCrates }
    if ($null -eq $all) { Stop-Ci 'cargo metadata failed, so the test-map rules cannot be checked.' }
    try { $paths = @(Get-GitRecords @('ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', '*.rs')) }
    catch { Stop-Ci $_.Exception.Message }
    $sources = @{}
    foreach ($p in $paths) {
        $full = Join-Path $root $p
        if (Test-Path -LiteralPath $full -PathType Leaf) { $sources[$p] = [System.IO.File]::ReadAllText($full) }
    }
    $times = $null
    $timesError = ''
    try { $times = Read-TestTimes (Join-Path $root 'scripts/ci-test-times.json') }
    catch { $timesError = "scripts/ci-test-times.json cannot be read: $($_.Exception.Message) (C24.27)" }
    $problems = @(Get-TestMapRuleProblems $all $sources $helperTargets $scannerTargets $dailyTests $staticScans $heavyCrates $times)
    if ($timesError) { $problems += $timesError }
    if ($problems.Count -gt 0) {
        $problems | ForEach-Object { Write-Host "  $_" }
        Stop-Ci 'the test-map rules failed (C24.18, C24.21, C24.22, C24.26, C24.27).'
    }
    Write-Host "test-map rules: OK ($($sources.Count) Rust files)."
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

# Launcher L13, LC3: whether the changed paths touch the installer; $null (no baseline) counts as changed (fail closed).
function Test-LauncherChange($Paths) {
    if ($null -eq $Paths) { return $true }
    $exact = @('scripts/build-installer.ps1', 'scripts/update-app.ps1', 'scripts/dev-app.ps1', 'scripts/tests/launcher-la2.ps1', 'app/src-tauri/tauri.conf.json', 'app/src-tauri/tauri.release.conf.json', 'Cargo.lock', 'app/package.json', 'app/pnpm-lock.yaml')
    foreach ($p in @($Paths)) {
        $q = "$p".Replace('\', '/')
        if ($exact -contains $q) { return $true }
        if ($q -like 'app/src-tauri/installer-*.nsh') { return $true }
    }
    return $false
}

# C24.35: the files the browser checker is made of; its own tests run when one changed.
function Test-CheckerChange([string[]]$Paths) {
    foreach ($p in @($Paths | Where-Object { $_ })) {
        if ($p -cmatch '^scripts/(tests/ui-[^/]+\.(mjs|json)|tests/ui-checks-pages/.+|package\.json|pnpm-lock\.yaml)$') { return $true }
    }
    return $false
}

# C24.35: whether a full run given $BaseCommit runs the checker's own tests: @{ Run; Why; Only }, Only the one test to run, if not all; any doubt runs them all.
function Get-CheckerTestsPlan([string]$BaseCommit) {
    if (-not $BaseCommit -or $BaseCommit -ceq 'none') { return @{ Run = $true; Why = 'no passing scheduled full run this week to compare with' } }
    $rev = Invoke-NativeUtf8 'git' @('rev-parse', '--verify', '--quiet', "$BaseCommit^{commit}")
    if ($rev.Code -ne 0) { return @{ Run = $true; Why = "fail closed: the baseline commit '$BaseCommit' is not available" } }
    try { $paths = @(Get-GitRecords @('diff', '--name-only', '-z', '--no-renames', '--no-ext-diff', $rev.Out.Trim(), 'HEAD', '--')) }
    catch { return @{ Run = $true; Why = "fail closed: the diff against '$BaseCommit' could not be computed ($($_.Exception.Message))" } }
    $hit = @($paths | Where-Object { Test-CheckerChange @($_) })
    if ($hit.Count -eq 1 -and $hit[0] -ceq 'scripts/tests/ui-shots.mjs') { return @{ Run = $true; Only = 'U4-56'; Why = "of the checker files only $($hit[0]) changed since $BaseCommit, and only U4-56 uses it (C24.35)" } }
    if ($hit.Count -gt 0) { return @{ Run = $true; Why = "checker files changed since ${BaseCommit}: $($hit -join ', ')" } }
    return @{ Run = $false; Why = "no checker file changed since $BaseCommit, which passed this week (C24.35)" }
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

# C24.18: a .rs file under a workspace crate's tests/ folder.
function Test-TestFilePath([string]$Path, $Crate) {
    ($Path -cmatch '\.rs$') -and $Path.StartsWith("$($Crate.Dir)tests/", [System.StringComparison]::Ordinal)
}

# C24.18: the scanner pairs ('crate/target') whose folders hold $Path.
function Get-ScannerPairs([string]$Path, $Scanners) {
    $pairs = @()
    if ($null -eq $Scanners) { return $pairs }
    foreach ($crate in @($Scanners.Keys | Sort-Object)) {
        foreach ($target in @($Scanners[$crate].Keys | Sort-Object)) {
            foreach ($folder in @($Scanners[$crate][$target])) {
                $hit = if (([string]$folder).Contains('*')) { $Path -like [string]$folder } else { $Path.StartsWith([string]$folder, [System.StringComparison]::OrdinalIgnoreCase) }
                if ($hit) { $pairs += "$crate/$target"; break }
            }
        }
    }
    return $pairs
}

# C24.33: the 'crate/target' pairs whose tests find the helper binary $Crate/$Helper by name: @{ Pairs; Error }, Error when they can't all be told.
function Get-HelperUsers([string]$Crate, [string]$Helper, $Map) {
    $users = New-Object System.Collections.Generic.HashSet[string]
    $seen = New-Object System.Collections.Generic.HashSet[string]
    $todo = New-Object System.Collections.Generic.Queue[string]
    $todo.Enqueue("$Crate/$Helper")
    [void]$seen.Add("$Crate/$Helper")
    while ($todo.Count -gt 0) {
        $pair = $todo.Dequeue()
        $c, $h = $pair -split '/', 2
        if ($null -eq $Map['Dirs'] -or -not $Map['Dirs'].ContainsKey($c)) { return @{ Pairs = @(); Error = "the folder of $c is unknown" } }
        $dir = [string]$Map['Dirs'][$c]
        # The lookup literal treats - and _ alike, as the test-map rules do.
        $literal = '"' + ([regex]::Escape($h) -replace '[-_]', '[-_]') + '-'
        $word = "(?<![A-Za-z0-9_])$([regex]::Escape($h))(?![A-Za-z0-9_])"
        $found = 0
        foreach ($file in @($Map['Reach'].Keys | Sort-Object)) {
            $text = if ($null -ne $Map['Texts']) { [string]$Map['Texts'][$file] } else { '' }
            if ($text -cnotmatch $literal -and -not ($file.StartsWith($dir, [System.StringComparison]::Ordinal) -and $text -cmatch $word)) { continue }
            foreach ($t in @($Map['Reach'][$file])) {
                $user = "$($t.Crate)/$($t.Target)"
                if ((@($t.Kinds) -join ',') -cne 'test') { return @{ Pairs = @(); Error = "$file, which finds $pair, is reached by the non-test target $user" } }
                if ($user -ceq $pair) { continue }
                $found++
                [void]$users.Add($user)
                # A user that is a helper itself brings its own users.
                if ($Map['Helpers'].ContainsKey($t.Crate) -and @($Map['Helpers'][$t.Crate]) -ccontains $t.Target -and $seen.Add($user)) { $todo.Enqueue($user) }
            }
        }
        if ($found -eq 0) { return @{ Pairs = @(); Error = "no test that finds $pair was found" } }
    }
    return @{ Pairs = @($users | Sort-Object); Error = '' }
}

# C24.18, C24.33: what a changed test file selects: @{ Crates = crates that count as changed; Pairs = 'crate/target' pairs; Why }.
function Resolve-TestFile([string]$Path, [string]$Status, $Crate, $Map) {
    $whole = { param($Why, $More = @()) @{ Crates = @(@($Crate.Name) + @($More) | Sort-Object -Unique); Pairs = @(); Why = $Why } }
    $bad = @($Map['Unmappable'] | Where-Object { $_ })
    if ($bad.Count -gt 0) { return (& $whole "the test-file map is incomplete ($($bad[0]))") }
    if ($Status -ceq 'D') { return (& $whole 'deleted test file') }
    $hits = @()
    if ($null -ne $Map['Reach'] -and $Map['Reach'].ContainsKey($Path)) { $hits = @($Map['Reach'][$Path]) }
    if ($hits.Count -eq 0) { return (& $whole 'test file reached by no target') }
    $other = @($hits | Where-Object { (@($_.Kinds) -join ',') -cne 'test' })
    if ($other.Count -gt 0) { return (& $whole "test file reached by the non-test target $($other[0].Crate)/$($other[0].Target)") }
    $helpers = if ($null -ne $Map['Helpers']) { $Map['Helpers'] } else { @{} }
    $inHelper = @($hits | Where-Object { $helpers.ContainsKey($_.Crate) -and @($helpers[$_.Crate]) -ccontains $_.Target })
    $pairs = @($hits | ForEach-Object { "$($_.Crate)/$($_.Target)" })
    foreach ($h in $inHelper) {
        $users = Get-HelperUsers $h.Crate $h.Target $Map
        if ($users.Error) { return (& $whole "test file in the tree of the helper $($h.Crate)/$($h.Target): $($users.Error)" @($inHelper | ForEach-Object { $_.Crate })) }
        $pairs += @($users.Pairs)
    }
    if ($inHelper.Count -gt 0) { return @{ Crates = @(); Pairs = @($pairs | Sort-Object -Unique); Why = "test file in the tree of the helper $($inHelper[0].Crate)/$($inHelper[0].Target)" } }
    return @{ Crates = @(); Pairs = @($pairs | Sort-Object -Unique); Why = 'test file' }
}

# A value is the first file that needs the group (for the summary), or $null; $Map is Get-TestFileMap's result and $Deps @{ Lock = Get-LockAffected's result; RootManifestMembersOnly }, either $null to fall back to whole crates and running everything; $Heavy names the heavy crates (C24.26).
function Get-Selection($Records, $Crates, $Map = $null, $Deps = $null, [string[]]$Heavy = @()) {
    $s = @{ All = $null; Docs = $null; Rust = $null; Fmt = $null; Prettier = $null; Frontend = $null; Types = $null; CargoDeps = $null; NpmDeps = $null; Fixtures = $null
        TestAll = $null; ClippyCrates = @(); TestScopes = @{}; TestPairs = @(); StaticScans = $null; Judge = $null; Devtools = $null; App = $null; Lint = $null; ScriptCases = $null; TestNotes = @() }
    $want = { param($Key, $Why) if ($null -eq $s[$Key]) { $s[$Key] = $Why } }
    $direct = @()
    $whole = @()
    $pairs = @()
    $scanners = if ($null -ne $Map) { $Map['Scanners'] } else { $null }
    foreach ($r in @($Records)) {
        $p = $r.Path
        if ($r.Class -eq 'ci') { & $want 'ScriptCases' "CI script change: $p" }
        # P1.3 F3: the fixture check scans every file under a fixtures/ folder.
        if ($p -match '(^|/)fixtures/') { & $want 'Fixtures' "fixture change: $p" }
        if ($r.Status -cnotmatch '^[AMDT]$') { & $want 'All' "change of unexpected kind '$($r.Status)': $p"; continue }
        if ($r.FormatOnly -eq 'rustfmt') { & $want 'Fmt' "formatting-only change: $p"; continue }
        # C24.3a: the lint policy and static checks read source as text.
        if ($r.FormatOnly -eq 'comments') { & $want 'Fmt' "comment-only change: $p"; & $want 'Lint' "comment-only change: $p"; continue }
        if ($r.FormatOnly -eq 'prettier') { & $want 'Prettier' "formatting-only change: $p"; continue }
        # C24.26, Q67: any other changed .rs file anywhere in the repo, deleted ones included, runs the static scans of the heavy targets.
        if ($p -cmatch '\.rs$') { & $want 'StaticScans' "Rust file change: $p" }
        # C24.18 (Paril, 11 Dec): formatting-only and comment-only changes select no scanner; the daily full run covers them.
        $scan = @(Get-ScannerPairs $p $scanners)
        if ($scan.Count -gt 0) { $pairs += $scan; & $want 'Rust' "file a scanner test reads: $p" }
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
                    $rel = if ($null -ne $c) { $p.Substring($c.Dir.Length) } else { '' }
                    if ($null -eq $c) { & $want 'TestAll' "Rust-class file outside every workspace crate: $p" }
                    elseif (Test-TestFilePath $p $c) {
                        # C24.26: the fail-closed cases of C24.18 select every target of their crate, heavy or not.
                        $t = if ($null -ne $Map) { Resolve-TestFile $p $r.Status $c $Map } else { @{ Crates = @($c.Name); Pairs = @() } }
                        $direct += @($t.Crates)
                        $whole += @($t.Crates)
                        $pairs += @($t.Pairs)
                        # C24.33: the summary says why a test file selects more than its own targets.
                        if ($t['Why'] -and $t['Why'] -cne 'test file') { $s.TestNotes += "$p is a $($t['Why'])" }
                    }
                    elseif ($rel -cmatch '^tests/') {
                        # C24.26, Q66: other files under tests/<name>/, <name> an integration target's name matched case-sensitively, select that target; anywhere else under tests/ every target of the crate.
                        $own = $null
                        if ($rel -cmatch '^tests/([^/]+)/') {
                            $folder = $Matches[1]
                            $own = @($c.Targets | Where-Object { $_.Kinds -ccontains 'test' -and $_.Name -ceq $folder }) | Select-Object -First 1
                        }
                        # Q65: one in a helper's folder follows the helper rule of C24.18: its crate counts as changed and runs every target.
                        $helperMap = if ($null -ne $Map -and $null -ne $Map['Helpers']) { $Map['Helpers'] } else { @{} }
                        if ($null -ne $own -and $helperMap.ContainsKey($c.Name) -and @($helperMap[$c.Name]) -ccontains $own.Name) {
                            $direct += $c.Name
                            $whole += $c.Name
                        }
                        elseif ($null -ne $own) { $pairs += "$($c.Name)/$($own.Name)" }
                        else { $whole += $c.Name }
                    }
                    else {
                        $direct += $c.Name
                        # C24.26 (Paril, 24 Dec): a member whose own Cargo.toml changed runs all its targets.
                        if ($rel -ceq 'Cargo.toml') { $whole += $c.Name }
                    }
                }
            }
            'frontend' {
                & $want 'Frontend' "frontend change: $p"
                if ($p -cmatch '^app/src/generated/') { & $want 'Types' "cross-language change: $p" }
                if ($p -cmatch '^app/(package\.json|pnpm-lock\.yaml|pnpm-workspace\.yaml)$') { & $want 'NpmDeps' "dependency change: $p" }
            }
            'ci' {
                if ($p -ceq 'scripts/check-lint-policy.ps1') { & $want 'Lint' "lint check change: $p" }
                if ($p -cmatch '^scripts/(package\.json|pnpm-lock\.yaml)$') { & $want 'NpmDeps' "dependency change: $p" }
                if ($p -ceq 'scripts/check-fixtures.ps1') { & $want 'Fixtures' "fixture check change: $p" }
                if ($p -ceq 'scripts/gen-types.ps1') { & $want 'Types' "type generator change: $p" }
                # Q72: the test-map rules check the time table.
                if ($p -ceq 'scripts/ci-test-times.json') { & $want 'Lint' "test time table change: $p" }
            }
            # C24.26: the judge results check and every svapna-judge-eval target.
            'judge' {
                & $want 'Judge' "judge evaluation data change: $p"
                if ($null -eq $Crates) { & $want 'TestAll' 'cargo metadata failed, so every crate is tested' }
                else { $whole += 'svapna-judge-eval' }
                # Claude C6 M1: the build reads the results files for the list of measured models.
                if ($null -ne $Crates -and $p -cmatch '^evals/judge/results') { $whole += @('svapna-judge', 'svapna-daemon') }
            }
            'gitignore' { }
            # C24.19: cargo deny and the lint and purity checks always; tests only for the members the change reaches.
            'dependencies' {
                & $want 'CargoDeps' "dependency change: $p"
                & $want 'Lint' "dependency change: $p"
                if ($p -ceq 'Cargo.lock') {
                    $lock = if ($null -ne $Deps) { $Deps['Lock'] } else { $null }
                    $lockCrates = @()
                    if ($null -ne $lock) { $lockCrates = @($lock['Crates'] | Where-Object { $_ }) }
                    if ($null -eq $lock) { & $want 'All' "workspace-wide change: $p (the lock files were not compared)" }
                    elseif ($lock['All']) { & $want 'All' "workspace-wide change: $p ($($lock['All']))" }
                    elseif ($lockCrates.Count -gt 0) {
                        & $want 'Rust' "Cargo.lock changes what $($lockCrates -join ', ') build$(if ($lockCrates.Count -eq 1) { 's' }) with"
                        $direct += $lockCrates
                        # C24.26 (Paril, 24 Dec): a dependency update can break code nobody edited.
                        $whole += $lockCrates
                        if ($null -eq $Crates) { & $want 'TestAll' 'cargo metadata failed, so every crate is tested' }
                        else {
                            $users = @(Get-WithDependents @('svapna-protocol') $Crates)
                            $hit = @($lockCrates | Where-Object { $users -ccontains $_ })
                            if ($hit.Count -gt 0) { & $want 'Types' "Cargo.lock changes what $($hit[0]) builds with"; & $want 'Frontend' "Cargo.lock changes what $($hit[0]) builds with" }
                        }
                    }
                }
                elseif ($null -eq $Deps -or -not $Deps['RootManifestMembersOnly']) { & $want 'All' "workspace-wide change: $p" }
            }
            'workspace-wide' { & $want 'All' "workspace-wide change: $p" }
            default { & $want 'All' "unclassified change: $p" }
        }
    }
    if ($null -ne $s.TestAll) {
        & $want 'Devtools' $s.TestAll
        & $want 'App' $s.TestAll
        & $want 'ScriptCases' $s.TestAll
        return $s
    }
    $names = @($direct | Sort-Object -Unique)
    if ($names.Count -gt 0) {
        $s.ClippyCrates = @(Get-WithDependents $names $Crates)
        # C24.2a: the devtools clippy pass and the debug app build run only for the crates they build.
        if ($s.ClippyCrates -ccontains 'svapna-provider') { & $want 'Devtools' "svapna-provider is changed or depends on a changed crate ($($names -join ', '))" }
        if (@(Get-WithDependents $names $Crates 'NormalDeps') -ccontains 'svapna-app') { & $want 'App' "svapna-app is changed or depends on a changed crate through normal or build dependencies ($($names -join ', '))" }
    }
    # C24.26: 'all' runs every target of the crate, 'unit' its library and binary targets only.
    foreach ($n in @($s.ClippyCrates)) {
        $s.TestScopes[$n] = if (($names -ccontains $n) -and (@($Heavy) -cnotcontains $n)) { 'all' } else { 'unit' }
    }
    foreach ($n in @($whole | Sort-Object -Unique)) { $s.TestScopes[$n] = 'all' }
    $s.TestPairs = @($pairs | Sort-Object -Unique)
    if ($s.TestScopes.ContainsKey('svapna-provider')) { & $want 'Devtools' 'every svapna-provider target is selected' }
    # C24.18: a2_devtools compiles only with the devtools feature.
    $provider = @($s.TestPairs | Where-Object { $_.StartsWith('svapna-provider/', [System.StringComparison]::Ordinal) })
    if ($provider.Count -gt 0) { & $want 'Devtools' "the test target $($provider[0]) is selected" }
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
    # C24.34: the static checks' cases that test only the CI scripts and the workflow.
    & $pick 'scriptCases' @($a, (& $g 'ScriptCases')) 'no CI script, hook or workflow change; the daily full run has them (C24.34)'
    & $pick 'npm' @($a, (& $g 'NpmDeps')) 'no change to a package.json or pnpm-lock.yaml of app/ or scripts/'
    $plan['audit'] = $plan['npm']
    $plan['licences'] = $plan['npm']
    & $pick 'prettier' @($a, (& $g 'Frontend'), (& $g 'Prettier')) 'no frontend change'
    & $pick 'frontend' @($a, (& $g 'Frontend')) 'no frontend change (other than formatting only)'
    & $pick 'fmt' @($a, (& $g 'Rust'), (& $g 'Fmt')) 'no Rust change'
    & $pick 'rust' @($a, (& $g 'Rust')) 'no Rust change (other than formatting or comments only)'
    & $pick 'judge' @($a, (& $g 'Rust'), (& $g 'Judge')) 'no Rust change (other than formatting or comments only) and no change under evals/judge/'
    & $pick 'tests' @($a, (& $g 'Rust'), (& $g 'Judge'), (& $g 'StaticScans')) 'no Rust change (other than formatting or comments only) and no change under evals/judge/'
    & $pick 'types' @($a, (& $g 'Types')) 'no change under crates/protocol/ or app/src/generated/'
    & $pick 'deny' @($a, (& $g 'CargoDeps')) 'no change to a Cargo.toml, Cargo.lock or deny.toml'
    if ($Mode -eq 'hook') { $plan['app'] = @{ Run = $false; Why = 'hook mode: no app build, CI builds it' } }
    elseif ($AppBuild -eq 'release') { $plan['app'] = @{ Run = $true; Why = 'the release build always runs (-AppBuild release)' } }
    else { & $pick 'app' @($a, (& $g 'App')) 'svapna-app is not changed and depends on no changed crate through normal or build dependencies (debug build, -AppBuild debug)' }
    & $pick 'devtools' @($a, (& $g 'Devtools')) 'svapna-provider is not changed and depends on no changed crate'
    # UI-4 BC1: not when changed mode fails closed, which would run it on a pull request.
    $plan['ui'] = @{ Run = ($Mode -eq 'full'); Why = 'the browser checks run in full mode only (UI-4 BC1)' }
    # C24.26: testScopes maps a crate to 'all' or 'unit', testPairs holds 'crate/target' pairs, testScans whether the static scans run; all three empty means the whole workspace.
    $plan['testScopes'] = @{}
    $plan['testPairs'] = @()
    $plan['testScans'] = $false
    $plan['clippyCrates'] = @()
    $plan['testWhy'] = $plan['tests'].Why
    if ($plan['tests'].Run -and -not $FullWhy -and -not $a) {
        $testAll = & $g 'TestAll'
        $scopes = & $g 'TestScopes'
        if ($null -eq $scopes) { $scopes = @{} }
        $pairSel = @(& $g 'TestPairs' | Where-Object { $_ })
        $scans = & $g 'StaticScans'
        $plan['clippyCrates'] = @(& $g 'ClippyCrates' | Where-Object { $_ })
        if ($testAll) { $plan['testWhy'] = "$($plan['tests'].Why); whole workspace: $testAll" }
        elseif ($scopes.Count -gt 0 -or $pairSel.Count -gt 0 -or $scans) {
            $plan['testScopes'] = $scopes
            $plan['testPairs'] = $pairSel
            $plan['testScans'] = [bool]$scans
            $parts = @()
            if ($scopes.Count -gt 0) { $parts += 'changed crates, all targets of light ones and library and binary targets of heavy ones and of dependents (C24.26)' }
            if ($pairSel.Count -gt 0) { $parts += "test targets the test-file map selects: $($pairSel -join ', ')" }
            if ($scans) { $parts += 'the static scans of the heavy targets' }
            $parts += @(& $g 'TestNotes' | Where-Object { $_ })
            $plan['testWhy'] = "$($plan['tests'].Why); $($parts -join '; ')"
        }
    }
    # M9b: the Tauri crate needs app/dist before any cargo build.
    if ($plan['frontend'].Run) { $plan['vite'] = $plan['frontend'] }
    elseif ($plan['rust'].Run -or $plan['app'].Run -or ($Mode -ne 'hook' -and ($plan['tests'].Run -or $plan['judge'].Run))) { $plan['vite'] = @{ Run = $true; Why = 'prerequisite: the Tauri crate needs app/dist before Rust compiles (M9b)' } }
    else { $plan['vite'] = @{ Run = $false; Why = 'no frontend change and nothing that compiles Rust' } }
    if ($Mode -eq 'hook') {
        $plan['pnpm'] = @{ Run = $false; Why = 'hook mode: uses the installed app/node_modules' }
        $plan['audit'] = @{ Run = $false; Why = 'hook mode: no network advisory check, CI runs it' }
        $plan['deny'] = @{ Run = $false; Why = 'hook mode: licences and advisories run in CI' }
        $plan['types'] = @{ Run = $false; Why = 'hook mode: CI checks the generated types (C24.13)' }
    }
    return $plan
}

function Get-AdvisoriesPlan {
    $why = 'advisories mode: only the advisory checks run'
    $plan = @{}
    foreach ($k in @('lint', 'fixtures', 'pnpm', 'static', 'scriptCases', 'npm', 'licences', 'prettier', 'frontend', 'vite', 'fmt', 'rust', 'judge', 'tests', 'devtools', 'types', 'app', 'ui')) {
        $plan[$k] = @{ Run = $false; Why = $why }
    }
    $plan['audit'] = @{ Run = $true; Why = 'advisories mode: new npm advisories surface without a diff' }
    $plan['deny'] = @{ Run = $true; Why = 'advisories mode: new RustSec advisories surface without a diff' }
    $plan['testScopes'] = @{}
    $plan['testPairs'] = @()
    $plan['testScans'] = $false
    $plan['clippyCrates'] = @()
    $plan['testWhy'] = $why
    return $plan
}

# C24.27: a machine after the first runs only its share of the tests, with the npm install and vite build its test build needs.
function Set-MachinePlan($Plan) {
    $why = "machine 1 runs it (machine $Machine of $Machines, C24.27)"
    foreach ($k in @('lint', 'fixtures', 'static', 'scriptCases', 'npm', 'audit', 'licences', 'prettier', 'frontend', 'fmt', 'rust', 'judge', 'devtools', 'types', 'deny', 'app', 'ui')) { $Plan[$k] = @{ Run = $false; Why = $why } }
    if ($Plan['tests'].Run) {
        $Plan['pnpm'] = @{ Run = $true; Why = 'prerequisite: vite build needs app/node_modules (C24.27)' }
        $Plan['vite'] = @{ Run = $true; Why = 'prerequisite: the Tauri crate needs app/dist before Rust compiles (M9b)' }
    }
    else {
        $Plan['pnpm'] = @{ Run = $false; Why = $why }
        $Plan['vite'] = @{ Run = $false; Why = $why }
    }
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

# ------------------------------------------------------- test runs (C24.20, C24.26, C24.27)

# C24.26: a changed heavy crate runs its library and binary targets, its static scans and the targets its changed test files select; every other member is light.
$heavyCrates = @('svapna-daemon', 'svapna-agent')

# C24.26: the modules inside heavy targets that read source as text, by 'crate/target'; any changed .rs file runs them, filtered by module path.
$staticScans = @{
    'svapna-daemon/m3_1' = @('s_static')
    'svapna-daemon/p2_5' = @('s_static')
    'svapna-daemon/o6' = @('h_statics')
    'svapna-daemon/p2_4' = @('s_static')
    'svapna-daemon/m4' = @('s_static')
    'svapna-daemon/o5' = @('statics')
    'svapna-agent/o2' = @('s_static')
    'svapna-agent/a3' = @('s_static')
}

# C24.27: a target missing from scripts/ci-test-times.json counts as 60 s; a run of static scans alone counts as ScanSeconds, since the table times whole targets.
$testShareRules = @{ DefaultSeconds = 60; ScanSeconds = 5; FirstMachineStart = 600; OneMachineAtMost = 900 }

# C24.22: single tests that run only in full mode, by 'crate/target', each with the file that defines it.
$dailyTests = @{
    'svapna-agent/p1_4' = @(
        @{ Name = 'perf_fsinfo::perf70_tag_query_only_for_reparse_points'; File = 'crates/agent/tests/p1_4/perf_fsinfo.rs' }
        @{ Name = 'perf_search::perf79_relative_path_only_on_match'; File = 'crates/agent/tests/p1_4/perf_search.rs' }
    )
    'svapna-agent/p2_2' = @(
        @{ Name = 'j_perf::perf14_exec_path_timeout'; File = 'crates/agent/tests/p2_2/j_perf.rs' }
        @{ Name = 'j_perf::perf14_store_timeout'; File = 'crates/agent/tests/p2_2/j_perf.rs' }
        @{ Name = 'j_perf::perf14_workspace_timeout'; File = 'crates/agent/tests/p2_2/j_perf.rs' }
        @{ Name = 'j_perf::perf15_cancel_latency'; File = 'crates/agent/tests/p2_2/j_perf.rs' }
        @{ Name = 'j_perf::perf16_large_output_drains'; File = 'crates/agent/tests/p2_2/j_perf.rs' }
        @{ Name = 'j_perf::perf17_exec_path_runs_once'; File = 'crates/agent/tests/p2_2/j_perf.rs' }
        @{ Name = 'perf_copy::seams::perf94_endless_growth_hits_the_deadline'; File = 'crates/agent/tests/p2_2/perf_copy.rs' }
        @{ Name = 'perf_copy::seams::perf97_cancel_mid_copy'; File = 'crates/agent/tests/p2_2/perf_copy.rs' }
        @{ Name = 'perf_copy::seams::perf98_deadline_mid_copy'; File = 'crates/agent/tests/p2_2/perf_copy.rs' }
        @{ Name = 'perf_dirs::perf111_a'; File = 'crates/agent/tests/p2_2/perf_dirs.rs' }
        @{ Name = 'perf_dirs::perf111_b_many_in_existing_folder'; File = 'crates/agent/tests/p2_2/perf_dirs.rs' }
        @{ Name = 'perf_dirs::seams::perf112_one_create_per_distinct_parent'; File = 'crates/agent/tests/p2_2/perf_dirs.rs' }
        @{ Name = 'perf_status::perf89_h'; File = 'crates/agent/tests/p2_2/perf_status.rs' }
        @{ Name = 'perf_status::seams::perf90_listings_and_metadata_counts'; File = 'crates/agent/tests/p2_2/perf_status.rs' }
        @{ Name = 'perf_status::seams::perf91_failed_listing_once'; File = 'crates/agent/tests/p2_2/perf_status.rs' }
        @{ Name = 'perf_status::seams::perf92_exact_parent_key'; File = 'crates/agent/tests/p2_2/perf_status.rs' }
        @{ Name = 'perf_walk::seams::perf84_matcher_before_entries_and_subfolders'; File = 'crates/agent/tests/p2_2/perf_walk.rs' }
        @{ Name = 'perf_walk::seams::perf85_no_gitignore_no_probe'; File = 'crates/agent/tests/p2_2/perf_walk.rs' }
        @{ Name = 'perf_walk::seams::perf85_probes_only_where_listed'; File = 'crates/agent/tests/p2_2/perf_walk.rs' }
        @{ Name = 'perf_walk::seams::perf86_one_listing_alive_in_a_deep_tree'; File = 'crates/agent/tests/p2_2/perf_walk.rs' }
    )
    'svapna-agent/p2_3' = @(
        @{ Name = 'i_perf::perf17_exec_path_only_without_registry_install'; File = 'crates/agent/tests/p2_3/i_perf.rs' }
        @{ Name = 'i_perf::perf18_live_detection_skips_exec_path'; File = 'crates/agent/tests/p2_3/i_perf.rs' }
    )
    'svapna-agent/perf_same' = @(
        @{ Name = 'rows::perf22_config_rows'; File = 'crates/agent/tests/perf_same/rows.rs' }
        @{ Name = 'rows::perf23_config_read_fails'; File = 'crates/agent/tests/perf_same/rows.rs' }
        @{ Name = 'rows::perf24_object_format_and_base'; File = 'crates/agent/tests/perf_same/rows.rs' }
        @{ Name = 'rows::perf25_shared_diff'; File = 'crates/agent/tests/perf_same/rows.rs' }
        @{ Name = 'rows::perf26_one_hash_object'; File = 'crates/agent/tests/perf_same/rows.rs' }
        @{ Name = 'rows::perf27_batched_commit_check'; File = 'crates/agent/tests/perf_same/rows.rs' }
        @{ Name = 'rows::perf28_version_once_per_operation'; File = 'crates/agent/tests/perf_same/rows.rs' }
        @{ Name = 'rows::perf29_calls_per_close'; File = 'crates/agent/tests/perf_same/rows.rs' }
    )
    'svapna-daemon/golden' = @(
        @{ Name = 'g_real::daily_t01_the_set_is_fixed_bytes'; File = 'crates/daemon/tests/golden/g_real.rs' }
        @{ Name = 'g_real::daily_t18_the_whole_recording_twice'; File = 'crates/daemon/tests/golden/g_real.rs' }
        @{ Name = 'g_real::daily_t24_the_whole_run_with_bait'; File = 'crates/daemon/tests/golden/g_real.rs' }
        @{ Name = 'g_real::daily_t24_the_whole_run_with_right_answers'; File = 'crates/daemon/tests/golden/g_real.rs' }
        @{ Name = 'h_live::daily_t28_a_provider_that_is_full'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t30_a_look_that_was_not_read'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t31_a_look_that_was_not_read'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t31_no_looks_after_an_unread_chat'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t30_a_trap_that_falls_in_the_first_look'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t30_stopped_once_and_cut_short'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t31_looks_that_find_too_little'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t31_more_looks_are_replayed'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t32_a_recording_that_cannot_be_written'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t33_a_model_that_learns_nothing'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t33_a_worse_prompt_is_caught'; File = 'crates/daemon/tests/golden/h_live.rs' }
        @{ Name = 'h_live::daily_t33_rubbish_with_traps'; File = 'crates/daemon/tests/golden/h_live.rs' }
    )
    'svapna-daemon/mcp2' = @(
        @{ Name = 'sign_in::s40_a_call'; File = 'crates/daemon/tests/mcp2/sign_in.rs' }
        @{ Name = 'sign_in::s40_a_lookup'; File = 'crates/daemon/tests/mcp2/sign_in.rs' }
        @{ Name = 'sign_in::s41_a_card_that_waited'; File = 'crates/daemon/tests/mcp2/sign_in.rs' }
        @{ Name = 'sign_in::s41_remembered_tools'; File = 'crates/daemon/tests/mcp2/sign_in.rs' }
        @{ Name = 'sign_in::s42_secrets'; File = 'crates/daemon/tests/mcp2/sign_in.rs' }
    )
    'svapna-daemon/perf_log' = @(
        @{ Name = 'a_workspace::perf01_prepare_line'; File = 'crates/daemon/tests/perf_log/a_workspace.rs' }
        @{ Name = 'a_workspace::perf02_close_lines'; File = 'crates/daemon/tests/perf_log/a_workspace.rs' }
        @{ Name = 'a_workspace::perf03_git_calls_edges'; File = 'crates/daemon/tests/perf_log/a_workspace.rs' }
        @{ Name = 'b_probe::perf04_probe_line'; File = 'crates/daemon/tests/perf_log/b_probe.rs' }
        @{ Name = 'c_model::perf06_fields_and_times'; File = 'crates/daemon/tests/perf_log/c_model.rs' }
        @{ Name = 'c_model::perf07_retries_and_edges'; File = 'crates/daemon/tests/perf_log/c_model.rs' }
        @{ Name = 'c_model::perf08_one_line_per_call'; File = 'crates/daemon/tests/perf_log/c_model.rs' }
        @{ Name = 'd_session::perf09_session_lines'; File = 'crates/daemon/tests/perf_log/d_session.rs' }
    )
    'svapna-daemon/perf_z5_seams' = @(
        @{ Name = 'perf50_list_does_not_read_the_transcript'; File = 'crates/daemon/tests/perf_z5_seams.rs' }
    )
    'svapna-dream/d1' = @(
        @{ Name = 'heavy::t51_many_random_nights'; File = 'crates/dream/tests/d1/heavy.rs' }
        @{ Name = 'heavy::t70_size'; File = 'crates/dream/tests/d1/heavy.rs' }
        @{ Name = 'heavy::t72_c_a_state_over_the_snapshots_cap'; File = 'crates/dream/tests/d1/heavy.rs' }
    )
    'svapna-dream/d10a' = @(
        @{ Name = 'random::t03_no_sentence_of_a_model_in_any_note'; File = 'crates/dream/tests/d10a/random.rs' }
        @{ Name = 'random::t48_random_days'; File = 'crates/dream/tests/d10a/random.rs' }
    )
    'svapna-dream/d2' = @(
        @{ Name = 'limits::heavy_t48_too_much_text'; File = 'crates/dream/tests/d2/limits.rs' }
        @{ Name = 'random::heavy_t60_random_histories'; File = 'crates/dream/tests/d2/random.rs' }
    )
    'svapna-dream/d7' = @(
        @{ Name = 'random::t26_t27_many_random_histories'; File = 'crates/dream/tests/d7/random.rs' }
    )
    'svapna-dream/d8' = @(
        @{ Name = 'eight::t25_eight_weeks_of_real_nights'; File = 'crates/dream/tests/d8/eight.rs' }
        @{ Name = 'random::t20_many_ledgers'; File = 'crates/dream/tests/d8/random.rs' }
        @{ Name = 'whole::t23_the_program'; File = 'crates/dream/tests/d8/whole.rs' }
    )
    'svapna-ipc/perf_buffer' = @(
        @{ Name = 'perf64_buffer_stays_bounded'; File = 'crates/ipc/tests/perf_buffer.rs' }
        @{ Name = 'perf64_stalled_reader_does_not_grow_the_buffer'; File = 'crates/ipc/tests/perf_buffer.rs' }
    )
    'svapna-mcp/mcp2' = @(
        @{ Name = 'p_find::s61_many_rights_before_the_link'; File = 'crates/mcp/tests/mcp2/p_find.rs' }
        @{ Name = 'p_net::s17_not_taken_at_a_renewal'; File = 'crates/mcp/tests/mcp2/p_net.rs' }
        @{ Name = 'p_net::s17_not_taken_at_the_exchange'; File = 'crates/mcp/tests/mcp2/p_net.rs' }
        @{ Name = 'p_net::s17_taken_at_a_renewal'; File = 'crates/mcp/tests/mcp2/p_net.rs' }
        @{ Name = 'p_net::s17_taken_at_the_exchange'; File = 'crates/mcp/tests/mcp2/p_net.rs' }
    )
    'svapna-store/m1_git' = @(
        @{ Name = 'history::heavy_ten_seconds_at_most'; File = 'crates/store/tests/m1_git/history.rs' }
    )
    'svapna-store/p1_2' = @(
        @{ Name = 'perf_probe::perf33_spawns_per_probe'; File = 'crates/store/tests/p1_2/perf_probe.rs' }
        @{ Name = 'perf_stream::perf44_marked_file_is_not_reparsed'; File = 'crates/store/tests/p1_2/perf_stream.rs' }
    )
    'svapna-winsys/perf_spawn' = @(
        @{ Name = 'perf11_in_job_from_the_start'; File = 'crates/winsys/tests/perf_spawn.rs' }
        @{ Name = 'perf13_returns_at_exit'; File = 'crates/winsys/tests/perf_spawn.rs' }
        @{ Name = 'perf13_cancel_and_deadline'; File = 'crates/winsys/tests/perf_spawn.rs' }
    )
}

# C24.18: test targets that other tests find by name at run time; a change in their tree counts as a change to their crate.
$helperTargets = @{
    'svapna-daemon' = @('stand_in', 'crash_stand_in')
    'svapna-agent' = @('git_spy', 'shell_spy')
    'svapna-winsys' = @('p2_3_spy')
    'svapna-store' = @('m1_spy')
    'svapna-memory' = @('m1_read_spy', 'm1_cut')
    'svapna-mcp' = @('mcp2_program')
    'svapna-provider' = @('ant_stand_in')
}

# C24.18: test targets that read other test files as text, with the folders and files they read; they run when a changed file lies there.
$scannerTargets = @{
    'svapna-provider' = @{
        'p1_3' = @('crates/provider/tests/', 'crates/daemon/tests/', 'crates/ipc/tests/', 'Cargo.lock', 'crates/*/Cargo.toml', 'app/src-tauri/Cargo.toml')
        'a2' = @('crates/provider/tests/a2/', 'crates/provider/tests/a2_devtools.rs', 'crates/judge/tests/', 'crates/*/Cargo.toml', 'app/src-tauri/Cargo.toml')
    }
    'svapna-policy' = @{
        'a1' = @('crates/*.rs', 'crates/*.md')
    }
    'svapna-daemon' = @{
        'golden' = @('crates/dream/src/', 'crates/ipc/src/', 'crates/memory/src/', 'crates/policy/src/', 'crates/protocol/src/', 'crates/provider/src/', 'crates/store/src/', 'crates/winsys/src/', 'crates/daemon/src/dreams/', 'crates/daemon/src/dreams.rs', 'crates/daemon/examples/golden/', 'crates/daemon/golden/')
        'p1_3' = @('crates/provider/tests/fixtures/')
        'p1_4' = @('crates/provider/tests/fixtures/')
        'p1_5' = @('crates/provider/tests/fixtures/')
        'p1_6' = @('crates/provider/tests/fixtures/')
        'p1_6_log' = @('crates/provider/tests/fixtures/')
        'p2_5' = @('crates/provider/tests/fixtures/')
        'ui2_sent' = @('crates/provider/tests/fixtures/')
        'perf_log' = @('crates/provider/tests/fixtures/')
    }
    'svapna-agent' = @{
        'look' = @('crates/agent/prompts/', 'crates/agent/src/tools/', 'crates/provider/src/', 'crates/store/src/config.rs', 'scripts/tests/end-look/recorded/')
    }
    'svapna-judge' = @{
        'a2' = @('crates/provider/tests/a2/fixtures/')
        'o5' = @('crates/provider/tests/a2/fixtures/')
    }
}

# C24.22: the daily tests $Pair skips; none in full mode, with SVAPNA_TESTS_FULL=1, when the changed paths are unknown, or for a test whose file changed.
function Get-DailySkips([string]$Pair, $Paths) {
    if ($Mode -ne 'changed') { return @() }
    if ($env:SVAPNA_TESTS_FULL -eq '1') { return @() }
    if ($null -eq $Paths -or -not $dailyTests.ContainsKey($Pair)) { return @() }
    return @($dailyTests[$Pair] | Where-Object { @($Paths) -notcontains $_.File } | ForEach-Object { $_.Name })
}

# C24.22: the tests the binary of $Pair lists, run from its crate's folder; stops the run when the call fails or lists none.
function Get-ListedTests([string]$Pair, [string]$Exe, [string]$Dir) {
    $global:LASTEXITCODE = 0
    $ErrorActionPreference = 'Continue'
    $errorsBefore = $global:Error.Count
    Set-Location -LiteralPath $Dir
    $out = @(& $Exe --list --format terse)
    $code = $LASTEXITCODE
    Set-Location -LiteralPath $root
    if ($code -eq 0 -and @($global:Error | Select-Object -First ([Math]::Max(0, $global:Error.Count - $errorsBefore)) | Where-Object { $_.Exception -is [System.Management.Automation.CommandNotFoundException] }).Count -gt 0) { $code = 1 }
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { Stop-Ci "the test list of $Pair failed (exit code $code), so its daily tests cannot be checked (C24.22)." }
    $names = @($out | ForEach-Object { ([string]$_).TrimEnd() } | Where-Object { $_.EndsWith(': test', [System.StringComparison]::Ordinal) } | ForEach-Object { $_.Substring(0, $_.Length - 6) })
    if ($names.Count -eq 0) { Stop-Ci "the test list of $Pair holds no test, so its daily tests cannot be checked (C24.22)." }
    return $names
}

# C24.20: the targets cargo test runs for a crate: library, binaries and integration tests with test = true and no required features.
function Get-TestableTargets($Crate) {
    $libKinds = @('lib', 'rlib', 'dylib', 'cdylib', 'staticlib', 'proc-macro')
    @($Crate.Targets | Where-Object {
            $t = $_
            $kind = @($t.Kinds | Where-Object { $libKinds -ccontains $_ -or $_ -ceq 'bin' -or $_ -ceq 'test' }).Count -gt 0
            $tested = if ($t.ContainsKey('Test')) { $t.Test } else { $true }
            $features = @()
            if ($t.ContainsKey('RequiredFeatures')) { $features = @($t.RequiredFeatures | Where-Object { $_ }) }
            $kind -and $tested -and $features.Count -eq 0
        })
}

# C24.20, C24.22, C24.26: @{ Run = 'crate/target' pairs to run; Filters = pair -> the module filters of a pair that runs only its static scans; Out = 'crate/target' integration targets of 'unit' crates left to the daily full run; Skip = pair -> the daily tests it skips; Args = the one cargo test --no-run; Error }.
function Get-TestRun($Crates, $Scopes, [string[]]$Pairs, $Scans, $DailyPaths) {
    $fail = { param($Why) @{ Run = @(); Filters = @{}; Out = @(); Skip = @{}; Args = @(); Error = $Why } }
    $byName = @{}
    foreach ($c in @($Crates)) { $byName[$c.Name] = $c }
    $integration = { param($Crate, $Target) if (-not $byName.ContainsKey($Crate)) { return $null }; @(Get-TestableTargets $byName[$Crate] | Where-Object { $_.Name -ceq $Target -and $_.Kinds -ccontains 'test' }) | Select-Object -First 1 }
    $run = New-Object System.Collections.Generic.HashSet[string]
    if ($null -eq $Scopes) { $Scopes = @{} }
    foreach ($n in @($Scopes.Keys | Sort-Object)) {
        if (-not $byName.ContainsKey($n)) { return (& $fail "the selected crate $n is not a workspace member") }
        foreach ($t in @(Get-TestableTargets $byName[$n])) {
            if ($Scopes[$n] -ceq 'all' -or $t.Kinds -cnotcontains 'test') { [void]$run.Add("$n/$($t.Name)") }
        }
    }
    foreach ($pair in @($Pairs | Where-Object { $_ } | Sort-Object -Unique)) {
        $crate, $target = $pair -split '/', 2
        if ($null -eq (& $integration $crate $target)) { return (& $fail "the selected pair $pair is no integration test target that cargo test runs") }
        [void]$run.Add($pair)
    }
    $filters = @{}
    if ($null -ne $Scans) {
        foreach ($pair in @($Scans.Keys | Sort-Object)) {
            $crate, $target = $pair -split '/', 2
            if ($null -eq (& $integration $crate $target)) { return (& $fail "the static scan list names $pair, which is no integration test target that cargo test runs") }
            if ($run.Contains($pair)) { continue }
            $filters[$pair] = @($Scans[$pair] | ForEach-Object { "$_::" })
            [void]$run.Add($pair)
        }
    }
    # C24.26, Q71: helpers test nothing by themselves, so they are never named as left out.
    $out = @()
    $helperList = Get-Variable helperTargets -ValueOnly -ErrorAction Ignore
    foreach ($n in @($Scopes.Keys | Sort-Object)) {
        if ($Scopes[$n] -cne 'unit') { continue }
        $helpers = if ($null -ne $helperList -and $helperList.ContainsKey($n)) { @($helperList[$n]) } else { @() }
        $out += @(Get-TestableTargets $byName[$n] | Where-Object { $_.Kinds -ccontains 'test' -and $helpers -cnotcontains $_.Name -and -not $run.Contains("$n/$($_.Name)") } | ForEach-Object { "$n/$($_.Name)" })
    }
    $sorted = @($run | Sort-Object)
    $skip = @{}
    foreach ($key in $sorted) { if ($dailyTests.ContainsKey($key) -and -not $filters.ContainsKey($key)) { $skip[$key] = @(Get-DailySkips $key $DailyPaths) } }
    # C24.20 (Paril, 11 Dec): the whole workspace, so dependency features match the cache of the full run and every helper binary is current.
    $cargoArgs = @('test', '--no-run', '--workspace', '--locked', '--message-format=json-render-diagnostics')
    return @{ Run = $sorted; Filters = $filters; Out = @($out | Sort-Object -Unique); Skip = $skip; Args = $cargoArgs; Error = '' }
}

# C24.27, Q72: scripts/ci-test-times.json as 'crate/target' -> seconds, keys matched case-sensitively; throws when it cannot be read, is not a JSON object, repeats a key or holds a value that is not a positive number.
function Read-TestTimes([string]$Path) {
    $text = [System.IO.File]::ReadAllText($Path)
    $o = $text | ConvertFrom-Json
    if ($o -isnot [System.Management.Automation.PSCustomObject]) { throw 'it is not a JSON object' }
    $seen = New-Object System.Collections.Generic.HashSet[string] ([System.StringComparer]::Ordinal)
    foreach ($m in [regex]::Matches($text, '"((?:[^"\\]|\\.)*)"\s*:')) { if (-not $seen.Add($m.Groups[1].Value)) { throw "the key $($m.Groups[1].Value) appears more than once" } }
    $times = New-Object 'System.Collections.Generic.Dictionary[string,double]' ([System.StringComparer]::Ordinal)
    foreach ($p in $o.PSObject.Properties) {
        $v = $p.Value
        if (-not ($v -is [int] -or $v -is [long] -or $v -is [double] -or $v -is [decimal]) -or $v -le 0) { throw "the value of $($p.Name) is not a positive number of seconds" }
        $times[$p.Name] = [double]$v
    }
    return , $times
}

# C24.27: each entry @{ Key; Seconds } goes, longest first, to the machine with the least load so far, the lower number on a tie; @{ Total; Shares = machine -> keys; Loads; Why }.
function Get-TestShares($Entries, [int]$Machines, [bool]$Full, $Rules) {
    $shares = @{}
    $loads = @{}
    foreach ($m in 1..([Math]::Max(1, $Machines))) { $shares[$m] = New-Object System.Collections.Generic.List[string]; $loads[$m] = [double]0 }
    $total = [double]0
    foreach ($e in @($Entries)) { $total += [double]$e.Seconds }
    # Q73: equal times in 'crate/target' order, ordinal.
    $list = New-Object System.Collections.Generic.List[object]
    foreach ($e in @($Entries)) { $list.Add($e) }
    $list.Sort([System.Comparison[object]] { param($x, $y) $c = ([double]$y.Seconds).CompareTo([double]$x.Seconds); if ($c -ne 0) { $c } else { [string]::CompareOrdinal([string]$x.Key, [string]$y.Key) } })
    $ordered = $list.ToArray()
    if ($Machines -le 1) {
        foreach ($e in $ordered) { $shares[1].Add($e.Key); $loads[1] += [double]$e.Seconds }
        $why = ('{0:N0} s of selected tests, and one machine runs them all' -f $total)
    }
    elseif (-not $Full -and $total -le $Rules.OneMachineAtMost) {
        foreach ($e in $ordered) { $shares[1].Add($e.Key); $loads[1] += [double]$e.Seconds }
        $why = ('{0:N0} s of selected tests, {1} s or less: machine 1 runs every test (C24.27)' -f $total, $Rules.OneMachineAtMost)
    }
    else {
        $from = if ($Full) { 2 } else { 1 }
        if (-not $Full) { $loads[1] = [double]$Rules.FirstMachineStart }
        foreach ($e in $ordered) {
            $best = $from
            foreach ($m in $from..$Machines) { if ($loads[$m] -lt $loads[$best]) { $best = $m } }
            $shares[$best].Add($e.Key)
            $loads[$best] += [double]$e.Seconds
        }
        $why = if ($Full) { ('{0:N0} s of tests; full mode: machines 2 to {1} share every test target, longest first (C24.27)' -f $total, $Machines) } else { ('{0:N0} s of selected tests, over {1} s, so the machines share them longest first, machine 1 starting at {2} s for its other checks (C24.27)' -f $total, $Rules.OneMachineAtMost, $Rules.FirstMachineStart) }
    }
    $result = @{}
    foreach ($m in @($shares.Keys)) { $result[$m] = $shares[$m].ToArray() }
    return @{ Total = $total; Shares = $result; Loads = $loads; Why = $why }
}

# C24.20: the test executables in cargo's JSON messages, in cargo's order: @{ Crate; Target; Exe } for each workspace crate's test-profile artifact.
function Get-TestExecutables([string[]]$Lines, $Crates, [string]$Root) {
    $dirs = @{}
    foreach ($c in @($Crates)) {
        $d = ([System.IO.Path]::GetFullPath((Join-Path $Root $c.Dir))).Replace('\', '/').TrimEnd('/')
        $dirs[$d] = $c.Name
    }
    $found = New-Object System.Collections.Generic.List[object]
    foreach ($line in @($Lines)) {
        if (-not $line -or $line.IndexOf('"compiler-artifact"', [System.StringComparison]::Ordinal) -lt 0) { continue }
        $o = $line | ConvertFrom-Json
        if ([string]$o.reason -cne 'compiler-artifact') { continue }
        if (-not $o.PSObject.Properties['executable'] -or -not $o.executable) { continue }
        if (-not $o.profile.test) { continue }
        if (-not $o.PSObject.Properties['manifest_path']) { throw "a test artifact without manifest_path: $($o.target.name)" }
        $d = ([System.IO.Path]::GetDirectoryName([string]$o.manifest_path)).Replace('\', '/').TrimEnd('/')
        if (-not $dirs.ContainsKey($d)) { continue }
        $found.Add(@{ Crate = $dirs[$d]; Target = [string]$o.target.name; Exe = [string]$o.executable })
    }
    return $found.ToArray()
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

function Test-NpmLicenses([string]$Dir) {
    $allowed = Get-AllowedLicenses
    # Read as UTF-8: package descriptions may hold non-ASCII text.
    $r = Invoke-NativeUtf8 'pnpm' @('--dir', $Dir, 'licenses', 'list', '--json', '--prod')
    if ($r.Code -ne 0) { Stop-Ci "pnpm licenses list --json --prod failed (exit code $($r.Code))." }
    $text = $r.Out.Trim()
    if ($text -eq '' -or $text -eq '{}') { Write-Host "npm licences: no production dependencies in $Dir."; return }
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
    Write-Host "npm licences: OK ($count production packages in $Dir)."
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
                if (& $only $n 'bundle.windows.nsis' @('installMode', 'compression', 'installerHooks', 'installerIcon', 'uninstallerIcon', 'headerImage', 'sidebarImage', 'customLanguageFiles')) {
                    if (-not (& $same (& $get $n 'installMode') 'currentUser')) { $bad.Add('nsis.installMode is not "currentUser"') }
                    if (-not (& $same (& $get $n 'compression') 'zlib')) { $bad.Add('nsis.compression is not "zlib"') }
                    if (-not (& $same (& $get $n 'installerHooks') 'installer-hooks.nsh')) { $bad.Add('nsis.installerHooks is not "installer-hooks.nsh"') }
                    $pictures = [ordered]@{ installerIcon = 'icons/icon.ico'; uninstallerIcon = 'icons/icon.ico'; headerImage = 'icons/installer-header.bmp'; sidebarImage = 'icons/installer-side.bmp' }
                    foreach ($k in $pictures.Keys) { if (-not (& $same (& $get $n $k) $pictures[$k])) { $bad.Add("nsis.$k is not `"$($pictures[$k])`" (B1 IN1, IN2)") } }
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

# C24.27, Q79: -Machine N -Machines M runs machine N's share; without them, or as machine 1 of 1, this run is one machine doing everything.
$machineArgs = @(@('Machine', 'Machines') | Where-Object { $PSBoundParameters.ContainsKey($_) })
if ($machineArgs.Count -gt 0) {
    if (@('full', 'changed', 'select') -notcontains $Mode) {
        Write-Host "ci.ps1: -Machine and -Machines are ignored in $Mode mode."
        $Machine = 0
        $Machines = 0
    }
    elseif ($machineArgs.Count -eq 1) { Stop-Ci "-$($machineArgs[0]) was given without -$(if ($machineArgs[0] -ceq 'Machine') { 'Machines' } else { 'Machine' }): give both (C24.27)." }
    elseif ($Machines -lt 1) { Stop-Ci "-Machines $Machines is not a machine count: give 1 or more (C24.27)." }
    elseif ($Machine -lt 1 -or $Machine -gt $Machines) { Stop-Ci "-Machine $Machine is outside 1 to $Machines (C24.27)." }
    elseif ($Machines -eq 1) {
        $Machine = 0
        $Machines = 0
    }
}
$shared = $Machines -gt 1
if ($shared) { $script:summary.Machine = "$Machine of $Machines" }

# Launcher L13, LC3: run after a passing full run; the installer is built and installed for real only when launcher files changed since -Base, the last passing scheduled full run's commit.
if ($Mode -eq 'launcher') {
    $paths = $null
    $why = ''
    if (-not $Base) { $why = 'fail closed: no passing scheduled full run to compare with' }
    else {
        $rev = Invoke-NativeUtf8 'git' @('rev-parse', '--verify', '--quiet', "$Base^{commit}")
        if ($rev.Code -ne 0) { $why = "fail closed: the baseline commit '$Base' is not available" }
        elseif ((Invoke-NativeUtf8 'git' @('show', "$($rev.Out.Trim()):scripts/ci.ps1")).Out -notmatch "Test-LauncherChange") { $why = "fail closed: the baseline '$Base' predates the launcher install tests, so they never ran there" }
        else {
            try { $paths = @(Get-GitRecords @('diff', '--name-only', '-z', '--no-renames', '--no-ext-diff', $rev.Out.Trim(), 'HEAD', '--')) }
            catch { $why = "fail closed: the diff against '$Base' could not be computed ($($_.Exception.Message))" }
        }
    }
    $script:summary.Base = $Base
    if (-not (Test-LauncherChange $paths)) {
        Add-StepLog 'launcher install tests (LA2 to LA5)' 'skipped' $null "no launcher file changed since $Base"
        $script:summary.Result = 'passed (skipped: no launcher file changed)'
        Write-Summary
        Write-Host "ci.ps1: launcher mode: no launcher file changed since $Base, so the installer tests are skipped."
        exit 0
    }
    if (-not $why) { $why = "launcher files changed since ${Base}: $((@($paths | Where-Object { Test-LauncherChange @($_) })) -join ', ')" }
    $script:stepWhy = $why
    Invoke-Step 'installer build (launcher L7)' { & powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-installer.ps1 }
    $script:stepWhy = $why
    Invoke-Step 'launcher install tests (LA2 to LA5)' { & powershell -NoProfile -ExecutionPolicy Bypass -File scripts\tests\launcher-la2.ps1 }
    $script:summary.Result = 'passed'
    Write-Summary
    Write-Host ''
    Write-Host 'ci.ps1: the launcher install tests passed.'
    exit 0
}

# 1. Tools (C12).
Write-Host '==> tool check'
Assert-Tool git 'Install Git for Windows.'
Assert-Tool cargo 'Install Rust with rustup; rust-toolchain.toml selects the version.'
# C24.27: the selection step runs before node and pnpm are set up, and only machine 1 runs cargo deny.
if ($Mode -ne 'select') {
    Assert-Tool node 'Install Node.js (see app/package.json "engines").'
    Assert-Tool pnpm 'Install pnpm (the version in app/package.json "packageManager").'
    if (-not (Test-Path -LiteralPath 'app/package.json')) {
        Stop-Ci 'app/package.json is missing, so the frontend checks cannot run.'
    }
}
$global:LASTEXITCODE = 0
if ($Mode -ne 'hook' -and $Mode -ne 'select' -and $Machine -le 1) {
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
$changed = $Mode -eq 'changed' -or $Mode -eq 'hook' -or $Mode -eq 'select'
$appNote = if ($Mode -eq 'hook') { 'none (hook mode)' } elseif ($Machine -gt 1) { "none (machine $Machine of $Machines)" } else { $AppBuild }
$baseLabel = $Base
if ($Head -and $Mode -ne 'changed' -and $Mode -ne 'select') { Write-Host "ci.ps1: -Head $Head is ignored in $Mode mode." }
if ($Mode -eq 'full') {
    $fullWhy = 'full mode'
    if ($Base) { Write-Host "ci.ps1: in full mode -Base $Base decides only the browser checker's own tests (C24.35)." }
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
        # C24.17: GitHub's merge commit is diffed against its first parent, the base it really merged with.
        if ($Mode -eq 'changed' -or $Mode -eq 'select') {
            $headSha = ''
            $parents = @()
            $note = ''
            if ($Head) {
                $hr = Invoke-NativeUtf8 'git' @('rev-parse', '--verify', '--quiet', "$Head^{commit}")
                $pr = Invoke-NativeUtf8 'git' @('rev-list', '--parents', '-n', '1', 'HEAD')
                if ($hr.Code -ne 0) { $note = "the passed base: the head commit '$Head' is not available" }
                elseif ($pr.Code -ne 0) { $note = 'the passed base: the parents of HEAD could not be read' }
                else {
                    $headSha = $hr.Out.Trim()
                    $parents = @(($pr.Out.Trim() -split '\s+') | Select-Object -Skip 1)
                }
            }
            $real = if ($note) { @{ Sha = $baseSha; Why = $note } } else { Get-RealBase $baseSha $headSha $parents }
            if ($real.Sha -cne $baseSha) { $baseLabel = 'HEAD^1' }
            $baseSha = $real.Sha
            $script:summary.BaseWhy = $real.Why
            Write-Host "ci.ps1: base: $($real.Why)."
        }
        try { $records = Get-ChangedFiles $baseSha }
        catch {
            $records = @()
            $fullWhy = "fail closed: the diff against '$baseLabel' could not be computed ($($_.Exception.Message))"
        }
    }
}
if ($changed) {
    $script:summary.Base = if ($baseSha) { "$baseLabel ($($baseSha.Substring(0, 12)))" } else { $Base }
    $script:summary.FailClosed = $fullWhy
}
$testMap = $null
$deps = $null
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
        # C24.18: the test-file map, from the working tree.
        if (@($records | Where-Object { $_.Class -eq 'Rust' }).Count -gt 0) {
            $repoReader = {
                param([string]$Rel)
                $full = Join-Path $root $Rel
                if (Test-Path -LiteralPath $full -PathType Leaf) { [System.IO.File]::ReadAllText($full) } else { $null }
            }.GetNewClosure()
            $testMap = Get-TestFileMap $crates $repoReader $helperTargets $scannerTargets
            foreach ($u in @($testMap.Unmappable)) { Write-Host "ci.ps1: test-file map: unmappable target $u" }
        }
    }
    # C24.19: the lock files and the root manifest, base against working tree.
    $deps = @{ Lock = $null; RootManifestMembersOnly = $false }
    $readBase = { param([string]$Path) $b = Invoke-NativeBytes 'git' @('cat-file', 'blob', "${baseSha}:$Path") $null $root; if ($b.Code -eq 0) { [System.Text.Encoding]::UTF8.GetString($b.Bytes) } else { '' } }
    $readHead = { param([string]$Path) $full = Join-Path $root $Path; if (Test-Path -LiteralPath $full -PathType Leaf) { [System.IO.File]::ReadAllText($full) } else { '' } }
    if ($null -ne $crates -and @($records | Where-Object { $_.Path -ceq 'Cargo.lock' }).Count -gt 0) {
        $deps.Lock = Get-LockAffected (& $readBase 'Cargo.lock') (& $readHead 'Cargo.lock') @($crates | ForEach-Object { $_.Name })
    }
    if (@($records | Where-Object { $_.Path -ceq 'Cargo.toml' }).Count -gt 0) {
        $deps.RootManifestMembersOnly = Test-RootManifestMembersOnly (& $readBase 'Cargo.toml') (& $readHead 'Cargo.toml')
    }
}
$script:summary.Records = $records
$plan = if ($Mode -eq 'advisories') { Get-AdvisoriesPlan }
elseif ($fullWhy) { Get-Plan $null $fullWhy }
else { Get-Plan (Get-Selection $records $crates $testMap $deps $heavyCrates) '' }

# C24.20, C24.26, C24.27: the test run, worked out before any step, so every machine knows its share.
$testRun = $null
$share = $null
$shareWhy = ''
$allCrates = $crates
$testPaths = if ($fullWhy) { $null } else { @($records | Where-Object { -not $_.FormatOnly } | ForEach-Object { $_.Path }) }
# C24.22, Q49, Q50: the daily tests skip nothing when the changed paths are unknown, cargo metadata failed or a file is unclassified.
$dailyPaths = if ($null -eq $testPaths -or $null -eq $crates -or @($records | Where-Object { $_.Class -eq 'unclassified' }).Count -gt 0) { $null } else { $testPaths }
if ($plan['tests'].Run -and ($Mode -eq 'changed' -or $Mode -eq 'select' -or ($Mode -eq 'full' -and $shared))) {
    if ($null -eq $allCrates) { $allCrates = Get-WorkspaceCrates }
    if ($null -ne $allCrates) {
        $scopes = $plan['testScopes']
        $selPairs = @($plan['testPairs'])
        $scans = if ($plan['testScans']) { $staticScans } else { $null }
        if ($Mode -eq 'full' -or ($scopes.Count -eq 0 -and $selPairs.Count -eq 0 -and $null -eq $scans)) {
            $scopes = @{}
            foreach ($c in @($allCrates)) { $scopes[$c.Name] = 'all' }
            $selPairs = @()
            $scans = $null
        }
        $testRun = Get-TestRun $allCrates $scopes $selPairs $scans $dailyPaths
        if ($testRun.Error) { Stop-Ci "$($testRun.Error) (C24.20)." }
        if ($shared) {
            $times = $null
            try { $times = Read-TestTimes (Join-Path $root 'scripts/ci-test-times.json') }
            catch {
                # Q72: an invalid table fails the test-map rules, here on every machine, since no share can be worked out.
                $problem = "scripts/ci-test-times.json cannot be read: $($_.Exception.Message) (C24.27)"
                Write-Host "  $problem"
                Add-StepLog 'test-map rules (C24.18, C24.21)' 'failed' $null $problem
                Stop-Ci 'the test-map rules failed (C24.18, C24.21, C24.22, C24.26, C24.27).'
            }
            $timeNotes = @{}
            $entries = @($testRun.Run | ForEach-Object {
                    if ($testRun.Filters.ContainsKey($_)) { $sec = $testShareRules.ScanSeconds; $timeNotes[$_] = 'static scans only' }
                    elseif ($times.ContainsKey($_)) { $sec = $times[$_] }
                    else { $sec = $testShareRules.DefaultSeconds; $timeNotes[$_] = 'not in the table' }
                    @{ Key = $_; Seconds = $sec }
                })
            $assign = Get-TestShares $entries $Machines ($Mode -eq 'full') $testShareRules
            $share = @($assign.Shares[$Machine])
            $shareWhy = $assign.Why
            $loads = @(1..$Machines | ForEach-Object { 'machine {0}: {1} target(s), {2:N0} s' -f $_, @($assign.Shares[$_]).Count, $assign.Loads[$_] })
            $secondsOf = @{}
            foreach ($e in $entries) { $secondsOf[$e.Key] = $e.Seconds }
            $shareText = if ($share.Count -gt 0) { @($share | ForEach-Object { '{0} ({1:N0} s{2})' -f $_, $secondsOf[$_], $(if ($timeNotes.ContainsKey($_)) { ", $($timeNotes[$_])" } else { '' }) }) -join ', ' } else { 'no test' }
            Write-Host "ci.ps1: test shares: $shareWhy; $($loads -join '; ')."
            Write-Host "ci.ps1: machine $Machine of $Machines runs: $shareText."
            Add-StepLog "test shares (machine $Machine of $Machines)" "$($share.Count) of $(@($testRun.Run).Count) here" $null "$shareWhy; $($loads -join '; '); this machine: $shareText"
        }
    }
    elseif ($Mode -eq 'full' -and $shared) { Stop-Ci 'cargo metadata failed, so the test targets cannot be shared between the machines (C24.27).' }
    elseif ($shared -and $Machine -gt 1) {
        $share = @()
        $shareWhy = 'cargo metadata failed, so machine 1 runs every test'
    }
}
$hasWork = (-not $shared) -or $Machine -eq 1 -or ($null -ne $share -and $share.Count -gt 0)
if (-not $hasWork) {
    $idleWhy = if (-not $plan['tests'].Run) { "no test runs: $($plan['tests'].Why) (C24.27)" } elseif ($shareWhy) { "its share is empty: $shareWhy" } else { 'its share is empty (C24.27)' }
    $idleWhy = "machine $Machine of $Machines has nothing to do, so it stops before restoring caches or building: $idleWhy"
}
# C24.27: the selection step before the caches; machines without a share stop there.
if ($Mode -eq 'select') {
    $answer = if ($hasWork) { 'true' } else { 'false' }
    if ($env:GITHUB_OUTPUT) { [System.IO.File]::AppendAllText($env:GITHUB_OUTPUT, "share=$answer`n") }
    $why = if ($hasWork) { "machine $(if ($shared) { "$Machine of $Machines" } else { '1 of 1' }) has work, so it goes on" } else { $idleWhy }
    Add-StepLog 'selection (C24.27)' 'ran' $null $why
    $script:summary.Result = "passed: $why"
    Write-Summary
    Write-Host ''
    Write-Host "ci.ps1: select mode: $why."
    exit 0
}
if (-not $hasWork) {
    Add-StepLog 'every check' 'skipped' $null $idleWhy
    $script:summary.Result = "passed: $idleWhy"
    Write-Summary
    Write-Host ''
    Write-Host "ci.ps1: $idleWhy."
    exit 0
}
if ($shared -and $Machine -gt 1) { Set-MachinePlan $plan }

Write-Host ''
if ($Mode -eq 'advisories') { Write-Host 'ci.ps1: advisories mode: pnpm audit and the cargo-deny advisory check only.' }
elseif ($fullWhy) { Write-Host "ci.ps1: running every check ($fullWhy); app build: $appNote." }
else {
    Write-Host "ci.ps1: $Mode mode against $($script:summary.Base): $($records.Count) changed files; app build: $appNote."
    foreach ($r in $records) {
        $note = if ($r.FormatOnly -eq 'comments') { ', comments only' } elseif ($r.FormatOnly) { ', formatting only' } else { '' }
        Write-Host "    $($r.Status) $($r.Path) [$($r.Class)$note]"
    }
    if (@($plan['testPairs']).Count -gt 0) { Write-Host "ci.ps1: test targets the test-file map selects: $(@($plan['testPairs']) -join ', ')" }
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
if (Select-Step $plan 'lint' 'test-map rules (C24.18, C24.21)') {
    Invoke-Step 'test-map rules (C24.18, C24.21)' { Test-TestMapRules }
}
# P1.3 F3: no key, project path or project number in any fixture.
if (Select-Step $plan 'fixtures' 'fixture check (F3)') {
    Invoke-Step 'fixture check (F3)' {
        & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/check-fixtures.ps1')
    }
}

# 3. npm dependencies, and the static checks (which need node_modules).
if (Select-Step $plan 'pnpm' 'pnpm install --frozen-lockfile') {
    Invoke-Step 'pnpm install --frozen-lockfile' {
        & pnpm --dir app install --frozen-lockfile
        if ($LASTEXITCODE -eq 0) { & pnpm --dir scripts install --frozen-lockfile }
    }
}

# C24.3 for Prettier files, now that app/node_modules exists; only machine 1 runs the frontend checks it narrows (C24.27).
if ($changed -and -not $fullWhy -and $Machine -le 1) {
    $candidates = @($records | Where-Object { $_.Status -ceq 'M' -and -not $_.FormatOnly -and (Test-PrettierPath $_.Path) -and -not (Test-FixturePath $_.Path) })
    if ($candidates.Count -gt 0) {
        $same = Get-PrettierFormatOnly @($candidates | ForEach-Object { $_.Path }) $baseSha
        $found = 0
        foreach ($r in $candidates) { if ($same.Contains($r.Path)) { $r.FormatOnly = 'prettier'; $found++ } }
        if ($found -gt 0) {
            Write-Host "ci.ps1: $found Prettier file(s) changed in formatting only."
            $lintPlan = $plan['lint']
            $plan = Get-Plan (Get-Selection $records $crates $testMap $deps $heavyCrates) ''
            $plan['lint'] = $lintPlan
        }
    }
}

if (Select-Step $plan 'static' 'test agent static checks') {
    $staticArgs = @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $root 'scripts/tests/static.ps1'))
    if (-not $plan['scriptCases'].Run) { $staticArgs += '-SkipScriptCases' }
    Invoke-Step 'test agent static checks' { & powershell.exe @staticArgs }
    if (-not $plan['scriptCases'].Run) { $null = Select-Step $plan 'scriptCases' 'tests of the CI scripts' }
}
# A2 T1: a changed class table raises its version; a run given a base it can't find fails, a run with no base skips.
if (-not $baseSha -and -not ($changed -and $Base)) {
    Write-Host ''
    Write-Host '--- skipped: class table version check (A2 T1) (no base commit to compare with)'
    Add-StepLog 'class table version check (A2 T1)' 'skipped' $null 'no base commit to compare with'
}
elseif (Select-Step $plan 'static' 'class table version check (A2 T1)') {
    Invoke-Step 'class table version check (A2 T1)' {
        if ($baseSha) {
            & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/check-class-table.ps1') -Base $baseSha
        }
        else {
            Write-Host "check-class-table: the base commit '$Base' is not available."
            $global:LASTEXITCODE = 1
        }
    }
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
        Invoke-InParts $frontend { & pnpm --dir app exec prettier --check '--' @args }
    }
}
if ((Select-Step $plan 'frontend' 'eslint') -and $eslintFiles.Count -gt 0) {
    Invoke-Step "eslint ($($eslintFiles.Count) files)" {
        Invoke-InParts $eslintFiles { & pnpm --dir app exec eslint --max-warnings 0 '--' @args }
    }
}
$script:stepWhy = ''
if (Select-Step $plan 'frontend' 'tsc --noEmit') { Invoke-Step 'tsc --noEmit' { & pnpm --dir app exec tsc --noEmit } }
# C19: the frontend tests exist (P1.6), so no --passWithNoTests.
if (Select-Step $plan 'frontend' 'vitest run') { Invoke-Step 'vitest run' { & pnpm --dir app exec vitest run } }
if (Select-Step $plan 'vite' 'vite build') { Invoke-Step 'vite build' { & pnpm --dir app exec vite build } }

# 7. Rust; the second clippy pass lints the dev-only tools behind svapna-provider's devtools feature (P1.3 K5, F2).
if (Select-Step $plan 'fmt' 'cargo fmt --check') { Invoke-Step 'cargo fmt --check' { & cargo fmt --all --check } }
if (Select-Step $plan 'rust' 'cargo clippy') {
    # C24.13, C24.26, Q46: hook mode lints the changed crates, their dependents and the crates of the selected test targets.
    $clippyCrates = @(@($plan['clippyCrates']) + @($plan['testScopes'].Keys) + @($plan['testPairs'] | ForEach-Object { ($_ -split '/', 2)[0] }) | Where-Object { $_ } | Sort-Object -Unique)
    if ($Mode -eq 'hook' -and $clippyCrates.Count -gt 0) {
        $clippyArgs = @($clippyCrates | ForEach-Object { '-p'; $_ })
        Invoke-Step "cargo clippy ($($clippyCrates -join ', '))" { & cargo clippy @clippyArgs --all-targets --locked -- -D warnings }
    }
    else { Invoke-Step 'cargo clippy' { & cargo clippy --workspace --all-targets --locked -- -D warnings } }
}
# C24.30: the tests always turn test-support on, so only this sees a daemon that needs it.
if ($Mode -ne 'hook' -and (Select-Step $plan 'rust' 'cargo check (svapna-daemon, as installed)')) {
    Invoke-Step 'cargo check (svapna-daemon, as installed)' { & cargo check -p svapna-daemon --locked }
}
# A5 K1, K2, K4: it calls no model and holds no key.
if ($Mode -ne 'hook' -and (Select-Step $plan 'judge' 'judge results check (A5 K1)')) {
    Invoke-Step 'judge results check (A5 K1)' {
        $checkArgs = @('run', '-q', '-p', 'svapna-judge-eval', '--locked', '--', 'check')
        $judgeBase = Get-Variable baseSha -ValueOnly -ErrorAction Ignore
        if ($judgeBase) { $checkArgs += @('--base', $judgeBase) }
        & cargo @checkArgs
    }
}
if (Select-Step $plan 'devtools' 'cargo clippy (svapna-provider, devtools)') { Invoke-Step 'cargo clippy (svapna-provider, devtools)' { & cargo clippy -p svapna-provider --features devtools --all-targets --locked -- -D warnings } }
if ($Mode -eq 'hook' -and $plan['tests'].Run) {
    Write-Host ''
    Write-Host '--- skipped: cargo test (hook mode: tests run in CI, C24.13)'
    Add-StepLog 'cargo test' 'skipped' $null 'hook mode: tests run in CI (C24.13)'
}
elseif (Select-Step $plan 'tests' 'cargo test') {
    $script:stepWhy = $plan['testWhy']
    if ($Mode -eq 'full' -and -not $shared) {
        # C24.23: full strength for this step only, then the earlier value back, unset included.
        $savedTestsFull = $env:SVAPNA_TESTS_FULL
        $env:SVAPNA_TESTS_FULL = '1'
        try { Invoke-Step 'cargo test' { & cargo test --workspace --locked --no-fail-fast } }
        finally { $env:SVAPNA_TESTS_FULL = $savedTestsFull }
    }
    elseif ($Mode -eq 'full' -and $Machine -eq 1) {
        # C24.27: machine 1 runs no test; it builds them so the cache it saves holds them.
        Invoke-Step 'cargo test --no-run (machine 1 builds every test target for the cache, C24.27)' { & cargo test --no-run --workspace --locked }
    }
    elseif ($null -eq $testRun) { Invoke-Step 'cargo test' { & cargo test --workspace --locked } }
    else {
        $full = $Mode -eq 'full'
        if (-not $full -and $Machine -le 1) {
            foreach ($group in @($testRun.Out | Group-Object { ($_ -split '/', 2)[0] })) {
                $left = @($group.Group | ForEach-Object { ($_ -split '/', 2)[1] }) -join ', '
                Write-Host ''
                Write-Host "--- skipped: cargo test ($($group.Name): $left) (daily full run, C24.26)"
                Add-StepLog "cargo test ($($group.Name): $left)" 'skipped' $null 'daily full run (C24.26)'
            }
        }
        $mine = @(if ($null -ne $share) { $testRun.Run | Where-Object { $share -ccontains $_ } } else { $testRun.Run })
        if ($mine.Count -eq 0) {
            $noneWhy = if ($shared) { "machine $Machine's share is empty: $shareWhy" } else { 'no test target is selected' }
            Write-Host ''
            Write-Host "--- skipped: cargo test ($noneWhy)"
            Add-StepLog 'cargo test' 'skipped' $null $noneWhy
        }
        else {
            # C24.23: full strength in full mode, for the test step only, then the earlier value back.
            $savedTestsFull = $env:SVAPNA_TESTS_FULL
            if ($full) { $env:SVAPNA_TESTS_FULL = '1' }
            $failed = New-Object System.Collections.Generic.List[string]
            try {
                $buildArgs = @($testRun.Args)
                $script:testBuildOut = ''
                $script:stepWhy = $plan['testWhy']
                Invoke-Step "cargo test --no-run ($($mine -join ', '))" {
                    $built = Invoke-NativeUtf8 'cargo' $buildArgs
                    $script:testBuildOut = $built.Out
                    $global:LASTEXITCODE = $built.Code
                }
                try { $exes = @(Get-TestExecutables @($script:testBuildOut -split "`r?`n") $allCrates $root) }
                catch { Stop-Ci "the cargo test build output could not be read: $($_.Exception.Message) (C24.20)." }
                $keys = @($exes | ForEach-Object { "$($_.Crate)/$($_.Target)" })
                $twice = @($keys | Group-Object | Where-Object { $_.Count -gt 1 } | ForEach-Object { $_.Name })
                if ($twice.Count -gt 0) { Stop-Ci "cargo built more than one test executable for $($twice -join ', ') (C24.20)." }
                $missing = @($mine | Where-Object { $keys -cnotcontains $_ })
                if ($missing.Count -gt 0) { Stop-Ci "no test executable was built for the selected $($missing -join ', ') (C24.20)." }
                foreach ($exe in $exes) {
                    $pair = "$($exe.Crate)/$($exe.Target)"
                    if ($mine -cnotcontains $pair) { continue }
                    $crate = @($allCrates | Where-Object { $_.Name -ceq $exe.Crate }) | Select-Object -First 1
                    $crateDir = ([System.IO.Path]::GetFullPath((Join-Path $root $crate.Dir))).TrimEnd('\', '/')
                    $exePath = $exe.Exe
                    $env:CARGO_MANIFEST_DIR = $crateDir
                    $env:CARGO_PKG_NAME = $exe.Crate
                    $runArgs = @()
                    $label = "test $pair"
                    $listed = $null
                    if ($testRun.Filters.ContainsKey($pair)) {
                        # C24.26: a static scan alone runs the target's binary filtered by module path; a module that matches no test stops the run.
                        $listed = @(Get-ListedTests $pair $exePath $crateDir)
                        foreach ($f in @($testRun.Filters[$pair])) {
                            if (@($listed | Where-Object { $_.StartsWith($f, [System.StringComparison]::Ordinal) }).Count -eq 0) { Stop-Ci "$pair lists no test in the static scan module $($f.TrimEnd(':')) that scripts/ci.ps1 names (C24.26)." }
                        }
                        $runArgs = @($testRun.Filters[$pair])
                        $label = "test $pair (static scans: $(@($testRun.Filters[$pair] | ForEach-Object { $_.TrimEnd(':') }) -join ', '))"
                    }
                    elseif (-not $full -and $testRun.Skip.ContainsKey($pair)) {
                        $listed = @(Get-ListedTests $pair $exePath $crateDir)
                        $daily = @($dailyTests[$pair] | ForEach-Object { $_.Name })
                        $absent = @($daily | Where-Object { $listed -cnotcontains $_ })
                        if ($absent.Count -gt 0) { Stop-Ci "$pair does not list the daily tests $($absent -join ', ') that scripts/ci.ps1 names (C24.22)." }
                        $skipNames = @($testRun.Skip[$pair])
                        if ($skipNames.Count -gt 0) { $runArgs = @('--exact') + @($skipNames | ForEach-Object { '--skip'; $_ }) }
                        $kept = $daily.Count - $skipNames.Count
                        $why = "$($skipNames.Count) of its $($daily.Count) daily tests skipped; they run in the daily full run (C24.22)"
                        if ($kept -gt 0) {
                            $keptWhy = if ($null -eq $dailyPaths) { 'the changed paths are unknown' } elseif (@($dailyTests[$pair] | Where-Object { @($dailyPaths) -contains $_.File }).Count -eq $kept) { 'the change touches their files' } else { 'SVAPNA_TESTS_FULL is 1' }
                            $why = "$why; $kept run: $keptWhy"
                        }
                        if (@($listed | Where-Object { $skipNames -cnotcontains $_ }).Count -eq 0) { $why = "ran none: all its $($listed.Count) tests are daily tests, which run in the daily full run (C24.22)" }
                        Write-Host ''
                        Write-Host "--- daily tests ($pair): $why"
                        Add-StepLog "daily tests ($pair)" "$($skipNames.Count) skipped" $null $why
                    }
                    $script:stepWhy = if ($full) { "machine $Machine's share of the full run (C24.27)" } else { 'selected test target (C24.20)' }
                    # C24.24, C24.27: in full mode every binary of the share runs, even after a failure.
                    Invoke-Step $label {
                        Set-Location -LiteralPath $crateDir
                        & $exePath @runArgs
                    } -KeepGoing:$full
                    Set-Location -LiteralPath $root
                    if ($script:lastStepFailed) { $failed.Add($pair) }
                }
            }
            finally {
                $env:SVAPNA_TESTS_FULL = $savedTestsFull
                $env:CARGO_MANIFEST_DIR = $null
                $env:CARGO_PKG_NAME = $null
            }
            if ($failed.Count -gt 0) { Stop-Ci "test binaries failed: $($failed -join ', ') (C24.24, C24.27)." }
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

# C24.4b, C24.27: a full run reports that its own builds (and, on one machine, the tests) passed before the dependency checks, so the daily or manual run can still save its caches; only machine 1 saves them.
if ($Mode -eq 'full' -and $Machine -le 1 -and $env:GITHUB_OUTPUT) { [System.IO.File]::AppendAllText($env:GITHUB_OUTPUT, "build_ok=true`n") }

# 10. Dependency checks, after the builds (C24.4b); cargo deny with devtools on so the dev-only tools' dependencies are checked too.
if (Select-Step $plan 'audit' 'pnpm audit (high and critical)') {
    Invoke-Step 'pnpm audit (high and critical)' {
        & pnpm --dir app audit --audit-level high
        if ($LASTEXITCODE -eq 0) { & pnpm --dir scripts audit --audit-level high }
    }
}
if (Select-Step $plan 'licences' 'npm licences (production)') {
    Invoke-Step 'npm licences (production)' { foreach ($dir in @('app', 'scripts')) { Test-NpmLicenses $dir } }
}
if ($Mode -eq 'advisories') {
    if (Select-Step $plan 'deny' 'cargo deny check advisories') { Invoke-Step 'cargo deny check advisories' { & cargo deny --locked --features svapna-provider/devtools check advisories } }
}
elseif (Select-Step $plan 'deny' 'cargo deny') { Invoke-Step 'cargo deny' { & cargo deny --locked --features svapna-provider/devtools check } }

# UI-4 BC1: every preview state in the runner's own Edge, after the dependency checks so a failure here never hides theirs.
if (Select-Step $plan 'ui' 'browser checks (UI-4)') {
    Invoke-Step 'browser checks (UI-4)' { & node scripts/tests/ui-checks.mjs }
}
# The older checks of single features, moved here from an on-demand script (Paril, 24 Dec 2026).
if (Select-Step $plan 'ui' 'feature checks in the browser') {
    Invoke-Step 'feature checks in the browser' { & node scripts/tests/ui-shots.mjs }
}
# C24.35: the checker's own tests take about 40 minutes, so they run when the checker changed and once a week.
$plan['checkerTests'] = if ($plan['ui'].Run) { Get-CheckerTestsPlan $Base } else { $plan['ui'] }
if (Select-Step $plan 'checkerTests' 'tests of the browser checks (UI-4)') {
    Invoke-Step 'tests of the browser checks (UI-4)' {
        $only = $plan['checkerTests']['Only']
        $pick = @(if ($only) { "--test-name-pattern=^$only\s" })
        & node --test @pick scripts/tests/ui-checks.test.mjs | Tee-Object -Variable printed | Out-Host
        # node passes when no test has the name, or when it is skipped.
        if ($only -and $LASTEXITCODE -eq 0 -and (@($printed | Where-Object { $_ -cmatch '\bpass 1$' }).Count -ne 1 -or @($printed | Where-Object { $_ -cmatch "^\S+ $only\s" }).Count -ne 1)) {
            Write-Host "    ${only}: not exactly one test ran and passed"
            $global:LASTEXITCODE = 1
        }
    }
}

# 11. Clean tree (M9a), last in every mode but hook, which checks the working tree as it is (C2); every machine that ran tests runs it after them (C24.27, Q76).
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
if ($Machine -gt 1) { Write-Host "ci.ps1: machine $Machine of ${Machines}: its share of the tests passed and the tree is clean." }
else { Write-Host 'ci.ps1: all checks passed.' }
exit 0
