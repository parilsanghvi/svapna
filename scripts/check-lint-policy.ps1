<#
.SYNOPSIS
    Checks that nothing in the repo weakens the workspace lints
    (P1.0 M2, C1, C18; acceptance A4, A14, A15). Run by the pre-push hook and
    by scripts/ci.ps1.

.DESCRIPTION
    1. Unsafe escapes: no allow(...), expect(...) or warn(...) lint list names
       unsafe_code in any .rs file outside crates/winsys/, in any attribute
       form (outer #[...], inner #![...], inside cfg_attr(...)). A plain text
       match: it also flags comments and strings, which fails closed.
    2. Group escapes: no allow(...), expect(...) or warn(...) lint list in any
       .rs file names a lint group (clippy::pedantic, warnings, unused, ...).
       Inline escapes must name single lints (C1).
    3. Lint config, read with a small TOML reader (any quoting, dotted keys,
       inline tables); anything it cannot read fails:
       - every workspace member's Cargo.toml has `[lints] workspace = true`
         and nothing else under `lints`;
       - the root Cargo.toml sets the agreed workspace lints at deny
         (rust unsafe_code; clippy pedantic, allow_attributes,
         allow_attributes_without_reason) and sets no lint below deny;
       - no .cargo/config(.toml) passes lint-lowering flags (-A, -W, --allow,
         --warn, --force-warn, --cap-lints), and no workflow sets RUSTFLAGS
         with them.
    4. Windows API dependency rule (P1.1 K28): only svapna-winsys depends
       directly on windows-sys or windows, in any dependency kind (normal,
       dev, build), renamed or not.
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

. (Join-Path $PSScriptRoot 'common.ps1')

$top = Invoke-NativeUtf8 'git' @('rev-parse', '--show-toplevel')
if ($top.Code -ne 0) { Write-Host 'check-lint-policy: not inside a git work tree.'; exit 1 }
$root = $top.Out.Trim()
Set-Location -LiteralPath $root

function Read-Text([string]$Path) {
    [System.IO.File]::ReadAllText((Join-Path $root $Path))
}

function Get-LineNumber([string]$Text, [int]$Index) {
    ($Text.Substring(0, $Index) -split "`n").Count
}

# ---------------------------------------------------------------- TOML reader
# Reads the TOML subset Cargo manifests use into a flat list of entries
# @{ Path = <key segments from the document root>; Value; IsString; Line }.
# Arrays are kept as raw text. Throws on anything it cannot read.

function Split-TomlStatement([string]$Text) {
    $statements = New-Object System.Collections.Generic.List[object]
    $sb = New-Object System.Text.StringBuilder
    $n = $Text.Length
    $i = 0; $line = 1; $startLine = 1; $depth = 0; $str = ''
    while ($i -lt $n) {
        $c = $Text[$i]
        if ($str -ne '') {
            if ($str.Length -eq 1 -and $c -eq "`n") { throw "line ${line}: unterminated string" }
            if (($str -ceq '"' -or $str -ceq '"""') -and $c -eq '\' -and $i + 1 -lt $n) {
                [void]$sb.Append($Text, $i, 2); $i += 2; continue
            }
            if ($i + $str.Length -le $n -and $Text.Substring($i, $str.Length) -ceq $str) {
                [void]$sb.Append($str); $i += $str.Length; $str = ''; continue
            }
            if ($c -eq "`n") { $line++ }
            [void]$sb.Append($c); $i++; continue
        }
        if ($c -eq '#') {
            while ($i -lt $n -and $Text[$i] -ne "`n") { $i++ }
            continue
        }
        if ($c -eq "`r") { $i++; continue }
        if ($c -eq "`n") {
            $line++; $i++
            if ($depth -eq 0) {
                $s = $sb.ToString().Trim()
                if ($s -ne '') { $statements.Add(@{ Text = $s; Line = $startLine }) }
                [void]$sb.Clear()
            }
            else { [void]$sb.Append(' ') }
            continue
        }
        if ($sb.ToString().Trim() -eq '' -and -not [char]::IsWhiteSpace($c)) { $startLine = $line }
        if ($c -eq '"' -or $c -eq "'") {
            $q = [string]$c
            if ($i + 3 -le $n -and $Text.Substring($i, 3) -ceq ($q * 3)) { $str = $q * 3 } else { $str = $q }
            [void]$sb.Append($str); $i += $str.Length; continue
        }
        if ($c -eq '[' -or $c -eq '{') { $depth++ }
        if ($c -eq ']' -or $c -eq '}') { $depth-- }
        [void]$sb.Append($c); $i++
    }
    if ($str -ne '') { throw "line ${line}: unterminated string" }
    if ($depth -ne 0) { throw "line ${line}: unbalanced brackets" }
    $s = $sb.ToString().Trim()
    if ($s -ne '') { $statements.Add(@{ Text = $s; Line = $startLine }) }
    $statements
}

function Skip-TomlSpace([string]$S, [ref]$Pos) {
    while ($Pos.Value -lt $S.Length -and [char]::IsWhiteSpace($S[$Pos.Value])) { $Pos.Value++ }
}

function Read-TomlString([string]$S, [ref]$Pos) {
    $q = [string]$S[$Pos.Value]
    $triple = $Pos.Value + 3 -le $S.Length -and $S.Substring($Pos.Value, 3) -ceq ($q * 3)
    $close = if ($triple) { $q * 3 } else { $q }
    $Pos.Value += $close.Length
    $sb = New-Object System.Text.StringBuilder
    while ($true) {
        if ($Pos.Value -ge $S.Length) { throw 'unterminated string' }
        if ($Pos.Value + $close.Length -le $S.Length -and $S.Substring($Pos.Value, $close.Length) -ceq $close) {
            $Pos.Value += $close.Length; break
        }
        $c = $S[$Pos.Value]
        if ($q -ceq '"' -and $c -eq '\') {
            $e = $S[$Pos.Value + 1]
            switch -CaseSensitive ([string]$e) {
                'n' { [void]$sb.Append("`n"); $Pos.Value += 2 }
                't' { [void]$sb.Append("`t"); $Pos.Value += 2 }
                'r' { [void]$sb.Append("`r"); $Pos.Value += 2 }
                '"' { [void]$sb.Append('"'); $Pos.Value += 2 }
                '\' { [void]$sb.Append('\'); $Pos.Value += 2 }
                'u' { [void]$sb.Append([char][Convert]::ToInt32($S.Substring($Pos.Value + 2, 4), 16)); $Pos.Value += 6 }
                'U' { [void]$sb.Append([char]::ConvertFromUtf32([Convert]::ToInt32($S.Substring($Pos.Value + 2, 8), 16))); $Pos.Value += 10 }
                default { throw "unsupported escape \$e" }
            }
            continue
        }
        [void]$sb.Append($c); $Pos.Value++
    }
    $v = $sb.ToString()
    if ($triple -and $v.StartsWith("`n")) { $v = $v.Substring(1) }
    $v
}

function Read-TomlKey([string]$S, [ref]$Pos) {
    $segments = @()
    while ($true) {
        Skip-TomlSpace $S $Pos
        if ($Pos.Value -ge $S.Length) { throw 'expected a key' }
        $c = $S[$Pos.Value]
        if ($c -eq '"' -or $c -eq "'") { $segments += Read-TomlString $S $Pos }
        else {
            $m = [regex]::Match($S.Substring($Pos.Value), '^[A-Za-z0-9_-]+')
            if (-not $m.Success) { throw "bad key at '$($S.Substring($Pos.Value))'" }
            $segments += $m.Value; $Pos.Value += $m.Length
        }
        Skip-TomlSpace $S $Pos
        if ($Pos.Value -lt $S.Length -and $S[$Pos.Value] -eq '.') { $Pos.Value++; continue }
        break
    }
    , $segments
}

function Read-TomlValue([string]$S, [ref]$Pos, [string[]]$Prefix, $Out, [int]$Line) {
    Skip-TomlSpace $S $Pos
    if ($Pos.Value -ge $S.Length) { throw 'expected a value' }
    $c = $S[$Pos.Value]
    if ($c -eq '"' -or $c -eq "'") {
        $Out.Add(@{ Path = $Prefix; Value = (Read-TomlString $S $Pos); IsString = $true; Line = $Line })
        return
    }
    if ($c -eq '{') {
        $Pos.Value++
        while ($true) {
            Skip-TomlSpace $S $Pos
            if ($Pos.Value -ge $S.Length) { throw 'unterminated inline table' }
            if ($S[$Pos.Value] -eq '}') { $Pos.Value++; return }
            $key = Read-TomlKey $S $Pos
            if ($Pos.Value -ge $S.Length -or $S[$Pos.Value] -ne '=') { throw "expected '=' in inline table" }
            $Pos.Value++
            Read-TomlValue $S $Pos ($Prefix + $key) $Out $Line
            Skip-TomlSpace $S $Pos
            if ($Pos.Value -lt $S.Length -and $S[$Pos.Value] -eq ',') { $Pos.Value++ }
            elseif ($Pos.Value -ge $S.Length -or $S[$Pos.Value] -ne '}') { throw "expected ',' or '}' in inline table" }
        }
    }
    $start = $Pos.Value
    $depth = 0
    while ($Pos.Value -lt $S.Length) {
        $ch = $S[$Pos.Value]
        if ($ch -eq '"' -or $ch -eq "'") { [void](Read-TomlString $S $Pos); continue }
        if ($ch -eq '[' -or $ch -eq '{') { $depth++ }
        elseif ($ch -eq ']' -or $ch -eq '}') {
            if ($depth -eq 0) { break }
            $depth--
            if ($depth -eq 0 -and $c -eq '[') { $Pos.Value++; break }
        }
        elseif ($ch -eq ',' -and $depth -eq 0) { break }
        $Pos.Value++
    }
    $Out.Add(@{ Path = $Prefix; Value = $S.Substring($start, $Pos.Value - $start).Trim(); IsString = $false; Line = $Line })
}

function Read-TomlEntry([string]$Rel) {
    $out = New-Object System.Collections.Generic.List[object]
    $table = @()
    foreach ($st in (Split-TomlStatement (Read-Text $Rel))) {
        $s = $st.Text
        try {
            $pos = 0
            if ($s.StartsWith('[[')) {
                $pos = 2; $table = Read-TomlKey $s ([ref]$pos)
                if ($s.Substring($pos).Trim() -cne ']]') { throw 'bad array-of-tables header' }
            }
            elseif ($s.StartsWith('[')) {
                $pos = 1; $table = Read-TomlKey $s ([ref]$pos)
                if ($s.Substring($pos).Trim() -cne ']') { throw 'bad table header' }
            }
            else {
                $key = Read-TomlKey $s ([ref]$pos)
                if ($pos -ge $s.Length -or $s[$pos] -ne '=') { throw "expected '='" }
                $pos++
                Read-TomlValue $s ([ref]$pos) ($table + $key) $out $st.Line
                if ($s.Substring($pos).Trim() -ne '') { throw "unexpected text '$($s.Substring($pos).Trim())'" }
            }
        }
        catch { throw "${Rel} line $($st.Line): could not read TOML ($($_.Exception.Message))" }
    }
    $out
}

# ------------------------------------------------------------------- checks

$files = Get-GitRecords @('ls-files', '-z', '--cached', '--others', '--exclude-standard')
$files = @($files | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf })
$rustFiles = @($files | Where-Object { $_ -match '\.rs$' })

