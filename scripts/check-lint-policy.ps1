<#
.SYNOPSIS
    Checks that nothing in the repo weakens the workspace lints
    (P1.0 M2, C1, C18; acceptance A4, A14, A15). Run by the pre-push hook and
    by scripts/ci.ps1.

.DESCRIPTION
    Three checks, all plain text matches that fail closed:

    1. Unsafe escapes: no allow(...), expect(...) or warn(...) lint list names
       unsafe_code in any .rs file outside crates/winsys/, in any attribute
       form (outer #[...], inner #![...], inside cfg_attr(...)).
    2. Group escapes: no allow(...), expect(...) or warn(...) lint list in any
       .rs file names a lint group (clippy::pedantic, warnings, unused, ...).
       Inline escapes must name single lints (C1).
    3. Lint config: every workspace member's Cargo.toml has exactly
       `[lints] workspace = true` and no lint table of its own; the root
       [workspace.lints.*] tables set nothing to allow or warn; no
       .cargo/config(.toml) passes lint-lowering flags (-A, -W, --allow,
       --warn, --force-warn, --cap-lints); no workflow sets RUSTFLAGS with them.
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (& git rev-parse --show-toplevel)
if ($LASTEXITCODE -ne 0) { Write-Host 'check-lint-policy: not inside a git work tree.'; exit 1 }
$root = $root.Trim()
Set-Location -LiteralPath $root

function Read-Text([string]$Path) {
    [System.IO.File]::ReadAllText((Join-Path $root $Path))
}

function Get-LineNumber([string]$Text, [int]$Index) {
    ($Text.Substring(0, $Index) -split "`n").Count
}

$files = @(& git ls-files --cached --others --exclude-standard)
if ($LASTEXITCODE -ne 0) { Write-Host 'check-lint-policy: git ls-files failed.'; exit 1 }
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

# 3a: member manifests.
$metadataJson = & cargo metadata --no-deps --format-version 1 --locked
if ($LASTEXITCODE -ne 0) { Write-Host 'check-lint-policy: cargo metadata failed.'; exit 1 }
$metadata = ($metadataJson -join "`n") | ConvertFrom-Json
$rootPrefix = ($root -replace '/', '\').TrimEnd('\') + '\'
foreach ($pkg in $metadata.packages) {
    $manifest = $pkg.manifest_path -replace '/', '\'
    $rel = $manifest.Substring($rootPrefix.Length).Replace('\', '/')
    $lines = @(Read-Text $rel) -split "`r?`n"
    $section = ''
    $lintsBody = $null
    foreach ($raw in $lines) {
        $l = ($raw -replace '#.*$', '').Trim()
        if ($l -eq '') { continue }
        if ($l -match '^\[\s*([^\]]+?)\s*\]$') {
            $section = $Matches[1]
            if ($section -eq 'lints') { $lintsBody = New-Object System.Collections.Generic.List[string] }
            elseif ($section -like 'lints.*') { $problems.Add("${rel}: has its own [$section] table; members only inherit the workspace lints (M2)") }
            continue
        }
        if ($l -match '^lints\s*[.=]') { $problems.Add("${rel}: sets lints inline ('$l'); use [lints] workspace = true (M2)") }
        if ($section -eq 'lints') { $lintsBody.Add(($l -replace '\s+', '')) }
    }
    if ($null -eq $lintsBody) {
        $problems.Add("${rel}: missing [lints] workspace = true (M2)")
    }
    elseif ($lintsBody.Count -ne 1 -or $lintsBody[0] -ne 'workspace=true') {
        $problems.Add("${rel}: [lints] must hold only 'workspace = true' (M2)")
    }
}

# 3b: the root workspace lint tables set nothing to allow or warn.
$rootLines = (Read-Text 'Cargo.toml') -split "`r?`n"
$section = ''
foreach ($raw in $rootLines) {
    $l = ($raw -replace '#.*$', '').Trim()
    if ($l -match '^\[\s*([^\]]+?)\s*\]$') { $section = $Matches[1]; continue }
    if ($section -like 'workspace.lints*' -and $l -match '"(allow|warn|expect|force-warn)"') {
        $problems.Add("Cargo.toml: [$section] lowers a lint: '$l' (M2)")
    }
}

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

if ($problems.Count -gt 0) {
    Write-Host 'Lint policy check failed:'
    $problems | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "lint policy check: OK ($($rustFiles.Count) Rust files, $(@($metadata.packages).Count) manifests)."
exit 0