$problems = New-Object System.Collections.Generic.List[string]

# A lint list: allow( ... ), expect( ... ) or warn( ... ). Strings may hold
# parentheses, so they are matched whole.
$listPattern = '\b(allow|expect|warn)\s*\(((?:[^()"]|"(?:[^"\\]|\\.)*")*)\)'
$reasonPattern = '\breason\s*=\s*"(?:[^"\\]|\\.)*"'

# Lint groups, from `rustc -W help` and `cargo clippy -- -W help` on Rust
# 1.100.1, plus the clippy::all and rustdoc::all aliases.
$groups = @(
    'warnings', 'deprecated_safe', 'future_incompatible', 'keyword_idents',
    'let_underscore', 'nonstandard_style', 'refining_impl_trait',
    'rust_2018_compatibility', 'rust_2018_idioms', 'rust_2021_compatibility',
    'rust_2024_compatibility', 'unknown_or_malformed_diagnostic_attributes', 'unused',
    'clippy::all', 'clippy::cargo', 'clippy::complexity', 'clippy::correctness',
    'clippy::default', 'clippy::nursery', 'clippy::pedantic', 'clippy::perf',
    'clippy::restriction', 'clippy::style', 'clippy::suspicious', 'rustdoc::all'
)

# 1 and 2: attribute checks.
foreach ($file in $rustFiles) {
    $text = Read-Text $file
    $inWinsys = $file -like 'crates/winsys/*'
    foreach ($m in [regex]::Matches($text, $listPattern)) {
        $line = Get-LineNumber $text $m.Index
        $lints = [regex]::Replace($m.Groups[2].Value, $reasonPattern, '')
        foreach ($lint in ($lints -split ',')) {
            $name = ($lint -replace '\s+', '').Replace('-', '_')
            if ($name -eq '') { continue }
            if ($name -eq 'unsafe_code' -and -not $inWinsys) {
                $problems.Add("${file}:${line}: only crates/winsys may allow unsafe_code (M2, C1): $($m.Groups[1].Value)($name)")
            }
            if ($groups -contains $name) {
                $problems.Add("${file}:${line}: lint escapes must name single lints, not the group '$name' (C1)")
            }
        }
    }
}

# 3a: member manifests inherit the workspace lints and add nothing.
$meta = Invoke-NativeUtf8 'cargo' @('metadata', '--no-deps', '--format-version', '1', '--locked')
if ($meta.Code -ne 0) { Write-Host 'check-lint-policy: cargo metadata failed.'; exit 1 }
$metadata = $meta.Out | ConvertFrom-Json
$rootPrefix = ($root -replace '/', '\').TrimEnd('\') + '\'
foreach ($pkg in $metadata.packages) {
    $rel = ($pkg.manifest_path -replace '/', '\').Substring($rootPrefix.Length).Replace('\', '/')
    try { $entries = @(Read-TomlEntry $rel) }
    catch { $problems.Add("$($_.Exception.Message) (M2)"); continue }
    $inherits = $false
    foreach ($e in $entries) {
        if ($e.Path.Count -eq 0 -or $e.Path[0] -cne 'lints') { continue }
        if ($e.Path.Count -eq 2 -and $e.Path[1] -ceq 'workspace' -and -not $e.IsString -and $e.Value -ceq 'true') {
            $inherits = $true
        }
        else {
            $problems.Add("${rel} line $($e.Line): sets '$($e.Path -join '.')'; members only have [lints] workspace = true (M2)")
        }
    }
    if (-not $inherits) { $problems.Add("${rel}: missing [lints] workspace = true (M2)") }
}

# 3b: the root workspace lints are present at deny, and none is lower.
$required = @{
    'rust.unsafe_code'                       = 'deny'
    'clippy.pedantic'                        = 'deny'
    'clippy.allow_attributes'                = 'deny'
    'clippy.allow_attributes_without_reason' = 'deny'
}
try {
    $levels = @{}
    foreach ($e in (Read-TomlEntry 'Cargo.toml')) {
        if ($e.Path.Count -lt 2 -or $e.Path[0] -cne 'workspace' -or $e.Path[1] -cne 'lints') { continue }
        $p = @($e.Path | Select-Object -Skip 2)
        if ($p.Count -eq 2 -and $e.IsString) { $level = $e.Value }
        elseif ($p.Count -eq 3 -and $p[2] -ceq 'level' -and $e.IsString) { $level = $e.Value }
        elseif ($p.Count -eq 3 -and $p[2] -ceq 'priority' -and -not $e.IsString) { continue }
        else {
            $problems.Add("Cargo.toml line $($e.Line): unexpected workspace lint setting '$($e.Path -join '.')' (M2)")
            continue
        }
        $name = "$($p[0]).$($p[1].Replace('-', '_'))"
        $levels[$name] = $level
        if ($level -cne 'deny' -and $level -cne 'forbid') {
            $problems.Add("Cargo.toml line $($e.Line): workspace lint '$name' is '$level'; workspace lints are deny (M2, M3)")
        }
    }
    foreach ($name in $required.Keys) {
        if (-not $levels.ContainsKey($name)) {
            $problems.Add("Cargo.toml: the workspace lint '$name' is missing; it must be '$($required[$name])' (M2, M3, C1)")
        }
        elseif ($levels[$name] -cne $required[$name]) {
            $problems.Add("Cargo.toml: the workspace lint '$name' is '$($levels[$name])'; it must be '$($required[$name])' (M2, M3, C1)")
        }
    }
}
catch { $problems.Add("$($_.Exception.Message) (M2)") }

# 3c: cargo config and workflow rustflags.
$lowering = '(?<![\w-])(-A|-W|--allow|--warn|--force-warn|--cap-lints)'
foreach ($file in $files) {
    if ($file -match '(^|/)\.cargo/config(\.toml)?$') {
        $text = Read-Text $file
        foreach ($m in [regex]::Matches($text, $lowering)) {
            $problems.Add("${file}:$(Get-LineNumber $text $m.Index): cargo config passes a lint-lowering flag '$($m.Value)' (M2)")
        }
    }
    elseif ($file -match '^\.github/workflows/.+\.ya?ml$') {
        $text = Read-Text $file
        foreach ($line in ($text -split "`n")) {
            if ($line -match 'RUSTFLAGS' -and $line -match $lowering) {
                $problems.Add("${file}: a workflow passes lint-lowering RUSTFLAGS: '$($line.Trim())' (M2)")
            }
        }
    }
}

# 4: only winsys depends directly on the Windows API crates (P1.1 K28).
$windowsCrates = @('windows-sys', 'windows')
foreach ($pkg in $metadata.packages) {
    if ($pkg.name -ceq 'svapna-winsys') { continue }
    foreach ($dep in @($pkg.dependencies)) {
        if ($windowsCrates -contains $dep.name) {
            $kind = if ($dep.kind) { $dep.kind } else { 'normal' }
            $problems.Add("$($pkg.name): depends directly on '$($dep.name)' ($kind); only svapna-winsys may (P1.1 K28)")
        }
    }
}

if ($problems.Count -gt 0) {
    Write-Host 'Lint policy check failed:'
    $problems | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "lint policy check: OK ($($rustFiles.Count) Rust files, $(@($metadata.packages).Count) manifests)."
exit 0
