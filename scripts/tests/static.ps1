# The test agent's fast static checks for P1.0 to P1.6 and P2.1 (C14, C17), run by ci.ps1 after pnpm install; exits 1 if any check fails.
[CmdletBinding()]
param([switch]$SkipScriptCases)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$OutputEncoding = New-Object System.Text.UTF8Encoding $false

$root = (& git -C $PSScriptRoot rev-parse --show-toplevel)
if ($LASTEXITCODE -ne 0) { Write-Host 'static.ps1: not inside a git work tree.'; exit 1 }
$root = "$root".Trim()
Set-Location -LiteralPath $root

$script:failures = New-Object System.Collections.Generic.List[string]
$script:passed = 0
$script:skipped = 0
$script:inScriptCase = $false
$script:outsideReads = New-Object System.Collections.Generic.List[string]

# C24.34: a case marked -ScriptCase may read only these three folders; anything else it reads fails it, a swallowed error or not.
function Add-ScriptCaseRead([string]$Path) {
    if (-not $script:inScriptCase) { return }
    $base = [System.IO.Path]::GetFullPath($root).TrimEnd('\') + '\'
    $full = [System.IO.Path]::GetFullPath((Join-Path $root $Path))
    $rel = if ($full.StartsWith($base, [System.StringComparison]::OrdinalIgnoreCase)) { $full.Substring($base.Length).Replace('\', '/') } else { $full }
    if ($rel -notmatch '^(\.github|\.githooks|scripts)/') { $script:outsideReads.Add($rel) }
}

function Read-Text([string]$Path) {
    Add-ScriptCaseRead $Path
    [System.IO.File]::ReadAllText((Join-Path $root $Path))
}

# Returns @{ Code; Out } with stdout lines only; never throws on stderr.
function Invoke-Native([string]$Exe, [string[]]$ArgList, [string]$InputText = $null, [string]$WorkDir = $root) {
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    Push-Location -LiteralPath $WorkDir
    try {
        $global:LASTEXITCODE = 0
        if ($null -ne $InputText) { $out = $InputText | & $Exe @ArgList 2>$null }
        else { $out = & $Exe @ArgList 2>$null }
        $code = $LASTEXITCODE
    }
    finally {
        Pop-Location
        $ErrorActionPreference = $old
    }
    return @{ Code = $code; Out = @($out | ForEach-Object { "$_" }) }
}

# The body returns problem strings (none means pass); an exception counts as a failure.
# -ScriptCase marks a case whose result depends only on .github/, .githooks/, scripts/ and the installed tools; the skip switch leaves it out (C24.34).
function Test-Case([string]$Id, [string]$Title, [scriptblock]$Body, [switch]$ScriptCase) {
    # SVAPNA_STATIC_ONLY, a regex on the case id, runs some cases alone while a case is being written.
    if ($env:SVAPNA_STATIC_ONLY -and $Id -notmatch $env:SVAPNA_STATIC_ONLY) { return }
    if ($ScriptCase -and $SkipScriptCases) { $script:skipped++; return }
    $problems = @()
    $script:outsideReads.Clear()
    $script:inScriptCase = [bool]$ScriptCase
    try { $problems = @(& $Body | Where-Object { $null -ne $_ -and "$_" -ne '' }) }
    catch { $problems = @("exception: $($_.Exception.Message)$(if ($env:SVAPNA_STATIC_TRACE) { " at $($_.ScriptStackTrace)" })") }
    $script:inScriptCase = $false
    $problems += @($script:outsideReads | Sort-Object -Unique | ForEach-Object { "reads $_, outside .github/, .githooks/ and scripts/, so it is no script case (C24.34)" })
    if ($problems.Count -eq 0) {
        Write-Host "PASS $Id $Title"
        $script:passed++
    }
    else {
        Write-Host "FAIL $Id $Title"
        foreach ($p in $problems) { Write-Host "     - $p" }
        $script:failures.Add("$Id $Title")
    }
}

function Write-SkippedCount { if ($SkipScriptCases) { Write-Host "static.ps1: $($script:skipped) script cases skipped: only the CI scripts and the workflow decide them (C24.34)." } }

# Good enough for this repo's flat manifests; not a general TOML parser.
function Get-TomlSections([string]$Path) {
    $sections = [ordered]@{ '' = (New-Object System.Collections.Generic.List[string]) }
    $current = ''
    foreach ($raw in ((Read-Text $Path) -split "`r?`n")) {
        $l = ($raw -replace '\s+#.*$', '' -replace '^#.*$', '').Trim()
        if ($l -eq '') { continue }
        if ($l -match '^\[\[?\s*([^\]]+?)\s*\]\]?$') {
            $current = $Matches[1]
            if (-not $sections.Contains($current)) { $sections[$current] = New-Object System.Collections.Generic.List[string] }
            continue
        }
        $sections[$current].Add($l)
    }
    return $sections
}

function Get-VersionsMd { Read-Text 'docs/versions.md' }

# True if versions.md has a table row whose first two cells are Name and Version.
function Test-VersionRow([string]$Md, [string]$Name, [string]$Version) {
    $pattern = '(?m)^\|\s*' + [regex]::Escape($Name) + '(\s*\([^|]*\))?\s*\|\s*' + [regex]::Escape($Version) + '\s*\|'
    return [regex]::IsMatch($Md, $pattern)
}

$cargoMeta = $null
function Get-CargoMetadata {
    Add-ScriptCaseRead 'Cargo.toml'
    if ($null -eq $script:cargoMeta) {
        $r = Invoke-Native 'cargo' @('metadata', '--no-deps', '--format-version', '1', '--locked')
        if ($r.Code -ne 0) { throw "cargo metadata failed (exit $($r.Code))" }
        $script:cargoMeta = ($r.Out -join "`n") | ConvertFrom-Json
    }
    return $script:cargoMeta
}

function Get-RelPath([string]$Abs) {
    $prefix = ($root -replace '/', '\').TrimEnd('\') + '\'
    return ($Abs -replace '/', '\').Substring($prefix.Length).Replace('\', '/')
}

$packageJson = (Read-Text 'app/package.json') | ConvertFrom-Json
$ciPs1 = Read-Text 'scripts/ci.ps1'
$preCommit = Read-Text '.githooks/pre-commit'
$prePush = Read-Text '.githooks/pre-push'
$hookLib = Read-Text '.githooks/lib.sh'
$workflowFiles = @(& git ls-files '.github/workflows/*.yml' '.github/workflows/*.yaml')

function Get-NpmDeps([string]$Kind) {
    $o = $packageJson.PSObject.Properties[$Kind]
    if ($null -eq $o) { return @() }
    return @($o.Value.PSObject.Properties | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Spec = "$($_.Value)" } })
}

# Direct Rust dependencies of every workspace member: name, version requirement, is-path.
function Get-RustDeps {
    $deps = @()
    foreach ($pkg in (Get-CargoMetadata).packages) {
        foreach ($d in $pkg.dependencies) {
            $deps += [pscustomobject]@{ Crate = $pkg.name; Name = $d.name; Req = "$($d.req)"; Path = ($null -ne $d.PSObject.Properties['path'] -and $null -ne $d.path) }
        }
    }
    return $deps
}

function Get-CargoLockVersion([string]$Name) {
    $m = [regex]::Matches((Read-Text 'Cargo.lock'), '(?m)^name = "' + [regex]::Escape($Name) + '"\r?\nversion = "([^"]+)"')
    return @($m | ForEach-Object { $_.Groups[1].Value })
}

function Get-PnpmLockVersion([string]$Name) {
    $lock = Read-Text 'app/pnpm-lock.yaml'
    $q = "'?" + [regex]::Escape($Name) + "'?"
    $m = [regex]::Match($lock, '(?m)^\s+' + $q + ':\r?\n\s+specifier:\s*\S+\r?\n\s+version:\s*([^\s(]+)')
    if ($m.Success) { return $m.Groups[1].Value }
    return $null
}

function Get-CleanVersion([string]$Spec) { ($Spec -replace '^[\^~=<>v ]+', '').Trim() }

$pinnedRust = $null
$tc = Read-Text 'rust-toolchain.toml'
if ($tc -match '(?m)^\s*channel\s*=\s*"([^"]+)"') { $pinnedRust = $Matches[1] }

# ---------------------------------------------------------------------------
Write-Host '==> P1.0 static checks (scripts/tests/static.ps1)'

Test-Case 'T-P1.0-03' 'workspace members, names, publish, targets' {
    $meta = Get-CargoMetadata
    $expected = @('crates/protocol', 'crates/ipc', 'crates/provider', 'crates/store', 'crates/policy', 'crates/judge', 'crates/memory', 'crates/dream', 'crates/agent', 'crates/winsys', 'crates/mcp', 'crates/daemon', 'app/src-tauri', 'tools/judge-eval')
    $dirs = @($meta.packages | ForEach-Object { (Split-Path (Get-RelPath $_.manifest_path) -Parent).Replace('\', '/') })
    $missing = @($expected | Where-Object { $dirs -notcontains $_ })
    $extra = @($dirs | Where-Object { $expected -notcontains $_ })
    if ($missing.Count) { "missing members: $($missing -join ', ')" }
    if ($extra.Count) { "unexpected members: $($extra -join ', ')" }
    if (@($meta.workspace_members).Count -ne 14) { "expected 14 workspace members, got $(@($meta.workspace_members).Count)" }
    foreach ($p in $meta.packages) {
        $dir = (Split-Path (Get-RelPath $p.manifest_path) -Parent).Replace('\', '/')
        if ($p.name -notlike 'svapna-*') { "$($p.name): name lacks the svapna- prefix" }
        if ($null -eq $p.publish -or @($p.publish).Count -ne 0) { "$($p.name): publish is not false" }
        $kinds = @($p.targets | ForEach-Object { $_.kind } | ForEach-Object { $_ })
        if ($dir -eq 'crates/daemon') { if ($kinds -notcontains 'bin') { 'svapna-daemon has no bin target' } }
        elseif ($dir -like 'crates/*') { if ($kinds -notcontains 'lib') { "$($p.name) has no lib target" } }
        if ($dir -eq 'tools/judge-eval') { foreach ($kind in 'lib', 'bin') { if ($kinds -notcontains $kind) { "$($p.name) has no $kind target" } } }
        if ($dir -eq 'app/src-tauri') {
            $lib = @($p.targets | Where-Object { @($_.kind) -contains 'lib' -or @($_.kind) -contains 'rlib' -or @($_.kind) -contains 'cdylib' -or @($_.kind) -contains 'staticlib' })
            $bin = @($p.targets | Where-Object { @($_.kind) -contains 'bin' })
            if ($lib.Count -eq 0 -or $bin.Count -eq 0) { 'Tauri crate needs a lib and a bin target' }
            else {
                $libNames = @($lib | ForEach-Object { $_.name.Replace('-', '_') })
                foreach ($b in $bin) { if ($libNames -contains $b.name.Replace('-', '_')) { "Tauri lib and bin targets share the name '$($b.name)' (S1, PDB clash)" } }
            }
        }
    }
}

Test-Case 'T-P1.0-04' 'rust-toolchain.toml pins an exact stable version with rustfmt and clippy' {
    if ($null -eq $pinnedRust) { 'no channel in rust-toolchain.toml' }
    elseif ($pinnedRust -notmatch '^\d+\.\d+\.\d+$') { "channel '$pinnedRust' is not an exact X.Y.Z version" }
    if ($tc -notmatch '(?s)components\s*=\s*\[[^\]]*"rustfmt"') { 'components lacks rustfmt' }
    if ($tc -notmatch '(?s)components\s*=\s*\[[^\]]*"clippy"') { 'components lacks clippy' }
    if ($pinnedRust -and -not [regex]::IsMatch((Get-VersionsMd), '(?m)^\|\s*Rust[^|]*\|\s*' + [regex]::Escape($pinnedRust) + '\s*\|')) { "docs/versions.md has no Rust row for $pinnedRust" }
}

Test-Case 'T-P1.0-57' 'rustup selects the pinned toolchain in the repo' {
    $r = Invoke-Native 'rustup' @('show', 'active-toolchain')
    $line = ($r.Out -join ' ')
    if ($r.Code -ne 0) { "rustup show active-toolchain failed ($($r.Code))" }
    elseif ($line -notmatch ('^' + [regex]::Escape($pinnedRust) + '-')) { "active toolchain is '$line', expected $pinnedRust" }
    elseif ($line -notmatch 'rust-toolchain\.toml') { "active toolchain is not selected by rust-toolchain.toml: '$line'" }
    $v = Invoke-Native 'rustc' @('--version')
    if (($v.Out -join ' ') -notmatch ('^rustc ' + [regex]::Escape($pinnedRust) + '\b')) { "rustc reports '$($v.Out -join ' ')'" }
}

Test-Case 'T-P1.0-05' 'README "Building svapna" section (presence parts)' {
    $readme = Read-Text 'README.md'
    $m = [regex]::Match($readme, '(?ms)^##\s+Building svapna\s*$(.*?)(?=^##\s|\z)')
    if (-not $m.Success) { 'README.md has no "## Building svapna" section'; return }
    $s = $m.Groups[1].Value
    foreach ($need in @('Visual Studio Build Tools', 'C++', 'Windows SDK', 'rustup', 'Node', 'pnpm', 'Git for Windows', 'cargo-deny')) {
        if ($s.IndexOf($need) -lt 0) { "prerequisites do not mention '$need' (S8)" }
    }
    if ($s -notmatch '(?m)^\s*git config core\.hooksPath \.githooks\s*$') { 'missing the exact line: git config core.hooksPath .githooks' }
    if ($s -notmatch 'scripts/ci\.ps1') { 'does not name scripts/ci.ps1' }
    if ($s -notmatch 'scripts/gen-types\.ps1') { 'does not name the ts-rs generation command (C13)' }
}

Test-Case 'T-P1.0-06' '.gitattributes forces LF; no CRLF in tracked text files (S9, A12)' {
    $ga = Read-Text '.gitattributes'
    if ($ga -notmatch '(?m)^\*\s+text(=auto)?\s+eol=lf\s*$') { '.gitattributes lacks "* text=auto eol=lf"' }
    if ($ga -notmatch '(?m)^\*\.ico\s+binary') { '.gitattributes does not mark .ico as binary' }
    if ($ga -notmatch '(?m)^\*\.png\s+binary') { '.gitattributes does not mark .png as binary' }
    $r = Invoke-Native 'git' @('ls-files', '--eol')
    foreach ($line in $r.Out) {
        if ($line -match '^i/(\S+)\s+w/(\S+)\s+attr/(.*?)\t(.+)$') {
            $i = $Matches[1]; $w = $Matches[2]; $path = $Matches[4]
            if ($i -eq 'crlf' -or $i -eq 'mixed') { "committed with CRLF: $path" }
            # The hook harness checks the working copy in a fresh clone (T-P1.0-06); old checkouts can keep pre-.gitattributes CRLF files.
            $null = $w
        }
    }
}

Test-Case 'T-P1.0-16' 'hooks are plain bash scripts; no hook helper package (M8, C10)' {
    foreach ($h in @('.githooks/pre-commit', '.githooks/pre-push')) {
        if (-not (Test-Path -LiteralPath $h)) { "$h is missing"; continue }
        $first = ((Read-Text $h) -split "`n")[0]
        if ($first -notmatch '^#!\s*(/usr/bin/env\s+(ba)?sh|/bin/(ba)?sh)\s*$') { "$h shebang is '$first'" }
    }
    $banned = @('husky', 'lefthook', 'simple-git-hooks', 'pre-commit', 'yorkie', 'lint-staged', 'nano-staged', 'ghooks', 'git-hooks')
    foreach ($kind in @('dependencies', 'devDependencies', 'optionalDependencies')) {
        foreach ($d in (Get-NpmDeps $kind)) { if ($banned -contains $d.Name) { "package.json $kind has hook helper '$($d.Name)'" } }
    }
    $scripts = $packageJson.PSObject.Properties['scripts']
    if ($null -ne $scripts) {
        foreach ($s in @('prepare', 'postinstall', 'preinstall', 'install')) {
            if ($null -ne $scripts.Value.PSObject.Properties[$s]) { "package.json has a '$s' script" }
        }
    }
    if ((Read-Text 'Cargo.lock') -match 'name = "cargo-husky"') { 'Cargo.lock has cargo-husky' }
    if ($preCommit -notmatch 'git diff --cached') { 'pre-commit does not select staged files itself (C10)' }
}

Test-Case 'T-P1.0-23' 'tsconfig strict flags are on and tsc enforces them (M5)' {
    $ts = (Read-Text 'app/tsconfig.json') | ConvertFrom-Json
    foreach ($f in @('strict', 'noUncheckedIndexedAccess', 'exactOptionalPropertyTypes')) {
        $p = $ts.compilerOptions.PSObject.Properties[$f]
        if ($null -eq $p -or $p.Value -ne $true) { "compilerOptions.$f is not true" }
    }
    if ($null -ne $ts.PSObject.Properties['files'] -and @($ts.files).Count -eq 0 -and $null -eq $ts.PSObject.Properties['include']) { 'tsconfig is solution-style (files: [])' }
    if ($null -eq $ts.PSObject.Properties['include'] -or @($ts.include) -notcontains 'src') { 'tsconfig include does not contain "src"' }
    $tsc = Join-Path $root 'app/node_modules/typescript/bin/tsc'
    if (-not (Test-Path -LiteralPath $tsc)) { 'app/node_modules/typescript is missing (run pnpm install first)'; return }
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-tsc-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $base = (Join-Path $root 'app/tsconfig.json').Replace('\', '/')
        [System.IO.File]::WriteAllText((Join-Path $tmp 'tsconfig.json'), "{ `"extends`": `"$base`", `"include`": [`"*.ts`"] }")
        [System.IO.File]::WriteAllText((Join-Path $tmp 'unchecked.ts'), "const a: number[] = [];`nexport const x: number = a[0];`n")
        [System.IO.File]::WriteAllText((Join-Path $tmp 'exactopt.ts'), "type T = { p?: string };`nexport const t: T = { p: undefined };`n")
        [System.IO.File]::WriteAllText((Join-Path $tmp 'plain.ts'), "export const n: number = `"x`";`n")
        [System.IO.File]::WriteAllText((Join-Path $tmp 'ok.ts'), "export const ok: number = 1;`n")
        $r = Invoke-Native 'node' @($tsc, '-p', (Join-Path $tmp 'tsconfig.json'), '--pretty', 'false') -WorkDir $tmp
        $text = $r.Out -join "`n"
        if ($r.Code -eq 0) { 'tsc passed on fixtures that must fail' }
        foreach ($f in @('unchecked.ts', 'exactopt.ts', 'plain.ts')) {
            if ($text -notmatch ([regex]::Escape($f) + '\(\d+,\d+\): error TS')) { "tsc did not report an error in $f" }
        }
        if ($text -match 'ok\.ts\(') { "tsc reported an error in the clean fixture: $text" }
    }
    finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}

# typescript-eslint's project service only sees files tsconfig includes, so fixtures go in a temporary folder under app/src.
$fixtures = @(
    # Expectation: the rule id that must be reported, '' for no errors at all, '*' for any error.
    @('control', 'ok.ts', "export const ok = 1;`n", ''),
    @('T-P1.0-53a jsx', 'a.tsx', "export const A = () => <div dangerouslySetInnerHTML={{ __html: `"x`" }} />;`n", 'no-restricted-syntax'),
    @('T-P1.0-53b nested', 'a/b/c.tsx', "export const A = () => <div dangerouslySetInnerHTML={{ __html: `"x`" }} />;`n", 'no-restricted-syntax'),
    @('T-P1.0-53c createElement', 'ce.ts', "import { createElement } from `"react`";`n`nexport const e = createElement(`"div`", {`n  dangerouslySetInnerHTML: { __html: `"x`" },`n});`n", 'no-restricted-syntax'),
    @('T-P1.0-53c string key', 'sk.ts', "import { createElement } from `"react`";`n`nexport const e = createElement(`"div`", {`n  `"dangerouslySetInnerHTML`": { __html: `"x`" },`n});`n", 'no-restricted-syntax'),
    @('T-P1.0-53d js', 'js.js', "export const p = { dangerouslySetInnerHTML: { __html: `"x`" } };`n", 'no-restricted-syntax'),
    @('T-P1.0-53e test file', 't.test.tsx', "export const A = () => <div dangerouslySetInnerHTML={{ __html: `"x`" }} />;`n", 'no-restricted-syntax'),
    @('T-P1.0-54 unnecessary-condition', 'uc.ts', "export function f(s: `"a`"): number {`n  if (s) {`n    return 1;`n  }`n  return 0;`n}`n", '@typescript-eslint/no-unnecessary-condition'),
    @('T-P1.0-54 non-null', 'nn.ts', "export function f(x: string | undefined): string {`n  return x!;`n}`n", '@typescript-eslint/no-non-null-assertion'),
    @('T-P1.0-09 floating promise', 'fp.ts', "export {};`nfetch(`"x`");`n", '@typescript-eslint/no-floating-promises'),
    @('T-P1.0-68 js eslint error', 'bad.js', "export function f() {`n  return undefinedThing;`n}`n", 'no-undef'),
    @('T-P1.0-67a no description', 'd1.ts', "export {};`n// eslint-disable-next-line @typescript-eslint/no-floating-promises`nfetch(`"x`");`n", '@eslint-community/eslint-comments/require-description'),
    @('T-P1.0-67b named + description', 'd2.ts', "export {};`n// eslint-disable-next-line @typescript-eslint/no-floating-promises -- fixture`nfetch(`"x`");`n", ''),
    @('T-P1.0-67c blanket next-line', 'd3.ts', "export {};`n// eslint-disable-next-line -- fixture`nfetch(`"x`");`n", '@eslint-community/eslint-comments/no-unlimited-disable'),
    @('T-P1.0-67c blanket file', 'd4.ts', "/* eslint-disable -- fixture */`nexport {};`nfetch(`"x`");`n", '@eslint-community/eslint-comments/no-unlimited-disable'),
    @('T-P1.0-67c blanket file, no description', 'd4b.ts', "/* eslint-disable */`nexport {};`nfetch(`"x`");`n", '@eslint-community/eslint-comments/no-unlimited-disable'),
    @('T-P1.0-67d disable the ban', 'd5.tsx', "// eslint-disable-next-line no-restricted-syntax -- fixture`nexport const A = () => <div dangerouslySetInnerHTML={{ __html: `"x`" }} />;`n", '@eslint-community/eslint-comments/no-restricted-disable'),
    @('T-P1.0-67d disable the ban, block', 'd5b.tsx', "/* eslint-disable no-restricted-syntax -- fixture */`nexport const A = () => <div dangerouslySetInnerHTML={{ __html: `"x`" }} />;`n", '@eslint-community/eslint-comments/no-restricted-disable'),
    @('T-P1.0-67d inline config', 'd6.tsx', "/* eslint no-restricted-syntax: `"off`" -- fixture */`nexport const A = () => <div dangerouslySetInnerHTML={{ __html: `"x`" }} />;`n", '*')
)

$fxDirName = '__svapna_static_fixtures_' + [guid]::NewGuid().ToString('N').Substring(0, 8)
$fxDir = Join-Path $root "app/src/$fxDirName"
$fxResults = @{}
$fxError = $null
$eslintBin = Join-Path $root 'app/node_modules/eslint/bin/eslint.js'
if (-not (Test-Path -LiteralPath $eslintBin)) { $fxError = 'app/node_modules/eslint is missing (run pnpm install first)' }
else {
    try {
        foreach ($fx in $fixtures) {
            $path = Join-Path $fxDir $fx[1]
            New-Item -ItemType Directory -Force -Path (Split-Path $path -Parent) | Out-Null
            [System.IO.File]::WriteAllText($path, $fx[2])
        }
        $r = Invoke-Native 'node' @($eslintBin, '--format', 'json', '--no-warn-ignored', "src/$fxDirName") -WorkDir (Join-Path $root 'app')
        $json = ($r.Out -join "`n").Trim()
        if ($json -eq '') { $fxError = "ESLint printed nothing (exit $($r.Code))" }
        else {
            $base = (Resolve-Path -LiteralPath $fxDir).Path.TrimEnd('\')
            # PS 5.1 emits a JSON array as one object; assign it, then enumerate.
            $parsed = $json | ConvertFrom-Json
            foreach ($res in $parsed) {
                $rel = $res.filePath.Substring($base.Length + 1).Replace('\', '/')
                $fxResults[$rel] = @($res.messages)
            }
        }
    }
    catch { $fxError = $_.Exception.Message }
    finally { if (Test-Path -LiteralPath $fxDir) { Remove-Item -LiteralPath $fxDir -Recurse -Force } }
}

foreach ($fx in $fixtures) {
    $fxId = $fx[0]; $fxFile = $fx[1]; $fxWant = $fx[3]
    Test-Case "ESLint $fxId" "($fxFile)" {
        if ($fxError) { $fxError; return }
        if (-not $fxResults.ContainsKey($fxFile)) { 'ESLint did not report on this file'; return }
        $msgs = @($fxResults[$fxFile])
        $fatal = @($msgs | Where-Object { $null -ne $_.PSObject.Properties['fatal'] -and $_.fatal })
        if ($fatal.Count) { "parse error: $($fatal[0].message)"; return }
        $rules = @($msgs | Where-Object { $_.severity -eq 2 } | ForEach-Object { if ($null -eq $_.ruleId) { '(no rule)' } else { $_.ruleId } })
        if ($fxWant -eq '') { if ($rules.Count -gt 0) { "expected no errors, got: $($rules -join ', ')" } }
        elseif ($fxWant -eq '*') { if ($rules.Count -eq 0) { 'expected an error, got none' } }
        elseif ($rules -notcontains $fxWant) { "expected $fxWant, got: $(if ($rules.Count) { $rules -join ', ' } else { 'no errors' })" }
    }
}

function Get-IfExpr([string]$Value) {
    if ($Value -match '^\$\{\{\s*(.*?)\s*\}\}$') { return $Matches[1] }
    return $Value
}

# Good enough for this repo's flat workflow: jobs at two spaces, their keys at four, steps at six.
function Get-WorkflowSteps([string]$Yaml) {
    $steps = @()
    $cur = $null
    $job = ''
    $inJobs = $false
    foreach ($line in ($Yaml -split "`r?`n")) {
        $flush = $false
        if ($line -match '^\S') { $flush = $true; $inJobs = $line -match '^jobs:' }
        elseif ($inJobs -and $line -match '^ {2}([\w-]+):\s*$') { $flush = $true; $job = $Matches[1] }
        elseif ($line -match '^ {6}-\s') { if ($null -ne $cur) { $steps += , @($cur.Job, $cur.Lines) }; $cur = @{ Job = $job; Lines = (New-Object System.Collections.Generic.List[string]) } }
        elseif ($line -match '^ {2,4}\S') { $flush = $true }
        if ($flush) { if ($null -ne $cur) { $steps += , @($cur.Job, $cur.Lines) }; $cur = $null; continue }
        if ($null -ne $cur) { $cur.Lines.Add($line) }
    }
    if ($null -ne $cur) { $steps += , @($cur.Job, $cur.Lines) }
    foreach ($s in $steps) {
        $text = $s[1] -join "`n"
        $if = [regex]::Match($text, '(?m)^\s+-?\s*if:\s*(.+?)\s*$')
        $uses = [regex]::Match($text, '(?m)^\s+-?\s*uses:\s*(\S+)')
        $name = [regex]::Match($text, '(?m)^\s+-?\s*name:\s*(.+?)\s*$')
        $id = [regex]::Match($text, '(?m)^\s+-?\s*id:\s*(\S+)\s*$')
        $ifText = if ($if.Success) { $if.Groups[1].Value } else { '' }
        [pscustomobject]@{
            Job    = $s[0]
            Text   = $text
            If     = $ifText
            IfExpr = Get-IfExpr $ifText
            Uses   = if ($uses.Success) { $uses.Groups[1].Value } else { '' }
            Name   = if ($name.Success) { $name.Groups[1].Value } else { '' }
            Id     = if ($id.Success) { $id.Groups[1].Value } else { '' }
        }
    }
}

# Each job's name and its own lines (before steps:), keyed in file order.
function Get-WorkflowJobs([string]$Yaml) {
    $jobs = [ordered]@{}
    $m = [regex]::Match($Yaml, '(?ms)^jobs:\s*\r?\n(.*?)(?=^\S|\z)')
    if (-not $m.Success) { return $jobs }
    $parts = [regex]::Split($m.Groups[1].Value, '(?m)^(?= {2}[\w-]+:\s*$)')
    foreach ($p in $parts) {
        $h = [regex]::Match($p, '^ {2}([\w-]+):\s*\r?\n')
        if (-not $h.Success) { continue }
        $head = ([regex]::Split($p, '(?m)^ {4}steps:'))[0]
        $if = [regex]::Match($head, '(?m)^ {4}if:\s*(.+?)\s*$')
        $perm = [regex]::Match($head, '(?ms)^ {4}permissions:\s*\r?\n((?: {6}.*\r?\n?)*)')
        $jobs[$h.Groups[1].Value] = [pscustomobject]@{
            Name        = $h.Groups[1].Value
            Text        = $p
            Head        = $head
            IfExpr      = if ($if.Success) { Get-IfExpr $if.Groups[1].Value } else { '' }
            Needs       = [regex]::Match($head, '(?m)^ {4}needs:\s*(.+?)\s*$').Groups[1].Value
            RunsOn      = [regex]::Match($head, '(?m)^ {4}runs-on:\s*(.+?)\s*$').Groups[1].Value
            Permissions = if ($perm.Success) { @([regex]::Matches($perm.Groups[1].Value, '(?m)^\s+([\w-]+):\s*(\w+)') | ForEach-Object { "$($_.Groups[1].Value)=$($_.Groups[2].Value)" } | Sort-Object) } elseif ($head -match '(?m)^ {4}permissions:') { @('<inline>') } else { $null }
        }
    }
    return $jobs
}

# Evaluates a GitHub Actions if: expression for one state; $Vars maps context names (github.*, matrix.machine, env.IDLE, steps.x.outputs.y, steps.x.outcome, steps.x.conclusion, needs.x.outputs.y, needs.x.result) to values, $Status holds success, failure and cancelled. Throws on anything else.
function Test-ActionsIf([string]$Expr, [hashtable]$Vars, [hashtable]$Status) {
    $e = Get-IfExpr $Expr
    if ($e -notmatch '\b(success|failure|cancelled|always)\(\)') { $e = "success() && ($e)" }
    $e = $e -replace '\balways\(\)', '$true' -replace '\bsuccess\(\)', '$s.success' -replace '\bfailure\(\)', '$s.failure' -replace '\bcancelled\(\)', '$s.cancelled'
    $e = [regex]::Replace($e, '\b(github\.[\w.]+|matrix\.[\w-]+|env\.\w+|steps\.[\w-]+\.outputs\.[\w-]+|steps\.[\w-]+\.(?:outcome|conclusion)|needs\.[\w-]+\.outputs\.[\w-]+|needs\.[\w-]+\.result)\b', {
            param($m)
            if (-not $Vars.ContainsKey($m.Value)) { throw "unknown context '$($m.Value)'" }
            "'" + $Vars[$m.Value] + "'"
        })
    $e = $e.Replace('&&', ' -and ').Replace('||', ' -or ').Replace('!=', ' -ne ').Replace('==', ' -eq ').Replace('!', ' -not ')
    $rest = [regex]::Replace($e, "\`$s\.(success|failure|cancelled)|\`$true|-and|-or|-eq|-ne|-not|'[\w./* ,-]*'|\b\d+\b|[()\s]", '')
    if ($rest) { throw "unsupported expression part '$rest' in '$Expr'" }
    $s = $Status
    [bool](& ([scriptblock]::Create($e)))
}

# The contexts and functions an if: may read (T-P1.0-28, C24.27); anything else, a bare true or false included, is named.
$allowedIfContexts = @('github.event_name', 'github.event.schedule', 'github.ref', 'matrix.machine', 'env.IDLE', 'needs.gate.outputs.skip', 'needs.gate.result', 'needs.ci.result', 'needs.promote.result', 'steps.select.outputs.share', 'steps.full.outputs.build_ok', 'steps.full.outcome', 'steps.look.conclusion', 'cancelled', 'always')
function Get-IfContextProblems([string]$Expr) {
    $noStrings = [regex]::Replace($Expr, "'(?:[^']|'')*'", "''")
    foreach ($t in [regex]::Matches($noStrings, '[A-Za-z_][\w.\-]*|\S')) {
        $v = $t.Value
        if ($v -match '^[A-Za-z_]') { if ($allowedIfContexts -cnotcontains $v) { "'$v'" } }
        elseif ($v -notmatch "^([()!=&|']|\d)$") { "'$v'" }
    }
}

# T-P1.0-28, rewritten for C24: the rules that still hold from M9, N4, C8.
Test-Case 'T-P1.0-28' 'workflow: named Windows image, PS 5.1 ci.ps1, SHA pins, no path filters (M9, N4, C8, C24)' {
    if ($workflowFiles.Count -eq 0) { 'no workflow files' }
    foreach ($wf in $workflowFiles) {
        $y = Read-Text $wf
        if ($y -match '(?m)^\s+(paths|paths-ignore|branches|branches-ignore|tags|tags-ignore):') { "${wf}: has a paths/branches filter (C24: the selection happens inside the job)" }
        $runsOn = @([regex]::Matches($y, '(?m)^\s+runs-on:\s*(.+?)\s*$') | ForEach-Object { $_.Groups[1].Value })
        if ($runsOn.Count -eq 0) { "${wf}: no runs-on" }
        foreach ($ro in $runsOn) {
            if ($ro -notmatch '^windows-[\w.-]+$') { "${wf}: runs-on '$ro' is not a named Windows image" }
            if ($ro -eq 'windows-latest') { "${wf}: runs-on windows-latest is not pinned (M9)" }
        }
        if ($y -match '(?i)ubuntu|macos') { "${wf}: mentions ubuntu/macos (N4)" }
        # C24.27: the one matrix is T-P1.0-408's, in the machine job.
        foreach ($j in (Get-WorkflowJobs $y).Values) { if ($j.Name -ne 'machine' -and $j.Head -match '(?m)^\s+(matrix|strategy):') { "${wf}: job $($j.Name) has a strategy or matrix (C24.27: only the machine job)" } }
        if ($y -match '(?m)^\s+uses:\s*\./') { "${wf}: uses a local reusable workflow or action" }
        foreach ($u in [regex]::Matches($y, '(?m)^\s*-?\s*uses:\s*(\S+)(.*)$')) {
            $ref = $u.Groups[1].Value
            if ($ref -notmatch '@[0-9a-f]{40}$') { "${wf}: '$ref' is not pinned to a full commit SHA (C8)" }
            if ($u.Groups[2].Value -notmatch '#\s*v?\d') { "${wf}: '$ref' has no tag comment (C8)" }
        }
        # C24.4c (Q3 answer): only the target prune may continue on error; it runs no check.
        foreach ($s in @(Get-WorkflowSteps $y | Where-Object { $_.Text -match '(?m)^\s+continue-on-error:' })) {
            if ($s.Name -notmatch '^Prune the target folder$' -or $s.Text -match 'ci\.ps1|cargo|pnpm') { "${wf}: continue-on-error on '$($s.Name)' (N2)" }
        }
        foreach ($j in (Get-WorkflowJobs $y).Values) { if ($j.Head -match '(?m)^\s+continue-on-error:') { "${wf}: job $($j.Name) continues on error (N2)" } }
        if ($y -match '(?m)^\s+shell:\s*pwsh') { "${wf}: uses pwsh, not Windows PowerShell 5.1" }
        # Only the event, cron and ref, the machine number and its idle flag, the gate job's output, the jobs' results, the select step's share, the full run's build report and outcome, and the run status; nothing a PR could set (C24.27).
        foreach ($m in [regex]::Matches($y, '(?m)^\s+if:\s*(.+?)\s*$')) {
            $bad = @(Get-IfContextProblems (Get-IfExpr $m.Groups[1].Value))
            if ($bad.Count) { "${wf}: if: condition '$($m.Groups[1].Value)' reads $($bad -join ', '), outside the allowed mode, machine and gate tests (N2, C24.1b, C24.27)" }
        }
        # Every ci.ps1 call runs under Windows PowerShell 5.1.
        $calls = @([regex]::Matches($y, '(?m)^\s+run:\s*(.*scripts[\\/]ci\.ps1.*?)\s*$') | ForEach-Object { $_.Groups[1].Value })
        if ($calls.Count -eq 0) { "${wf}: never runs scripts/ci.ps1 (M9)" }
        foreach ($call in $calls) {
            if ($call -notmatch '^powershell(\.exe)?\s+-NoProfile\s+-ExecutionPolicy\s+Bypass\s+-File\s+scripts[\\/]ci\.ps1(\s|$)') { "${wf}: ci.ps1 is not run as 'powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1': $call (M9)" }
        }
    }
}

$ciYml = if (Test-Path -LiteralPath '.github/workflows/ci.yml') { Read-Text '.github/workflows/ci.yml' } else { '' }
# C24.27: the checks run in the machine job, a matrix of 4; the daily full run gate is the gate job's one step.
$ciSteps = @(Get-WorkflowSteps $ciYml | Where-Object { $_.Job -eq 'machine' })
$gateSteps = @(Get-WorkflowSteps $ciYml | Where-Object { $_.Job -eq 'gate' })
$ciJobs = Get-WorkflowJobs $ciYml

# A small evaluator for ci.yml's GitHub Actions expressions: literals, contexts, ==, !=, &&, ||, !, parentheses, format() and the status functions.
function Test-GhTruthy($Value) {
    if ($null -eq $Value) { return $false }
    if ($Value -is [bool]) { return $Value }
    if ($Value -is [string]) { return $Value -ne '' }
    if ($Value -is [int] -or $Value -is [long] -or $Value -is [double]) { return $Value -ne 0 }
    return $true
}
function Test-GhEqual($A, $B) {
    if ($null -eq $A -or $null -eq $B) { return ($null -eq $A) -and ($null -eq $B) }
    return [string]$A -eq [string]$B
}
function Read-GhNext { $t = $script:ghToks[$script:ghPos]; $script:ghPos++; $t }
function Test-GhPeek([string[]]$Ops) { $script:ghPos -lt $script:ghToks.Count -and $Ops -ccontains $script:ghToks[$script:ghPos] }
function Read-GhPrimary {
    if ($script:ghPos -ge $script:ghToks.Count) { throw 'unexpected end of expression' }
    $t = Read-GhNext
    if ($t -eq '(') { $v = Read-GhOr; if ((Read-GhNext) -ne ')') { throw 'missing )' }; return , $v }
    if ($t.StartsWith("'")) { return $t.Substring(1, $t.Length - 2).Replace("''", "'") }
    # A job-level status function, for a run that was not cancelled and whose needed jobs succeeded.
    if (@('always', 'success', 'failure', 'cancelled') -ccontains $t -and (Test-GhPeek @('('))) {
        $null = Read-GhNext
        if ((Read-GhNext) -ne ')') { throw "$t( without )" }
        return ($t -ceq 'always' -or $t -ceq 'success')
    }
    if ($t -match '^\d+$') { return [int]$t }
    if ($t -ceq 'null') { return $null }
    if ($t -ceq 'true') { return $true }
    if ($t -ceq 'false') { return $false }
    if ($t -ceq 'format') {
        if ((Read-GhNext) -ne '(') { throw 'format without (' }
        $parts = New-Object System.Collections.Generic.List[object]
        $parts.Add((Read-GhOr))
        while (Test-GhPeek @(',')) { $null = Read-GhNext; $parts.Add((Read-GhOr)) }
        if ((Read-GhNext) -ne ')') { throw 'format without )' }
        $s = [string]$parts[0]
        for ($i = 1; $i -lt $parts.Count; $i++) { $s = $s.Replace('{' + ($i - 1) + '}', [string]$parts[$i]) }
        return $s
    }
    if ($t -match '^[A-Za-z_]') {
        if (-not $script:ghCtx.ContainsKey($t)) { throw "unknown context '$t'" }
        return , $script:ghCtx[$t]
    }
    throw "unexpected token '$t'"
}
function Read-GhUnary { if (Test-GhPeek @('!')) { $null = Read-GhNext; return -not (Test-GhTruthy (Read-GhUnary)) }; return , (Read-GhPrimary) }
function Read-GhCmp {
    $l = Read-GhUnary
    while (Test-GhPeek @('==', '!=')) {
        $op = Read-GhNext
        $r = Read-GhUnary
        $l = if ($op -eq '==') { Test-GhEqual $l $r } else { -not (Test-GhEqual $l $r) }
    }
    return , $l
}
function Read-GhAnd { $l = Read-GhCmp; while (Test-GhPeek @('&&')) { $null = Read-GhNext; $r = Read-GhCmp; if (Test-GhTruthy $l) { $l = $r } }; return , $l }
function Read-GhOr { $l = Read-GhAnd; while (Test-GhPeek @('||')) { $null = Read-GhNext; $r = Read-GhAnd; if (-not (Test-GhTruthy $l)) { $l = $r } }; return , $l }
function Invoke-GhExpr([string]$Expr, [hashtable]$Ctx) {
    $src = (Get-IfExpr $Expr.Trim()).Trim()
    $toks = @([regex]::Matches($src, "'(?:[^']|'')*'|&&|\|\||==|!=|!|\(|\)|,|[A-Za-z_][\w.\-]*|\d+|\S") | ForEach-Object { $_.Value })
    $script:ghToks = $toks
    $script:ghPos = 0
    $script:ghCtx = $Ctx
    $v = Read-GhOr
    if ($script:ghPos -ne $toks.Count) { throw "unparsed tail in '$src'" }
    return , $v
}

# C24.15, C24.24: the scheduled runs, told apart by github.event.schedule (Q29 of the tests run once addendum); the weekly cron only for negative samples.
$dailyCron = '11 18 * * *'
$advisoryCron = '41 2 * * *'
$oldWeeklyCron = '11 18 * * 1'

# Each event the ci job can meet, with the contexts ci.yml may read: no github.event.action or github.event.changes, so nothing can tell an edit apart (C24.16).
function Get-WorkflowEvents {
    $pr = { param($Number) @{ 'github.event_name' = 'pull_request'; 'github.event.pull_request.number' = $Number; 'github.event.pull_request.title' = 'A pull request'; 'github.event.schedule' = $null; 'github.workflow' = 'CI'; 'github.run_id' = '9001' } }
    @(
        @{ Label = 'opened'; Kind = 'run'; Ctx = (& $pr 42) },
        @{ Label = 'synchronize'; Kind = 'run'; Ctx = (& $pr 42) },
        @{ Label = 'reopened'; Kind = 'run'; Ctx = (& $pr 42) },
        @{ Label = 'synchronize on pull request 43'; Kind = 'other'; Ctx = (& $pr 43) },
        @{ Label = 'schedule, daily full'; Kind = 'own'; Ctx = @{ 'github.event_name' = 'schedule'; 'github.event.schedule' = $dailyCron; 'github.event.pull_request.number' = $null; 'github.event.pull_request.title' = $null; 'github.workflow' = 'CI'; 'github.run_id' = '9002' } },
        @{ Label = 'schedule, advisory'; Kind = 'own'; Ctx = @{ 'github.event_name' = 'schedule'; 'github.event.schedule' = $advisoryCron; 'github.event.pull_request.number' = $null; 'github.event.pull_request.title' = $null; 'github.workflow' = 'CI'; 'github.run_id' = '9004' } },
        @{ Label = 'workflow_dispatch'; Kind = 'own'; Ctx = @{ 'github.event_name' = 'workflow_dispatch'; 'github.event.schedule' = $null; 'github.event.pull_request.number' = $null; 'github.event.pull_request.title' = $null; 'github.workflow' = 'CI'; 'github.run_id' = '9003' } }
    )
}
function Get-WorkflowRouting([string]$Yaml = $ciYml) {
    $c = [regex]::Match($Yaml, '(?ms)^concurrency:\s*\r?\n(.*?)(?=^\S)')
    $jobs = Get-WorkflowJobs $Yaml
    $head = if ($jobs.Contains('ci')) { $jobs['ci'].Head } else { '' }
    @{
        Group  = [regex]::Match($c.Groups[1].Value, '(?m)^\s+group:\s*(.+?)\s*$').Groups[1].Value
        Cancel = [regex]::Match($c.Groups[1].Value, '(?m)^\s+cancel-in-progress:\s*(.+?)\s*$').Groups[1].Value
        Name   = [regex]::Match($head, '(?m)^ {4}name:\s*(.+?)\s*$').Groups[1].Value
        If     = [regex]::Match($head, '(?m)^ {4}if:\s*(.+?)\s*$').Groups[1].Value
    }
}

$fullStep = @($ciSteps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' -and $_.Text -match '-Mode full\b' })
$fullId = if ($fullStep.Count -eq 1) { $fullStep[0].Id } else { '' }
$runRefs = @{ pull_request = @('refs/pull/7/merge'); schedule = @('refs/heads/prelive'); workflow_dispatch = @('refs/heads/prelive', 'refs/heads/main', 'refs/heads/feature', 'refs/heads/prelive-x', 'refs/heads/x/prelive', 'refs/tags/prelive') }
# The cron of each run kind of an event: a scheduled run is the daily full or the advisory run (C24.15, C24.24); other events have none.
$runCrons = @{ pull_request = @(''); schedule = @($dailyCron, $advisoryCron); workflow_dispatch = @('') }
# Every state a machine-job step can meet: event, cron, ref, machine (C24.27), the gate job's output (only the daily full run's gate runs), the select step's share (pull requests, machines 2 to 4), the full run's report (machine 1 only), and how the steps before it ended.
function Get-StepStates {
    foreach ($ev in @('pull_request', 'schedule', 'workflow_dispatch')) {
        foreach ($cron in $runCrons[$ev]) {
            foreach ($ref in $runRefs[$ev]) {
                foreach ($m in 1..4) {
                    foreach ($skip in $(if ($ev -eq 'schedule' -and $cron -ceq $dailyCron) { @('', 'false', 'true') } else { @('') })) {
                        # C24.27, Q78: machines 2 to 4 are idle on the advisory run and on a skipped daily full run.
                        $idle = if ($m -ne 1 -and $ev -eq 'schedule' -and ($cron -cne $dailyCron -or $skip -eq 'true')) { 'true' } else { 'false' }
                        $fullRan = ($ev -eq 'workflow_dispatch' -or ($ev -eq 'schedule' -and $cron -ceq $dailyCron)) -and $skip -ne 'true'
                        foreach ($share in $(if ($ev -eq 'pull_request' -and $m -ne 1) { @('true', 'false') } else { @('') })) {
                            # build_ok='true' also where ci.ps1 never writes it (pull requests, machines 2 to 4), so a step must not lean on that (C24.4b, C24.27).
                            foreach ($ok in $(if ($ev -eq 'pull_request' -or $fullRan) { @('', 'true') } else { @('') })) {
                                # The full step's outcome as GitHub reports it: skipped unless it ran (C24.1b, C24.15); a run that reported build_ok may still fail a later check (C24.4b).
                                foreach ($out in $(if (-not $fullRan) { @('skipped') } elseif ($ok -eq 'true' -or $m -ne 1) { @('success', 'failure') } else { @('failure') })) {
                                    foreach ($st in @('success', 'failure', 'cancelled')) {
                                        @{ Vars = @{ 'github.event_name' = $ev; 'github.event.schedule' = $cron; 'github.ref' = $ref; 'github.ref_name' = ($ref -replace '^refs/(heads|tags|pull)/', ''); 'matrix.machine' = "$m"; 'env.IDLE' = $idle; 'needs.gate.outputs.skip' = $skip; 'steps.select.outputs.share' = $share; "steps.$fullId.outputs.build_ok" = $ok; "steps.$fullId.outcome" = $out }; Status = @{ success = ($st -eq 'success'); failure = ($st -eq 'failure'); cancelled = ($st -eq 'cancelled') }; Label = "$ev$(if ($cron) { " '$cron'" }) on $ref, machine $m, skip='$skip', share='$share', build_ok='$ok', full $out, $st" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
# C24.4b, C24.1b, C24.27: a save or prune runs exactly on machine 1 when the full run of a scheduled or manual run reported and the run was not cancelled.
function Test-SaveCondition($Step) {
    if (-not $fullId) { return 'no single full ci.ps1 step with an id' }
    foreach ($s in (Get-StepStates)) {
        $want = $s.Vars['matrix.machine'] -eq '1' -and $s.Vars['github.event_name'] -ne 'pull_request' -and $s.Vars["steps.$fullId.outputs.build_ok"] -eq 'true' -and -not $s.Status.cancelled
        try { $got = Test-ActionsIf $Step.If $s.Vars $s.Status } catch { return "$($Step.Name): $($_.Exception.Message)" }
        if ($got -ne $want) { return "$($Step.Name): runs=$got for ($($s.Label)), expected $want (C24.4b)" }
    }
}

Test-Case 'T-P1.0-80/250' 'workflow triggers: pull_request, schedules and a manual run with no inputs (C24.1, C24.1b, C24.4; the schedules are T-P1.0-278)' {
    if (-not $ciYml) { 'no .github/workflows/ci.yml'; return }
    $on = [regex]::Match($ciYml, '(?ms)^on:\s*\r?\n(.*?)(?=^\S)')
    if (-not $on.Success) { 'no on: block'; return }
    $events = @([regex]::Matches($on.Groups[1].Value, '(?m)^\s{2}([a-z_]+):') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
    if (($events -join ',') -ne 'pull_request,schedule,workflow_dispatch') { "triggers are '$($events -join ', ')', expected exactly pull_request, schedule and workflow_dispatch (C24.1b)" }
    $wd = [regex]::Match($on.Groups[1].Value, '(?m)^ {2}workflow_dispatch:([^\r\n]*)\r?\n((?:[ \t]*(?:#[^\r\n]*)?\r?\n)*)( *)\S')
    if ($wd.Success -and ($wd.Groups[1].Value -notmatch '^\s*(\{\s*\}|null|~)?\s*(#.*)?$' -or $wd.Groups[3].Value.Length -gt 2)) { 'workflow_dispatch has inputs or other settings (C24.1b, Q15: none)' }
    if ($ciYml -match '\binputs\.|github\.event\.inputs') { 'the workflow reads dispatch inputs (C24.1b, Q15: none)' }
    foreach ($wf in $workflowFiles) {
        $y = Read-Text $wf
        foreach ($bad in @('pull_request_target', 'workflow_run', 'repository_dispatch', 'workflow_call')) {
            if ($y -match "(?m)^[^#]*\b$bad\b") { "${wf}: uses $bad (C24.1, C24.4)" }
        }
        if ($y -match '(?m)^\s{2}push:') { "${wf}: has a push trigger; CI does not run on pushes to main (C24.1)" }
    }
}

# C24.15, C24.24: exactly the daily full run's cron and the advisory cron, each once.
function Test-Crons([string]$OnBlock) {
    $crons = @([regex]::Matches($OnBlock, "(?m)-\s*cron:\s*['""]?([^'""]+?)['""]?\s*$") | ForEach-Object { $_.Groups[1].Value })
    if ((@($crons | Sort-Object) -join '|') -cne (@($dailyCron, $advisoryCron | Sort-Object) -join '|')) { "the crons are '$($crons -join "', '")', expected exactly '$dailyCron' (daily full run) and '$advisoryCron' (advisory checks, every day) (C24.15, C24.24)" }
}

# T-P1.0-375 rewrites T-P1.0-278.
Test-Case -ScriptCase 'T-P1.0-278/375 (static)' 'two daily schedules: the full run at 11 18 * * * and the advisory run at 41 2 * * *, each once (C24.15, C24.24)' {
    $on = [regex]::Match($ciYml, '(?ms)^on:\s*\r?\n(.*?)(?=^\S)')
    if (-not $on.Success) { 'no on: block'; return }
    Test-Crons $on.Groups[1].Value
    if ($ciYml -match '0,2-6') { 'the workflow still names the 10 Dec advisory days 0,2-6' }
    if ($ciYml.Contains($oldWeeklyCron)) { "375: the workflow still names the weekly cron $oldWeeklyCron" }
    $samples = @(
        @('one daily cron (before C24.15)', "  schedule:`n    - cron: '41 2 * * *'`n"),
        @('375 the weekly cron (before C24.24)', "  schedule:`n    - cron: '11 18 * * 1'`n    - cron: '41 2 * * *'`n"),
        @('375 every day spelled 0-6', "  schedule:`n    - cron: '11 18 * * 0-6'`n    - cron: '41 2 * * *'`n"),
        @('the advisory run off on Mondays (the first C24.15 draft)', "  schedule:`n    - cron: '11 18 * * *'`n    - cron: '41 2 * * 0,2-6'`n"),
        @('the full run at 02:41', "  schedule:`n    - cron: '41 2 * * 1'`n    - cron: '41 2 * * *'`n"),
        @('375 no advisory run', "  schedule:`n    - cron: '11 18 * * *'`n"),
        @('the daily cron twice', "  schedule:`n    - cron: '11 18 * * *'`n    - cron: '11 18 * * *'`n"),
        @('375 a third cron', "  schedule:`n    - cron: '11 18 * * *'`n    - cron: '41 2 * * *'`n    - cron: '0 12 * * *'`n")
    )
    foreach ($k in $samples) { if (-not (Test-Crons $k[1])) { "self-test: the check misses $($k[0])" } }
    if (Test-Crons "  schedule:`n    - cron: `"41 2 * * *`"`n    - cron: '11 18 * * *'`n") { 'self-test: the check rejects the two crons in another order or quoting' }
}

# C24.15, C24.24: the run-name of each run kind; the gate and the notify job find the daily full run by it.
function Test-RunName([string]$Expr) {
    if (-not $Expr) { return 'the workflow has no run-name' }
    foreach ($ev in (Get-WorkflowEvents)) {
        $c = $ev.Ctx
        $want = switch ($c['github.event_name']) {
            'pull_request' { $c['github.event.pull_request.title'] }
            'workflow_dispatch' { 'CI manual full run' }
            'schedule' { if ($c['github.event.schedule'] -ceq $dailyCron) { 'CI daily full run' } else { 'CI daily advisory checks' } }
        }
        try { $got = [string](Invoke-GhExpr $Expr $c) } catch { return "the run-name: $($_.Exception.Message)" }
        if ($got -cne $want) { return "the run-name on $($ev.Label) is '$got', expected '$want'" }
    }
}

# T-P1.0-377 rewrites T-P1.0-280.
Test-Case -ScriptCase 'T-P1.0-280/377 (static)' 'run-name: CI daily full run, CI daily advisory checks, CI manual full run, or the pull request title (C24.15, C24.24)' {
    $m = [regex]::Match($ciYml, '(?m)^run-name:\s*\$\{\{\s*(.+?)\s*\}\}\s*$')
    if (-not $m.Success) { 'no top-level run-name: ${{ }} line'; return }
    Test-RunName $m.Groups[1].Value
    $named = { param([string]$Name, [string]$Cron = $dailyCron) "github.event_name == 'schedule' && (github.event.schedule == '$Cron' && '$Name' || 'CI daily advisory checks') || github.event_name == 'workflow_dispatch' && 'CI manual full run' || github.event.pull_request.title" }
    if (Test-RunName (& $named 'CI daily full run')) { 'self-test: the check rejects the right run-name' }
    $samples = @(
        @('377 CI weekly full run left in', (& $named 'CI weekly full run')),
        @('377 CI Daily full run', (& $named 'CI Daily full run')),
        @('377 a trailing space', (& $named 'CI daily full run ')),
        @('the weekly cron, so the daily full run is named an advisory run', (& $named 'CI daily full run' $oldWeeklyCron)),
        @('every scheduled run named the daily full run', "github.event_name == 'schedule' && 'CI daily full run' || github.event_name == 'workflow_dispatch' && 'CI manual full run' || github.event.pull_request.title"),
        @('the advisory run named the daily full run', (& $named 'CI daily full run' $advisoryCron)),
        @('a manual run named the daily full run', "(github.event_name == 'workflow_dispatch' || github.event.schedule == '$dailyCron') && 'CI daily full run' || github.event_name == 'schedule' && 'CI daily advisory checks' || github.event.pull_request.title")
    )
    foreach ($k in $samples) { if (-not (Test-RunName $k[1])) { "self-test: the check misses $($k[0])" } }
}

Test-Case -ScriptCase 'T-P1.0-81/258/284/382' 'a newer push to the same PR cancels the older run; a daily full, advisory or manual run is never cancelled and never cancels another, also on the same day (C24.1, C24.1b, C24.15, C24.24)' {
    $w = Get-WorkflowRouting
    if (-not $w.Group -or -not $w.Cancel) { 'no top-level concurrency group or cancel-in-progress'; return }
    $ctx = { param($Ev, $Pr, $Run, $Cron = $dailyCron) @{ 'github.event_name' = $Ev; 'github.event.schedule' = $(if ($Ev -eq 'schedule') { $Cron } else { $null }); 'github.event.pull_request.number' = $Pr; 'github.workflow' = 'CI'; 'github.run_id' = $Run } }
    try {
        $group = { param($c) [string](Invoke-GhExpr $w.Group $c) }
        $p1 = & $group (& $ctx 'pull_request' 7 '1')
        $s1 = & $group (& $ctx 'schedule' $null '4')
        if ($p1 -cne (& $group (& $ctx 'pull_request' 7 '2'))) { 'two pushes to one pull request get different concurrency groups' }
        if ($p1 -ceq (& $group (& $ctx 'pull_request' 8 '3'))) { 'two pull requests share a concurrency group' }
        if ($s1 -ceq (& $group (& $ctx 'schedule' $null '5')) -or $s1 -ceq $p1) { 'a scheduled run shares a concurrency group (382: two daily full runs on two days)' }
        if (-not (Test-GhTruthy (Invoke-GhExpr $w.Cancel (& $ctx 'pull_request' 7 '2')))) { 'a newer push does not cancel the older run' }
        if (Test-GhTruthy (Invoke-GhExpr $w.Cancel (& $ctx 'schedule' $null '4'))) { 'a scheduled run can be cancelled' }
        $d1 = & $group (& $ctx 'workflow_dispatch' $null '6')
        if ($d1 -ceq (& $group (& $ctx 'workflow_dispatch' $null '7')) -or $d1 -ceq $p1 -or $d1 -ceq $s1) { 'a manual run shares a concurrency group (T-P1.0-258, Q16)' }
        if (Test-GhTruthy (Invoke-GhExpr $w.Cancel (& $ctx 'workflow_dispatch' $null '6'))) { 'a manual run can be cancelled (T-P1.0-258, Q16)' }
        $a1 = & $group (& $ctx 'schedule' $null '8' $advisoryCron)
        if ($a1 -ceq $s1 -or $a1 -ceq $d1 -or $a1 -ceq $p1 -or $a1 -ceq (& $group (& $ctx 'schedule' $null '9' $advisoryCron))) { 'an advisory run shares a concurrency group with another run (T-P1.0-284)' }
        if (Test-GhTruthy (Invoke-GhExpr $w.Cancel (& $ctx 'schedule' $null '8' $advisoryCron))) { 'an advisory run can be cancelled (T-P1.0-284)' }
    }
    catch { "the concurrency expressions: $($_.Exception.Message)" }
}

# A ci.ps1 mode on a command line or in an argument array ('-Mode', 'launcher'), as the launcher step builds one.
function Get-ModeRx([string]$Mode) { "-Mode('\s*,\s*'|\s+)$Mode\b" }

# An environment variable a step passes to ci.ps1 as %VAR%, $env:VAR or ${{ }}, and where its value comes from.
function Get-StepArgSource($Step, [string]$Arg) {
    $m = [regex]::Match($Step.Text, "-$Arg\s+(%(\w+)%|\`$env:(\w+)|\`$\{\{[^}]+\}\}|\d+)")
    if (-not $m.Success) { return $null }
    $var = if ($m.Groups[2].Success) { $m.Groups[2].Value } elseif ($m.Groups[3].Success) { $m.Groups[3].Value } else { '' }
    if ($var) { return [regex]::Match($Step.Text, "(?m)^\s+${var}:\s*(.+?)\s*$").Groups[1].Value }
    return $m.Groups[1].Value
}

Test-Case -ScriptCase 'T-P1.0-82' 'mode per run kind: PR select on machines 2 to 4 and changed against its base with a debug build; daily full and manual full release; each on its machine of 4; advisories daily and when the daily full run gate skips (C24.1, C24.6, C24.7, C24.15, C24.24, C24.27)' {
    $run = @($ciSteps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' })
    $pr = @($run | Where-Object { $_.Text -match '-Mode changed\b' })
    $sel = @($run | Where-Object { $_.Text -match '-Mode select\b' })
    $full = @($run | Where-Object { $_.Text -match '-Mode full\b' })
    $adv = @($run | Where-Object { $_.Text -match '-Mode advisories\b' })
    $lau = @($run | Where-Object { $_.Text -match (Get-ModeRx 'launcher') })
    if ($run.Count -ne 5) { "expected 5 ci.ps1 steps in the machine job (select, pull request, full, launcher, advisories), found $($run.Count)" }
    foreach ($k in @(@('pull request', $pr), @('select', $sel))) {
        if ($k[1].Count -ne 1) { "no single $($k[0]) ci.ps1 step"; continue }
        foreach ($b in @(@('Base', 'github\.event\.pull_request\.base\.sha'), @('Head', 'github\.event\.pull_request\.head\.sha'))) {
            $src = Get-StepArgSource $k[1][0] $b[0]
            if ($null -eq $src) { "the $($k[0]) step passes no -$($b[0])" }
            elseif ($src -notmatch $b[1]) { "the $($k[0]) step's -$($b[0]) comes from '$src'" }
        }
    }
    if ($pr.Count -eq 1 -and $pr[0].Text -notmatch '-AppBuild debug') { 'the PR step does not build the app in debug' }
    if ($sel.Count -eq 1 -and $sel[0].Text -match '-AppBuild') { 'the select step passes -AppBuild' }
    # C24.27: the matrix value as the machine number and the literal 4 as the count, in every mode that shares the tests.
    foreach ($k in @(@('pull request', $pr), @('select', $sel), @('full', $full))) {
        if ($k[1].Count -ne 1) { continue }
        $mSrc = Get-StepArgSource $k[1][0] 'Machine'
        $nSrc = Get-StepArgSource $k[1][0] 'Machines'
        if ($mSrc -notmatch '^\$\{\{\s*matrix\.machine\s*\}\}$') { "the $($k[0]) step's -Machine is '$mSrc', not the matrix value (C24.27)" }
        if ($nSrc -cne '4') { "the $($k[0]) step's -Machines is '$nSrc', not the literal 4 (C24.27)" }
    }
    foreach ($k in @(@('launcher', $lau), @('advisories', $adv))) { if ($k[1].Count -eq 1 -and $k[1][0].Text -match '-Machines?\b') { "the $($k[0]) step passes a machine argument; machine 1 alone runs it (C24.27)" } }
    if ($full.Count -ne 1) { 'no single full ci.ps1 step' }
    elseif ($full[0].Text -notmatch '-AppBuild release') { 'the full step is not -Mode full -AppBuild release' }
    # C24.35: the full run's base is the checker baseline step's output (T-P1.0-455, 459).
    elseif ((Get-StepArgSource $full[0] 'Base') -cnotmatch '^\$\{\{ steps\.[\w-]+\.outputs\.sha \|\| ''none'' \}\}$') { "the full step's -Base comes from '$(Get-StepArgSource $full[0] 'Base')', expected the checker baseline step's output" }
    if ($adv.Count -ne 1) { 'no single advisories ci.ps1 step for a skipped day (C24.7)' }
    elseif ($adv[0].Text -match '-Base|-AppBuild') { 'the advisories step passes -Base or -AppBuild' }
    if ($lau.Count -ne 1) { 'no single launcher ci.ps1 step (launcher L13, T-L-19)' }
    elseif ($lau[0].If -cne "matrix.machine == 1 && steps.$fullId.outcome == 'success'") { "the launcher step runs on '$($lau[0].If)', expected only on machine 1 after its full step passed (T-L-19, C24.27)" }
    elseif ($lau[0].Text -match '-AppBuild') { 'the launcher step passes -AppBuild' }
    $gate = @($gateSteps | Where-Object { $_.Id -eq 'daily' })
    if ($gate.Count -ne 1) { 'no gate step with id: daily in the gate job' }
    if (-not $ciJobs.Contains('gate')) { 'no gate job (C24.27)' }
    elseif ($ciJobs['gate'].IfExpr -cne "github.event_name == 'schedule' && github.event.schedule == '$dailyCron'") { "the gate job runs on '$($ciJobs['gate'].IfExpr)', expected the daily full run only (C24.15, C24.24)" }
    $co = @($ciSteps | Where-Object { $_.Uses -like 'actions/checkout@*' })
    if ($co.Count -ne 1 -or $co[0].Text -notmatch 'fetch-depth:\s*0') { 'checkout does not fetch full history, so the PR base may be missing (C24.2)' }
    if ($co.Count -eq 1 -and $co[0].Text -notmatch 'persist-credentials:\s*false') { 'checkout keeps credentials' }
}

# C24.27: one matrix of the literal machines 1 to 4 in the machine job, fail-fast off, nothing that changes the count; every job on a named Windows image.
function Test-Matrix([string]$Yaml) {
    $jobs = Get-WorkflowJobs $Yaml
    foreach ($j in $jobs.Values) { if ($j.RunsOn -notmatch '^windows-[\w.-]+$' -or $j.RunsOn -eq 'windows-latest') { "job $($j.Name) runs on '$($j.RunsOn)', not a named Windows image" } }
    $with = @($jobs.Values | Where-Object { $_.Head -match '(?m)^\s+matrix:' })
    if ($with.Count -ne 1 -or $with[0].Name -ne 'machine') { "the jobs with a matrix are '$(@($with | ForEach-Object { $_.Name }) -join ', ')', expected only machine"; return }
    $h = $with[0].Head
    $st = [regex]::Match($h, '(?m)^ {4}strategy:\s*\r?\n((?: {6,}.*\r?\n?)*)')
    if (-not $st.Success) { 'the machine job has no strategy block'; return }
    $body = $st.Groups[1].Value
    if ($body -notmatch '(?m)^ {6}fail-fast:\s*false\s*$') { 'the matrix does not set fail-fast: false' }
    $mp = [regex]::Match($body, '(?m)^ {6}max-parallel:\s*(.+?)\s*$')
    if ($mp.Success -and ($mp.Groups[1].Value -notmatch '^\d+$' -or [int]$mp.Groups[1].Value -lt 4)) { "max-parallel is $($mp.Groups[1].Value)" }
    $mx = [regex]::Match($body, '(?m)^ {6}matrix:\s*\r?\n((?: {8,}.*\r?\n?)*)')
    $lines = @(($mx.Groups[1].Value -split "`r?`n") | Where-Object { $_.Trim() -and $_.Trim() -notmatch '^#' })
    if ($lines.Count -ne 1 -or $lines[0] -notmatch '^ {8}machine:\s*\[\s*1\s*,\s*2\s*,\s*3\s*,\s*4\s*\]\s*$') { "the matrix is '$(($lines | ForEach-Object { $_.Trim() }) -join ' | ')', expected exactly machine: [1, 2, 3, 4]" }
    if ($h -match '(?m)^\s+continue-on-error:') { 'the machine job continues on error' }
}

Test-Case -ScriptCase 'T-P1.0-408 (static)' 'one fixed matrix of 4 Windows machines with fail-fast off; every job on a named Windows image (C24.27, M9, N4)' {
    Test-Matrix $ciYml
    $samples = @(
        @('fail-fast missing', $ciYml.Replace("      fail-fast: false`n", '')),
        @('fail-fast true', $ciYml.Replace('fail-fast: false', 'fail-fast: true')),
        @('a matrix of [1, 2, 3]', $ciYml.Replace('machine: [1, 2, 3, 4]', 'machine: [1, 2, 3]')),
        @('a matrix from fromJSON', $ciYml.Replace('machine: [1, 2, 3, 4]', 'machine: ${{ fromJSON(needs.plan.outputs.machines) }}')),
        @('an include that adds a machine', $ciYml.Replace('machine: [1, 2, 3, 4]', "machine: [1, 2, 3, 4]`n        include:`n          - machine: 5")),
        @('max-parallel 2', $ciYml.Replace('fail-fast: false', "fail-fast: false`n      max-parallel: 2")),
        @('a selection job on ubuntu-latest', $ciYml.Replace("jobs:`n", "jobs:`n  plan:`n    runs-on: ubuntu-latest`n    steps:`n      - run: echo`n`n"))
    )
    foreach ($k in $samples) {
        if ($k[1] -ceq $ciYml) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-Matrix $k[1])) { "self-test: the check misses $($k[0])" }
    }
}

# C24.1, C24.1b, C24.7: in each state exactly the ci.ps1 steps of its mode run; a manual run runs the one full step whatever the gate; the launcher step runs exactly when the full step passed (launcher L13).
function Test-CiStepRouting($Steps) {
    foreach ($s in (Get-StepStates)) {
        if (-not $s.Status.success) { continue }
        $ev = $s.Vars['github.event_name']
        $skip = $s.Vars['needs.gate.outputs.skip']
        $one = $s.Vars['matrix.machine'] -eq '1'
        $dailyFull = $ev -eq 'schedule' -and $s.Vars['github.event.schedule'] -ceq $dailyCron
        $fullRuns = $ev -eq 'workflow_dispatch' -or ($dailyFull -and $skip -ne 'true')
        # C24.27: machines 2 to 4 of a pull request run select first and the changed step only with a share; machine 1 alone runs the launcher and advisory steps.
        $want = [ordered]@{ select = ($ev -eq 'pull_request' -and -not $one); changed = ($ev -eq 'pull_request' -and ($one -or $s.Vars['steps.select.outputs.share'] -ne 'false')); full = $fullRuns; advisories = ($one -and $ev -eq 'schedule' -and (-not $dailyFull -or $skip -eq 'true')); launcher = ($one -and $fullRuns -and $s.Vars["steps.$fullId.outcome"] -eq 'success') }
        try { $ran = @($Steps | Where-Object { Test-ActionsIf $_.If $s.Vars $s.Status }) } catch { return "the ci.ps1 steps' if: $($_.Exception.Message)" }
        foreach ($mode in $want.Keys) {
            $n = @($ran | Where-Object { $_.Text -match (Get-ModeRx $mode) }).Count
            if ($n -ne [int]$want[$mode]) { return "($($s.Label)): $n $mode step(s) ran, expected $([int]$want[$mode])" }
        }
    }
}
function Test-GateRouting([string]$If) {
    foreach ($ev in $runRefs.Keys) {
        foreach ($cron in $runCrons[$ev]) {
            $got = Test-ActionsIf $If @{ 'github.event_name' = $ev; 'github.event.schedule' = $cron; 'github.ref' = $runRefs[$ev][0] } @{ success = $true; failure = $false; cancelled = $false }
            if ($got -ne ($ev -eq 'schedule' -and $cron -ceq $dailyCron)) { return "the gate runs=$got on $ev '$cron', expected only on the daily full run" }
        }
    }
}
function Copy-StepWithIf($Step, [string]$If) { [pscustomobject]@{ Name = $Step.Name; Text = $Step.Text; If = $If; IfExpr = Get-IfExpr $If } }

Test-Case -ScriptCase 'T-P1.0-251/252/259/279/376' 'a manual run runs the one full step whatever the gate; the gate runs only on the daily full run; the advisory run runs only the advisories, the daily full run only when its gate skips; never on a PR (C24.1b, C24.1, C24.7, C24.15, C24.24)' {
    $run = @($ciSteps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' })
    if ($run.Count -eq 0) { 'no ci.ps1 steps'; return }
    $e = Test-CiStepRouting $run
    if ($e) { "251/259: $e" }
    if (-not $ciJobs.Contains('gate')) { 'no gate job'; return }
    try { $e = Test-GateRouting $ciJobs['gate'].IfExpr } catch { $e = $_.Exception.Message }
    if ($e) { "252: $e" }
    $full = @($run | Where-Object { $_.Text -match '-Mode full\b' })
    $adv = @($run | Where-Object { $_.Text -match '-Mode advisories\b' })
    if ($full.Count -ne 1 -or $adv.Count -ne 1) { return }
    $withFull = { param($If) @((Copy-StepWithIf $full[0] $If)) + @($run | Where-Object { $_ -ne $full[0] }) }
    $withAdv = { param($If) @((Copy-StepWithIf $adv[0] $If)) + @($run | Where-Object { $_ -ne $adv[0] }) }
    $lau = @($run | Where-Object { $_.Text -match (Get-ModeRx 'launcher') })
    $prStep = @($run | Where-Object { $_.Text -match '-Mode changed\b' })
    $selStep = @($run | Where-Object { $_.Text -match '-Mode select\b' })
    $withPr = { param($If) if ($prStep.Count -eq 1) { @((Copy-StepWithIf $prStep[0] $If)) + @($run | Where-Object { $_ -ne $prStep[0] }) } else { $run } }
    $withSel = { param($If) if ($selStep.Count -eq 1) { @((Copy-StepWithIf $selStep[0] $If)) + @($run | Where-Object { $_ -ne $selStep[0] }) } else { $run } }
    $withLau = { param($If) if ($lau.Count -eq 1) { @((Copy-StepWithIf $lau[0] $If)) + @($run | Where-Object { $_ -ne $lau[0] }) } else { $run } }
    $samples = @(
        @('the full step on the daily full run only', (& $withFull "github.event_name == 'schedule' && github.event.schedule == '$dailyCron' && needs.gate.outputs.skip != 'true'")),
        @('376 the full step still on the weekly cron, so the daily full run runs nothing', (& $withFull "(github.event_name == 'workflow_dispatch' || (github.event_name == 'schedule' && github.event.schedule == '$oldWeeklyCron')) && needs.gate.outputs.skip != 'true'")),
        @('376 the advisories step still on the weekly cron', (& $withAdv "github.event_name == 'schedule' && (github.event.schedule != '$oldWeeklyCron' || needs.gate.outputs.skip == 'true')")),
        @('the full step only when the gate says run', (& $withFull "github.event_name != 'pull_request' && needs.gate.outputs.skip == 'false'")),
        @('the full step on every event', (& $withFull "needs.gate.outputs.skip != 'true'")),
        @('the full step on any scheduled run (the 10 Dec C24.1b form)', (& $withFull "github.event_name != 'pull_request' && needs.gate.outputs.skip != 'true'")),
        @('the full step on the advisory run', (& $withFull "(github.event_name == 'workflow_dispatch' || github.event_name == 'schedule') && needs.gate.outputs.skip != 'true'")),
        @('advisories on a manual run', (& $withAdv "github.event_name != 'pull_request' && needs.gate.outputs.skip != 'false'")),
        @('advisories only when the gate says skip (the advisory run runs nothing)', (& $withAdv "github.event_name != 'pull_request' && needs.gate.outputs.skip == 'true'")),
        @('a second, dispatch-only full step', ($run + @((Copy-StepWithIf $full[0] "github.event_name == 'workflow_dispatch'")))),
        @('the launcher step whenever the full run reported its builds (a dependency check may still have failed)', (& $withLau "steps.full.outputs.build_ok == 'true'")),
        @('the launcher step on any run but a pull request', (& $withLau "github.event_name != 'pull_request'")),
        @('the launcher step on the daily full run only', (& $withLau "github.event_name == 'schedule' && steps.full.outcome == 'success'")),
        @('the launcher step even after the full step failed', (& $withLau "!cancelled() && steps.full.outcome != 'skipped'")),
        @('C24.27 the launcher step on every machine', (& $withLau "steps.full.outcome == 'success'")),
        @('C24.27 the advisories step on every machine', (& $withAdv "github.event_name == 'schedule' && (github.event.schedule != '$dailyCron' || needs.gate.outputs.skip == 'true')")),
        @('C24.27 the pull request step on a machine with no share', (& $withPr "github.event_name == 'pull_request'")),
        @('C24.27 the select step on machine 1 too', (& $withSel "github.event_name == 'pull_request'")),
        @('C24.27 no select step', @($run | Where-Object { $_.Text -notmatch '-Mode select\b' })),
        @('a second launcher step on the advisory run', ($run + @((Copy-StepWithIf ([pscustomobject]@{ Name = 'launcher'; Text = 'run: scripts/ci.ps1 -Mode launcher' }) "github.event_name == 'schedule' && github.event.schedule == '$advisoryCron'"))))
    )
    foreach ($k in $samples) { if (-not (Test-CiStepRouting $k[1])) { "self-test: the routing check misses $($k[0])" } }
    if (-not (Test-GateRouting "github.event_name != 'pull_request'")) { 'self-test: the gate check misses a gate on workflow_dispatch' }
    if (-not (Test-GateRouting "github.event_name == 'schedule'")) { 'self-test: the gate check misses a gate on the advisory run' }
    if (-not (Test-GateRouting "github.event_name == 'schedule' && github.event.schedule == '$oldWeeklyCron'")) { '376 self-test: the gate check misses a gate still on the weekly cron' }
    foreach ($m in [regex]::Matches($ciYml, '(?m)^\s+if:\s*(.+?)\s*$')) { if ($m.Groups[1].Value.Contains($oldWeeklyCron)) { "376: an if still compares with the weekly cron: $($m.Groups[1].Value)" } }
}

Test-Case -ScriptCase 'T-P1.0-254' 'a manual run restores no cache: every restore is pull-request-only in every state, and no setup action caches (C24.1b, C24.4)' {
    $rest = @($ciSteps | Where-Object { $_.Uses -like 'actions/cache/restore@*' })
    if ($rest.Count -eq 0) { 'no restore steps'; return }
    $check = { param($Step) foreach ($s in (Get-StepStates)) { try { $got = Test-ActionsIf $Step.If $s.Vars $s.Status } catch { return "$($Step.Name): $($_.Exception.Message)" }; if ($got -ne ($s.Vars['github.event_name'] -eq 'pull_request' -and $s.Vars['steps.select.outputs.share'] -ne 'false' -and $s.Status.success)) { return "$($Step.Name): restores=$got for ($($s.Label))" } } }
    foreach ($r in $rest) { & $check $r }
    if (-not (& $check (Copy-StepWithIf $rest[0] "github.event_name != 'schedule'"))) { "self-test: the check misses a restore on workflow_dispatch" }
    if (-not (& $check (Copy-StepWithIf $rest[0] "github.event_name == 'pull_request'"))) { 'self-test: the check misses a restore on a machine with no share (C24.27, T-P1.0-413 c)' }
    foreach ($s in $ciSteps) {
        if ($s.Uses -match '^(actions/cache@|Swatinem/rust-cache@|mozilla-actions/sccache)') { "$($s.Name) $($s.Uses): caches outside cache/restore and cache/save" }
        if ($s.Uses -like 'actions/setup-node@*' -and ($s.Text -match '(?m)^\s+cache:' -or $s.Text -notmatch '(?m)^\s+package-manager-cache:\s*false\s*$')) { 'setup-node may restore a package cache' }
        if ($s.Uses -like 'pnpm/action-setup@*' -and $s.Text -match '(?m)^\s+(cache|run_install):') { 'pnpm/action-setup caches or installs' }
    }
}

Test-Case -ScriptCase 'T-P1.0-83' 'caches: restore-only on PRs, save only after a full run''s builds passed, safe paths, full keys (C24.4, C24.4b, C24.15)' {
    $cache = @($ciSteps | Where-Object { $_.Uses -like 'actions/cache*' })
    if ($cache.Count -eq 0) { 'no actions/cache steps'; return }
    if ($fullStep.Count -ne 1) { 'no single full ci.ps1 step'; return }
    $runIdx = [array]::IndexOf($ciSteps, $fullStep[0])
    $image = [regex]::Match($ciYml, '(?m)^\s+runs-on:\s*(\S+)').Groups[1].Value
    $paths = @{}
    for ($i = 0; $i -lt $ciSteps.Count; $i++) {
        $s = $ciSteps[$i]
        if ($s.Uses -notlike 'actions/cache*') { continue }
        $kind = if ($s.Uses -like 'actions/cache/restore@*') { 'restore' } elseif ($s.Uses -like 'actions/cache/save@*') { 'save' } else { 'both' }
        if ($kind -eq 'both') { "$($s.Name): plain actions/cache restores and saves; use cache/restore and cache/save (C24.4)"; continue }
        if ($kind -eq 'restore' -and $s.IfExpr -ne "github.event_name == 'pull_request' && steps.select.outputs.share != 'false'") { "$($s.Name): restores on '$($s.If)'; only pull requests restore, and only on a machine with a share (C24.4, C24.27)" }
        if ($kind -eq 'save') {
            Test-SaveCondition $s
            if ($i -lt $runIdx) { "$($s.Name): saves before the full run" }
        }
        $p = [regex]::Match($s.Text, '(?ms)^\s+path:\s*(\|\s*\r?\n(.*?)(?=^\s+\w[\w-]*:)|(.+?)$)')
        $pathText = if ($p.Groups[2].Success -and $p.Groups[2].Value) { $p.Groups[2].Value } else { $p.Groups[3].Value }
        foreach ($bad in @('.cargo/bin', '.cargo\bin', 'credentials', '.git-credentials', '.npmrc', '.ssh', 'token')) {
            if ($pathText -match [regex]::Escape($bad)) { "$($s.Name): caches '$bad' (C24.4)" }
        }
        if ($pathText -match '(?m)^\s*~/\.cargo/?\s*$') { "$($s.Name): caches all of ~/.cargo, which holds bin/ and credentials" }
        $key = [regex]::Match($s.Text, '(?m)^\s+key:\s*(.+?)\s*$').Groups[1].Value
        if ($image -and $key -notmatch [regex]::Escape($image)) { "$($s.Name): key '$key' does not include the runner image $image" }
        $paths[$kind + ':' + ($pathText -replace '\s+', ' ').Trim()] = $key
        if ($pathText -match '(?m)^\s*target/?\s*$') {
            foreach ($need in @('rust-toolchain.toml', 'Cargo.lock', '.cargo/config')) { if ($key -notmatch [regex]::Escape($need)) { "$($s.Name): target key lacks $need" } }
        }
        if ($pathText -match 'registry' -and $key -notmatch 'Cargo\.lock') { "$($s.Name): registry key lacks Cargo.lock" }
        if ($pathText -match 'pnpm-store' -and $key -notmatch 'pnpm-lock\.yaml') { "$($s.Name): pnpm store key lacks pnpm-lock.yaml" }
    }
    $all = ($paths.Keys -join "`n")
    foreach ($need in @('target/', '.cargo/registry', 'pnpm-store')) {
        if ($all -notmatch [regex]::Escape($need)) { "no cache covers $need" }
    }
    # Every restored cache is also saved with the same key.
    foreach ($k in @($paths.Keys | Where-Object { $_ -like 'restore:*' })) {
        $saveKey = 'save:' + $k.Substring(8)
        if (-not $paths.ContainsKey($saveKey)) { "restored cache '$($k.Substring(8))' is never saved by a full run" }
        elseif ($paths[$saveKey] -ne $paths[$k]) { "cache '$($k.Substring(8))': save key differs from the restore key" }
    }
}

Test-Case 'T-P1.0-84' 'cargo-deny from its pinned release binary, checked against a committed SHA-256 (C24.4, M9)' {
    if ($ciYml -match 'cargo install cargo-deny') { 'cargo-deny is still compiled with cargo install' }
    $step = @($ciSteps | Where-Object { $_.Name -match 'cargo-deny' })
    if ($step.Count -ne 1) { "expected one cargo-deny install step, found $($step.Count)"; return }
    $t = $step[0].Text
    $ver = [regex]::Match($t, 'CARGO_DENY_VERSION:\s*(\S+)').Groups[1].Value
    if (-not $ver) { 'no CARGO_DENY_VERSION'; return }
    if (-not (Test-VersionRow (Get-VersionsMd) 'cargo-deny' $ver)) { "cargo-deny $ver is not the version in docs/versions.md" }
    if ($t -notmatch 'https://github\.com/EmbarkStudios/cargo-deny/releases/download/') { 'the binary is not downloaded from the cargo-deny GitHub releases' }
    if ($t -notmatch 'Get-FileHash\s+-Algorithm\s+SHA256') { 'the download is not hashed with SHA-256' }
    if ($t -notmatch 'scripts/tool-checksums\.txt') { 'the step does not read scripts/tool-checksums.txt' }
    if ($t -notmatch '(?s)-cne\s+\$want\)\s*\{\s*throw') { 'a checksum mismatch does not throw' }
    $asset = "cargo-deny-$ver-x86_64-pc-windows-msvc.tar.gz"
    if (-not (Test-Path -LiteralPath 'scripts/tool-checksums.txt')) { 'scripts/tool-checksums.txt is missing'; return }
    $lines = @((Read-Text 'scripts/tool-checksums.txt') -split "`r?`n" | Where-Object { $_ -match ('^[0-9a-f]{64}  ' + [regex]::Escape($asset) + '$') })
    if ($lines.Count -ne 1) { "scripts/tool-checksums.txt has $($lines.Count) lines for $asset, expected 1" }
    elseif ((Get-VersionsMd).IndexOf($lines[0].Substring(0, 64)) -lt 0) { 'the checksum is not recorded in docs/versions.md' }
    if ($t -match '\.cargo[\\/]bin') { 'cargo-deny is installed into ~/.cargo/bin' }
}

# C24.24: the titles a full-run title filter must keep (the first two) and drop.
$fullRunTitles = @('CI daily full run', 'CI weekly full run', 'ci daily full run', 'CI Daily full run', 'CI daily full run ', 'CI daily full run (old)', 'CI daily full runs', 'ci weekly full run', 'CI weekly full run (old)', 'CI', 'CI daily advisory checks', 'CI manual full run')
# T-P1.0-378 to 380: the one Where-Object filter on $Field in $Text keeps exactly the runs titled CI daily full run or CI weekly full run, case and spaces included.
function Test-FullRunFilter([string]$Text, [string]$Field) {
    $m = @([regex]::Matches($Text, "Where-Object\s*\{([^{}]*\`$_\.$Field\b[^{}]*)\}"))
    if ($m.Count -ne 1) { return "expected one Where-Object filter on $Field, found $($m.Count)" }
    try { $f = [scriptblock]::Create($m[0].Groups[1].Value) } catch { return "the filter does not parse: $($_.Exception.Message)" }
    foreach ($t in $fullRunTitles) {
        $keep = @([pscustomobject]@{ $Field = $t } | Where-Object $f).Count -eq 1
        $want = @($fullRunTitles[0], $fullRunTitles[1]) -ccontains $t
        if ($keep -ne $want) { "the filter keeps=$keep a run titled '$t', expected $want" }
    }
}
# The negative filters of T-P1.0-378 to 380, as @(label, filter).
function Get-FullRunFilterNegatives([string]$Field) {
    $x = "`$_.$Field"
    @(
        @('the daily name alone', "Where-Object { $x -ceq 'CI daily full run' }"),
        @('the weekly name alone', "Where-Object { $x -ceq 'CI weekly full run' }"),
        @('a case-insensitive match', "Where-Object { $x -eq 'CI daily full run' -or $x -eq 'CI weekly full run' }"),
        @('a prefix match', "Where-Object { $x -clike 'CI daily full run*' -or $x -clike 'CI weekly full run*' }"),
        @('any run named CI*', "Where-Object { $x -like 'CI*' }")
    )
}

# T-P1.0-281, T-P1.0-378: the gate keeps only runs titled exactly 'CI daily full run' or 'CI weekly full run', since the advisory run passes daily at the same HEAD.
function Test-GateQuery([string]$Text) {
    foreach ($need in @('event=schedule', 'status=success', 'head_sha=$env:GITHUB_SHA', 'GITHUB_STEP_SUMMARY', 'GITHUB_OUTPUT')) {
        if ($Text.IndexOf($need) -lt 0) { "the gate does not use $need" }
    }
    $e = Test-FullRunFilter $Text 'display_title'
    if ($e) { "the gate's title filter: $e (C24.24, T-P1.0-378)" }
    if ($Text -notmatch "(?s)\`$skip = 'false'.*try\s*\{.*\`$skip = 'true'.*\}\s*catch") { 'the gate does not default to the full run when the API cannot be read' }
}

Test-Case -ScriptCase 'T-P1.0-85/281/378 (static)' 'daily full run gate: skips only after a successful run titled CI daily full run or CI weekly full run at the same commit; fails closed (C24.1, C24.7, C24.15, C24.24)' {
    $gate = @($gateSteps | Where-Object { $_.Text -match '(?m)^\s+id:\s*daily\s*$' })
    if ($gate.Count -ne 1) { 'no gate step in the gate job'; return }
    Test-GateQuery $gate[0].Text
    $filter = [regex]::Match($gate[0].Text, "\s*\|\s*(Where-Object\s*\{[^{}]*\`$_\.display_title\b[^{}]*\})")
    if (-not $filter.Success) { 'self-test: could not find the gate''s title filter'; return }
    if (-not (Test-GateQuery $gate[0].Text.Replace($filter.Value, ''))) { 'self-test: the check misses a gate that counts any successful scheduled run (the 10 Dec gate)' }
    foreach ($n in (Get-FullRunFilterNegatives 'display_title')) {
        if (-not (Test-GateQuery $gate[0].Text.Replace($filter.Groups[1].Value, $n[1]))) { "378 self-test: the check misses a gate with $($n[0])" }
    }
}

Test-Case -ScriptCase 'T-P1.0-87' 'permissions read-only; no secrets beyond the job token (C24.4)' {
    $perm = [regex]::Match($ciYml, '(?ms)^permissions:\s*\r?\n(.*?)(?=^\S)')
    if (-not $perm.Success) { 'no top-level permissions block' }
    else {
        $p = @([regex]::Matches($perm.Groups[1].Value, '(?m)^\s+([\w-]+):\s*(\w+)') | ForEach-Object { "$($_.Groups[1].Value)=$($_.Groups[2].Value)" } | Sort-Object)
        if (($p -join ',') -ne 'actions=read,contents=read') { "permissions are '$($p -join ', ')', expected contents: read and actions: read" }
    }
    # C24.9, C24.31: only the notify job (issues: write plus the reads that list the merged pull requests) and the promote job (contents and statuses: write) have their own permissions; the other jobs keep the read-only token.
    foreach ($j in $ciJobs.Values) {
        if ($null -eq $j.Permissions) { continue }
        if ($j.Name -eq 'promote') { if ((@($j.Permissions | Sort-Object) -join ',') -cne 'contents=write,statuses=write') { "the promote job's permissions are '$($j.Permissions -join ', ')', expected contents: write and statuses: write alone (C24.31, T-P1.0-435)" } }
        elseif ($j.Name -ne 'notify') { "job $($j.Name) sets its own permissions" }
        elseif ((@($j.Permissions | Sort-Object) -join ',') -ne 'actions=read,contents=read,issues=write') { "the notify job's permissions are '$($j.Permissions -join ', ')', expected issues: write, actions: read and contents: read (C24.9, T-P1.0-248)" }
    }
    if ([regex]::Matches($ciYml, '(?m)^\s+permissions:').Count -ne @($ciJobs.Values | Where-Object { $null -ne $_.Permissions }).Count) { 'a step or nested block sets permissions' }
    foreach ($m in [regex]::Matches($ciYml, '\$\{\{\s*([^}]+?)\s*\}\}')) {
        if ($m.Groups[1].Value -match '\bsecrets\.') { "uses $($m.Groups[1].Value)" }
    }
}

Test-Case 'T-P1.0-40' 'deny.toml: exact licence list, private ignore, Windows targets, advisories (M11, C9)' {
    $d = Read-Text 'deny.toml'
    $nc = [regex]::Replace($d, '(?m)#.*$', '')
    $allowM = [regex]::Match($nc, '(?s)\[licenses\][^\[]*?\ballow\s*=\s*\[(.*?)\]')
    # MIT-0 added by the Fable reviewer, 29 Nov (P1.4: jsonschema -> ... -> borrow-or-share).
    $want = @('MIT', 'MIT-0', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'BSD-2-Clause', 'BSD-3-Clause', 'ISC', 'Zlib', '0BSD', 'BSL-1.0', 'CC0-1.0', 'Unicode-3.0', 'Unicode-DFS-2016', 'MPL-2.0', 'CDLA-Permissive-2.0')
    if (-not $allowM.Success) { 'no [licenses] allow list' }
    else {
        $have = @([regex]::Matches($allowM.Groups[1].Value, '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
        $miss = @($want | Where-Object { $have -cnotcontains $_ }); $extra = @($have | Where-Object { $want -cnotcontains $_ })
        if ($miss.Count) { "allow list is missing: $($miss -join ', ')" }
        if ($extra.Count) { "allow list has extra licences: $($extra -join ', ')" }
        if ($have.Count -ne $want.Count) { "allow list has $($have.Count) entries, expected $($want.Count)" }
    }
    if ($nc -notmatch '(?s)\[licenses\.private\][^\[]*?\bignore\s*=\s*true') { '[licenses.private] ignore = true is missing (M11)' }
    $t = [regex]::Match($nc, '(?s)\[graph\][^\[]*?\btargets\s*=\s*\[(.*?)\]')
    if (-not $t.Success) { '[graph] targets is missing (M11)' }
    else {
        $tg = @([regex]::Matches($t.Groups[1].Value, '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
        if (($tg -join ',') -ne 'aarch64-pc-windows-msvc,x86_64-pc-windows-msvc') { "[graph] targets is '$($tg -join ', ')'" }
    }
    $adv = [regex]::Match($nc, '(?s)\[advisories\](.*?)(?=^\[|\z)', 'Multiline')
    if (-not $adv.Success) { 'no [advisories] section' }
    else {
        $a = $adv.Groups[1].Value
        if ($a -notmatch '(?m)^\s*unmaintained\s*=\s*"workspace"') { 'advisories.unmaintained is not "workspace" (C9)' }
        if ($a -notmatch '(?m)^\s*yanked\s*=\s*"deny"') { 'advisories.yanked is not "deny" (C9)' }
        if ($a -match '(?m)^\s*unsound\s*=\s*"(none)"') { 'advisories.unsound is "none" (C9)' }
        if ($a -match '(?m)^\s*(vulnerability|notice)\s*=') { 'advisories sets a removed/lowering vulnerability or notice level' }
        $ig = [regex]::Match($d, '(?s)\[advisories\].*?\bignore\s*=\s*\[(.*?)\]')
        if ($ig.Success) {
            foreach ($line in ($ig.Groups[1].Value -split "`n")) {
                $l = $line.Trim()
                if ($l -match '^"?\{?.*RUSTSEC' -and $l -notmatch '#|reason\s*=') { "advisory ignore entry without a reason: $l (C9)" }
            }
        }
    }
    if ($nc -match '(?m)^\s*exceptions\s*=\s*\[\s*\S') { 'deny.toml has licence exceptions: these go to the build agent (C9)' }
    if ($nc -match '(?m)^\s*\[\[?licenses\.clarify') { 'deny.toml has licence clarify entries: these go to the build agent (C9)' }
}

Test-Case 'T-P1.0-44' 'docs/versions.md lists every pin with source and date (A7, C8, C23)' {
    $md = Get-VersionsMd
    foreach ($kind in @('dependencies', 'devDependencies')) {
        foreach ($d in (Get-NpmDeps $kind)) {
            $locked = Get-PnpmLockVersion $d.Name
            $ver = if ($locked) { $locked } else { Get-CleanVersion $d.Spec }
            if (-not (Test-VersionRow $md $d.Name $ver)) { "npm $($d.Name) $ver (locked) has no matching row" }
            if ($locked -and (Get-CleanVersion $d.Spec) -ne $locked -and $d.Spec -match '^[\^~]') {
                # caret ranges are allowed (C8); the lockfile version is the pin
            }
        }
    }
    foreach ($d in (Get-RustDeps | Where-Object { -not $_.Path })) {
        $locked = @(Get-CargoLockVersion $d.Name)
        $ver = if ($locked.Count -eq 1) { $locked[0] } else { Get-CleanVersion $d.Req }
        if (-not (Test-VersionRow $md $d.Name $ver)) { "crate $($d.Name) $ver ($($d.Crate)) has no matching row" }
    }
    $pm = "$($packageJson.packageManager)"
    if ($pm -notmatch '^pnpm@(\d+\.\d+\.\d+)') { "packageManager '$pm' does not pin pnpm" }
    elseif (-not (Test-VersionRow $md 'pnpm' $Matches[1])) { "pnpm $($Matches[1]) has no row" }
    $eng = $packageJson.PSObject.Properties['engines']
    if ($null -eq $eng -or $null -eq $eng.Value.PSObject.Properties['node']) { 'package.json has no engines.node' }
    elseif ("$($eng.Value.node)" -ne '>=24.11.1') { "engines.node is '$($eng.Value.node)', expected '>=24.11.1' (C23)" }
    foreach ($wf in $workflowFiles) {
        $y = Read-Text $wf
        foreach ($u in [regex]::Matches($y, '(?m)uses:\s*([^@\s]+)@([0-9a-f]{40})\s*#\s*(\S+)')) {
            $name = $u.Groups[1].Value; $sha = $u.Groups[2].Value; $tag = $u.Groups[3].Value
            $pattern = '(?m)^\|\s*' + [regex]::Escape($name) + '\s*\|\s*' + [regex]::Escape($tag) + '\s*\|\s*' + $sha + '\s*\|'
            if (-not [regex]::IsMatch($md, $pattern)) { "action $name $tag $sha has no matching row" }
        }
        $nv = [regex]::Match($y, 'node-version:\s*([\d.]+)')
        if ($nv.Success) {
            if (-not [regex]::IsMatch($md, '(?m)^\|\s*Node(\.js)?\s*\|\s*' + [regex]::Escape($nv.Groups[1].Value) + '\s*\|')) { "Node $($nv.Groups[1].Value) (workflow) has no row" }
        }
        else { "${wf}: no node-version" }
        $img = [regex]::Match($y, 'runs-on:\s*(\S+)')
        if ($img.Success -and $md.IndexOf($img.Groups[1].Value) -lt 0) { "runner image $($img.Groups[1].Value) is not in versions.md" }
    }
    if ($md -notmatch '(?i)gap[^|]*24\.11\.1|24\.11\.1[^|]*gap') { 'versions.md does not record the Node gap (C23)' }
    # Every table row in the pin sections has a full date of 2026 or later.
    $section = ''
    foreach ($line in ($md -split "`r?`n")) {
        if ($line -match '^##\s+(.+)$') { $section = $Matches[1]; continue }
        if ($section -match 'Tracked') { continue }
        if ($line -match '^\|' -and $line -notmatch '^\|\s*-' -and $line -notmatch '^\|\s*(What|Crate|Package|Action|Item)\s*\|') {
            if ($line -notmatch '\|\s*20(?:2[6-9]|[3-9]\d)-\d{2}-\d{2}\s*\|') { "row without a YYYY-MM-DD date of 2026 or later: $line" }
            if ($section -match 'Toolchains|Rust crates' -and $line -notmatch 'https?://|`rustup|`cargo') { "row without a source: $line" }
        }
    }
    foreach ($sec in @('npm packages', 'CI actions')) {
        $m = [regex]::Match($md, '(?ms)^##\s+' + [regex]::Escape($sec) + '.*?(?=^##\s|\z)')
        if (-not $m.Success) { "no '$sec' section" } elseif ($m.Value -notmatch 'Source') { "'$sec' section names no source" }
    }
    $msedge = [regex]::Match($md, '(?m)^\|\s*msedgedriver[^\n]*$')
    if ($msedge.Success -and $msedge.Value -notmatch 'matches installed WebView2') { 'msedgedriver row does not say "matches installed WebView2" (C20)' }
}

Test-Case 'T-P1.0-46' 'no version overrides (M12a)' {
    foreach ($k in @('resolutions', 'overrides')) { if ($null -ne $packageJson.PSObject.Properties[$k]) { "package.json has '$k'" } }
    $pn = $packageJson.PSObject.Properties['pnpm']
    if ($null -ne $pn) {
        foreach ($k in @('overrides', 'peerDependencyRules', 'packageExtensions')) { if ($null -ne $pn.Value.PSObject.Properties[$k]) { "package.json pnpm.$k" } }
    }
    if (Test-Path -LiteralPath 'app/pnpm-workspace.yaml') {
        $ws = Read-Text 'app/pnpm-workspace.yaml'
        if ($ws -match '(?m)^(overrides|peerDependencyRules|packageExtensions|strictPeerDependencies:\s*false)') { 'pnpm-workspace.yaml overrides versions or peer rules' }
    }
    foreach ($m in @('Cargo.toml') + @((Get-CargoMetadata).packages | ForEach-Object { Get-RelPath $_.manifest_path })) {
        if ((Read-Text $m) -match '(?m)^\s*\[(patch|replace)\b') { "${m}: has [patch] or [replace]" }
    }
}

Test-Case 'T-P1.0-47' 'Tauri crate and CLI on the same 2.x major.minor' {
    $t = @(Get-CargoLockVersion 'tauri')
    $cli = Get-PnpmLockVersion '@tauri-apps/cli'
    if ($t.Count -ne 1) { "Cargo.lock has $($t.Count) tauri versions" }
    elseif ($t[0] -notmatch '^2\.') { "tauri $($t[0]) is not 2.x" }
    if (-not $cli) { '@tauri-apps/cli not in pnpm-lock.yaml' }
    elseif ($cli -notmatch '^2\.') { "@tauri-apps/cli $cli is not 2.x" }
    if ($t.Count -eq 1 -and $cli) {
        $a = ($t[0] -split '\.')[0..1] -join '.'; $b = ($cli -split '\.')[0..1] -join '.'
        if ($a -ne $b) { "tauri $($t[0]) and @tauri-apps/cli $cli differ in major.minor" }
    }
    $api = Get-PnpmLockVersion '@tauri-apps/api'
    if ($api -and $t.Count -eq 1 -and (($api -split '\.')[0..1] -join '.') -ne (($t[0] -split '\.')[0..1] -join '.')) { "@tauri-apps/api $api differs from tauri $($t[0])" }
}

Test-Case 'T-P1.0-48' 'lockfiles committed; hooks and ci.ps1 use --locked / --frozen-lockfile (C8)' {
    $tracked = @(& git ls-files 'Cargo.lock' 'app/pnpm-lock.yaml')
    if ($tracked -notcontains 'Cargo.lock') { 'Cargo.lock is not tracked' }
    if ($tracked -notcontains 'app/pnpm-lock.yaml') { 'app/pnpm-lock.yaml is not tracked' }
    foreach ($pair in @(@('scripts/ci.ps1', $ciPs1), @('.githooks/pre-push', $prePush))) {
        foreach ($line in ($pair[1] -split "`n")) {
            if ($line -match '^\s*#') { continue }
            # A Stop-Ci message, or a step name that Select-Step or Add-StepLog checks, runs nothing.
            $cmd = $line -replace '(Stop-Ci|&\s*\$fail)\s+"[^"]*"', '' -replace "(Select-Step\s+\`$\w+\s+'[^']*'|Add-StepLog)\s+'[^']*'", '' -replace '(Invoke-Step\s+|Error\s*=\s*)"[^"]*"', ''
            if ($cmd -cmatch '\bcargo\s+(clippy|test|build|deny)\b' -and $cmd -match "[&{]|^\s*run\s" -and $cmd -notmatch '--locked' -and $cmd -notmatch '--version') { "$($pair[0]): cargo call without --locked: $($line.Trim())" }
            if ($line -cmatch 'pnpm\s[^\r\n]*\binstall\b' -and $line -notmatch '--frozen-lockfile' -and $line -notmatch '^\s*#|Write-Host|fail ') { "$($pair[0]): pnpm install without --frozen-lockfile: $($line.Trim())" }
        }
    }
    if ($ciPs1 -notmatch 'install --frozen-lockfile') { 'ci.ps1 does not run pnpm install --frozen-lockfile' }
    # C24.20: the changed-mode build runs from an argument list.
    if ($ciPs1 -notmatch "(?m)^\s*\`$cargoArgs = @\('test', [^)]*'--locked'") { 'ci.ps1''s changed-mode cargo test --no-run build has no --locked' }
}

Test-Case 'T-P1.0-51' 'production and dev CSP (M13, C7)' {
    $conf = (Read-Text 'app/src-tauri/tauri.conf.json') | ConvertFrom-Json
    $sec = $conf.app.security
    function ConvertTo-Csp($v) {
        $h = @{}
        if ($null -eq $v) { return $null }
        if ($v -is [string]) {
            foreach ($part in ($v -split ';')) { $p = $part.Trim(); if ($p) { $t = @($p -split '\s+'); $h[$t[0]] = @($t | Select-Object -Skip 1) } }
        }
        else { foreach ($pr in $v.PSObject.Properties) { $h[$pr.Name] = @("$($pr.Value)" -split '\s+' | Where-Object { $_ }) } }
        return $h
    }
    $csp = ConvertTo-Csp $sec.csp
    if ($null -eq $csp) { 'app.security.csp is not set'; return }
    $need = @{ 'default-src' = "'self'"; 'script-src' = "'self'"; 'object-src' = "'none'"; 'base-uri' = "'none'"; 'frame-ancestors' = "'none'"; 'form-action' = "'none'" }
    foreach ($k in $need.Keys) {
        if (-not $csp.ContainsKey($k)) { "production CSP lacks $k" }
        elseif (($csp[$k] -join ' ') -ne $need[$k]) { "production CSP $k is '$($csp[$k] -join ' ')', expected $($need[$k])" }
    }
    $ipc = @('ipc:', 'http://ipc.localhost', 'http://tauri.localhost')
    if (-not $csp.ContainsKey('connect-src')) { 'production CSP lacks connect-src' }
    else { foreach ($s in $csp['connect-src']) { if ($ipc -notcontains $s) { "production connect-src allows '$s'" } } }
    $bad = @("'unsafe-inline'", "'unsafe-eval'", "'unsafe-hashes'", "'wasm-unsafe-eval'", '*', 'http:', 'https:', 'data:', 'blob:')
    foreach ($k in @('script-src', 'default-src')) { if ($csp.ContainsKey($k)) { foreach ($s in $csp[$k]) { if ($bad -contains $s) { "production $k contains $s" } } } }
    if ($null -ne $sec.PSObject.Properties['dangerousDisableAssetCspModification'] -and $sec.dangerousDisableAssetCspModification -ne $false) { 'dangerousDisableAssetCspModification is set' }
    if ($null -ne $sec.PSObject.Properties['devCsp'] -and $null -ne $sec.devCsp) {
        $dev = ConvertTo-Csp $sec.devCsp
        $keys = @($csp.Keys) + @($dev.Keys) | Sort-Object -Unique
        foreach ($k in $keys) {
            if ($k -in @('script-src', 'style-src')) {
                if ($dev.ContainsKey($k) -and $dev[$k] -contains '*') { "devCsp $k contains *" }
                continue
            }
            $p = if ($csp.ContainsKey($k)) { ($csp[$k] | Sort-Object) -join ' ' } else { '<absent>' }
            $dv = if ($dev.ContainsKey($k)) { @($dev[$k]) } else { @() }
            if ($k -eq 'connect-src') { $dv = @($dv | Where-Object { $_ -ne 'ws://localhost:1420' }) }
            $d = if ($dev.ContainsKey($k)) { ($dv | Sort-Object) -join ' ' } else { '<absent>' }
            if ($p -ne $d) { "devCsp $k ('$d') differs from production ('$p') beyond what C7 allows" }
        }
    }
}

# T-P1.0-52 was "no capabilities" for P1.0's empty window; from P1.6 the window holds exactly A2's commands (A4, checked in T-P1.6-96), so only the no-plugins half stays here.
# A4 W1: the one allowed plugin is tauri-plugin-notification 2.8.1, a direct dependency of svapna-app only, called from Rust; no npm plugin package.
function Test-AllowedPlugin($Dep) { $Dep.Name -eq 'tauri-plugin-notification' -and $Dep.Crate -eq 'svapna-app' -and (Get-CleanVersion $Dep.Req) -eq '2.8.1' }

Test-Case 'T-P1.0-52' 'no Tauri plugins but A4 W1''s notification plugin in the app (M13, C7; capabilities per P1.6 A4 in T-P1.6-96)' {
    foreach ($d in (Get-RustDeps)) { if ($d.Name -like 'tauri-plugin-*' -and -not (Test-AllowedPlugin $d)) { "Rust plugin dependency: $($d.Name) $($d.Req) in $($d.Crate)" } }
    foreach ($m in [regex]::Matches((Read-Text 'Cargo.lock'), 'name = "(tauri-plugin-[^"]+)"')) { if ($m.Groups[1].Value -ne 'tauri-plugin-notification') { "Cargo.lock has a plugin: $($m.Groups[1].Value)" } }
    foreach ($kind in @('dependencies', 'devDependencies')) { foreach ($d in (Get-NpmDeps $kind)) { if ($d.Name -like '@tauri-apps/plugin-*') { "npm plugin dependency: $($d.Name)" } } }
}

Test-Case -ScriptCase 'T-P1.0-62' 'no skip switches in hooks, ci.ps1, workflow (N2, C24.6)' {
    foreach ($pair in @(@('.githooks/pre-commit', $preCommit), @('.githooks/pre-push', $prePush), @('.githooks/lib.sh', $hookLib))) {
        $name = $pair[0]
        $lines = $pair[1] -split "`n"
        for ($i = 0; $i -lt $lines.Count; $i++) {
            $l = $lines[$i]
            if ($l -match '^\s*#') { continue }
            foreach ($v in [regex]::Matches($l, '\$\{?([A-Z][A-Z0-9_]*)')) {
                if ($v.Groups[1].Value -notin @('TS_RS_EXPORT_DIR')) { "${name}:$($i+1): reads environment variable $($v.Groups[1].Value)" }
            }
            if ($l -match 'set\s+\+e') { "${name}:$($i+1): set +e" }
            if ($l -match '\|\|\s*true' -and $l -notmatch '^\s*grep\s') { "${name}:$($i+1): '|| true' outside a grep filter" }
            if ($l -match '\bgit\s+config\b') { "${name}:$($i+1): reads git config" }
        }
    }
    if ($prePush -match '(?m)^\s*exit\s+0') { 'pre-push has an early exit 0' }
    $exit0 = [regex]::Matches($preCommit, '(?m)^\s*exit\s+0')
    if ($exit0.Count -gt 1) { 'pre-commit has more than one exit 0' }
    elseif ($exit0.Count -eq 1 -and $preCommit.IndexOf('cargo fmt') -gt $exit0[0].Index) { 'pre-commit exits before cargo fmt' }
    # C24.6, C24.17, C24.27: only -Mode, -Base, -Head and -AppBuild, each a string, and the machine number and count, never a [switch]; default full.
    $param = [regex]::Match($ciPs1, '(?ms)^param\((.*?)^\)')
    if (-not $param.Success) { 'ci.ps1 has no param() block' }
    else {
        $pt = $param.Groups[1].Value
        $names = @([regex]::Matches($pt, '\$(\w+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
        if (($names -join ',') -ne 'AppBuild,Base,Head,Machine,Machines,Mode') { "ci.ps1 parameters are '$($names -join ', ')', expected Mode, Base, Head, AppBuild, Machine and Machines (C24.6, C24.17, C24.27)" }
        foreach ($n in @('Machine', 'Machines')) { if ($pt -notmatch "\[int\]\`$$n\s*=\s*0\b") { "ci.ps1 -$n is not an [int] with the default 0 (C24.27, Q79)" } }
        if ($pt -notmatch "\[string\]\`$Head\s*=\s*''") { 'ci.ps1 -Head is not a string with an empty default (C24.17)' }
        if ($pt -match '\[switch\]') { 'ci.ps1 has a [switch] parameter' }
        if ($pt -notmatch "\[ValidateSet\('full',\s*'changed',\s*'advisories',\s*'hook',\s*'launcher',\s*'select'\)\]\[string\]\`$Mode\s*=\s*'full'") { 'ci.ps1 -Mode is not ValidateSet(full, changed, advisories, hook, launcher, select) with default full (launcher L13, C24.27)' }
        if ($pt -notmatch "\[ValidateSet\('debug',\s*'release'\)\]\[string\]\`$AppBuild\s*=\s*'release'") { 'ci.ps1 -AppBuild is not ValidateSet(debug, release) with default release' }
    }
    # The summary path changes where the summary goes, never which checks run.
    # C24.12, C24.22, C24.23: these reads are pinned to their lines; since C24.11 (7 Dec) ci.ps1 reads neither GITHUB_ACTIONS nor TEMP nor TMP, and since C24.13 (10 Dec) neither SVAPNA_HOOK_FULL nor CARGO_HOME nor USERPROFILE.
    $envLines = @{
        SVAPNA_TESTS_FULL = @('if ($env:SVAPNA_TESTS_FULL -eq ''1'') { return @() }', '$savedTestsFull = $env:SVAPNA_TESTS_FULL')
    }
    foreach ($l in @($ciPs1 -split "`r?`n")) {
        foreach ($v in [regex]::Matches($l, '\$env:([A-Za-z_]+)(\s*=(?!=))?')) {
            $n = $v.Groups[1].Value
            if ($v.Groups[2].Success -or @('GITHUB_STEP_SUMMARY', 'GITHUB_OUTPUT') -ccontains $n) { continue }
            if (-not $envLines.ContainsKey($n) -or $envLines[$n] -cnotcontains $l.Trim()) { "ci.ps1 reads environment variable ${n}: $($l.Trim())" }
        }
    }
    $envDrive = @($ciPs1 -split "`r?`n" | Where-Object { $_ -match '\bEnv:' -and $_ -notmatch '\$env:' })
    if ($envDrive.Count -ne 0) { "ci.ps1 reads the Env: drive, which only the retired input key did (C24.6b, C24.13): $($envDrive[0].Trim())" }
    # C24.4b, C24.27: GITHUB_OUTPUT only carries machine 1's build report and the select step's share out; it never chooses a check inside ci.ps1.
    $outLines = @('if ($Mode -eq ''full'' -and $Machine -le 1 -and $env:GITHUB_OUTPUT) { [System.IO.File]::AppendAllText($env:GITHUB_OUTPUT, "build_ok=true`n") }', 'if ($env:GITHUB_OUTPUT) { [System.IO.File]::AppendAllText($env:GITHUB_OUTPUT, "share=$answer`n") }')
    $outSeen = @($ciPs1 -split "`r?`n" | Where-Object { $_ -match 'GITHUB_OUTPUT' } | ForEach-Object { $_.Trim() })
    foreach ($l in $outSeen) { if ($outLines -cnotcontains $l) { "ci.ps1 uses GITHUB_OUTPUT for more than the build report and the share: $l" } }
    foreach ($l in $outLines) { if (@($outSeen | Where-Object { $_ -ceq $l }).Count -ne 1) { "ci.ps1 does not write this GITHUB_OUTPUT line exactly once: $l" } }
    if ($ciPs1 -match "SilentlyContinue" -and ([regex]::Matches($ciPs1, 'SilentlyContinue').Count -ne @([regex]::Matches($ciPs1, 'Get-Command \$Tool -ErrorAction SilentlyContinue')).Count)) { 'ci.ps1 uses SilentlyContinue outside the tool check' }
}

# T-P1.0-64 from P1.1 on: every direct Rust dependency is in docs/versions.md with the crates that use it; no Tauri plugins.
function Get-VersionsRustRows {
    $rows = @{}
    $inRust = $false
    foreach ($l in ((Read-Text 'docs/versions.md') -split "`r?`n")) {
        if ($l -match '^##\s') { $inRust = ($l -match '^##\s+Rust crates'); continue }
        if (-not $inRust -or $l -notmatch '^\|') { continue }
        $cells = @($l.Trim().Trim('|').Split('|') | ForEach-Object { $_.Trim() })
        if ($cells.Count -lt 3 -or $cells[0] -eq 'Crate' -or $cells[0] -match '^-+$') { continue }
        $rows[$cells[0]] = @([regex]::Matches($cells[2], '`([^`]+)`') | ForEach-Object { $_.Groups[1].Value })
    }
    return $rows
}

Test-Case 'T-P1.0-64' 'every dependency is recorded for the crate that uses it; no Tauri plugins but A4 W1''s (N3, C7)' {
    $rows = Get-VersionsRustRows
    $alias = @{}
    foreach ($p in (Get-CargoMetadata).packages) {
        $dir = (Split-Path (Get-RelPath $p.manifest_path) -Parent).Replace('\', '/')
        $alias[$p.name] = @($p.name, $dir)
    }
    $users = @{}
    foreach ($d in (Get-RustDeps)) {
        if ($d.Path) { continue }
        if ($d.Name -like 'tauri-plugin-*' -and -not (Test-AllowedPlugin $d)) { "Tauri plugin $($d.Name) in $($d.Crate)"; continue }
        if (-not $users.ContainsKey($d.Name)) { $users[$d.Name] = New-Object System.Collections.Generic.List[string] }
        $users[$d.Name].Add($d.Crate)
        if (-not $rows.ContainsKey($d.Name)) { "Rust dependency $($d.Name) of $($d.Crate) has no row in docs/versions.md"; continue }
        $named = @($rows[$d.Name] | Where-Object { $alias[$d.Crate] -contains $_ })
        if ($named.Count -eq 0) { "docs/versions.md does not name $($d.Crate) as a user of $($d.Name) (Used by: $($rows[$d.Name] -join ', '))" }
    }
    foreach ($name in $rows.Keys) {
        foreach ($u in $rows[$name]) {
            $pkg = @($alias.Keys | Where-Object { $alias[$_] -contains $u })
            if ($pkg.Count -eq 0) { continue }
            if (-not ($users.ContainsKey($name) -and $users[$name].Contains($pkg[0]))) { "docs/versions.md names $u as a user of $name, but it does not depend on it" }
        }
    }
    # P1.6 adds the markdown renderer, GFM, the virtualiser (S4) and the test agent's component test tools (C16).
    $prodAllowed = @('react', 'react-dom', '@tauri-apps/api', 'react-markdown', 'remark-gfm', '@tanstack/react-virtual', 'highlight.js', 'lowlight')
    $devAllowed = @('@tauri-apps/cli', 'vite', '@vitejs/plugin-react', 'typescript', 'eslint', '@eslint/js', 'typescript-eslint', '@eslint-community/eslint-plugin-eslint-comments', 'prettier', 'vitest', '@types/react', '@types/react-dom', '@testing-library/react', '@testing-library/dom', 'jsdom')
    foreach ($d in (Get-NpmDeps 'dependencies')) { if ($prodAllowed -notcontains $d.Name) { "npm dependency $($d.Name) is not on the scaffold allowlist" } }
    foreach ($d in (Get-NpmDeps 'devDependencies')) { if ($devAllowed -notcontains $d.Name) { "npm devDependency $($d.Name) is not on the allowlist" } }
    foreach ($k in @('optionalDependencies', 'peerDependencies')) { foreach ($d in (Get-NpmDeps $k)) { "npm $k $($d.Name)" } }
}

Test-Case 'T-P1.0-72 (static)' 'workspace lints and member lint config on the clean tree (M2, M3, C1)' {
    $rootToml = Get-TomlSections 'Cargo.toml'
    $rust = if ($rootToml.Contains('workspace.lints.rust')) { $rootToml['workspace.lints.rust'] -join "`n" } else { '' }
    $clippy = if ($rootToml.Contains('workspace.lints.clippy')) { $rootToml['workspace.lints.clippy'] -join "`n" } else { '' }
    if ($rust -notmatch '(?m)^unsafe_code\s*=\s*["'']deny["'']') { 'workspace.lints.rust unsafe_code is not "deny" (M2)' }
    if ($clippy -notmatch '(?m)^pedantic\s*=\s*\{[^}]*level\s*=\s*["''](deny|forbid)["''][^}]*priority\s*=\s*-1') { 'workspace.lints.clippy pedantic is not { level = "deny", priority = -1 } (M3)' }
    foreach ($l in @('allow_attributes', 'allow_attributes_without_reason')) {
        if ($clippy -notmatch ('(?m)^' + $l + '\s*=\s*["''](deny|forbid)["'']')) { "workspace.lints.clippy $l is not denied (C1)" }
    }
    foreach ($k in @($rootToml.Keys | Where-Object { $_ -like 'workspace.lints*' })) {
        foreach ($l in $rootToml[$k]) { if ($l -match '["''](allow|warn|expect|force-warn)["'']') { "[$k] lowers a lint: $l" } }
    }
    foreach ($p in (Get-CargoMetadata).packages) {
        $rel = Get-RelPath $p.manifest_path
        $s = Get-TomlSections $rel
        if (-not $s.Contains('lints')) { "${rel}: no [lints] table" }
        elseif (($s['lints'] -join '|') -notmatch '^workspace\s*=\s*true$') { "${rel}: [lints] holds '$($s['lints'] -join '; ')'" }
        foreach ($k in @($s.Keys | Where-Object { $_ -like 'lints.*' })) { "${rel}: own [$k] table" }
    }
    $cfg = @(& git ls-files --cached --others --exclude-standard | Where-Object { $_ -match '(^|/)\.cargo/config(\.toml)?$' })
    foreach ($c in $cfg) { "cargo config file present: $c (check it lowers no lints)" }
    $ws = Read-Text 'crates/winsys/src/lib.rs'
    if ($ws -notmatch 'unsafe_code') { 'crates/winsys does not allow unsafe_code' }
    if ($ciPs1 -notmatch 'check-lint-policy\.ps1') { 'ci.ps1 does not run the lint policy check' }
    if ($prePush -notmatch 'scripts/ci\.ps1') { 'pre-push does not run scripts/ci.ps1, which runs the lint policy check' }
}

Test-Case -ScriptCase 'T-P1.0-73/74 (static)' 'ci.ps1 order and clean-tree step; hooks frontend first; C13 export dir (M9a, M9b, C13)' {
    $flowAst = [System.Management.Automation.Language.Parser]::ParseInput($ciPs1, [ref]$null, [ref]$null)
    $flow = (@($flowAst.EndBlock.Statements | Where-Object { $_ -isnot [System.Management.Automation.Language.FunctionDefinitionAst] } | ForEach-Object { $_.Extent.Text })) -join "`n"
    $vite = $flow.IndexOf("Invoke-Step 'vite build'")
    $firstCargo = ([regex]::Match($flow, "Invoke-Step '[^']*' \{ & cargo")).Index
    if ($vite -lt 0) { 'ci.ps1 has no vite build step' }
    elseif ($firstCargo -gt 0 -and $vite -gt $firstCargo) { 'ci.ps1 runs a cargo step before vite build (M9b)' }
    if ($ciPs1.IndexOf('check-lint-policy.ps1') -lt 0) { 'no lint policy step' }
    if ($prePush -notmatch '(?m)^run powershell\.exe [^\r\n]*-File scripts/ci\.ps1 "\$\{args\[@\]\}"' -or $prePush -notmatch 'args=\(-Mode hook\)') { 'pre-push does not run scripts/ci.ps1 -Mode hook, which keeps the M9b order' }
    $st = $ciPs1.LastIndexOf('git status --porcelain')
    if ($st -lt 0) { 'ci.ps1 has no git status --porcelain check (M9a)' }
    elseif ($st -lt $ciPs1.IndexOf('tauri build --no-bundle')) { 'the clean-tree check is not the last step (M9a)' }
    # C24.4b: the dependency checks come after the app build and before the clean tree, in every mode.
    $lastApp = $ciPs1.LastIndexOf("Invoke-Step 'tauri build")
    foreach ($dep in @("Invoke-Step 'pnpm audit", "Invoke-Step 'npm licences", "Invoke-Step 'cargo deny check advisories'", "Invoke-Step 'cargo deny'")) {
        $all = @([regex]::Matches($ciPs1, [regex]::Escape($dep)) | ForEach-Object { $_.Index })
        if ($all.Count -eq 0) { "ci.ps1 has no step $dep" }
        foreach ($at in $all) {
            if ($at -lt $lastApp) { "ci.ps1 runs $dep before the app build (C24.4b)" }
            if ($st -ge 0 -and $at -gt $st) { "ci.ps1 runs $dep after the clean-tree check (M9a)" }
        }
    }
    foreach ($pair in @(@('ci.ps1', $ciPs1), @('pre-push', $prePush))) {
        if ($pair[1] -notmatch 'TS_RS_EXPORT_DIR[^\r\n]*target') { "$($pair[0]) does not point TS_RS_EXPORT_DIR into target/ (C13)" }
    }
    if ($ciPs1 -notmatch 'tauri build --no-bundle') { 'ci.ps1 does not run tauri build --no-bundle (C6)' }
}

Test-Case -ScriptCase 'T-P1.0-75/76 (static)' 'ci.ps1 runs pnpm audit (high) and the production licence check (C22)' {
    if ($ciPs1 -notmatch 'pnpm[^\r\n]*\baudit\b[^\r\n]*--audit-level\s+high') { 'ci.ps1 does not run pnpm audit --audit-level high' }
    if ($ciPs1 -match 'pnpm[^\r\n]*\baudit\b[^\r\n]*(--prod|-P\b|--production)') { 'pnpm audit is limited to production dependencies (C22 says all)' }
    if ($ciPs1 -notmatch 'licenses list --json --prod') { 'ci.ps1 does not run pnpm licenses list --json --prod' }
}

Test-Case 'T-P1.0-77' 'Vitest --passWithNoTests only while no frontend test exists (C19)' {
    $tests = @(& git ls-files --cached --others --exclude-standard 'app' | Where-Object { $_ -match '\.(test|spec)\.[cm]?[jt]sx?$' -and $_ -notmatch 'node_modules' })
    foreach ($pair in @(@('ci.ps1', $ciPs1), @('pre-push', $prePush), @('package.json test script', "$($packageJson.scripts.test)"))) {
        $has = $pair[1] -match 'vitest[^\r\n]*--passWithNoTests'
        if ($tests.Count -eq 0 -and -not $has -and $pair[1] -match 'vitest') { "$($pair[0]) runs Vitest without --passWithNoTests while there are no tests" }
        if ($tests.Count -gt 0 -and $has) { "$($pair[0]) still passes --passWithNoTests although $($tests.Count) frontend test file(s) exist (C19)" }
    }
}

# --- P1.1 static checks (docs/specs/p1.1-protocol-tests.md) -----------------

function Get-RustFiles([string]$Under = '') {
    $all = @(& git ls-files --cached --others --exclude-standard -- '*.rs')
    @($all | Where-Object { $_ -and ($Under -eq '' -or $_.StartsWith($Under)) -and (Test-Path -LiteralPath $_) })
}

Test-Case 'T-P1.1-82' 'unsafe and the Windows API crates stay in winsys (S5, N4, K28)' {
    foreach ($f in (Get-RustFiles | Where-Object { -not $_.StartsWith('crates/winsys/') })) {
        $lines = (Read-Text $f) -split "`r?`n"
        for ($i = 0; $i -lt $lines.Count; $i++) {
            $l = $lines[$i]
            if ($l.TrimStart().StartsWith('//')) { continue }
            if ($l -match '\bunsafe\s*(\{|fn\b|impl\b|trait\b|extern\b)') { "${f}:$($i + 1): unsafe outside winsys" }
        }
    }
    foreach ($f in (Get-RustFiles 'crates/winsys/src/')) {
        $lines = (Read-Text $f) -split "`r?`n"
        for ($i = 0; $i -lt $lines.Count; $i++) {
            if ($lines[$i] -match '^\s*pub\s+unsafe\s+(fn|trait)\b') { "${f}:$($i + 1): public unsafe API in winsys (S5)" }
        }
    }
    foreach ($p in (Get-CargoMetadata).packages) {
        if ($p.name -eq 'svapna-winsys') { continue }
        foreach ($d in $p.dependencies) {
            if ($d.name -in @('windows-sys', 'windows')) { "$($p.name) depends directly on $($d.name) (K28)" }
        }
    }
    $policy = Read-Text 'scripts/check-lint-policy.ps1'
    if ($policy -notmatch 'windows-sys' -or $policy -notmatch 'svapna-winsys') { 'check-lint-policy.ps1 has no Windows API dependency rule (K28)' }
    if ($ciPs1 -notmatch 'check-lint-policy\.ps1') { 'ci.ps1 does not run check-lint-policy.ps1 (K28)' }
}

Test-Case 'T-P1.1-90 (static)' 'no network listener in the daemon, ipc, protocol or winsys code or dependencies (N3)' {
    foreach ($dir in @('crates/daemon/src/', 'crates/ipc/src/', 'crates/protocol/src/', 'crates/winsys/src/')) {
        foreach ($f in (Get-RustFiles $dir)) {
            if ((Read-Text $f) -match '\b(TcpListener|UdpSocket|TcpStream)\b') { "${f}: uses $($Matches[1])" }
        }
    }
    $servers = @('hyper', 'hyper-util', 'axum', 'warp', 'actix-web', 'tiny_http', 'rocket', 'poem', 'salvo', 'tide', 'tower-http')
    foreach ($d in (Get-RustDeps)) {
        if ($d.Crate -in @('svapna-daemon', 'svapna-ipc', 'svapna-protocol', 'svapna-winsys') -and $servers -contains $d.Name) { "$($d.Crate) depends on the server crate $($d.Name)" }
    }
}

Test-Case 'T-P1.1-51 (static)' 'generated TypeScript types exist for every P1.1 wire type (P2)' {
    # P1.5 T4 removed StopAllTasksParams and StopAllTasksResult (T-P1.5-62 checks they are gone).
    $need = @('BuildVersion', 'HelloParams', 'HelloResult', 'ShutdownParams', 'ShutdownReason', 'ShutdownResult', 'ChatEventParams', 'ChatEvent', 'UserMessageSpan', 'SpanOrigin', 'ProviderSetKeyParams', 'Secret')
    foreach ($n in $need) {
        if (-not (Test-Path -LiteralPath "app/src/generated/$n.ts")) { "app/src/generated/$n.ts is missing" }
    }
    $seqFile = 'app/src/generated/ChatEventParams.ts'
    if ((Test-Path -LiteralPath $seqFile) -and (Read-Text $seqFile) -notmatch '\bseq:\s*number') { 'ChatEventParams.seq is not a TypeScript number' }
}

Test-Case 'T-P1.5-62 (static)' 'daemon.stopAllTasks is gone from the types, the client and the daemon; the P1.5 wire types exist (T4, A6, P1.1 P2)' {
    foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $root 'app/src/generated') -File)) {
        if ($f.Name -like 'StopAllTasks*') { "app/src/generated/$($f.Name) is left" }
        elseif ([System.IO.File]::ReadAllText($f.FullName) -match '(?i)stopAllTasks|stop_all_tasks') { "app/src/generated/$($f.Name) mentions stopAllTasks" }
    }
    foreach ($dir in @('crates/protocol/src/', 'crates/ipc/src/', 'crates/daemon/src/')) {
        foreach ($f in (Get-RustFiles $dir)) {
            $t = Read-Text $f
            # Comment lines may say the method was removed; code may not (case-sensitive).
            foreach ($line in ($t -split "`n")) {
                if ($line -notmatch '^\s*//' -and $line -cmatch 'STOP_ALL_TASKS|StopAllTasks|stop_all_tasks|"daemon\.stopAllTasks"') { "${f}: $($line.Trim())" }
            }
        }
    }
    foreach ($n in @('ChatCancelParams', 'ChatCancelResult', 'ChatSubscribeParams', 'ChatSubscribeResult', 'ChatUnsubscribeParams', 'ChatUnsubscribeResult', 'ChatResumeParams', 'ChatResumeResult', 'SubscriptionEndedParams', 'SubscriptionEndedReason')) {
        if (-not (Test-Path -LiteralPath "app/src/generated/$n.ts")) { "app/src/generated/$n.ts is missing" }
    }
    $sub = 'app/src/generated/ChatSubscribeParams.ts'
    if ((Test-Path -LiteralPath $sub) -and (Read-Text $sub) -notmatch '\bafterSeq:\s*number') { 'ChatSubscribeParams.afterSeq is not a TypeScript number' }
}

# --- C24 change selection, unit level: ci.ps1's functions loaded from its AST, so nothing in ci.ps1 runs.
$selectionNames = @('Get-PathClass', 'Test-FixturePath', 'Test-PrettierPath', 'Find-Crate', 'Get-WithDependents', 'Get-Selection', 'Get-Plan', 'Get-AdvisoriesPlan', 'Get-WorkspaceCrates',
    'Test-TestFilePath', 'Get-ScannerPairs', 'Get-HelperUsers', 'Resolve-TestFile', 'Import-RustScan', 'Join-RepoPath', 'Get-TargetFiles', 'Get-TestFileMap', 'ConvertFrom-CargoLock', 'Resolve-LockRef', 'Get-LockAffected',
    'Remove-WorkspaceMembers', 'Test-RootManifestMembersOnly', 'Get-RealBase', 'Get-TestMapRuleProblems', 'Get-TestExecutables')
$selectionLoadError = $null
try {
    $ciAst = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $root 'scripts/ci.ps1'), [ref]$null, [ref]$null)
    $fnAsts = @($ciAst.FindAll({ param($a) $a -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $false))
    foreach ($n in $selectionNames) {
        $f = @($fnAsts | Where-Object { $_.Name -eq $n })
        if ($f.Count -ne 1) { throw "ci.ps1 has $($f.Count) definitions of $n" }
        . ([scriptblock]::Create($f[0].Extent.Text))
    }
    . (Join-Path $root 'scripts/common.ps1')
}
catch { $selectionLoadError = $_.Exception.Message }

function New-Rec([string]$Path, [string]$Status = 'M', [string]$FormatOnly = '') {
    @{ Path = $Path; Status = $Status; Class = (Get-PathClass $Path); FormatOnly = $FormatOnly }
}
# Which plan keys run, as a sorted comma list (test crates appended).
function Get-PlanRuns($Plan) {
    $keys = @('lint', 'npm', 'prettier', 'frontend', 'vite', 'fmt', 'rust', 'devtools', 'types', 'deny', 'app') | Where-Object { $Plan[$_].Run }
    $t = if (@($Plan['clippyCrates']).Count) { ' test=' + ((@($Plan['clippyCrates']) | Sort-Object) -join '+') } else { '' }
    (($keys | Sort-Object) -join ',') + $t
}
$synthCrates = @(
    @{ Name = 'a'; Dir = 'crates/a/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @() },
    @{ Name = 'b'; Dir = 'crates/b/'; Edition = '2024'; Deps = @('a'); NormalDeps = @('a'); Targets = @() },
    @{ Name = 'c'; Dir = 'crates/c/'; Edition = '2024'; Deps = @('b'); NormalDeps = @('b'); Targets = @() },
    @{ Name = 'd'; Dir = 'crates/d/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @() },
    @{ Name = 'svapna-protocol'; Dir = 'crates/protocol/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @() },
    @{ Name = 'svapna-app'; Dir = 'app/src-tauri/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @() }
)

Test-Case -ScriptCase 'T-P1.0-89/90/91/92 (unit)' 'every file class, Markdown outside docs/ is code, unknown paths fail closed; CI files are class ci (C24.2, C24.14)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $table = @(
        @('docs/x.md', 'docs'), @('docs/specs/p1.0-bootstrap.md', 'docs'), @('docs/img/a.png', 'docs'), @('README.md', 'docs'), @('CHANGELOG.md', 'docs'),
        @('crates/store/README.md', 'Rust'), @('crates/protocol/src/lib.rs', 'Rust'), @('app/src-tauri/tauri.conf.json', 'Rust'), @('app/src-tauri/build.rs', 'Rust'),
        @('app/NOTES.md', 'frontend'), @('app/src/main.tsx', 'frontend'), @('app/package.json', 'frontend'), @('app/pnpm-lock.yaml', 'frontend'), @('app/src/generated/X.ts', 'frontend'),
        @('Cargo.toml', 'dependencies'), @('Cargo.lock', 'dependencies'), @('deny.toml', 'workspace-wide'), @('rust-toolchain.toml', 'workspace-wide'),
        @('rustfmt.toml', 'workspace-wide'), @('.rustfmt.toml', 'workspace-wide'), @('clippy.toml', 'workspace-wide'), @('.clippy.toml', 'workspace-wide'),
        @('.cargo/config.toml', 'workspace-wide'), @('.github/workflows/ci.yml', 'ci'), @('.githooks/pre-push', 'ci'),
        @('scripts/ci.ps1', 'ci'), @('scripts/tests/static.ps1', 'ci'), @('.gitattributes', 'workspace-wide'),
        @('.gitignore', 'gitignore'), @('app/.gitignore', 'frontend'), @('crates/agent/.gitignore', 'Rust'), @('evals/judge/results.json', 'judge'), @('evals/judge/fixtures/dev/a/b.json', 'judge'),
        @('evals/judgex/a.json', 'unclassified'), @('evals/other/x.json', 'unclassified'), @('Evals/judge/x.json', 'unclassified'), @('evals/Judge/x.json', 'unclassified'), @('.Gitignore', 'unclassified'), @('LICENSE', 'unclassified'), @('NOTES.txt', 'unclassified'), @('Docs/x.md', 'unclassified'),
        @('Crates/x/src/lib.rs', 'unclassified'), @('README.MD', 'unclassified'), @('sub/README.md', 'unclassified'), @('docs', 'unclassified'),
        # C24.8 assets (T-P1.0-116): images under app/, any letter case.
        @('app/src-tauri/icons/icon.ico', 'assets'), @('app/src-tauri/icons/128x128.png', 'assets'), @('app/src/a.PNG', 'assets'), @('app/src/img/b.Jpeg', 'assets'),
        @('app/public/x.svg', 'assets'), @('app/public/y.webp', 'assets'), @('app/z.gif', 'assets'), @('app/logo.jpg', 'assets'),
        @('docs/x.png', 'docs'), @('crates/x/a.png', 'Rust'), @('a.png', 'unclassified'), @('app/src-tauri/icons/notes.txt', 'Rust'), @('app/src/a.png.ts', 'frontend')
    )
    foreach ($row in $table) {
        $got = Get-PathClass $row[0]
        if ($got -cne $row[1]) { "$($row[0]): class '$got', expected '$($row[1])'" }
    }
    foreach ($p in @('crates/a/tests/fixtures/x.rs', 'app/src/__fixtures__/a.ts', 'crates/a/testdata/y.json', 'app/src/__snapshots__/s.ts')) { if (-not (Test-FixturePath $p)) { "$p is not treated as a fixture (C24.3)" } }
    foreach ($p in @('app/src/main.tsx', 'crates/a/src/lib.rs')) { if (Test-FixturePath $p) { "$p is treated as a fixture" } }
}

Test-Case -ScriptCase 'T-P1.0-89..105 (unit)' 'the plan per change set (C24.2, C24.3, C24.7)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $script:AppBuild = 'debug'
    $script:Mode = 'changed'
    $cases = @(
        @('docs only', @((New-Rec 'docs/x.md'), (New-Rec 'README.md')), ''),
        @('Markdown in a crate', @(New-Rec 'crates/d/NOTES.md' 'A'), 'fmt,lint,rust,vite test=d'),
        @('Markdown under app/', @(New-Rec 'app/NOTES.md' 'A'), 'frontend,prettier,vite'),
        @('leaf crate', @(New-Rec 'crates/d/src/lib.rs'), 'fmt,lint,rust,vite test=d'),
        @('reverse dependencies', @(New-Rec 'crates/a/src/lib.rs'), 'fmt,lint,rust,vite test=a+b+c'),
        @('middle crate', @(New-Rec 'crates/b/src/lib.rs'), 'fmt,lint,rust,vite test=b+c'),
        @('deleted Rust file', @(New-Rec 'crates/d/src/old.rs' 'D'), 'fmt,lint,rust,vite test=d'),
        @('crate manifest', @(New-Rec 'crates/d/Cargo.toml'), 'deny,fmt,lint,rust,vite test=d'),
        @('Tauri config (Rust + Prettier)', @(New-Rec 'app/src-tauri/tauri.conf.json'), 'app,fmt,lint,prettier,rust,vite test=svapna-app'),
        @('protocol (cross-language)', @(New-Rec 'crates/protocol/src/lib.rs'), 'fmt,frontend,lint,prettier,rust,types,vite test=svapna-protocol'),
        @('generated types', @(New-Rec 'app/src/generated/X.ts'), 'frontend,prettier,types,vite'),
        @('package.json', @(New-Rec 'app/package.json'), 'frontend,npm,prettier,vite'),
        @('pnpm-lock.yaml', @(New-Rec 'app/pnpm-lock.yaml'), 'frontend,npm,prettier,vite'),
        @('frontend', @(New-Rec 'app/src/main.tsx'), 'frontend,prettier,vite'),
        @('formatting-only Rust', @(New-Rec 'crates/d/src/lib.rs' 'M' 'rustfmt'), 'fmt'),
        @('formatting-only Prettier', @(New-Rec 'app/src/main.tsx' 'M' 'prettier'), 'prettier'),
        @('mixed: formatting-only Rust + frontend', @((New-Rec 'crates/d/src/lib.rs' 'M' 'rustfmt'), (New-Rec 'app/src/main.tsx')), 'fmt,frontend,prettier,vite'),
        @('mixed: docs + Rust', @((New-Rec 'docs/x.md'), (New-Rec 'crates/d/src/lib.rs')), 'fmt,lint,rust,vite test=d'),
        @('Rust file outside every crate', @(New-Rec 'crates/README.md'), 'app,devtools,fmt,lint,rust,vite'),
        @('odd status', @(New-Rec 'crates/d/src/lib.rs' 'X'), 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite'),
        @('Cargo.lock, lock files not compared (C24.19 fails closed)', @(New-Rec 'Cargo.lock'), 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite'),
        @('ci (C24.14)', @(New-Rec '.github/workflows/ci.yml'), ''),
        @('unclassified', @(New-Rec 'NOTES.txt' 'A'), 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite'),
        # C24.8 (T-P1.0-116): an app/src-tauri icon runs static checks only; a bundled image runs the frontend steps.
        @('icon under app/src-tauri', @(New-Rec 'app/src-tauri/icons/icon.ico'), ''),
        @('icon under app/src-tauri, upper case', @(New-Rec 'app/src-tauri/icons/ICON.PNG'), ''),
        @('image under app/src', @(New-Rec 'app/src/a.png' 'A'), 'frontend,prettier,vite'),
        @('image under app/public', @(New-Rec 'app/public/x.SVG' 'A'), 'frontend,prettier,vite'),
        @('image elsewhere under app/', @(New-Rec 'app/logo.png' 'A'), ''),
        @('icon plus a Rust change', @((New-Rec 'app/src-tauri/icons/icon.ico'), (New-Rec 'crates/d/src/lib.rs')), 'fmt,lint,rust,vite test=d')
    )
    foreach ($k in $cases) {
        $plan = Get-Plan (Get-Selection $k[1] $synthCrates) ''
        $got = Get-PlanRuns $plan
        if ($got -cne $k[2]) { "$($k[0]): plan runs '$got', expected '$($k[2])'" }
        if (-not $plan['pnpm'].Run -or -not $plan['static'].Run) { "$($k[0]): pnpm install or the static checks do not run" }
    }
    # Full mode and fail-closed: everything, whole-workspace tests.
    $plan = Get-Plan $null 'full mode'
    if ((Get-PlanRuns $plan) -cne 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite') { "full mode plan: $(Get-PlanRuns $plan)" }
    # cargo metadata unavailable: Rust changes test the whole workspace.
    $plan = Get-Plan (Get-Selection @(New-Rec 'crates/d/src/lib.rs') $null) ''
    if (@($plan['clippyCrates']).Count -ne 0 -or $plan['testScopes'].Count -ne 0 -or @($plan['testPairs']).Count -ne 0 -or -not $plan['rust'].Run) { 'without cargo metadata a Rust change does not test the whole workspace' }
    if (-not $plan['devtools'].Run -or -not $plan['app'].Run) { 'without cargo metadata the devtools clippy or the debug app build does not run (C24.2a, T-P1.0-145)' }
    # Release builds always build the app; debug only for Rust changes.
    $script:AppBuild = 'release'
    $plan = Get-Plan (Get-Selection @(New-Rec 'docs/x.md') $synthCrates) ''
    if (-not $plan['app'].Run) { '-AppBuild release does not always build the app' }
    $script:AppBuild = 'debug'
    $adv = Get-AdvisoriesPlan
    $runs = @($adv.Keys | Where-Object { $adv[$_] -is [hashtable] -and $adv[$_].ContainsKey('Run') -and $adv[$_].Run } | Sort-Object)
    if (($runs -join ',') -ne 'audit,deny') { "advisories plan runs '$($runs -join ', ')', expected audit and deny only (C24.7)" }
    # Hook mode (Paril, 6 Dec 2026): changed-mode picks without npm install, audit, cargo deny or the app build, even when failing closed.
    $script:Mode = 'hook'
    $script:AppBuild = 'release'
    $hookCases = @(
        @('hook: docs only', (Get-Plan (Get-Selection @(New-Rec 'docs/x.md') $synthCrates) ''), ''),
        @('hook: frontend', (Get-Plan (Get-Selection @(New-Rec 'app/src/main.tsx') $synthCrates) ''), 'frontend,prettier,vite'),
        @('hook: middle crate', (Get-Plan (Get-Selection @(New-Rec 'crates/b/src/lib.rs') $synthCrates) ''), 'fmt,lint,rust,vite test=b+c'),
        @('hook: crate manifest', (Get-Plan (Get-Selection @(New-Rec 'crates/d/Cargo.toml') $synthCrates) ''), 'fmt,lint,rust,vite test=d'),
        @('hook: protocol (no types check, C24.13)', (Get-Plan (Get-Selection @(New-Rec 'crates/protocol/src/lib.rs') $synthCrates) ''), 'fmt,frontend,lint,prettier,rust,vite test=svapna-protocol'),
        @('hook: fail closed (no types check, C24.13)', (Get-Plan $null 'fail closed'), 'devtools,fmt,frontend,lint,npm,prettier,rust,vite')
    )
    foreach ($k in $hookCases) {
        $got = Get-PlanRuns $k[1]
        if ($got -cne $k[2]) { "$($k[0]): plan runs '$got', expected '$($k[2])'" }
        if ($k[1]['pnpm'].Run -or $k[1]['audit'].Run -or -not $k[1]['static'].Run) { "$($k[0]): pnpm install or audit runs, or the static checks do not" }
    }
    $script:Mode = 'changed'
    $script:AppBuild = 'debug'
}

Test-Case 'T-P1.0-95 (unit)' 'reverse dependencies come from cargo metadata, all dependency kinds (C24.2)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $crates = Get-WorkspaceCrates
    if ($null -eq $crates) { 'Get-WorkspaceCrates returned nothing'; return }
    $meta = Get-CargoMetadata
    $names = @($meta.packages | ForEach-Object { $_.name })
    foreach ($p in $meta.packages) {
        # Independent closure: every workspace crate that depends on p, directly or not.
        $want = New-Object System.Collections.Generic.HashSet[string]
        [void]$want.Add($p.name)
        do {
            $grew = $false
            foreach ($q in $meta.packages) {
                if ($want.Contains($q.name)) { continue }
                foreach ($d in $q.dependencies) { if ($names -contains $d.name -and $want.Contains($d.name)) { [void]$want.Add($q.name); $grew = $true; break } }
            }
        } while ($grew)
        $got = @(Get-WithDependents @($p.name) $crates)
        $w = @($want | Sort-Object)
        if (($got -join ',') -ne ($w -join ',')) { "$($p.name): ci.ps1 tests '$($got -join ', ')', cargo metadata says '$($w -join ', ')'" }
    }
}

# --- Faster CI addendum (6 Dec 2026): T-P1.0-117 to 162 in docs/specs/p1.0-bootstrap-tests.md.

function Get-CacheStep([string]$Kind, [string]$PathPattern) {
    @($ciSteps | Where-Object { $_.Uses -like "actions/cache/$Kind@*" -and $_.Text -match $PathPattern })
}
function Get-StepValue($Step, [string]$Key) {
    [regex]::Match($Step.Text, "(?m)^\s+-?\s*${Key}:\s*(.+?)\s*$").Groups[1].Value
}
# The body of a step's run: | block, without the YAML indentation.
function Get-RunScript($Step) {
    $lines = $Step.Text -split "`n"
    $at = -1
    for ($i = 0; $i -lt $lines.Count; $i++) { if ($lines[$i] -match '^\s+run:\s*\|\s*$') { $at = $i; break } }
    if ($at -lt 0) { throw "$($Step.Name) has no run: | block" }
    $indent = ([regex]::Match($lines[$at], '^\s*')).Length + 2
    $body = New-Object System.Collections.Generic.List[string]
    for ($i = $at + 1; $i -lt $lines.Count; $i++) {
        $l = $lines[$i]
        if ($l.Trim() -eq '') { $body.Add(''); continue }
        if ($l.Length -lt $indent -or $l.Substring(0, $indent).Trim() -ne '') { break }
        $body.Add($l.Substring($indent))
    }
    ($body -join "`n").TrimEnd() + "`n"
}
function Invoke-StepScript([string]$Script, [string]$WorkDir, [hashtable]$Env) {
    $file = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-step-' + [guid]::NewGuid().ToString('N') + '.ps1')
    [System.IO.File]::WriteAllText($file, $Script, (New-Object System.Text.UTF8Encoding $true))
    $saved = @{}
    foreach ($k in $Env.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k, 'Process'); [Environment]::SetEnvironmentVariable($k, $Env[$k], 'Process') }
    $old = $ErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        Push-Location -LiteralPath $WorkDir
        $global:LASTEXITCODE = 0
        $out = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $file 2>&1 | ForEach-Object { "$_" }
        @{ Code = $LASTEXITCODE; Text = ($out -join "`n") }
    }
    finally {
        Pop-Location
        $ErrorActionPreference = $old
        foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k], 'Process') }
        Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue
    }
}
function New-TempDir([string]$Tag) {
    $d = Join-Path ([System.IO.Path]::GetTempPath()) ("svapna-$Tag-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Force -Path $d | Out-Null
    $d
}

$targetPath = '(?m)^\s+path:\s*target/?\s*$'

Test-Case -ScriptCase 'T-P1.0-117' 'target cache key: image, toolchain, cargo config, Cargo.lock, then the run id (C24.4a)' {
    $save = @(Get-CacheStep 'save' $targetPath)
    if ($save.Count -ne 1) { "expected one target save step, found $($save.Count)"; return }
    $key = Get-StepValue $save[0] 'key'
    $parts = @([regex]::Escape($ciJobs['ci'].RunsOn), "hashFiles\('rust-toolchain\.toml'\)", "hashFiles\('\.cargo/config\.toml'(, '\.cargo/config')?\)", "hashFiles\('Cargo\.lock'\)", 'github\.run_id')
    $pos = -1
    foreach ($p in $parts) {
        $m = [regex]::Match($key, $p)
        if (-not $m.Success) { "the target key lacks /$p/: $key" }
        elseif ($m.Index -le $pos) { "the target key has /$p/ out of order: $key" }
        else { $pos = $m.Index }
    }
    if ($key -notmatch '\$\{\{\s*github\.run_id\s*\}\}$') { "the target key does not end with the run id: $key" }
}

Test-Case -ScriptCase 'T-P1.0-118' 'a PR restores the newest target with the same lockfile, else the same image, toolchain and cargo config; nothing broader (C24.4a)' {
    $save = @(Get-CacheStep 'save' $targetPath)
    $rest = @(Get-CacheStep 'restore' $targetPath)
    if ($save.Count -ne 1 -or $rest.Count -ne 1) { "expected one target save and one target restore step, found $($save.Count) and $($rest.Count)"; return }
    if ($rest[0].IfExpr -cne "github.event_name == 'pull_request' && steps.select.outputs.share != 'false'") { "the target restore runs on '$($rest[0].If)'" }
    $key = Get-StepValue $save[0] 'key'
    $p1 = $key -replace '\$\{\{\s*github\.run_id\s*\}\}$', ''
    $p2 = $p1 -replace "\$\{\{\s*hashFiles\('Cargo\.lock'\)\s*\}\}-$", ''
    if ($p1 -eq $key -or $p2 -eq $p1) { "cannot derive the prefixes from the save key: $key"; return }
    $m = [regex]::Match($rest[0].Text, '(?ms)^\s+restore-keys:\s*\|\s*\r?\n((?:[ ]{12,}\S.*(?:\r?\n|$))+)')
    if (-not $m.Success) { 'the target restore has no restore-keys block'; return }
    $rk = @($m.Groups[1].Value -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    if (($rk -join '|') -cne (@($p1, $p2) -join '|')) { "restore-keys are '$($rk -join ' | ')', expected '$p1 | $p2'" }
}

Test-Case -ScriptCase 'T-P1.0-120' 'ci.ps1 reports build_ok after the app build, in full mode only, before the dependency checks (C24.4b)' {
    $at = @([regex]::Matches($ciPs1, 'build_ok=') | ForEach-Object { $_.Index })
    if ($at.Count -ne 1) { "ci.ps1 writes build_ok $($at.Count) times, expected once"; return }
    $lastApp = $ciPs1.LastIndexOf("Invoke-Step 'tauri build")
    $deps = @(@("Invoke-Step 'pnpm audit", "Invoke-Step 'npm licences", "Invoke-Step 'cargo deny") | ForEach-Object { $ciPs1.IndexOf($_) } | Where-Object { $_ -ge 0 })
    if ($at[0] -lt $lastApp) { 'the report comes before the app build' }
    if ($deps.Count -lt 3) { 'ci.ps1 lacks a dependency check step' }
    elseif ($at[0] -gt ($deps | Measure-Object -Minimum).Minimum) { 'the report comes after a dependency check' }
    $line = ($ciPs1.Substring(0, $at[0]) -split "`n")[-1]
    if ($line -notmatch "\`$Mode -eq 'full'") { 'the report is not limited to full mode' }
    if ($ciYml -match '(?m)^[^#]*build_ok\s*=(?!=)') { 'the workflow writes build_ok itself' }
}

Test-Case -ScriptCase 'T-P1.0-127/255/279' 'the saves run after the full run, only when it reported and the run was not cancelled; never on the advisory run (C24.4b, C24.1b, C24.15)' {
    $saves = @($ciSteps | Where-Object { $_.Uses -like 'actions/cache/save@*' })
    if ($saves.Count -ne 3) { "expected three save steps (pnpm store, registry, target), found $($saves.Count)" }
    if ($fullStep.Count -ne 1 -or $fullStep[0].Text -notmatch '-Mode full') { 'no single -Mode full step'; return }
    $fi = [array]::IndexOf($ciSteps, $fullStep[0])
    foreach ($s in $saves) {
        Test-SaveCondition $s
        if ([array]::IndexOf($ciSteps, $s) -lt $fi) { "$($s.Name) comes before the full run" }
        if ($s.IfExpr -match '\balways\(\)') { "$($s.Name) uses always(), which runs on a cancelled run" }
    }
    if ($saves.Count -eq 0) { return }
    foreach ($k in @(
            @('a save on schedule only', "`${{ !cancelled() && github.event_name == 'schedule' && steps.$fullId.outputs.build_ok == 'true' }}"),
            @('a save that needs the gate to say run', "`${{ !cancelled() && matrix.machine == 1 && github.event_name != 'pull_request' && needs.gate.outputs.skip == 'false' && steps.$fullId.outputs.build_ok == 'true' }}"),
            @('C24.27 a save on every machine', "`${{ !cancelled() && github.event_name != 'pull_request' && steps.$fullId.outputs.build_ok == 'true' }}"),
            @('a save with always()', "`${{ always() && github.event_name != 'pull_request' && steps.$fullId.outputs.build_ok == 'true' }}"),
            @('a save on a pull request', "`${{ !cancelled() && steps.$fullId.outputs.build_ok == 'true' }}"))) {
        if (-not (Test-SaveCondition (Copy-StepWithIf $saves[0] $k[1]))) { "255 self-test: the check misses $($k[0])" }
    }
}

$pruneStep = @($ciSteps | Where-Object { $_.Name -match '^Prune the target folder$' })

Test-Case -ScriptCase 'T-P1.0-130/224' 'the prune runs on the full-run path between the full run and the target save, on exactly five folders, target/installer included, logging sizes (C24.4c, launcher #66)' {
    if ($pruneStep.Count -ne 1) { "expected one prune step, found $($pruneStep.Count)"; return }
    $p = $pruneStep[0]
    Test-SaveCondition $p
    $pi = [array]::IndexOf($ciSteps, $p)
    $save = @(Get-CacheStep 'save' $targetPath)
    if ($fullStep.Count -eq 1 -and $pi -lt [array]::IndexOf($ciSteps, $fullStep[0])) { 'the prune comes before the full run' }
    if ($save.Count -eq 1 -and $pi -gt [array]::IndexOf($ciSteps, $save[0])) { 'the prune comes after the target save' }
    $script = Get-RunScript $p
    $dirs = @([regex]::Matches($script, "'(target[^']*)'") | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
    if (($dirs -join ',') -cne 'target/debug/incremental,target/installer,target/release,target/tmp,target/ts-rs-scratch') { "224: the prune names '$($dirs -join ', ')'" }
    if ($script -match 'Remove-Item') { 'the prune uses Remove-Item, which can follow a junction or stop on a long path; it uses rd' }
    $rd = @([regex]::Matches($script, '(?im)^.*\brd\b.*$') | ForEach-Object { $_.Value.Trim() } | Where-Object { $_ -notmatch '^#' })
    if ($rd.Count -ne 1 -or $rd[0] -cne 'cmd.exe /d /c rd /s /q "$full"') { "the prune does not run one rd /s /q on each listed folder's full path: '$($rd -join ' | ')'" }
    $fullLine = @($script -split "`r?`n" | Where-Object { $_ -match '^\s*\$full\s*=' } | ForEach-Object { $_.Trim() })
    if ($fullLine.Count -ne 1 -or $fullLine[0] -cne '$full = [System.IO.Path]::GetFullPath((Join-Path (Get-Location).ProviderPath $dir))') { "the full path is not resolved against the PowerShell location: '$($fullLine -join ' | ')'" }
    if ($script -notmatch [regex]::Escape("foreach (`$dir in @('target/release', 'target/installer', 'target/debug/incremental', 'target/ts-rs-scratch', 'target/tmp'))")) { '224: the prune does not loop over the five folders, listed literally' }
    if ($script -match '(?i)(?<![\w-])-Path\s|\*|-Filter|-Include|Get-ChildItem[^\r\n]*target/') { '224: the prune matches folders by pattern, which could take target/tmpx' }
    if ($script -notmatch '\$LASTEXITCODE -ne 0 -or \(Test-Path -LiteralPath \$dir\)' -or $script -notmatch '(?m)^if \(\$failed\.Count -gt 0\) \{ throw ') { '226: a folder rd leaves behind is not counted, or the step does not fail at the end' }
    if ($script -notmatch '(?i)before' -or $script -notmatch '(?i)after') { 'the prune does not log the size before and after' }
    if ($p.Text -notmatch '(?m)^\s+continue-on-error:\s*true\s*$') { 'a failed prune would fail the job (Q3: continue-on-error)' }
}

# Writes a file of 4 KiB, through the \\?\ prefix so paths over 260 characters work.
function Write-PruneFile([string]$Path) {
    $long = '\\?\' + $Path.Replace('/', '\')
    [void][System.IO.Directory]::CreateDirectory([System.IO.Path]::GetDirectoryName($long))
    [System.IO.File]::WriteAllBytes($long, (New-Object byte[] 4096))
}

Test-Case -ScriptCase 'T-P1.0-131..133/225/226 (unit)' 'the prune step on fixture folders: removes five, target/installer included, with read-only, long-path and junction content in target/tmp; keeps the rest and the junction''s target; tolerates missing ones; reports a failure (C24.4c)' {
    if ($pruneStep.Count -ne 1) { 'no prune step'; return }
    $script = Get-RunScript $pruneStep[0]
    $keep = @('target/debug/deps/keep', 'target/debug/build/keep', 'target/debug/.fingerprint/keep', 'target/CACHEDIR.TAG', 'target/tmpx/keep', 'target/installerx/keep')
    $gone = @('target/release/x', 'target/installer/release/svapna.exe', 'target/debug/incremental/y', 'target/ts-rs-scratch/z', 'target/tmp/other.txt', 'target/tmp/svapna-lab/lab1/.git/objects/ab/cd')
    $five = @('target/release', 'target/installer', 'target/debug/incremental', 'target/ts-rs-scratch', 'target/tmp')
    foreach ($case in @('full', 'missing', 'missing-tmp', 'locked', 'locked-tmp', 'moved')) {
        $d = New-TempDir 'prune'
        $outside = New-TempDir 'prune-outside'
        $decoy = $null
        $junction = $false
        $files = switch ($case) {
            'missing' { $keep + @('target/debug/incremental/y', 'target/tmp/other.txt') }
            'missing-tmp' { $keep + @('target/release/x', 'target/installer/release/svapna.exe', 'target/debug/incremental/y', 'target/ts-rs-scratch/z') }
            default { $keep + $gone }
        }
        foreach ($f in $files) { Write-PruneFile (Join-Path $d $f) }
        $lock = $null
        try {
            if ($case -eq 'full') {
                [System.IO.File]::SetAttributes('\\?\' + (Join-Path $d 'target/tmp/svapna-lab/lab1/.git/objects/ab/cd').Replace('/', '\'), 'ReadOnly')
                $deep = Join-Path $d ('target/tmp/svapna-lab/lab2/' + ((1..30 | ForEach-Object { 'segment{0:D2}' -f $_ }) -join '/') + '/deep.txt')
                Write-PruneFile $deep
                if ($deep.Length -le 260) { "225: the long path is only $($deep.Length) characters" }
            }
            $junction = $case -eq 'full' -or $case -eq 'moved'
            if ($junction) {
                [System.IO.File]::WriteAllText((Join-Path $outside 'outside.txt'), 'keep')
                $null = & cmd.exe /c mklink /J "$((Join-Path $d 'target/tmp/svapna-lab/j').Replace('/', '\'))" "$outside" 2>&1
                if (-not (Test-Path -LiteralPath (Join-Path $d 'target/tmp/svapna-lab/j/outside.txt'))) { "225 ${case}: the junction could not be made" }
            }
            if ($case -eq 'locked') { $lock = [System.IO.File]::Open((Join-Path $d 'target/release/x'), 'Open', 'Read', 'None') }
            if ($case -eq 'locked-tmp') { $lock = [System.IO.File]::Open((Join-Path $d 'target/tmp/other.txt'), 'Open', 'Read', 'None') }
            if ($case -eq 'moved') {
                # The process folder is a decoy holding the same five folders; only the PowerShell location is the fixture.
                $decoy = New-TempDir 'prune-decoy'
                foreach ($f in $gone) { Write-PruneFile (Join-Path $decoy $f) }
                $r = Invoke-StepScript ("Set-Location -LiteralPath '$d'`n" + $script) $decoy @{}
            }
            else { $r = Invoke-StepScript $script $d @{} }
        }
        finally { if ($lock) { $lock.Dispose() } }
        if ($decoy) {
            foreach ($f in $gone) { if (-not (Test-Path -LiteralPath (Join-Path $decoy $f))) { "225 moved: $f was deleted in the process folder instead of the PowerShell location" } }
            $null = & cmd.exe /c rmdir /s /q "$decoy" 2>&1
        }
        foreach ($f in $keep) { if (-not (Test-Path -LiteralPath (Join-Path $d $f))) { "${case}: $f was deleted" } }
        if ($junction -and -not (Test-Path -LiteralPath (Join-Path $outside 'outside.txt'))) { "225 ${case}: the prune followed the junction and deleted a file outside target/" }
        switch ($case) {
            'locked' {
                if ($r.Code -eq 0) { '133: the prune hid a failed delete' }
                elseif ($r.Text -notmatch 'could not prune: target/release') { "133: the failure does not name the folder: $($r.Text)" }
                foreach ($f in @('target/installer', 'target/debug/incremental', 'target/ts-rs-scratch', 'target/tmp')) { if (Test-Path -LiteralPath (Join-Path $d $f)) { "133: $f is still there after target/release failed" } }
                if (@([regex]::Matches($r.Text, '\d[\d.,]*\s*[KMG]i?B')).Count -lt 2) { "133: no size before and after in the log: $($r.Text)" }
            }
            'locked-tmp' {
                if ($r.Code -eq 0) { '226b: the prune hid a failed delete in target/tmp' }
                elseif ($r.Text -notmatch 'could not prune: target/tmp') { "226b: the failure does not name target/tmp: $($r.Text)" }
                foreach ($f in @('target/release', 'target/installer', 'target/debug/incremental', 'target/ts-rs-scratch')) { if (Test-Path -LiteralPath (Join-Path $d $f)) { "226b: $f is still there after target/tmp failed" } }
            }
            default {
                if ($r.Code -ne 0) { "${case}: the prune failed (exit $($r.Code)): $($r.Text)" }
                foreach ($f in $five) { if (Test-Path -LiteralPath (Join-Path $d $f)) { "${case}: $f is still there" } }
                if (@([regex]::Matches($r.Text, '\d[\d.,]*\s*[KMG]i?B')).Count -lt 2) { "${case}: no size before and after in the log: $($r.Text)" }
            }
        }
        $null = & cmd.exe /c rmdir /s /q "$d" 2>&1
        Remove-Item -LiteralPath $outside -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# A path in the synthetic workspace C:\ws, with this platform's separator so ci.ps1's path functions read it.
function Get-FakeWsPath([string]$Rel) { if ([System.IO.Path]::DirectorySeparatorChar -eq '\') { "C:\ws\$($Rel.Replace('/', '\'))".TrimEnd('\') } else { "/ws/$($Rel.Replace('\', '/'))".TrimEnd('/') } }
# Graph G of the tests doc, as cargo metadata reports it, read through ci.ps1's own parser.
function New-FakeMetadata {
    $dep = { param($n, $k, $t) [ordered]@{ name = $n; kind = $k; target = $t; path = (Get-FakeWsPath "crates\$n"); req = '*' } }
    $pkg = { param($n, $dir, $deps) [ordered]@{ name = $n; edition = '2024'; manifest_path = (Get-FakeWsPath "$dir\Cargo.toml"); dependencies = @($deps); targets = @([ordered]@{ name = $n.Replace('-', '_'); kind = @('lib'); doctest = $true }) } }
    $plain = { param($n) & $pkg $n "crates\$n" @() }
    $serde = [ordered]@{ name = 'serde'; kind = $null; target = $null; req = '1' }
    $pkgs = @(
        (& $pkg 'svapna-protocol' 'crates\protocol' @($serde)),
        (& $pkg 'svapna-winsys' 'crates\winsys' @()),
        (& $pkg 'svapna-ipc' 'crates\ipc' @((& $dep 'svapna-protocol' $null $null), (& $dep 'svapna-winsys' $null $null))),
        (& $pkg 'svapna-provider' 'crates\provider' @((& $dep 'svapna-protocol' $null $null), (& $dep 'tfix' 'dev' $null))),
        (& $pkg 'svapna-agent' 'crates\agent' @((& $dep 'svapna-provider' $null $null))),
        (& $pkg 'mid' 'crates\mid' @((& $dep 'leaf' 'dev' $null))),
        (& $pkg 'svapna-app' 'app\src-tauri' @((& $dep 'svapna-ipc' $null $null), (& $dep 'mid' $null $null), (& $dep 'bld' 'build' $null), (& $dep 'devonly' 'dev' $null), (& $dep 'both' $null $null), (& $dep 'both' 'dev' $null), (& $dep 'tgt' $null 'cfg(windows)'), $serde)),
        (& $plain 'tfix'), (& $plain 'bld'), (& $plain 'devonly'), (& $plain 'both'), (& $plain 'tgt'), (& $plain 'leaf')
    )
    [ordered]@{ packages = $pkgs; workspace_root = (Get-FakeWsPath ''); target_directory = (Get-FakeWsPath 'target') } | ConvertTo-Json -Depth 8
}
$fakeMetadata = New-FakeMetadata
function Get-ScopedPlan($Records, $Crates, [string]$FailWhy = '') {
    $plan = if ($FailWhy) { Get-Plan $null $FailWhy } else { Get-Plan (Get-Selection $Records $Crates) '' }
    $t = (@($plan['clippyCrates']) | Sort-Object) -join '+'
    "devtools=$($plan['devtools'].Run) app=$($plan['app'].Run) test=$(if ($t) { $t } else { '*' })"
}

Test-Case -ScriptCase 'T-P1.0-135..149 (unit)' 'devtools clippy and the debug app build follow cargo metadata: provider over all kinds, app over normal and build edges (C24.2a)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    function Invoke-NativeUtf8 { @{ Code = 0; Out = $fakeMetadata } }
    $g = Get-WorkspaceCrates
    if ($null -eq $g) { 'Get-WorkspaceCrates rejected the synthetic metadata'; return }
    $app = @($g | Where-Object { $_.Name -eq 'svapna-app' })[0]
    if ((@($app.NormalDeps) -join ',') -cne 'bld,both,mid,svapna-ipc,tgt') { "svapna-app's normal and build edges are '$(@($app.NormalDeps) -join ',')' (T-P1.0-143)" }
    if ((@($app.Deps) -join ',') -cne 'bld,both,devonly,mid,svapna-ipc,tgt') { "svapna-app's edges are '$(@($app.Deps) -join ',')'" }
    $script:AppBuild = 'debug'
    $script:Mode = 'changed'
    $cases = @(
        @('T-P1.0-135 agent only', @(New-Rec 'crates/agent/src/lib.rs'), 'devtools=False app=False test=svapna-agent'),
        @('T-P1.0-136 provider', @(New-Rec 'crates/provider/src/lib.rs'), 'devtools=True app=False test=svapna-agent+svapna-provider'),
        @('T-P1.0-137 protocol', @(New-Rec 'crates/protocol/src/lib.rs'), 'devtools=True app=True test=svapna-agent+svapna-app+svapna-ipc+svapna-protocol+svapna-provider'),
        @('T-P1.0-138 dev-dependency of provider', @(New-Rec 'crates/tfix/src/lib.rs'), 'devtools=True app=False test=svapna-agent+svapna-provider+tfix'),
        @('T-P1.0-139 winsys through ipc', @(New-Rec 'crates/winsys/src/lib.rs'), 'devtools=False app=True test=svapna-app+svapna-ipc+svapna-winsys'),
        @('T-P1.0-140 build-dependency', @(New-Rec 'crates/bld/build.rs'), 'devtools=False app=True test=bld+svapna-app'),
        @('T-P1.0-141 dev-dependency only', @(New-Rec 'crates/devonly/src/lib.rs'), 'devtools=False app=False test=devonly+svapna-app'),
        @('T-P1.0-142 dev edge mid-chain', @(New-Rec 'crates/leaf/src/lib.rs'), 'devtools=False app=False test=leaf+mid+svapna-app'),
        @('T-P1.0-143 normal and dev', @(New-Rec 'crates/both/src/lib.rs'), 'devtools=False app=True test=both+svapna-app'),
        @('T-P1.0-143 target-specific', @(New-Rec 'crates/tgt/src/lib.rs'), 'devtools=False app=True test=svapna-app+tgt'),
        @('T-P1.0-144 app itself', @(New-Rec 'app/src-tauri/src/lib.rs'), 'devtools=False app=True test=svapna-app'),
        @('T-P1.0-146 Rust file outside every crate (Q2)', @(New-Rec 'crates/README.md'), 'devtools=True app=True test=*'),
        @('T-P1.0-147 formatting-only provider', @(New-Rec 'crates/provider/src/lib.rs' 'M' 'rustfmt'), 'devtools=False app=False test=*'),
        @('T-P1.0-147 formatting-only app', @(New-Rec 'app/src-tauri/src/lib.rs' 'M' 'rustfmt'), 'devtools=False app=False test=*'),
        @('T-P1.0-147 docs', @(New-Rec 'docs/x.md'), 'devtools=False app=False test=*'),
        @('T-P1.0-147 frontend', @(New-Rec 'app/src/main.tsx'), 'devtools=False app=False test=*'),
        @('T-P1.0-147 icon', @(New-Rec 'app/src-tauri/icons/icon.ico'), 'devtools=False app=False test=*')
    )
    foreach ($k in $cases) {
        $got = Get-ScopedPlan $k[1] $g
        if ($got -cne $k[2]) { "$($k[0]): '$got', expected '$($k[2])'" }
    }
    foreach ($p in @('Cargo.lock', 'NOTES.txt')) {
        $got = Get-ScopedPlan @(New-Rec $p) $g
        if (-not $got.StartsWith('devtools=True app=True')) { "T-P1.0-146 ${p}: '$got'" }
    }
    $got = Get-ScopedPlan @(New-Rec '.github/workflows/ci.yml') $g
    if ($got -cne 'devtools=False app=False test=*') { "T-P1.0-146/272 .github/workflows/ci.yml (class ci since C24.14): '$got'" }
    $got = Get-ScopedPlan @(New-Rec 'crates/agent/src/lib.rs' 'X') $g
    if (-not $got.StartsWith('devtools=True app=True')) { "T-P1.0-146 unknown git status: '$got'" }
    $got = Get-ScopedPlan $null $null 'fail closed'
    if (-not $got.StartsWith('devtools=True app=True')) { "T-P1.0-146 diff failed: '$got'" }
    $got = Get-ScopedPlan @(New-Rec 'crates/agent/src/lib.rs') $null
    if ($got -cne 'devtools=True app=True test=*') { "T-P1.0-145 cargo metadata failed: '$got'" }
    $plan = Get-Plan (Get-Selection @(New-Rec 'crates/agent/src/lib.rs') $g) ''
    if ($plan['devtools'].Why -notmatch 'svapna-provider' -or $plan['app'].Why -notmatch 'svapna-app') { "T-P1.0-151 skip reasons: devtools '$($plan['devtools'].Why)', app '$($plan['app'].Why)'" }
    $script:Mode = 'hook'
    foreach ($k in @(@('agent', @(New-Rec 'crates/agent/src/lib.rs'), 'devtools=False app=False'), @('provider', @(New-Rec 'crates/provider/src/lib.rs'), 'devtools=True app=False'))) {
        $got = Get-ScopedPlan $k[1] $g
        if (-not $got.StartsWith($k[2])) { "T-P1.0-148 hook $($k[0]): '$got', expected '$($k[2])'" }
    }
    $got = Get-ScopedPlan $null $null 'fail closed'
    if (-not $got.StartsWith('devtools=True app=False')) { "T-P1.0-148 hook fail closed: '$got'" }
    $script:Mode = 'full'
    $script:AppBuild = 'release'
    if (-not (Get-ScopedPlan $null $null 'full mode').StartsWith('devtools=True app=True')) { 'T-P1.0-149 full mode does not run both' }
    $script:Mode = 'changed'
    if (-not (Get-ScopedPlan @(New-Rec 'docs/x.md') $g).Contains('app=True')) { 'T-P1.0-149 -AppBuild release does not always build the app' }
    $script:AppBuild = 'debug'
    function Invoke-NativeUtf8 { @{ Code = 101; Out = '' } }
    if ($null -ne (Get-WorkspaceCrates)) { 'T-P1.0-145 a failing cargo metadata does not give $null' }
}

Test-Case 'T-P1.0-150 (unit)' 'on the live graph, svapna-app is reached through normal and build edges only, as cargo metadata says (C24.2a)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $crates = Get-WorkspaceCrates
    if ($null -eq $crates) { 'Get-WorkspaceCrates returned nothing'; return }
    $meta = Get-CargoMetadata
    $names = @($meta.packages | ForEach-Object { $_.name })
    foreach ($p in $meta.packages) {
        $want = New-Object System.Collections.Generic.HashSet[string]
        [void]$want.Add($p.name)
        do {
            $grew = $false
            foreach ($q in $meta.packages) {
                if ($want.Contains($q.name)) { continue }
                foreach ($d in $q.dependencies) { if ($d.kind -ne 'dev' -and $names -contains $d.name -and $want.Contains($d.name)) { [void]$want.Add($q.name); $grew = $true; break } }
            }
        } while ($grew)
        $got = @(Get-WithDependents @($p.name) $crates 'NormalDeps')
        $w = @($want | Sort-Object)
        if (($got -join ',') -ne ($w -join ',')) { "$($p.name): ci.ps1 gives '$($got -join ', ')' over normal and build edges, cargo metadata says '$($w -join ', ')'" }
    }
    if (@(Get-WithDependents @('svapna-winsys') $crates 'NormalDeps') -notcontains 'svapna-app') { 'a winsys change does not reach svapna-app' }
}

$notify = if ($ciJobs.Contains('notify')) { $ciJobs['notify'] } else { $null }
$notifySteps = @(Get-WorkflowSteps $ciYml | Where-Object { $_.Job -eq 'notify' })

Test-Case -ScriptCase 'T-P1.0-153/155/248' 'the notify job: needs ci and promote, Windows, issues: write with actions and contents read, the job token, no checks or caches; the ci job keeps its name, needs the machines and the look, and runs always (C24.9, C24.5, C24.27, C24.31, N4, EL16)' {
    if ($null -eq $notify) { 'no notify job'; return }
    if ((@($ciJobs.Keys) -join ',') -cne 'gate,machine,look,ci,notify,promote') { "jobs are '$(@($ciJobs.Keys) -join ', ')', expected gate, machine, look, ci, notify and promote (C24.27, C24.31, EL16)" }
    if ((Get-WorkflowRouting).Name) { "the ci job has a name: '$((Get-WorkflowRouting).Name)', so the required check may not be 'ci' (T-P1.0-155)" }
    if ($notify.Needs -notmatch '^\[\s*ci\s*,\s*promote\s*\]$') { "the notify job needs '$($notify.Needs)', expected [ci, promote] (Q82, C24.31)" }
    if ($ciJobs.Contains('ci')) {
        $cj = $ciJobs['ci']
        if ($cj.Needs -notmatch '^\[\s*machine\s*,\s*look\s*\]$') { "the ci job needs '$($cj.Needs)', expected [machine, look] (C24.27, EL16)" }
        if ($cj.IfExpr -cne 'always()') { "the ci job runs on '$($cj.IfExpr)', expected always(), so a skipped or failed machine still gives a ci result (C24.27, T-P1.0-423)" }
        if ($cj.Text -notmatch 'RESULT:\s*\$\{\{\s*needs\.machine\.result\s*\}\}' -or $cj.Text -notmatch "if \(\`$env:RESULT -ne 'success'\)\s*\{[^}]*exit 1") { 'the ci job does not fail unless needs.machine.result is success (C24.27, T-P1.0-423)' }
        if ($cj.Text -match 'ci\.ps1|actions/cache|actions/checkout') { 'the ci job runs checks, caches or checks out code' }
    }
    if ($notify.RunsOn -cne $ciJobs['ci'].RunsOn) { "the notify job runs on '$($notify.RunsOn)', not the ci job's image" }
    if ((@($notify.Permissions | Sort-Object) -join ',') -cne 'actions=read,contents=read,issues=write') { "248: the notify job's permissions are '$(@($notify.Permissions) -join ', ')', expected issues: write, actions: read, contents: read" }
    if ($null -ne $ciJobs['ci'].Permissions) { 'the ci job sets its own permissions' }
    if ($notify.Text -match 'ci\.ps1|actions/cache|actions/checkout') { 'the notify job runs checks, caches or checks out code' }
    if ($notify.Text -notmatch 'GH_TOKEN:\s*\$\{\{\s*github\.token\s*\}\}') { 'the notify job does not use the job token' }
}

# C24.9, C24.1b, C24.15, C24.24, Q82: the notify job runs after a failed daily full or advisory run, or a failed manual run on refs/heads/prelive exactly, and after a failed promote.
function Test-NotifyIf([string]$If) {
    foreach ($ev in @('pull_request', 'schedule', 'workflow_dispatch')) {
        foreach ($cron in $runCrons[$ev]) {
            foreach ($ref in $runRefs[$ev]) {
                foreach ($res in @('success', 'failure', 'cancelled')) {
                    $promoteRuns = $res -eq 'success' -and $ref -ceq 'refs/heads/prelive' -and ($ev -eq 'workflow_dispatch' -or ($ev -eq 'schedule' -and $cron -ceq $dailyCron))
                    foreach ($pro in $(if ($promoteRuns) { @('success', 'failure', 'skipped') } else { @('skipped') })) {
                        $want = ($res -eq 'failure' -or $pro -eq 'failure') -and ($ev -eq 'schedule' -or ($ev -eq 'workflow_dispatch' -and $ref -ceq 'refs/heads/prelive'))
                        try { $got = Test-ActionsIf $If @{ 'github.event_name' = $ev; 'github.event.schedule' = $cron; 'github.ref' = $ref; 'github.ref_name' = ($ref -replace '^refs/(heads|tags|pull)/', ''); 'needs.ci.result' = $res; 'needs.promote.result' = $pro } @{ success = ($res -eq 'success' -and $pro -ne 'failure'); failure = ($res -eq 'failure' -or $pro -eq 'failure'); cancelled = ($res -eq 'cancelled') } }
                        catch { return "the notify if: $($_.Exception.Message)" }
                        if ($got -ne $want) { return "the notify job runs=$got on $ev '$cron' $ref with ci $res and promote $pro, expected $want" }
                    }
                }
            }
        }
    }
}

Test-Case -ScriptCase 'T-P1.0-154/256/283/381 (static)' 'the notify job runs only after a failed daily full or advisory run or a failed manual run on prelive, never on a pull request, another branch, success or cancel; the issue keeps its title Daily CI run failed (C24.9, C24.1b, C24.15, C24.24, C24.31)' {
    if ($null -eq $notify) { 'no notify job'; return }
    Test-NotifyIf $notify.IfExpr
    $titles = @([regex]::Matches($notify.Text, "(?m)^\s*\`$title\s*=\s*'([^']*)'") | ForEach-Object { $_.Groups[1].Value })
    if ((@($titles) -join '|') -cne 'Daily CI run failed') { "381: the issue title is '$($titles -join "', '")', expected exactly 'Daily CI run failed' once" }
    foreach ($bad in @('Daily CI full run failed', 'Weekly CI run failed')) { if ($notify.Text.Contains($bad)) { "381: the notify job names the title '$bad'" } }
    $nf = Test-FullRunFilter $notify.Text 'displayTitle'
    if ($nf) { "379: the merged list's title filter: $nf" }
    foreach ($n in (Get-FullRunFilterNegatives 'displayTitle')) {
        $f = [regex]::Match($notify.Text, "Where-Object\s*\{[^{}]*\`$_\.displayTitle\b[^{}]*\}")
        if ($f.Success -and -not (Test-FullRunFilter $notify.Text.Replace($f.Value, $n[1]) 'displayTitle')) { "379 self-test: the check misses a merged list with $($n[0])" }
    }
    foreach ($k in @(
            @('schedule only', "!cancelled() && github.event_name == 'schedule' && needs.ci.result != 'success'"),
            @('the daily full run only, so a failed advisory run reports nothing (283)', "!cancelled() && ((github.event_name == 'schedule' && github.event.schedule == '$dailyCron') || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/prelive')) && needs.ci.result != 'success'"),
            @('a manual run on any branch', "!cancelled() && github.event_name != 'pull_request' && needs.ci.result != 'success'"),
            @('github.ref_name, which a tag named prelive matches', "!cancelled() && (github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref_name == 'prelive')) && needs.ci.result != 'success'"),
            @('always()', "always() && (github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/prelive')) && needs.ci.result != 'success'"),
            @('C24.31 a manual run on main, not prelive', "!cancelled() && (github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main')) && (needs.ci.result != 'success' || needs.promote.result == 'failure')"),
            @('Q82 the notify job blind to a failed promote', "!cancelled() && (github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/prelive')) && needs.ci.result != 'success'"),
            @('Q82 a skipped promote job counted as a failure', "!cancelled() && (github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/prelive')) && (needs.ci.result != 'success' || needs.promote.result != 'success')"))) {
        if (-not (Test-NotifyIf $k[1])) { "256 self-test: the check misses $($k[0])" }
    }
}

Test-Case -ScriptCase 'T-P1.0-157/158' 'the notify job links this run and never closes or reopens an issue (C24.9)' {
    if ($notifySteps.Count -eq 0) { 'no notify steps'; return }
    $t = ($notifySteps | ForEach-Object { $_.Text }) -join "`n"
    if ($t -notmatch 'RUN_URL:\s*\$\{\{\s*github\.server_url\s*\}\}/\$\{\{\s*github\.repository\s*\}\}/actions/runs/\$\{\{\s*github\.run_id\s*\}\}') { 'the run link is not server_url/repository/actions/runs/run_id' }
    if ($notify.Text -match 'github\.event\.') { 'the notify job interpolates github.event text' }
    if ($t -match '(?i)gh\s+issue\s+(close|reopen|edit|delete)|state[=:\s]+closed|--state\s+closed') { 'the notify job closes, reopens or edits an issue' }
}

Test-Case 'T-P1.0-160 (pending)' 'third-party crates drop debug info in dev and test builds; svapna crates keep it (C24.10)' {
    $s = Get-TomlSections 'Cargo.toml'
    $star = @($s.Keys | Where-Object { $_ -match '^profile\.(dev|test)\.package\."\*"$' })
    if ($star.Count -eq 0) { Write-Host '     note: C24.10 is not applied yet (it waits on the measurement); only the negatives are checked' }
    foreach ($k in $star) {
        $d = @($s[$k] | Where-Object { $_ -match '^debug\s*=' })
        if ($d.Count -ne 1 -or $d[0] -notmatch '^debug\s*=\s*(false|0|"none")$') { "[$k] sets '$($d -join '; ')', expected debug = false, 0 or `"none`"" }
    }
    foreach ($k in @($s.Keys | Where-Object { $_ -match '^profile\.(dev|test)$' -or $_ -match '^profile\.(dev|test)\.package\."?svapna-' })) {
        if (@($s[$k] | Where-Object { $_ -match '^debug\s*=' }).Count) { "[$k] changes debug info of svapna's own crates" }
    }
    foreach ($k in @($s.Keys | Where-Object { $_ -match '^profile\.release' })) {
        if (@($s[$k] | Where-Object { $_ -match '^debug\s*=' }).Count) { "[$k] changes release debug info (C24.10 is dev and test only)" }
    }
}

# --- Stacked pull requests and faster local runs addendum (6 Dec 2026): T-P1.0-164 to 213 in docs/specs/p1.0-bootstrap-tests.md; T-P1.0-163 is retired (C24.16).

# --- No run on edits addendum (10 Dec 2026): T-P1.0-286 to 289.

# C24.16: the pull_request types, and the routing, name and if: of every pull request run; nothing reads an edit.
function Test-PrRuns([string]$Yaml) {
    $types = [regex]::Match($Yaml, '(?m)^on:\s*\r?\n\s+pull_request:\s*\r?\n(?:\s+#.*\r?\n)*\s+types:\s*\[([^\]]*)\]')
    if (-not $types.Success) { 'the pull_request trigger has no types: [...] list (C24.16, Q35)' }
    $have = @($types.Groups[1].Value -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ } | Sort-Object)
    if ($types.Success -and ($have -join ',') -cne 'opened,reopened,synchronize') { "286: pull_request types are '$($have -join ', ')', expected exactly opened, synchronize and reopened (C24.16)" }
    foreach ($l in @($Yaml -split '\r?\n' | Where-Object { $_ -notmatch '^\s*#' })) {
        if ($l -match '\bedited\b|github\.event\.(action|changes)\b') { "287: a line names an edit or reads github.event.action or github.event.changes: '$($l.Trim())' (C24.16)" }
    }
    $w = Get-WorkflowRouting $Yaml
    if (-not $w.Group -or -not $w.Cancel) { 'no top-level concurrency group or cancel-in-progress'; return }
    foreach ($ev in (Get-WorkflowEvents)) {
        try {
            $runs = if ($w.If) { Test-GhTruthy (Invoke-GhExpr $w.If $ev.Ctx) } else { $true }
            $name = if (-not $w.Name) { 'ci' } elseif ($w.Name -match '^\$\{\{') { [string](Invoke-GhExpr $w.Name $ev.Ctx) } else { $w.Name.Trim('''', '"') }
            $group = [string](Invoke-GhExpr $w.Group $ev.Ctx)
            $cancel = Test-GhTruthy (Invoke-GhExpr $w.Cancel $ev.Ctx)
        }
        catch { "$($ev.Label): $($_.Exception.Message)"; continue }
        if (-not $runs) { "289: on $($ev.Label) the ci job does not run, so the required 'ci' check is skipped (C24.16, C24.5)" }
        if ($name -cne 'ci') { "289: on $($ev.Label) the ci job reports as '$name', not as the required 'ci' (C24.16, C24.5)" }
        switch ($ev.Kind) {
            'run' {
                if ($group -cne 'CI-pr-42') { "288: $($ev.Label): concurrency group '$group' is not the pull request's own group 'CI-pr-42' (C24.1)" }
                if (-not $cancel) { "288: $($ev.Label): a newer push does not cancel the older run (C24.1)" }
            }
            'other' { if ($group -ceq 'CI-pr-42') { "288: $($ev.Label) shares pull request 42's group" } }
        }
    }
}

Test-Case -ScriptCase 'T-P1.0-286..289 (static)' 'pull requests run on opened, synchronize and reopened only; nothing reads an edit; every pull request run is in its own PR group with cancel-in-progress and reports as ci (C24.16, C24.1, C24.5)' {
    if (-not $ciYml) { 'no .github/workflows/ci.yml'; return }
    Test-PrRuns $ciYml
    $oldTypes = '    types: [opened, synchronize, reopened, edited]'
    $oldConcurrency = "  group: `${{ github.event_name == 'pull_request' && (github.event.action != 'edited' || github.event.changes.base != null) && format('{0}-pr-{1}', github.workflow, github.event.pull_request.number) || format('{0}-{1}-{2}', github.workflow, github.event_name, github.run_id) }}`n  cancel-in-progress: `${{ github.event_name == 'pull_request' && (github.event.action != 'edited' || github.event.changes.base != null) }}"
    $oldJob = "  ci:`n    name: `${{ (github.event.action == 'edited' && !github.event.changes.base) && 'ci (title or body edit, nothing ran)' || 'ci' }}`n    if: `${{ github.event.action != 'edited' || github.event.changes.base != null }}"
    $types = [regex]::Match($ciYml, '(?m)^ {4}types:.*$').Value
    $concurrency = [regex]::Match($ciYml, '(?m)^ {2}group:.*\r?\n {2}cancel-in-progress:.*$').Value
    $job = [regex]::Match($ciYml, '(?m)^ {2}ci:[ \t]*$').Value
    if (-not $types -or -not $concurrency -or -not $job) { 'self-test: the types, concurrency or ci job lines were not found'; return }
    $samples = @(
        @('the 3b3ca4d types', @(, @($types, $oldTypes))),
        @('the 3b3ca4d concurrency', @(, @($concurrency, $oldConcurrency))),
        @('the 3b3ca4d job name: and if:', @(, @($job, $oldJob))),
        @('the whole 3b3ca4d form', @(@($types, $oldTypes), @($concurrency, $oldConcurrency), @($job, $oldJob))),
        @('ready_for_review added', @(, @($types, '    types: [opened, synchronize, reopened, ready_for_review]'))),
        @('no types: list', @(, @("$types`n", ''))),
        @('cancel-in-progress false', @(, @($concurrency, "  group: `${{ github.event_name == 'pull_request' && format('{0}-pr-{1}', github.workflow, github.event.pull_request.number) || format('{0}-{1}-{2}', github.workflow, github.event_name, github.run_id) }}`n  cancel-in-progress: false"))),
        @('a group by run id', @(, @($concurrency, "  group: `${{ format('{0}-{1}-{2}', github.workflow, github.event_name, github.run_id) }}`n  cancel-in-progress: `${{ github.event_name == 'pull_request' }}"))),
        @('name: CI', @(, @($job, "  ci:`n    name: CI"))),
        @('an if: false on a pull request', @(, @($job, "  ci:`n    if: github.event_name != 'pull_request'")))
    )
    foreach ($k in $samples) {
        $y = $ciYml
        foreach ($r in $k[1]) { $y = $y.Replace($r[0], $r[1]) }
        if ($y -ceq $ciYml) { "self-test: the sample '$($k[0])' changed nothing" }
        elseif (-not (Test-PrRuns $y)) { "self-test: the check misses $($k[0])" }
    }
}

$script:stepLog = New-Object System.Collections.Generic.List[object]
$script:stepWhy = ''
$stackNames = @('Invoke-NativeBytes', 'Remove-RustComments', 'Test-RustFormatOnly', 'Add-StepLog', 'Invoke-Step', 'Select-Step', 'Get-DailySkips', 'Get-ListedTests', 'Get-TestableTargets', 'Get-TestRun', 'Read-TestTimes', 'Get-TestShares', 'Set-MachinePlan')
$stackLoadError = $null
try {
    if ($selectionLoadError) { throw $selectionLoadError }
    foreach ($n in $stackNames) {
        $f = @($fnAsts | Where-Object { $_.Name -eq $n })
        if ($f.Count -ne 1) { throw "ci.ps1 has $($f.Count) definitions of $n" }
        . ([scriptblock]::Create($f[0].Extent.Text))
    }
    foreach ($v in @('rustCommentsCs', 'heavyCrates', 'staticScans', 'testShareRules', 'dailyTests', 'helperTargets', 'scannerTargets')) {
        $a = @($ciAst.FindAll({ param($x) $x -is [System.Management.Automation.Language.AssignmentStatementAst] -and $x.Left.Extent.Text -eq "`$$v" }, $false))
        if ($a.Count -ne 1) { throw "ci.ps1 has $($a.Count) top-level assignments of `$$v" }
        . ([scriptblock]::Create($a[0].Extent.Text))
    }
    if (-not ('SvapnaRustComments' -as [type])) { Add-Type -TypeDefinition $rustCommentsCs -Language CSharp }
}
catch { $stackLoadError = $_.Exception.Message }
$liveHeavy = if (Test-Path variable:heavyCrates) { $heavyCrates } else { @() }
$liveScans = if (Test-Path variable:staticScans) { $staticScans } else { @{} }
$liveShareRules = if (Test-Path variable:testShareRules) { $testShareRules } else { @{} }
$liveDailyTests = if (Test-Path variable:dailyTests) { $dailyTests } else { @{} }
$liveHelpers = if (Test-Path variable:helperTargets) { $helperTargets } else { @{} }
$liveScanners = if (Test-Path variable:scannerTargets) { $scannerTargets } else { @{} }

function Get-Stripped([string]$Text) { [SvapnaRustComments]::Strip($Text) }
# Rows: id, old, new, and S (same once stripped), D (differs) or N (stripping in doubt).
function Test-StripRows($Rows) {
    foreach ($r in $Rows) {
        $a = Get-Stripped $r[1]
        $b = Get-Stripped $r[2]
        switch ($r[3]) {
            'S' { if ($null -eq $a -or $null -eq $b) { "$($r[0]): stripping was in doubt" } elseif ($a -cne $b) { "$($r[0]): counted as changed, expected comment-only" } }
            'D' { if ($null -eq $a -or $null -eq $b) { "$($r[0]): stripping was in doubt" } elseif ($a -ceq $b) { "$($r[0]): a code change was hidden by stripping" } }
            'N' { if ($null -ne $a) { "$($r[0]): stripping was not in doubt (Q2)" } }
        }
    }
}

Test-Case -ScriptCase 'T-P1.0-167/168 (unit)' 'plain comment edits strip to the same text; a code change next to a comment does not (C24.3a)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    Test-StripRows @(
        @('167 line comment', "let n = 1; // a", "let n = 1; // b", 'S'),
        @('167 block comment', "/* a */ let n = 1;", "/* b */ let n = 1;", 'S'),
        @('167 three-line block', "/* a`n   b`n   c */`nlet n = 1;", "/* x`n   y */`nlet n = 1;", 'S'),
        @('167 code-looking comment', "// let n = 2;`nlet m = 1;", "// let n = 3;`nlet m = 1;", 'S'),
        @('168 code and comment', "let n = 1; // a", "let n = 2; // b", 'D'),
        @('168 comment edit plus a new item', "// a`nfn f() {}`n", "// b`nfn f() {}`npub fn g() {}`n", 'D')
    )
}

Test-Case -ScriptCase 'T-P1.0-167 (unit, whole-line comments)' 'a plain comment alone on its lines goes with its line break; any other becomes a space; doc comments stay (C24.3a)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    foreach ($k in @(
            @('line comment alone', "a;`n// c`nb;", "a;`nb;"),
            @('inline block comment', "x /* c */ y", "x   y"),
            @('indented line comment', "a;`n    // c`n    b;", "a;`n    b;"),
            @('CRLF', "a;`r`n    // c`r`nb;`r`n", "a;`r`nb;`r`n"),
            @('block comment alone over two lines', "a;`n  /* x`n     y */`nb;", "a;`nb;"),
            @('two comment lines', "a;`n// c`n// d`nb;", "a;`nb;"),
            @('first line', "// c`nb;", "b;"),
            @('the line breaks around it stay', "let x = a`n// c`nb;", "let x = a`nb;"),
            @('blank line before it stays', "a;`n`n// c`nb;", "a;`n`nb;"),
            @('doc comment alone', "a;`n/// d`nb;", "a;`n/// d`nb;"))) {
        $got = Get-Stripped $k[1]
        if ($got -cne $k[2]) { "$($k[0]): stripped to '$(($got -replace "`r", '\r') -replace "`n", '\n')', expected '$(($k[2] -replace "`r", '\r') -replace "`n", '\n')'" }
    }
    $got = Get-Stripped "a; // c`nb;"
    if ($got -notmatch "^a;\s+`nb;$") { "a trailing comment did not become a space before the line break: '$($got -replace "`n", '\n')'" }
    $fn = "pub fn f() -> u8 {`n    let n = 1;`n    n`n}`n"
    Test-StripRows @(
        @('comment line added between statements', $fn, $fn.Replace("    let n = 1;`n", "    let n = 1;`n    // note`n"), 'S'),
        @('comment line removed between statements', $fn.Replace("    let n = 1;`n", "    let n = 1;`n    // note`n"), $fn, 'S'),
        @('comment lines added between items', "fn a() {}`nfn b() {}`n", "fn a() {}`n// one`n/* two`n   three */`nfn b() {}`n", 'S'),
        @('comment line with code after it on the next line still separates', "let x = a b;", "let x = a`n// c`nb;", 'D'),
        @('a block comment followed by code on its line is not alone', "/* c */ let n = 1;", "/* c */ let n = 2;", 'D')
    )
}

Test-Case -ScriptCase 'T-P1.0-169..172 (unit)' 'comment markers inside strings, raw, byte and C strings, chars and lifetimes never hide code; a plain comment change there qualifies (C24.3a, Q2)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $n2 = { param($s) @($s, $s.Replace('let n = 1;', 'let n = 2;')) }
    $rows = @()
    foreach ($k in @(
            @('169a', "let s = `"/*`"; let n = 1; let t = `"*/`";"), @('169b', "let s = `"//`"; let n = 1;"), @('169c', "let s = `"\`"//`"; let n = 1;"),
            @('169d', "let s = `"\\`"; let n = 1; // c"), @('169e', "let s = `"a`n// b`nc`";`nlet n = 1;"),
            @('170a', "let s = r#`"say `"/*`" now`"#; let n = 1; let t = r#`"*/`"#;"), @('170b', "let s = r##`"a `"# // `"##; let n = 1;"), @('170c', "let s = r`"//`"; let n = 1;"),
            @('170d', "let s = br#`"/*`"#; let n = 1; let t = br#`"*/`"#;"), @('170e', "let s = c`"//`"; let n = 1;"), @('170e2', "let s = cr#`"/*`"#; let n = 1; let t = c`"*/`";"),
            @('171a', "let s = b`"//`"; let n = 1;"), @('171b', "let s = b`"/*`"; let n = 1; let t = b`"*/`";"), @('171c', "let q = b'`"'; let s = `"// x`"; let n = 1;"),
            @('171d', "let q = b'\''; let s = `"// x`"; let n = 1;"), @('171e', "let q = b'/'; let n = 1;"),
            @('172a', "let c = '`"'; let s = `"// x`"; let n = 1;"), @('172b', "let c = '\''; let s = `"// x`"; let n = 1;"), @('172c', "let c = 'a'; let s = `"//`"; let n = 1;"),
            @('172d', "fn g<'a>(x: &'a u8) -> u8 { let n = 1; *x }"), @('172e', "'outer: loop { let n = 1; break 'outer; }"), @('172f', "let c = '/'; let n = 1;"))) {
        $p = & $n2 $k[1]
        $rows += , @($k[0], $p[0], $p[1], 'D')
    }
    $rows += , @('169f', "let s = `"// a`";", "let s = `"// b`";", 'D')
    $rows += , @('170f', "let s = r#`"// a`"#;", "let s = r#`"// b`"#;", 'D')
    foreach ($k in @(
            @('169g', "let s = `"x`"; "), @('170g', "let s = r#`"x`"#; "), @('171f', "let q = b'/'; "), @('172g lifetimes', "fn g<'a>(x: &'a str) -> &'a str { x } "),
            @('172g static', "let s: &'static str = `"x`"; "), @('172g label', "'outer: loop { break 'outer; } "), @('172g char', "let c = 'a'; "))) {
        $rows += , @($k[0], ($k[1] + '// a'), ($k[1] + '// b'), 'S')
    }
    $rows += , @('172g apostrophe in a comment', "fn g<'a>(x: &'a str) -> &'a str { x } // it's", "fn g<'a>(x: &'a str) -> &'a str { x } // it is", 'S')
    Test-StripRows $rows
}

Test-Case -ScriptCase 'T-P1.0-173 (unit)' 'nested block comments qualify; markers inside comments never hide code (C24.3a, Q2)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    Test-StripRows @(
        @('173a', "/* a /* b */ c */", "/* a /* x */ c */", 'S'),
        @('173b', "/* outer /* inner */ let n = 1; */", "/* outer /* inner */ let n = 2; */", 'S'),
        @('173c', "/* a /* b */ */ let n = 1;", "/* a /* b */ */ let n = 2;", 'D'),
        @('173d', "// /*`nlet n = 1;`n// */", "// /*`nlet n = 2;`n// */", 'D'),
        @('173e', "/* // */ let n = 1;", "/* // */ let n = 2;", 'D'),
        @('173f', "// a */`nlet n = 1;", "// a */`nlet n = 2;", 'D')
    )
}

Test-Case -ScriptCase 'T-P1.0-174/175 (unit)' 'every doc-comment form stays code, /**/ and /***/ included; removing a comment never joins tokens (C24.3a, Q3)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $item = "`npub fn g() {}"
    $rows = @()
    foreach ($form in @(@('///', "/// a$item", "/// b$item"), @('//!', '//! a', '//! b'), @('/** */', "/** a */$item", "/** b */$item"), @('/*! */', '/*! a */', '/*! b */'), @('////', '//// a', '//// b'), @('/*** */', "/*** a */$item", "/*** b */$item"))) {
        $rows += , @("174 text change in $($form[0])", $form[1], $form[2], 'D')
        $rows += , @("174 adding $($form[0])", "pub fn g() {}", $form[2], 'D')
        $rows += , @("174 removing $($form[0])", $form[1], "pub fn g() {}", 'D')
    }
    $rows += , @('174 adding /**/', "pub fn g() {}", "/**/$item", 'D')
    $rows += , @('174 adding /***/', "pub fn g() {}", "/***/$item", 'D')
    $rows += , @('174 // to ///', "// a$item", "/// a$item", 'D')
    $rows += , @('174 /// to //', "/// a$item", "// a$item", 'D')
    $rows += , @('174 //// to //', "//// a$item", "// a$item", 'D')
    $rows += , @('174 #[doc]', "#[doc = `"a`"]$item", "#[doc = `"b`"]$item", 'D')
    $rows += , @('175a', "let x = ab;", "let x = a/* c */b;", 'D')
    $rows += , @('175b', "let x = ab;", "let x = a/**/b;", 'D')
    $rows += , @('175c', "let x = ab;", "let x = a// c`nb;", 'D')
    $rows += , @('175d', "pub fn g() {}", "pub/* c */fn g() {}", 'S')
    Test-StripRows $rows
}

Test-Case -ScriptCase 'T-P1.0-176 (unit)' 'CRLF files: a comment edit qualifies, the line after a comment is still code (C24.3a)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    Test-StripRows @(
        @('176a', "fn f() {`r`n    let n = 1; // a`r`n}`r`n", "fn f() {`r`n    let n = 1; // b`r`n}`r`n", 'S'),
        @('176b', "/* a`r`n b */`r`nlet n = 1;`r`n", "/* x`r`n y */`r`nlet n = 1;`r`n", 'S'),
        @('176c', "let x = 1; // a`r`nlet n = 1;`r`n", "let x = 1; // a`r`nlet n = 2;`r`n", 'D'),
        @('176d', "let n = 1;`r`n// a", "let n = 1;`r`n// b", 'S')
    )
}

Test-Case -ScriptCase 'T-P1.0-177 (unit, doubt)' 'stripping is in doubt only when it cannot lex: unterminated string or block comment, or a char escape that does not close within 12 characters (C24.3a, Q2)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    Test-StripRows @(
        @('unterminated string', "let s = `"abc;", "let s = `"abd;", 'N'),
        @('unterminated block comment', "let n = 1; /* a", "let n = 1; /* b", 'N'),
        @('unterminated raw string', "let s = r#`"abc`";", "let s = r#`"abd`";", 'N'),
        @('char escape that does not close', "let c = '\xxxxxxxxxxxxxxx';", "let c = '\xxxxxxxxxxxxxxy';", 'N'),
        @('longest char escape closes', "let c = '\u{10FFFF}'; // a", "let c = '\u{10FFFF}'; // b", 'S')
    )
    try { if ($null -ne (Remove-RustComments ([byte[]](0x2F, 0x2F, 0xFF, 0x0A)))) { 'non-UTF-8 bytes were stripped instead of failing' } } catch { }
}

# The real comparison, with rustfmt: Test-RustFormatOnly on a scratch repo holding crates/agent/src/lib.rs.
function Test-CommentOnlyPair([string]$Old, $New, [switch]$NoStrip) {
    $repo = New-TempDir 'c24-3a'
    try {
        $f = Join-Path $repo 'crates/agent/src/lib.rs'
        [void](New-Item -ItemType Directory -Force -Path (Split-Path $f -Parent))
        $utf8 = New-Object System.Text.UTF8Encoding $false
        [System.IO.File]::Copy((Join-Path $root 'rust-toolchain.toml'), (Join-Path $repo 'rust-toolchain.toml'))
        [System.IO.File]::WriteAllText($f, $Old, $utf8)
        foreach ($a in @(@('init', '-q'), @('add', '-A'), @('-c', 'user.name=t', '-c', 'user.email=t@invalid', '-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'old'))) {
            $r = Invoke-Native 'git' $a -WorkDir $repo
            if ($r.Code -ne 0) { throw "git $($a -join ' ') failed" }
        }
        $sha = (Invoke-Native 'git' @('rev-parse', 'HEAD') -WorkDir $repo).Out[0].Trim()
        if ($New -is [byte[]]) { [System.IO.File]::WriteAllBytes($f, $New) } else { [System.IO.File]::WriteAllText($f, [string]$New, $utf8) }
        $root = $repo
        if ($NoStrip) { return [bool](Test-RustFormatOnly 'crates/agent/src/lib.rs' '2024' $sha) }
        return [bool](Test-RustFormatOnly 'crates/agent/src/lib.rs' '2024' $sha -StripComments)
    }
    finally { Remove-Item -LiteralPath $repo -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case 'T-P1.0-167..177 (unit, rustfmt)' 'with rustfmt: added, removed and moved comments are comment-only; code, parse failures and a failing rustfmt are changed (C24.3a, C24.3)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $fn = "/// Doc.`npub fn f() -> u8 {`n    let n = 1;`n    n`n}`n"
    $rows = @(
        @('167 comment added', $fn, "/// Doc.`npub fn f() -> u8 {`n    // note`n    let n = 1;`n    n`n}`n", $true),
        @('167 comment removed', "/// Doc.`npub fn f() -> u8 {`n    // note`n    let n = 1;`n    n`n}`n", $fn, $true),
        @('167 trailing comment moved above', "/// Doc.`npub fn f() -> u8 {`n    let n = 1; // a`n    n`n}`n", "/// Doc.`npub fn f() -> u8 {`n    // a`n    let n = 1;`n    n`n}`n", $true),
        @('167 three-line block added', $fn, "/// Doc.`npub fn f() -> u8 {`n    /* a`n       b`n       c */`n    let n = 1;`n    n`n}`n", $true),
        @('167 comment line added between statements', $fn, $fn.Replace("    let n = 1;`n", "    let n = 1;`n    // note`n"), $true),
        @('167 comment line removed between statements', $fn.Replace("    let n = 1;`n", "    let n = 1;`n    // note`n"), $fn, $true),
        @('167 comment line added between items', "/// A.`npub fn a() {}`n/// B.`npub fn b() {}`n", "/// A.`npub fn a() {}`n// note`n/// B.`npub fn b() {}`n", $true),
        @('175d gap kept', "/// Doc.`npub fn g() {}`n", "/// Doc.`npub/* c */fn g() {}`n", $true),
        @('168 code change', $fn, $fn.Replace('let n = 1;', 'let n = 2; // b'), $false),
        @('174 doc text change', $fn, $fn.Replace('/// Doc.', '/// Other.'), $false),
        @('177a unbalanced brace', $fn, $fn.Replace("    n`n}", "    n // b`n"), $false),
        @('177b old does not parse', "pub fn f( {`n// a`n", "pub fn f( {`n// b`n", $false),
        @('177c unterminated block comment', $fn, ($fn + "/* open`n"), $false),
        @('177 non-UTF-8', $fn, ([byte[]]((New-Object System.Text.UTF8Encoding $false).GetBytes($fn) + [byte[]](0x2F, 0x2F, 0xFF, 0x0A))), $false)
    )
    foreach ($r in $rows) {
        $got = Test-CommentOnlyPair $r[1] $r[2]
        if ($got -ne $r[3]) { "$($r[0]): comment-only=$got, expected $($r[3])" }
    }
    if (Test-CommentOnlyPair $fn ($fn.Replace('let n = 1;', 'let n = 1; // c')) -NoStrip) { 'a comment change already counts as formatting-only without stripping, so the case proves nothing' }
    $savedPath = $env:PATH
    $stub = New-TempDir 'rustfmt-stub'
    try {
        [System.IO.File]::WriteAllText((Join-Path $stub 'rustfmt.cmd'), "@echo off`r`nexit /b 1`r`n")
        $env:PATH = "$stub;$savedPath"
        if (Test-CommentOnlyPair $fn ($fn.Replace('let n = 1;', 'let n = 1; // c'))) { '177d: a failing rustfmt still gave comment-only' }
        $gitDir = Split-Path (@(Get-Command git -CommandType Application)[0].Source) -Parent
        $env:PATH = "$gitDir;$env:SystemRoot\System32"
        if (Test-CommentOnlyPair $fn ($fn.Replace('let n = 1;', 'let n = 1; // c'))) { '177e: no rustfmt on PATH still gave comment-only' }
    }
    finally { $env:PATH = $savedPath; Remove-Item -LiteralPath $stub -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case -ScriptCase 'T-P1.0-178 (static)' 'only status-M, non-fixture .rs files are compared, and the diff has no renames (C24.3a, Q5)' {
    if ($ciPs1 -notmatch "\`$r\.Status -ceq 'M' -and \`$r\.Class -eq 'Rust' -and \`$r\.Path -cmatch '\\\.rs\`$' -and -not \(Test-FixturePath \`$r\.Path\)") { 'the comment-only check is not limited to status-M, non-fixture .rs files' }
    if ($ciPs1 -notmatch "Get-GitRecords @\('diff', '--name-status', '-z', '--no-renames'") { 'the diff is not taken with --no-renames, so a rename could be compared' }
    if ($ciPs1 -notmatch "elseif \(Test-RustFormatOnly [^\r\n]*-StripComments\) \{ \`$r\.FormatOnly = 'comments' \}") { 'a file is not marked comments only through Test-RustFormatOnly -StripComments' }
}

Test-Case -ScriptCase 'T-P1.0-179..181 (unit)' 'a comment-only file runs fmt, the lint policy and the static checks only; mixed changes and full mode run as before (C24.3a, C24.2a, Q4)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    foreach ($m in @('changed', 'hook')) {
        $script:Mode = $m
        $script:AppBuild = 'debug'
        $cases = @(
            @('crate', @(New-Rec 'crates/d/src/lib.rs' 'M' 'comments'), 'fmt,lint'),
            @('protocol (no types, no frontend)', @(New-Rec 'crates/protocol/src/lib.rs' 'M' 'comments'), 'fmt,lint'),
            @('app/src-tauri (no app build)', @(New-Rec 'app/src-tauri/src/lib.rs' 'M' 'comments'), 'fmt,lint'),
            @('build script', @(New-Rec 'app/src-tauri/build.rs' 'M' 'comments'), 'fmt,lint'),
            @('180a comments in protocol plus code in d', @((New-Rec 'crates/protocol/src/lib.rs' 'M' 'comments'), (New-Rec 'crates/d/src/lib.rs')), 'fmt,lint,rust,vite test=d'),
            @('180c comments plus docs', @((New-Rec 'crates/d/src/lib.rs' 'M' 'comments'), (New-Rec 'docs/x.md')), 'fmt,lint')
        )
        foreach ($k in $cases) {
            $plan = Get-Plan (Get-Selection $k[1] $synthCrates) ''
            $got = Get-PlanRuns $plan
            if ($got -cne $k[2]) { "${m}: $($k[0]): plan runs '$got', expected '$($k[2])'" }
            if (-not $plan['static'].Run) { "${m}: $($k[0]): the static checks do not run" }
        }
        $all = if ($m -eq 'hook') { 'devtools,fmt,frontend,lint,npm,prettier,rust,vite' } else { 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite' }
        $plan = Get-Plan (Get-Selection @((New-Rec 'crates/d/src/lib.rs' 'M' 'comments'), (New-Rec 'Cargo.lock')) $synthCrates) ''
        if ((Get-PlanRuns $plan) -cne $all) { "${m}: 180b comments plus Cargo.lock: plan runs '$(Get-PlanRuns $plan)', expected '$all'" }
        $plan = Get-Plan (Get-Selection @((New-Rec 'crates/d/src/lib.rs' 'M' 'comments'), (New-Rec '.github/workflows/ci.yml')) $synthCrates) ''
        if ((Get-PlanRuns $plan) -cne 'fmt,lint') { "${m}: 180b comments plus .github/ (class ci since C24.14): plan runs '$(Get-PlanRuns $plan)', expected 'fmt,lint'" }
    }
    $script:Mode = 'changed'
    $script:AppBuild = 'release'
    $plan = Get-Plan (Get-Selection @(New-Rec 'app/src-tauri/src/lib.rs' 'M' 'comments') $synthCrates) ''
    if (-not $plan['app'].Run) { 'with -AppBuild release a comment-only change does not build the app (T-P1.0-149)' }
    $script:Mode = 'full'
    if ((Get-PlanRuns (Get-Plan $null 'full mode')) -cne 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite') { '181: full mode does not run everything' }
    $script:Mode = 'changed'
    $script:AppBuild = 'debug'
    $plan = Get-Plan (Get-Selection @(New-Rec 'crates/d/src/lib.rs' 'M' 'comments') $synthCrates) ''
    if ($plan['rust'].Why -notmatch 'no Rust change \(other than formatting or comments only\)' -or $plan['fmt'].Why -notmatch 'comment-only change: crates/d/src/lib\.rs') { "182: the plan does not say why clippy and the tests were skipped, or why fmt ran: rust='$($plan['rust'].Why)', fmt='$($plan['fmt'].Why)'" }
}

# --- Tests run once addendum (10 Dec 2026): T-P1.0-261 to 285 in docs/specs/p1.0-bootstrap-tests.md.

# Each sign of the retired hook pass record (C24.6a, C24.6b) or SVAPNA_HOOK_FULL that $Text holds.
function Get-PassRecordSigns([string]$Text) {
    foreach ($p in @('SVAPNA_HOOK_FULL', 'svapna-hook-passes', 'Invoke-HookTests', 'Test-PassRecorded', 'Add-PassRecord', 'Get-PassRecordPath', 'Get-CrateInputKey', 'Get-KeyInputs', 'keyExtraInputs', 'Get-DependencyOrder')) {
        if ($Text -match "(?i)$([regex]::Escape($p))") { $p }
    }
}

Test-Case 'T-P1.0-266/270 (static)' 'the hook pass record and SVAPNA_HOOK_FULL are gone from ci.ps1, the scripts it runs, the hooks and the workflow; the pre-push hook runs ci.ps1 -Mode hook and sets no SVAPNA_ variable (C24.13, C24.6, C24.31)' {
    $files = @('scripts/ci.ps1', 'scripts/common.ps1', 'scripts/gen-types.ps1', 'scripts/check-lint-policy.ps1', 'scripts/check-fixtures.ps1', '.githooks/pre-push', '.githooks/pre-commit', '.githooks/lib.sh') + $workflowFiles
    foreach ($f in $files) {
        if (-not (Test-Path -LiteralPath $f)) { continue }
        foreach ($s in @(Get-PassRecordSigns (Read-Text $f))) { "${f}: still names $s (C24.13)" }
    }
    if ($prePush -notmatch 'args=\(-Mode hook\)' -or $prePush -notmatch 'merge-base') { '270: pre-push does not run ci.ps1 -Mode hook against the merge base' }
    if ($prePush -notmatch 'merge-base "\$pushed" origin/prelive\b' -or $prePush -match 'origin[ /]main\b') { '441: pre-push does not take its base from origin/prelive alone (C24.31)' }
    if ($prePush -match '(?m)^[^#]*\bSVAPNA_\w+=') { '270: pre-push sets an SVAPNA_ variable' }
    if ($prePush -match '(?m)^[^#]*\bcargo\s+test\b') { '270: pre-push runs cargo test itself' }
    foreach ($bad in @('$useRecord = $env:SVAPNA_HOOK_FULL -ne ''1''', 'Join-Path $target ''svapna-hook-passes''', 'SVAPNA_HOOK_FULL=1 run powershell.exe', 'function Invoke-HookTests([string[]]$Names) { }')) {
        if (@(Get-PassRecordSigns $bad).Count -eq 0) { "self-test: the check misses '$bad'" }
    }
    if (@(Get-PassRecordSigns 'if ($env:SVAPNA_TESTS_FULL -eq ''1'') { return @() }').Count) { 'self-test: the check flags SVAPNA_TESTS_FULL' }
}

# --- Lab folders and a daily tier addendum (7 Dec 2026): T-P1.0-215 to 249 in docs/specs/p1.0-bootstrap-tests.md.

# Each write of TEMP or TMP that $Text holds, for T-P1.0-215; reading them is fine.
function Get-TempWrites([string]$Text) {
    $pats = @(
        '(?i)\$env:(TEMP|TMP)\s*=(?!=)',
        '(?i)\b(Set|New|Remove|Clear)-Item\b[^\r\n]*\bEnv:\\?(TEMP|TMP)\b',
        '(?i)SetEnvironmentVariable\(\s*[''"](TEMP|TMP)[''"]',
        '(?i)\.Environment(Variables)?\[\s*[''"](TEMP|TMP)[''"]\s*\]',
        '(?i)\.Environment(Variables)?\.Add\(\s*[''"](TEMP|TMP)[''"]',
        '(?m)^\s*(export\s+)?(TEMP|TMP)=',
        '(?m)(^|[\s;&|(])(TEMP|TMP)=\S*\s+\S',
        '(?m)^\s+(TEMP|TMP):',
        '(?ms)^\[env\][^\[]*?^\s*(TEMP|TMP)\s*='
    )
    foreach ($p in $pats) { foreach ($m in [regex]::Matches($Text, $p)) { $m.Value.Trim() } }
}

Test-Case 'T-P1.0-215 (static)' 'nothing in the CI path sets TEMP or TMP: ci.ps1, the scripts it runs, the hooks, the workflow, .cargo/config.toml (C24.11)' {
    $files = @('scripts/ci.ps1', 'scripts/common.ps1', 'scripts/gen-types.ps1', 'scripts/check-lint-policy.ps1', 'scripts/check-fixtures.ps1', '.githooks/pre-push', '.githooks/lib.sh', '.cargo/config.toml') + $workflowFiles
    foreach ($f in $files) {
        if (-not (Test-Path -LiteralPath $f)) { continue }
        foreach ($w in @(Get-TempWrites (Read-Text $f))) { "${f}: sets TEMP or TMP: $w" }
    }
    if ($ciPs1 -match 'test-tmp') { 'ci.ps1 still names test-tmp (the 6 Dec C24.11)' }
    foreach ($bad in @('$env:TEMP = "x"', '$env:tmp="x"', 'Set-Item Env:TEMP x', 'Remove-Item Env:\TMP', "[Environment]::SetEnvironmentVariable('TEMP', 'x', 'Process')", '$psi.EnvironmentVariables["TMP"] = "x"', 'export TEMP=/x', 'TMP=/x cargo test', "    env:`n      TEMP: x", "[env]`nTEMP = 'x'")) {
        if (@(Get-TempWrites $bad).Count -eq 0) { "self-test: the check misses '$bad'" }
    }
    foreach ($ok in @('$old = $env:TEMP', 'if ($env:TEMP -eq $x) { }', 'Join-Path $env:TMP x', 'TS_RS_EXPORT_DIR=x cargo test', "[env]`nTS_RS = 'x'`n[alias]`nTEMP = 'x'")) {
        if (@(Get-TempWrites $ok).Count) { "self-test: the check flags '$ok'" }
    }
}

Test-Case -ScriptCase 'T-P1.0-216 (static)' 'the 6 Dec test-tmp code is gone and hook mode runs no cargo test, so no cargo test can see a moved TEMP (C24.11, C24.13; supersedes 211..214)' {
    foreach ($n in @('Get-TestTempDir', 'Invoke-WithTestTemp', 'Invoke-HookTests')) { if (@($fnAsts | Where-Object { $_.Name -eq $n }).Count) { "ci.ps1 still defines $n" } }
    if ($ciPs1 -match '\$script:testTemp') { 'ci.ps1 still keeps $script:testTemp' }
}

Test-Case 'T-P1.0-222 (static)' 'only the shared lab roots use CARGO_TARGET_TMPDIR and svapna-lab; no Rust code sets or removes TEMP or TMP (C24.11)' {
    # The golden rig is listed as M1's labs are: its homes may never fall back to another drive, and every project in them is a repo of its own.
    $allowed = @('crates/agent/tests/p1_4/fixture.rs', 'crates/agent/tests/p1_4/lab.rs', 'crates/agent/tests/p2_3/h.rs', 'crates/memory/tests/m1/h.rs', 'crates/daemon/tests/golden/rig.rs')
    $seen = @()
    foreach ($f in (Get-RustFiles)) {
        $code = (@((Read-Text $f) -split "`r?`n" | Where-Object { $_ -notmatch '^\s*//' })) -join "`n"
        if ($code -match 'CARGO_TARGET_TMPDIR' -or $code -match '"svapna-lab"') {
            if ($allowed -cnotcontains $f) { "${f}: uses CARGO_TARGET_TMPDIR or svapna-lab outside the shared lab roots" } else { $seen += $f }
        }
        if ($code -match '\b(set_var|remove_var)\s*\(\s*"(TEMP|TMP)"') { "${f}: sets or removes $($Matches[2]) (nothing changes TEMP for a test)" }
    }
    $labText = (@($allowed | Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { Read-Text $_ })) -join "`n"
    if ($labText -notmatch 'env!\(\s*"CARGO_TARGET_TMPDIR"\s*\)' -or $labText -notmatch '"svapna-lab"') { 'the shared lab roots do not put their folders under svapna-lab in CARGO_TARGET_TMPDIR' }
}

# T-P1.0-228..234, 236, 237, 276, 277, 323, 359 and 383 are retired with the daily tier (C24.26); T-P1.0-387 to 390, 401 to 404 and 407 replace them.

# C24.23: the full-mode test step, the only place ci.ps1 sets the switch: saved, set to exactly 1 for the one cargo test, restored in a finally.
$fullTestStep = @(
    "if (`$Mode -eq 'full' -and -not `$shared) {",
    '# C24.23: full strength for this step only, then the earlier value back, unset included.',
    '$savedTestsFull = $env:SVAPNA_TESTS_FULL',
    "`$env:SVAPNA_TESTS_FULL = '1'",
    "try { Invoke-Step 'cargo test' { & cargo test --workspace --locked --no-fail-fast } }",
    'finally { $env:SVAPNA_TESTS_FULL = $savedTestsFull }',
    '}'
) -join "`n"
# T-P1.0-374: where $CiText sets SVAPNA_TESTS_FULL outside that step, and every workflow or hook text in $Others that names it.
function Get-SwitchSetters([string]$CiText, [hashtable]$Others) {
    foreach ($n in @($Others.Keys | Sort-Object)) { if ([regex]::IsMatch([string]$Others[$n], 'SVAPNA_TESTS_FULL')) { "${n}: names SVAPNA_TESTS_FULL" } }
    $lines = @($CiText -split "`r?`n" | ForEach-Object { $_.Trim() })
    $setRx = '(?i)\$env:SVAPNA_TESTS_FULL\s*=(?!=)|SetEnvironmentVariable\(\s*[''"]SVAPNA_TESTS_FULL|(Set-Item|New-Item)\s+[^\r\n]*env:[\\/]?SVAPNA_TESTS_FULL'
    $sets = @($lines | Where-Object { $_ -match $setRx })
    $want = @("`$env:SVAPNA_TESTS_FULL = '1'", 'finally { $env:SVAPNA_TESTS_FULL = $savedTestsFull }', "if (`$full) { `$env:SVAPNA_TESTS_FULL = '1' }", '$env:SVAPNA_TESTS_FULL = $savedTestsFull')
    if ((@($sets) -join '|') -cne ($want -join '|')) { "ci.ps1 sets SVAPNA_TESTS_FULL on these lines: '$($sets -join "' | '")', expected only the two lines of one machine's full-mode test step and the two of a machine's share in full mode (C24.23, C24.27)" }
    # C24.27: on a machine's share the switch is set only when the mode is full.
    if (@($lines | Where-Object { $_ -ceq "`$full = `$Mode -eq 'full'" }).Count -ne 1) { "ci.ps1 does not decide a share's strength by `$full = `$Mode -eq 'full' exactly once (C24.23, C24.27)" }
    $at = ($lines -join "`n").IndexOf($fullTestStep)
    if ($at -lt 0) { "ci.ps1 lacks full mode's test step as T-P1.0-372 and 374 pin it: $($fullTestStep.Replace("`n", ' / '))" }
    elseif (($lines -join "`n").IndexOf($fullTestStep, $at + 1) -ge 0) { 'ci.ps1 has full mode''s test step twice' }
}

# T-P1.0-374 replaces T-P1.0-235.
Test-Case 'T-P1.0-374 (static)' 'the workflow and the pre-push hook never set SVAPNA_TESTS_FULL; ci.ps1 sets it only in full mode''s test step, to 1, then back (C24.23)' {
    $others = @{ '.githooks/pre-push' = $prePush; '.githooks/lib.sh' = $hookLib; '.githooks/pre-commit' = $preCommit }
    foreach ($wf in $workflowFiles) { $others[$wf] = Read-Text $wf }
    # ci.ps1 dot-sources common.ps1 and runs these scripts; static.ps1 is left out, since its unit cases set the switch for ci.ps1's functions and restore it.
    foreach ($p in @('scripts/common.ps1', 'scripts/check-lint-policy.ps1', 'scripts/check-fixtures.ps1', 'scripts/gen-types.ps1', 'scripts/check-class-table.ps1', 'scripts/build-installer.ps1', 'scripts/tests/launcher-la2.ps1')) { if (Test-Path -LiteralPath $p) { $others[$p] = Read-Text $p } }
    Get-SwitchSetters $ciPs1 $others
    $hooks = @{ '.githooks/pre-push' = $prePush }
    $mode = $ciPs1.Replace("if (`$Mode -eq 'full' -and -not `$shared) {", "if (`$Mode -eq 'changed' -and -not `$shared) {")
    $samples = @(
        @('SVAPNA_TESTS_FULL: 1 under the job''s env:', @{ 'ci.yml' = "jobs:`n  ci:`n    env:`n      SVAPNA_TESTS_FULL: 1`n" }, $ciPs1),
        @('SVAPNA_TESTS_FULL: 1 under one step''s env:', @{ 'ci.yml' = "      - name: x`n        env:`n          SVAPNA_TESTS_FULL: '1'`n" }, $ciPs1),
        @('a run: script that sets it', @{ 'ci.yml' = "        run: |`n          `$env:SVAPNA_TESTS_FULL = '1'`n" }, $ciPs1),
        @('vars. or secrets. that carry it', @{ 'ci.yml' = "        env:`n          X: `${{ vars.SVAPNA_TESTS_FULL }}`n" }, $ciPs1),
        @('export in the hook', @{ '.githooks/pre-push' = "export SVAPNA_TESTS_FULL=1`n" }, $ciPs1),
        @('ci.ps1 setting it in changed mode', $hooks, $mode),
        @('ci.ps1 setting it once more elsewhere', $hooks, ($ciPs1 + "`n`$env:SVAPNA_TESTS_FULL = '1'`n")),
        @('ci.ps1 through SetEnvironmentVariable', $hooks, ($ciPs1 + "`n[Environment]::SetEnvironmentVariable('SVAPNA_TESTS_FULL', '1')`n")),
        @('ci.ps1 never restoring it', $hooks, $ciPs1.Replace('finally { $env:SVAPNA_TESTS_FULL = $savedTestsFull }', '')),
        @('418c a share at full strength in changed mode too', $hooks, $ciPs1.Replace("`$full = `$Mode -eq 'full'", "`$full = `$true")),
        @('418c a share never restoring it', $hooks, $ciPs1.Replace("`$env:SVAPNA_TESTS_FULL = `$savedTestsFull`r`n", '').Replace("`$env:SVAPNA_TESTS_FULL = `$savedTestsFull`n", ''))
    )
    if ($mode -ceq $ciPs1) { 'self-test: could not build the changed-mode sample from ci.ps1' }
    foreach ($k in $samples) { if (-not @(Get-SwitchSetters $k[2] $k[1]).Count) { "self-test: the check misses $($k[0])" } }
}

# A native gh first on PATH, so Windows PowerShell 5.1 builds its command line as for the real gh: it logs the argv it receives and rejects, as gh does, any argument it does not expect.
$ghStubCs = @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
public static class SvapnaGhStub {
    static string Env(string n) { return Environment.GetEnvironmentVariable(n) ?? ""; }
    static int Code(string n) { int c; return int.TryParse(Env(n), out c) ? c : 0; }
    static string Json(string s) {
        var b = new StringBuilder("\"");
        foreach (char c in s) {
            if (c == '"' || c == '\\') { b.Append('\\').Append(c); }
            else if (c < ' ') { b.Append("\\u").Append(((int)c).ToString("x4")); }
            else { b.Append(c); }
        }
        return b.Append('"').ToString();
    }
    static int Reject(string message) {
        File.AppendAllText(Env("GH_STUB_REJECT"), message + "\n");
        Console.Error.WriteLine(message);
        return 1;
    }
    static int Print(string path) { if (File.Exists(path)) { Console.Out.Write(File.ReadAllText(path)); } return 0; }
    public static int Main(string[] a) {
        var logged = new List<string>();
        foreach (string x in a) { logged.Add(Json(x)); }
        File.AppendAllText(Env("GH_STUB_LOG"), "[" + string.Join(",", logged.ToArray()) + "]\n");
        if (a.Length < 2) { return Reject("stub: no command"); }
        bool api = a[0] == "api";
        string command = api ? "api" : a[0] + " " + a[1];
        string[] valued;
        string[] bare = new string[0];
        int maxPositional = 0;
        switch (command) {
            case "run list": valued = new[] { "--workflow", "--event", "--status", "--branch", "--limit", "--json", "--jq" }; break;
            case "api": valued = new[] { "--jq" }; bare = new[] { "--paginate" }; maxPositional = 1; break;
            case "issue list": valued = new[] { "--state", "--author", "--json", "--limit" }; break;
            case "issue comment": valued = new[] { "--body" }; maxPositional = 1; break;
            case "issue create": valued = new[] { "--title", "--body" }; break;
            default: return Reject("unknown command \"" + command + "\" for \"gh\"");
        }
        var flags = new Dictionary<string, string>();
        var positional = new List<string>();
        for (int i = api ? 1 : 2; i < a.Length; i++) {
            if (a[i].StartsWith("--")) {
                if (Array.IndexOf(bare, a[i]) >= 0) { flags[a[i]] = ""; }
                else if (Array.IndexOf(valued, a[i]) < 0) { return Reject("unknown flag: " + a[i]); }
                else if (i + 1 >= a.Length) { return Reject("flag needs an argument: " + a[i]); }
                else { flags[a[i]] = a[++i]; }
            }
            else if (positional.Count >= maxPositional) { return Reject("unknown command \"" + a[i] + "\" for \"gh " + command + "\""); }
            else { positional.Add(a[i]); }
        }
        if (positional.Count < maxPositional) { return Reject("stub: gh " + command + " needs an argument"); }
        if (command == "run list") {
            if (flags.ContainsKey("--jq")) { return Reject("stub: gh run list --jq is not evaluated"); }
            int code = Code("GH_STUB_RUN_CODE");
            if (code != 0) { return code; }
            string evt;
            return Print(Env(flags.TryGetValue("--event", out evt) && evt == "schedule" ? "GH_STUB_RUNS_SCHEDULE" : "GH_STUB_RUNS_ANY"));
        }
        if (command == "api") {
            int code = Code("GH_STUB_API_CODE");
            if (positional[0].Contains("/compare/...") || positional[0].Contains("/compare/null...")) { code = 1; }
            if (code != 0) { return code; }
            return Print(Env("GH_STUB_MSGS"));
        }
        int issueCode = Code("GH_STUB_CODE");
        if (issueCode == 0 && command == "issue list") { Print(Env("GH_STUB_LIST")); }
        return issueCode;
    }
}
'@

# Runs the notify step with the native gh stub: GH_STUB_LAST is the newest full run's sha ('' none, 'null' a null sha) and GH_STUB_LAST_TITLE its name (an older CI weekly full run follows it), GH_STUB_ADV a later advisory run's, GH_STUB_EMPTY lists no scheduled run, GH_STUB_ANY a run of another event, GH_STUB_MSGS the commit messages since, GH_STUB_LIST the open issues.
function Invoke-NotifyStub([string]$Script, [string]$Dir, [hashtable]$Vars) {
    $bin = Join-Path $Dir 'bin'
    $exe = Join-Path $bin 'gh.exe'
    if (-not (Test-Path -LiteralPath $exe)) {
        New-Item -ItemType Directory -Force -Path $bin | Out-Null
        Add-Type -TypeDefinition $ghStubCs -Language CSharp -OutputAssembly $exe -OutputType ConsoleApplication
    }
    $log = Join-Path $Dir 'log.txt'
    $rejects = Join-Path $Dir 'rejects.txt'
    foreach ($f in @($log, $rejects)) { if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force } }
    $e = @{ GH_STUB_LOG = $log; GH_STUB_REJECT = $rejects; GH_STUB_CODE = '0'; GH_STUB_RUN_CODE = '0'; GH_STUB_API_CODE = '0'; GH_STUB_LAST = 'aaaa111'; GH_STUB_ADV = 'eeee555'; GH_STUB_ANY = 'bbbb222'; GH_STUB_EMPTY = ''
        GH_STUB_MSGS = (Join-Path $Dir 'msgs.txt'); GH_STUB_LIST = (Join-Path $Dir 'list.json'); GH_STUB_RUNS_SCHEDULE = (Join-Path $Dir 'runs-schedule.json'); GH_STUB_RUNS_ANY = (Join-Path $Dir 'runs-any.json')
        GH_TOKEN = 'not-a-token'; GH_REPO = 'owner/repo'; RUN_URL = 'https://github.example/owner/repo/actions/runs/42'; RESULT = 'failure'; HEAD_SHA = 'dddd444'; WORKFLOW = 'CI'; PATH = "$bin;$env:PATH" }
    foreach ($k in $Vars.Keys) { $e[$k] = $Vars[$k] }
    if (-not $Vars.ContainsKey('RUN_KIND')) { $e.RUN_KIND = if ($e['GITHUB_EVENT_NAME'] -ceq 'workflow_dispatch') { 'manual full CI run' } else { 'scheduled CI run' } }
    $run = { param($sha, $title) [pscustomobject]@{ headSha = $sha; displayTitle = $title } }
    $last = if ($e.ContainsKey('GH_STUB_LAST_TITLE')) { $e.GH_STUB_LAST_TITLE } else { 'CI daily full run' }
    $sched = @()
    if ($e.GH_STUB_ADV) { $sched += & $run $e.GH_STUB_ADV 'CI daily advisory checks' }
    $sched += & $run 'ffff666' 'ci daily full run'
    $sched += & $run 'ffff777' 'CI daily full run (old)'
    $sched += & $run 'ffff888' 'CI daily full runs'
    $sched += & $run 'fefe666' 'ci weekly full run'
    $sched += & $run 'fefe777' 'CI weekly full run (old)'
    if ($e.GH_STUB_LAST -ceq 'null') { $sched += & $run $null $last }
    elseif ($e.GH_STUB_LAST) { $sched += & $run $e.GH_STUB_LAST $last; $sched += & $run 'abab999' 'CI weekly full run' }
    $sched += & $run 'cdcd000' 'CI'
    if ($e.GH_STUB_EMPTY) { $sched = @() }
    [System.IO.File]::WriteAllText($e.GH_STUB_RUNS_SCHEDULE, $(if ($sched.Count) { ConvertTo-Json -InputObject @($sched) -Depth 3 } else { '[]' }))
    [System.IO.File]::WriteAllText($e.GH_STUB_RUNS_ANY, (ConvertTo-Json -InputObject @((& $run $e.GH_STUB_ANY 'CI manual full run')) -Depth 3))
    $r = Invoke-StepScript $Script $Dir $e
    $calls = @()
    if (Test-Path -LiteralPath $log) { $calls = @([System.IO.File]::ReadAllLines($log) | Where-Object { $_ } | ForEach-Object { , [string[]]($_ | ConvertFrom-Json) }) }
    $rej = @()
    if (Test-Path -LiteralPath $rejects) { $rej = @([System.IO.File]::ReadAllLines($rejects) | Where-Object { $_ }) }
    [pscustomobject]@{ Code = $r.Code; Text = $r.Text; Calls = $calls; Rejects = $rej }
}
function Get-NotifyPost($Run) {
    foreach ($c in $Run.Calls) { if ($c[0] -eq 'issue' -and ($c[1] -eq 'comment' -or $c[1] -eq 'create')) { , $c } }
}
function Get-NotifyBody($Call) { $i = [array]::IndexOf($Call, '--body'); if ($i -ge 0 -and $i + 1 -lt $Call.Count) { $Call[$i + 1] } else { '' } }
function Get-NotifyCompare($Run) { @($Run.Calls | Where-Object { $_[0] -eq 'api' } | ForEach-Object { $_[1] }) -join ' | ' }
# The argv problems of one stub run: a call gh rejects, a run list other than the exact one, a compare filter or body not passed as one argument.
function Get-NotifyArgvProblems($Run) {
    foreach ($x in $Run.Rejects) { "291: gh rejected a call: $x" }
    $quoted = { param($c) "'" + ($c -join "' '") + "'" }
    $want = @('--branch prelive', '--event schedule', '--json headSha,displayTitle', '--limit 100', '--status success', '--workflow CI') | Sort-Object
    foreach ($c in @($Run.Calls | Where-Object { $_[0] -eq 'run' -and $_[1] -eq 'list' })) {
        $pairs = @(for ($i = 2; $i -lt $c.Count; $i += 2) { if ($i + 1 -lt $c.Count) { "$($c[$i]) $($c[$i + 1])" } else { $c[$i] } }) | Sort-Object
        if (($pairs -join '|') -cne ($want -join '|')) { "246e/282/291: gh run list received $(& $quoted $c); expected exactly $($want -join ', ') and no --jq" }
    }
    foreach ($c in @($Run.Calls | Where-Object { $_[0] -eq 'api' })) {
        $i = [array]::IndexOf($c, '--jq')
        if ($i -lt 0 -or $i + 1 -ge $c.Count -or $c[$i + 1] -cne '.commits[].commit.message | @json' -or [array]::IndexOf($c, '--paginate') -lt 0) { "246/291: the compare does not print each message as one JSON line, every page, as one --jq argument: $(& $quoted $c)" }
    }
    foreach ($c in @(Get-NotifyPost $Run)) {
        if ((Get-NotifyBody $c) -notmatch '^The [^\n]* on prelive ended with `\w+`: \S+\n\nPull requests merged since the last successful daily or weekly full run: [^\n]+$') { "247/291: the body did not reach gh as one argument: $(& $quoted $c)" }
    }
}

Test-Case -ScriptCase 'T-P1.0-156/246/247/257/282/283/291..293/379/381 (unit)' 'the notify step comments on the first open Actions issue with the exact title, or opens one, listing by number the pull requests merged since the newest successful run titled exactly CI daily full run or CI weekly full run (never an advisory run), or saying the list is unknown; every gh argument reaches a native gh as written; the body names the run kind; a failed manual or advisory run gets the same post (C24.9, C24.1b, C24.15, C24.24, Q4, Q55)' {
    if ($notifySteps.Count -ne 1) { "expected one notify step, found $($notifySteps.Count)"; return }
    $script = Get-RunScript $notifySteps[0]
    if ($notifySteps[0].Text -notmatch '(?m)^\s+PROMOTE_RESULT:\s*\$\{\{\s*needs\.promote\.result\s*\}\}\s*$') { '440b: the notify step does not read needs.promote.result' }
    if ($notifySteps[0].Text -notmatch [regex]::Escape("RUN_KIND: `${{ github.event_name == 'workflow_dispatch' && 'manual full CI run' || 'scheduled CI run' }}")) { "293a: the step's RUN_KIND is not the mapping the stub sets: workflow_dispatch to 'manual full CI run', any other event to 'scheduled CI run'" }
    $d = New-TempDir 'ghstub'
    try {
        $issue = { param($n, $title) [ordered]@{ number = $n; title = $title } }
        $setList = { param($items) [System.IO.File]::WriteAllText((Join-Path $d 'list.json'), (ConvertTo-Json -InputObject @($items) -Depth 4 -Compress)) }
        $setMsgs = { param([string[]]$messages) [System.IO.File]::WriteAllLines((Join-Path $d 'msgs.txt'), [string[]]@($messages | ForEach-Object { ConvertTo-Json -InputObject ([string]$_) -Compress })) }
        $merged = 'Pull requests merged since the last successful daily or weekly full run: '
        $firstLine = { param([string]$kind) "The $kind on prelive ended with ``failure``: https://github.example/owner/repo/actions/runs/42`n`n" }
        $fromA = 'repos/owner/repo/compare/aaaa111...dddd444'
        & $setMsgs @("Merge pull request #11 from owner/branch`n`nMerge a branch (#98)", "Add a thing (#12)`n`n* an older line (#99)", 'Fix a thing (#13)', 'A plain commit', 'Another mention (#12)', "Body only`n`nmentions (#97)")
        $cases = @(
            @('156a none open', @(), 'create'),
            @('156b one open', @((& $issue 7 'Daily CI run failed')), 'comment 7'),
            @('156b2 two open, first wins', @((& $issue 9 'Daily CI run failed'), (& $issue 4 'Daily CI run failed')), 'comment 9'),
            @('156e near titles only', @((& $issue 5 'Daily CI run failed (old)'), (& $issue 6 'daily ci run failed')), 'create')
        )
        foreach ($k in $cases) {
            & $setList $k[1]
            $r = Invoke-NotifyStub $script $d @{}
            foreach ($p in (Get-NotifyArgvProblems $r)) { "$($k[0]): $p" }
            $lists = @($r.Calls | Where-Object { $_[0] -eq 'issue' -and $_[1] -eq 'list' })
            if ($lists.Count -ne 1) { "$($k[0]): gh issue list called $($lists.Count) times; output: $($r.Text)"; continue }
            $lj = $lists[0] -join ' '
            if ($lj -notmatch '--state open' -or $lj -notmatch '--author "?''?github-actions\[bot\]' -or $lj -match 'app/github-actions') { "$($k[0]): the list is not limited to open issues by GitHub Actions: $lj" }
            if ($r.Code -ne 0) { "$($k[0]): the step failed: $($r.Text)"; continue }
            $posts = @(Get-NotifyPost $r)
            if ($posts.Count -ne 1) { "$($k[0]): $($posts.Count) posts"; continue }
            $p = $posts[0]
            if ($k[2] -eq 'create') { if ($p[1] -ne 'create' -or [array]::IndexOf($p, '--title') -lt 0 -or $p[[array]::IndexOf($p, '--title') + 1] -cne 'Daily CI run failed') { "$($k[0]): '$($p -join ' ')', expected an issue create titled exactly 'Daily CI run failed'" } }
            elseif ($p[1] -ne 'comment' -or $p[2] -ne ($k[2] -replace '^comment ', '')) { "$($k[0]): '$($p -join ' ')', expected $($k[2])" }
            $body = Get-NotifyBody $p
            if (-not $body.StartsWith((& $firstLine 'scheduled CI run'))) { "293 $($k[0]): the body does not open with the scheduled run's line and link: $body" }
            if ($body -notmatch [regex]::Escape("$merged#11, #12, #13") + '\s*$') { "246 $($k[0]): the body does not list #11, #12, #13 (once each, oldest first, as one argument): $body" }
        }
        & $setList @((& $issue 7 'Daily CI run failed'))
        $r = Invoke-NotifyStub $script $d @{}
        if (@($r.Calls | Where-Object { $_[0] -eq 'run' -and $_[1] -eq 'list' }).Count -ne 1) { "246e: gh run list called $(@($r.Calls | Where-Object { $_[0] -eq 'run' }).Count) times" }
        if ((Get-NotifyCompare $r) -cne $fromA) { "246f/h/282/292a/379a: the commits are not read from the newest successful daily full run (past a later advisory run, near titles and an older weekly run) to this run's commit: $(Get-NotifyCompare $r)" }
        foreach ($k in @(, @('379b only weekly full runs', @{ GH_STUB_LAST_TITLE = 'CI weekly full run' }))) {
            $rw = Invoke-NotifyStub $script $d $k[1]
            foreach ($p in (Get-NotifyArgvProblems $rw)) { "$($k[0]): $p" }
            if ((Get-NotifyCompare $rw) -cne $fromA) { "$($k[0]): the commits are not read from the newest successful weekly full run: $(Get-NotifyCompare $rw)" }
        }
        $bugLine = '$last = gh run list --workflow $env:WORKFLOW --event schedule --status success --branch prelive --limit 100 --json headSha,displayTitle --jq ''[.[] | select(.displayTitle == "CI weekly full run")][0].headSha // ""'''
        $bugScript = [regex]::Replace($script, '(?m)^([ \t]*)\$runs = gh run list [^\r\n]*\r?\n[ \t]*\$last = [^\r\n]*', { param($m) $m.Groups[1].Value + $bugLine })
        if ($bugScript -ceq $script) { '291 self-test: could not build the 6e021f5 step from the workflow' }
        else {
            $rb = Invoke-NotifyStub $bugScript $d @{}
            $bl = @($rb.Calls | Where-Object { $_[0] -eq 'run' -and $_[1] -eq 'list' })
            if ($bl.Count -ne 1 -or [array]::IndexOf($bl[0], 'weekly') -lt 0) { "291 self-test: the 6e021f5 run list did not reach gh split at its inner quotes: $(@($bl | ForEach-Object { $_ -join ' ' }) -join ' | ')" }
            if (-not @(Get-NotifyArgvProblems $rb | Where-Object { $_ -match 'unknown command "weekly"' }).Count) { '291 self-test: the check does not catch the 6e021f5 split' }
            if ((Get-NotifyBody @(Get-NotifyPost $rb)[0]) -notmatch [regex]::Escape($merged) + 'unknown: .*could not be read') { "291 self-test: the 6e021f5 step's comment does not say the list could not be read: $($rb.Text)" }
        }
        $filter = "Where-Object { `$_.displayTitle -ceq 'CI daily full run' -or `$_.displayTitle -ceq 'CI weekly full run' } | "
        foreach ($n in @(@('no title filter', '', 'eeee555', @{}), @('a case-insensitive match', "Where-Object { `$_.displayTitle -eq 'CI daily full run' -or `$_.displayTitle -eq 'CI weekly full run' } | ", 'ffff666', @{}), @('a prefix match', "Where-Object { `$_.displayTitle -clike 'CI daily full run*' -or `$_.displayTitle -clike 'CI weekly full run*' } | ", 'ffff777', @{}), @('379 the weekly name alone', "Where-Object { `$_.displayTitle -ceq 'CI weekly full run' } | ", 'abab999', @{}), @('379 the daily name alone', "Where-Object { `$_.displayTitle -ceq 'CI daily full run' } | ", '', @{ GH_STUB_LAST_TITLE = 'CI weekly full run' }))) {
            $neg = $script.Replace($filter, $n[1])
            if ($neg -ceq $script) { "292/379 self-test: could not build the step with $($n[0]) from the workflow"; continue }
            $rn = Invoke-NotifyStub $neg $d $n[3]
            $nc = Get-NotifyCompare $rn
            $caught = if ($n[2]) { $nc -cne $fromA -and $nc -match "/compare/$($n[2])\.\.\." } else { -not $nc }
            if (-not $caught) { "292/379 self-test: the stub does not tell the newest full run from the run $($n[0]) takes: $nc" }
        }
        $schedBody = Get-NotifyBody @(Get-NotifyPost $r)[0]
        foreach ($k in @(@('257a open issue', @((& $issue 7 'Daily CI run failed'))), @('257b no open issue', @()))) {
            & $setList $k[1]
            $rs = Invoke-NotifyStub $script $d @{ GITHUB_EVENT_NAME = 'schedule'; GITHUB_REF = 'refs/heads/prelive' }
            $ra = Invoke-NotifyStub $script $d @{ GITHUB_EVENT_NAME = 'schedule'; GITHUB_REF = 'refs/heads/prelive'; GITHUB_EVENT_SCHEDULE = $advisoryCron }
            if (((@(Get-NotifyPost $ra) | ForEach-Object { $_ -join ' ' }) -join '|') -cne ((@(Get-NotifyPost $rs) | ForEach-Object { $_ -join ' ' }) -join '|')) { "283 $($k[0]): a failed advisory run does not post as a daily full run does" }
            $rm = Invoke-NotifyStub $script $d @{ GITHUB_EVENT_NAME = 'workflow_dispatch'; GITHUB_REF = 'refs/heads/prelive'; GH_STUB_ANY = 'cccc333' }
            foreach ($p in @(Get-NotifyArgvProblems $rs) + @(Get-NotifyArgvProblems $ra) + @(Get-NotifyArgvProblems $rm)) { "$($k[0]): $p" }
            if ($rm.Code -ne 0) { "$($k[0]): the step failed for a manual run: $($rm.Text)"; continue }
            $ps = @(Get-NotifyPost $rs) | ForEach-Object { $_ -join ' ' }
            $pm = @(Get-NotifyPost $rm) | ForEach-Object { $_ -join ' ' }
            $manualBody = Get-NotifyBody @(Get-NotifyPost $rm)[0]
            if (-not "$manualBody".StartsWith((& $firstLine 'manual full CI run'))) { "293 $($k[0]): a manual run's body does not open with the manual run's line and link: $manualBody" }
            if (@($pm).Count -ne 1 -or ($pm -join '|').Replace('The manual full CI run on prelive', 'The scheduled CI run on prelive') -cne ($ps -join '|')) { "$($k[0]): a manual run on prelive posts '$($pm -join ' | ')', a scheduled run '$($ps -join ' | ')', not equal but for the run kind" }
            if ((Get-NotifyCompare $rm) -cne $fromA) { "257c/d: a successful manual run bounds the list: $(Get-NotifyCompare $rm)" }
        }
        & $setList @((& $issue 7 'Daily CI run failed'))
        if ($schedBody -notmatch [regex]::Escape("$merged#11, #12, #13")) { "257: the reference body lacks the list: $schedBody" }
        & $setMsgs @()
        $r = Invoke-NotifyStub $script $d @{}
        if ((Get-NotifyBody @(Get-NotifyPost $r)[0]) -notmatch [regex]::Escape("${merged}none")) { "246c: no merged pull request does not say none: $($r.Text)" }
        & $setMsgs @(1..35 | ForEach-Object { "Change $_ (#$(100 + $_))" })
        $r = Invoke-NotifyStub $script $d @{}
        $b = Get-NotifyBody @(Get-NotifyPost $r)[0]
        if (@([regex]::Matches($b, '#1\d\d')).Count -ne 35) { "246h: 35 merged pull requests listed as '$b'" }
        & $setMsgs @('Title $(Write-Output pwned) (#21)', "Ping @someone and ``code`` **bold** (#22)`n`n`$(Write-Output pwned) @other", 'Merge pull request #23 from x/"quoted"; rm -rf', 'line one', '${{ github.token }} (#24)')
        $r = Invoke-NotifyStub $script $d @{}
        foreach ($p in (Get-NotifyArgvProblems $r)) { "247: $p" }
        $b = Get-NotifyBody @(Get-NotifyPost $r)[0]
        if ($b -notmatch [regex]::Escape("$merged#21, #22, #23, #24") + '\s*$') { "247: titles with code, quotes and mentions did not list as numbers only: $b" }
        if ($b -match '#9[789]') { "246: a number from a message body, not its first line, was listed: $b" }
        if ($b -match 'pwned|@|\*\*|\$\{\{|rm -rf' -or $r.Text -match 'pwned') { "247: title text reached the comment or ran: $b" }
        $none = 'unknown: no successful daily or weekly full run found'
        $unread = 'unknown: the last successful daily or weekly full run or the commits since it could not be read'
        foreach ($k in @(@('246i/282d/292b/379d no run titled CI daily full run or CI weekly full run', @{ GH_STUB_LAST = '' }, $none), @('379e the run list fails', @{ GH_STUB_RUN_CODE = '1'; GH_STUB_LAST_TITLE = 'CI weekly full run' }, $unread), @('292c a null headSha', @{ GH_STUB_LAST = 'null' }, $none), @('292c an empty run list', @{ GH_STUB_EMPTY = '1' }, $none), @('246j the compare fails', @{ GH_STUB_API_CODE = '1' }, $unread), @('246j/292d the run list fails', @{ GH_STUB_RUN_CODE = '1' }, $unread))) {
            $r = Invoke-NotifyStub $script $d $k[1]
            if ($r.Code -ne 0) { "$($k[0]): the step failed: $($r.Text)"; continue }
            foreach ($p in (Get-NotifyArgvProblems $r)) { "$($k[0]): $p" }
            $posts = @(Get-NotifyPost $r)
            if ($posts.Count -ne 1 -or (Get-NotifyBody $posts[0]) -notmatch ([regex]::Escape("$merged$($k[2])") + '$') -or (Get-NotifyBody $posts[0]) -notmatch 'actions/runs/42') { "$($k[0]): the comment does not post with the run link and '$($k[2])': $(@($posts | ForEach-Object { $_ -join ' ' }) -join ' | ')" }
            if ($k[2] -ceq $none -and (Get-NotifyCompare $r)) { "$($k[0]): with no daily or weekly full run it still compares: $(Get-NotifyCompare $r)" }
        }
        $r = Invoke-NotifyStub $script $d @{ RESULT = 'success'; PROMOTE_RESULT = 'failure' }
        $b = Get-NotifyBody @(Get-NotifyPost $r)[0]
        if ($r.Code -ne 0 -or $b -notmatch '^The scheduled CI run on prelive passed, but [^\n]*\bmain\b[^\n]*`failure`: https://github\.example/owner/repo/actions/runs/42\n') { "440b: a failed promote is not reported with the run link: $b" }
        $r = Invoke-NotifyStub $script $d @{ GH_STUB_CODE = '1' }
        if ($r.Code -eq 0) { '156f: the step passed although gh issue list failed' }
        if (@(Get-NotifyPost $r).Count) { '156f: it posted after the failed issue list' }
        & $setList @()
        $r = Invoke-NotifyStub $script $d @{ GH_STUB_CODE = '0' }
        if ($r.Code -ne 0) { "156: the step failed with every call passing: $($r.Text)" }
    }
    finally { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
    if ((Get-RunScript $notifySteps[0]) -match '\$\{\{') { '247: the notify script interpolates ${{ }} expressions instead of reading env' }
}

# The clippy and cargo test steps of ci.ps1's main body (its section 7), run with cargo, the step runner and the step log stubbed: the cargo calls and step-log lines they make.
$rustStepsText = ''
$i7 = $ciPs1.IndexOf('# 7. Rust')
$i8 = $ciPs1.IndexOf('# 8. Generated types.')
if ($i7 -ge 0 -and $i8 -gt $i7) { $rustStepsText = $ciPs1.Substring($i7, $i8 - $i7) }
# C24.20, C24.26, C24.27: the main body's block that works out the test run and this machine's share before any step, up to the line that decides whether the machine has work.
$testRunText = ''
$iRun = $ciPs1.IndexOf('# C24.20, C24.26, C24.27: the test run, worked out before any step')
$iWork = $ciPs1.IndexOf('$hasWork = ')
if ($iRun -ge 0 -and $iWork -gt $iRun) { $testRunText = $ciPs1.Substring($iRun, $iWork - $iRun) }
# C24.20: the JSON lines of a cargo test --no-run --workspace build of $Crates: one test executable per target cargo test runs, in crate order, with a dependency and other messages around them.
function Get-FakeTestBuildOut($Crates, [string[]]$Omit = @()) {
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add('{"reason":"compiler-artifact","package_id":"registry+https://github.com/rust-lang/crates.io-index#serde@1.0.230","manifest_path":"C:\\reg\\serde\\Cargo.toml","target":{"name":"serde","kind":["lib"]},"profile":{"test":false},"executable":null,"fresh":true}')
    $lines.Add('{"reason":"compiler-message","message":{"rendered":"warning: x"}}')
    foreach ($c in @($Crates)) {
        $manifest = Join-Path ([System.IO.Path]::GetFullPath((Join-Path $root $c.Dir))) 'Cargo.toml'
        foreach ($t in @(Get-TestableTargets $c)) {
            if ($Omit -ccontains "$($c.Name)/$($t.Name)") { continue }
            $o = [ordered]@{ reason = 'compiler-artifact'; package_id = "path+file:///ws/$($c.Dir.TrimEnd('/'))#$($c.Name)@0.1.0"; manifest_path = $manifest; target = [ordered]@{ name = $t.Name; kind = @($t.Kinds) }; profile = [ordered]@{ test = $true }; executable = (Join-Path $root "target/debug/deps/$($t.Name)-0123abcd.exe"); fresh = $false }
            $lines.Add((ConvertTo-Json -InputObject $o -Compress -Depth 5))
        }
    }
    $lines.Add('{"reason":"build-finished","success":true}')
    $lines -join "`n"
}
# $Lists maps a 'crate/target' pair to its --list --format terse names (default: its daily tests and other_test); $FailPairs may name 'cargo <args>' too; Lists record each --list call, Skips each binary's arguments, Envs the switch at each cargo call and test binary.
# $MachineNo and $MachineCount are -Machine and -Machines; $Times stands in for scripts/ci-test-times.json; the result's Shares holds the machine's share and the step log, Pre the logs of the test-run block.
function Invoke-RustSteps($Plan, [string]$RunMode, $Records, $Crates, [string]$FullWhy = '', [string[]]$Omit = @(), [string[]]$FailPairs = @(), [int]$BuildCode = 0, [hashtable]$Lists = @{}, [int]$MachineNo = 0, [int]$MachineCount = 0, $Times = $null, $ScanTable = $null, [switch]$SharesOnly) {
    if (-not $rustStepsText) { throw "ci.ps1 has no '# 7. Rust' to '# 8. Generated types.' section" }
    if (-not $testRunText) { throw "ci.ps1 has no test-run block before `$hasWork" }
    $shareOut = New-Object System.Collections.Generic.List[string]
    $calls = New-Object System.Collections.Generic.List[string]
    $logs = New-Object System.Collections.Generic.List[string]
    $listCalls = New-Object System.Collections.Generic.List[string]
    $skips = New-Object System.Collections.Generic.List[string]
    $envs = New-Object System.Collections.Generic.List[string]
    $switchOf = { if ($null -eq $env:SVAPNA_TESTS_FULL) { '<unset>' } else { "'$env:SVAPNA_TESTS_FULL'" } }
    $savedMode = $script:Mode
    $savedEnv = @($env:CARGO_MANIFEST_DIR, $env:CARGO_PKG_NAME)
    $script:Mode = $RunMode
    try {
        & {
            $Mode = $RunMode
            $plan = $Plan
            $records = @($Records)
            $crates = $Crates
            $fullWhy = $FullWhy
            $Machine = $MachineNo
            $Machines = $MachineCount
            # Synthetic crates hold none of the live static-scan targets, so only the listed pairs they have are scanned.
            $staticScans = $ScanTable
            if ($null -eq $staticScans -and $null -eq $crates) { $staticScans = $liveScans }
            elseif ($null -eq $staticScans) {
                $staticScans = @{}
                foreach ($k in @($liveScans.Keys)) { $cn, $tn = $k -split '/', 2; if (@($crates | Where-Object { $_.Name -ceq $cn -and @($_.Targets | Where-Object { $_.Name -ceq $tn -and @($_.Kinds) -ccontains 'test' }).Count }).Count) { $staticScans[$k] = $liveScans[$k] } }
            }
            $shared = $Machines -gt 1
            $testPaths = if ($fullWhy) { $null } else { @($records | Where-Object { -not $_.FormatOnly } | ForEach-Object { $_.Path }) }
            $dailyPaths = if ($null -eq $testPaths -or $null -eq $crates -or @($records | Where-Object { $_.Class -eq 'unclassified' }).Count -gt 0) { $null } else { $testPaths }
            function Write-Host { }
            function Add-StepLog($N, $S, $C, $W) { $logs.Add("$N | $S | $W") }
            function Select-Step($P, [string]$K, [string]$L) { if ($P[$K].Run) { return $true }; Add-StepLog $L 'skipped' $null $P[$K].Why; return $false }
            function Invoke-Step([string]$N, [scriptblock]$B, [switch]$KeepGoing) {
                $script:lastStepFailed = $false
                if ($N -cmatch '^test (\S+/\S+)( \(static scans: [^)]+\))?$') {
                    $p = $Matches[1]
                    $calls.Add("run $p [$env:CARGO_PKG_NAME] [$env:CARGO_MANIFEST_DIR]")
                    $skips.Add("$p :: $(@($runArgs) -join ' ')")
                    $envs.Add("run $p :: $(& $switchOf)")
                    if ($FailPairs -ccontains $p) {
                        $logs.Add("$N | failed | ")
                        if ($KeepGoing) { $script:lastStepFailed = $true; return }
                        Stop-Ci "step failed (exit code 101): $N"
                    }
                    return
                }
                $global:LASTEXITCODE = 0
                & $B
                if ($LASTEXITCODE -ne 0) { Stop-Ci "step failed (exit code $LASTEXITCODE): $N" }
            }
            # ci.ps1 assigns its own $times, which would hide $Times from the stub.
            $timesStub = $Times
            if ($null -ne $timesStub) { function Read-TestTimes([string]$Path) { if ($timesStub -is [string]) { throw $timesStub }; , $timesStub } }
            function cargo { $c = (@($args | ForEach-Object { "$_" } | Where-Object { $_ -ne '--' }) -join ' '); $calls.Add($c); $envs.Add("cargo $c :: $(& $switchOf)"); if ($FailPairs -ccontains "cargo $c") { $global:LASTEXITCODE = 101 } }
            function Get-ListedTests([string]$Pair, [string]$Exe, [string]$Dir) {
                $listCalls.Add($Pair)
                $calls.Add("list $Pair")
                $scanNames = if ($staticScans.ContainsKey($Pair)) { @($staticScans[$Pair] | ForEach-Object { "$_::scan_test" }) } else { @() }
                $names = if ($Lists.ContainsKey($Pair)) { $Lists[$Pair] } elseif ($dailyTests.ContainsKey($Pair)) { @($dailyTests[$Pair] | ForEach-Object { $_.Name }) + @('other_test') + $scanNames } else { @('other_test') + $scanNames }
                if ($names -is [int]) { Stop-Ci "the test list of $Pair failed (exit code $names), so its daily tests cannot be checked (C24.22)." }
                if (@($names).Count -eq 0) { Stop-Ci "the test list of $Pair holds no test, so its daily tests cannot be checked (C24.22)." }
                @($names)
            }
            function Invoke-NativeUtf8([string]$File, [string[]]$ArgumentList) {
                if (@($ArgumentList)[0] -ceq 'metadata') { return @{ Code = 1; Out = '' } }
                $calls.Add((@($ArgumentList) -join ' '))
                @{ Code = $BuildCode; Out = (Get-FakeTestBuildOut $crates $Omit) }
            }
            function Stop-Ci([string]$Message) { $logs.Add("stop | $Message"); throw "STOP-CI: $Message" }
            . ([scriptblock]::Create($testRunText))
            $shareOut.Add("share | $(if ($null -eq $share) { '<none>' } else { @($share) -join ',' })")
            $shareOut.Add("run | $(if ($null -eq $testRun) { '<none>' } else { @($testRun.Run) -join ',' })")
            if ($SharesOnly) { return }
            # As ci.ps1 does after the selection: a machine with no share stops before any build (C24.27).
            if ($shared -and $Machine -ne 1 -and -not ($null -ne $share -and @($share).Count -gt 0)) { $shareOut.Add('idle'); return }
            if ($shared -and $Machine -gt 1) { Set-MachinePlan $plan }
            . ([scriptblock]::Create($rustStepsText))
        } | Out-Null
    }
    catch { if ($_.Exception.Message -notmatch '^STOP-CI: ') { throw } }
    finally { $script:Mode = $savedMode; $env:CARGO_MANIFEST_DIR = $savedEnv[0]; $env:CARGO_PKG_NAME = $savedEnv[1] }
    [pscustomobject]@{ Calls = @($calls); Logs = @($logs); Lists = @($listCalls); Skips = @($skips); Envs = @($envs); Shares = @($shareOut) }
}
function Get-ClippyCalls($Run) { @($Run.Calls | Where-Object { $_ -cmatch '^clippy ' -and $_ -notmatch '--features devtools' }) }
function Get-TestCalls($Run) { @($Run.Calls | Where-Object { $_ -cmatch '^test( |$)' }) }
# C24.20: the 'crate/target' pairs whose test binary ran, in order.
function Get-RunPairs($Run) { @($Run.Calls | Where-Object { $_ -cmatch '^run \S+/\S+ \[' } | ForEach-Object { ($_ -split ' ')[1] }) }
function Get-RunCrates($Run) { (@(Get-RunPairs $Run | ForEach-Object { ($_ -split '/', 2)[0] } | Sort-Object -Unique) -join ' ') }
function Get-PFlags([string]$Call) { (@([regex]::Matches($Call, '(?:^|\s)-p\s+(\S+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object) -join ' ') }

Test-Case -ScriptCase 'T-P1.0-261/263/268/269 (unit)' 'hook mode runs no cargo test and plans no types check; its clippy names the changed crates and their dependents over every edge kind, or the workspace when everything is selected; the two flags change nothing; changed mode is unchanged (C24.13, C24.2, C24.2a)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    function Invoke-NativeUtf8 { @{ Code = 0; Out = $fakeMetadata } }
    $g = Get-WorkspaceCrates
    $script:cargoTargetDir = $null
    if ($null -eq $g) { 'Get-WorkspaceCrates rejected the synthetic metadata'; return }
    $savedFull = $env:SVAPNA_TESTS_FULL
    $savedHook = $env:SVAPNA_HOOK_FULL
    $savedMode = $script:Mode
    $savedApp = $script:AppBuild
    $flags = '--all-targets --locked -D warnings'
    try {
        $env:SVAPNA_TESTS_FULL = $null
        $env:SVAPNA_HOOK_FULL = $null
        $script:AppBuild = 'debug'
        $rows = @(
            @('263a agent', @(New-Rec 'crates/agent/src/lib.rs'), 'svapna-agent', $false),
            @('263b provider', @(New-Rec 'crates/provider/src/lib.rs'), 'svapna-agent svapna-provider', $false),
            @('263c tfix, a dev-dependency of provider', @(New-Rec 'crates/tfix/src/lib.rs'), 'svapna-agent svapna-provider tfix', $false),
            @('263d leaf, mid dev-depends on it', @(New-Rec 'crates/leaf/src/lib.rs'), 'leaf mid svapna-app', $false),
            @('263e app', @(New-Rec 'app/src-tauri/src/lib.rs'), 'svapna-app', $false),
            @('261b protocol', @(New-Rec 'crates/protocol/src/lib.rs'), 'svapna-agent svapna-app svapna-ipc svapna-protocol svapna-provider', $true),
            @('261h a path the retired tier covered', @(New-Rec 'crates/agent/src/workspace/a.rs'), 'svapna-agent', $false),
            @('261d/263f Cargo.lock', @(New-Rec 'Cargo.lock'), '*', $true),
            @('263g Rust file outside every crate', @(New-Rec 'crates/README.md'), '*', $false),
            @('263j formatting-only', @(New-Rec 'crates/agent/src/lib.rs' 'M' 'rustfmt'), '', $false),
            @('263j comment-only', @(New-Rec 'crates/agent/src/lib.rs' 'M' 'comments'), '', $false),
            @('263k ci.yml only', @(New-Rec '.github/workflows/ci.yml'), '', $false),
            @('261c generated types', @(New-Rec 'app/src/generated/X.ts'), '', $true)
        )
        foreach ($k in $rows) {
            $script:Mode = 'hook'
            $plan = Get-Plan (Get-Selection $k[1] $g) ''
            $r = Invoke-RustSteps $plan 'hook' $k[1] $g
            $cl = @(Get-ClippyCalls $r)
            if (@(Get-TestCalls $r).Count) { "261 $($k[0]): hook mode runs '$((Get-TestCalls $r) -join ' | ')'" }
            if ($plan['types'].Run) { "261 $($k[0]): hook mode plans the types check" }
            if ($k[2] -eq '') { if ($cl.Count) { "263 $($k[0]): hook clippy runs '$($cl -join ' | ')', expected none" } }
            elseif ($k[2] -eq '*') { if ($cl.Count -ne 1 -or $cl[0] -cne "clippy --workspace $flags") { "263 $($k[0]): hook clippy runs '$($cl -join ' | ')', expected one workspace call" } }
            elseif ($cl.Count -ne 1 -or $cl[0] -match '--workspace' -or (Get-PFlags $cl[0]) -cne $k[2] -or -not $cl[0].EndsWith(" $flags")) { "263 $($k[0]): hook clippy runs '$($cl -join ' | ')', expected one call with -p $($k[2]) and $flags" }
            if ($plan['rust'].Run -and @($r.Logs | Where-Object { $_ -ceq 'cargo test | skipped | hook mode: tests run in CI (C24.13)' }).Count -ne 1) { "261 $($k[0]): the hook does not log cargo test as left to CI: $($r.Logs -join ' / ')" }
            $script:Mode = 'changed'
            $cp = Get-Plan (Get-Selection $k[1] $g) ''
            try { $rc = Invoke-RustSteps $cp 'changed' $k[1] $g }
            catch { "269 $($k[0]): ci.ps1's Rust steps threw: $($_.Exception.Message)"; continue }
            $cc = @(Get-ClippyCalls $rc)
            if ($cp['rust'].Run) {
                if ($cc.Count -ne 1 -or $cc[0] -cne "clippy --workspace $flags") { "269 $($k[0]): changed-mode clippy runs '$($cc -join ' | ')', expected one workspace call" }
                $tc = @(Get-TestCalls $rc)
                $wantCrates = if ($k[2] -eq '*') { (@($g | ForEach-Object { $_.Name } | Sort-Object) -join ' ') } else { (@($k[2] -split ' ' | Sort-Object) -join ' ') }
                if ($tc.Count -ne 1 -or $tc[0] -cne 'test --no-run --workspace --locked --message-format=json-render-diagnostics') { "269 $($k[0]): changed mode builds '$($tc -join ' | ')', expected one cargo test --no-run --workspace build (C24.20)" }
                if ((Get-RunCrates $rc) -cne $wantCrates) { "269 $($k[0]): changed mode runs the test binaries of '$(Get-RunCrates $rc)', expected '$wantCrates'" }
            }
            elseif ($cc.Count -or @(Get-TestCalls $rc).Count) { "269 $($k[0]): changed mode runs '$($rc.Calls -join ' | ')'" }
            if ($cp['types'].Run -ne $k[3]) { "269 $($k[0]): changed mode types=$($cp['types'].Run), expected $($k[3])" }
        }
        $script:Mode = 'hook'
        foreach ($f in @(@('261e diff fails', $null, 'fail closed'), @('261f no cargo metadata', $null, ''))) {
            $plan = if ($f[2]) { Get-Plan $null $f[2] } else { Get-Plan (Get-Selection @(New-Rec 'crates/agent/src/lib.rs') $null) '' }
            $r = Invoke-RustSteps $plan 'hook' @(New-Rec 'crates/agent/src/lib.rs') $null $f[2]
            $cl = @(Get-ClippyCalls $r)
            if ($cl.Count -ne 1 -or $cl[0] -cne "clippy --workspace $flags") { "263 $($f[0]): hook clippy runs '$($cl -join ' | ')', expected one workspace call" }
            if (@(Get-TestCalls $r).Count -or $plan['types'].Run) { "261 $($f[0]): hook mode runs a test or plans the types check" }
        }
        foreach ($recs in @(@(New-Rec 'crates/agent/src/lib.rs'), @(New-Rec 'Cargo.lock'))) {
            $seen = @()
            foreach ($env2 in @(@($null, $null), @('1', $null), @($null, '1'), @('1', '1'))) {
                $env:SVAPNA_HOOK_FULL = $env2[0]
                $env:SVAPNA_TESTS_FULL = $env2[1]
                $plan = Get-Plan (Get-Selection $recs $g) ''
                $r = Invoke-RustSteps $plan 'hook' $recs $g
                $seen += "$(Get-PlanRuns $plan) :: $($r.Calls -join ' | ') :: $($r.Logs -join ' | ')"
                if (@(Get-TestCalls $r).Count) { "268 $($recs[0].Path): the hook runs cargo test with SVAPNA_HOOK_FULL='$($env2[0])' SVAPNA_TESTS_FULL='$($env2[1])'" }
            }
            if (@($seen | Sort-Object -Unique).Count -ne 1) { "268 $($recs[0].Path): SVAPNA_HOOK_FULL or SVAPNA_TESTS_FULL changes the hook: $($seen -join ' <> ')" }
        }
    }
    finally {
        $env:SVAPNA_TESTS_FULL = $savedFull
        $env:SVAPNA_HOOK_FULL = $savedHook
        $script:Mode = $savedMode
        $script:AppBuild = $savedApp
    }
}

Test-Case -ScriptCase 'T-P1.0-262 (unit)' 'hook mode keeps every other check changed mode selects: fmt, the lint policy, fixtures, static, Prettier, the frontend checks with Vitest, clippy and devtools clippy (C24.13, Q21)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $savedMode = $script:Mode
    $savedApp = $script:AppBuild
    $keys = @('lint', 'fixtures', 'static', 'prettier', 'frontend', 'vite', 'fmt', 'rust', 'devtools')
    $show = { param($p) (@($keys | Where-Object { $p[$_].Run }) -join ',') + ' test=' + ((@($p['clippyCrates']) | Sort-Object) -join '+') }
    try {
        $script:AppBuild = 'debug'
        $inputs = @(
            @('a crate', @(New-Rec 'crates/d/src/lib.rs'), ''),
            @('frontend', @(New-Rec 'app/src/main.tsx'), ''),
            @('docs only', @(New-Rec 'docs/x.md'), ''),
            @('a fixture', @(New-Rec 'crates/d/tests/fixtures/x.json'), ''),
            @('comment-only', @(New-Rec 'crates/d/src/lib.rs' 'M' 'comments'), ''),
            @('fail closed', $null, 'fail closed')
        )
        foreach ($k in $inputs) {
            $script:Mode = 'changed'
            $c = if ($k[2]) { Get-Plan $null $k[2] } else { Get-Plan (Get-Selection $k[1] $synthCrates) '' }
            $script:Mode = 'hook'
            $h = if ($k[2]) { Get-Plan $null $k[2] } else { Get-Plan (Get-Selection $k[1] $synthCrates) '' }
            if ((& $show $h) -cne (& $show $c)) { "$($k[0]): hook runs '$(& $show $h)', changed mode '$(& $show $c)'" }
            foreach ($off in @('types', 'pnpm', 'audit', 'deny', 'app')) { if ($h[$off].Run) { "$($k[0]): hook mode runs $off" } }
        }
        $script:Mode = 'hook'
        $h = Get-Plan (Get-Selection @(New-Rec 'app/src/main.tsx') $synthCrates) ''
        if (-not $h['frontend'].Run -or -not $h['vite'].Run -or $h['rust'].Run) { 'b: a frontend change in hook mode does not run the frontend checks with Vitest, or runs clippy (Q21)' }
    }
    finally {
        $script:Mode = $savedMode
        $script:AppBuild = $savedApp
    }
}

Test-Case -ScriptCase 'T-P1.0-271 (unit)' 'files under .github/, .githooks/ and scripts/ are class ci, matched case-sensitively; workspace-wide keeps the root Rust and git config; the root manifest and the lock file are class dependencies (C24.14, C24.19, Q26)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $table = @(
        @('.github/workflows/ci.yml', 'ci'), @('.github/CODEOWNERS', 'ci'), @('.githooks/pre-push', 'ci'), @('.githooks/lib.sh', 'ci'),
        @('scripts/ci.ps1', 'ci'), @('scripts/tests/static.ps1', 'ci'), @('scripts/harness-note.txt', 'ci'), @('scripts/package-lock.json', 'ci'),
        @('scripts/check-lint-policy.ps1', 'ci'), @('scripts/check-fixtures.ps1', 'ci'), @('scripts/gen-types.ps1', 'ci'),
        @('Cargo.toml', 'dependencies'), @('Cargo.lock', 'dependencies'), @('deny.toml', 'workspace-wide'), @('rust-toolchain.toml', 'workspace-wide'),
        @('rustfmt.toml', 'workspace-wide'), @('clippy.toml', 'workspace-wide'), @('.cargo/config.toml', 'workspace-wide'), @('.gitattributes', 'workspace-wide'),
        @('scriptsx/a.ps1', 'unclassified'), @('.githubx/a.yml', 'unclassified'), @('Scripts/ci.ps1', 'unclassified'), @('.GitHub/workflows/ci.yml', 'unclassified'),
        @('scripts', 'unclassified'), @('.github', 'unclassified'),
        @('crates/agent/scripts/a.ps1', 'Rust'), @('app/scripts/a.js', 'frontend'), @('docs/scripts/a.md', 'docs')
    )
    foreach ($row in $table) {
        $got = Get-PathClass $row[0]
        if ($got -cne $row[1]) { "$($row[0]): class '$got', expected '$($row[1])'" }
    }
}

Test-Case -ScriptCase 'T-P1.0-272..274 (unit)' 'a ci change runs the static checks only, the three named scripts add their own check (no types check in hook mode), and mixed changes add the other files'' plans (C24.14, C24.13, C24.2, Q25, Q27, Q28)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $savedMode = $script:Mode
    $savedApp = $script:AppBuild
    $all = 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite'
    try {
        $script:AppBuild = 'debug'
        foreach ($m in @('changed', 'hook')) {
            $script:Mode = $m
            $cases = @(
                @('272 ci.yml', @(New-Rec '.github/workflows/ci.yml'), '', ''),
                @('272 pre-push', @(New-Rec '.githooks/pre-push'), '', ''),
                @('272 ci.ps1', @(New-Rec 'scripts/ci.ps1'), '', ''),
                @('272 static.ps1', @(New-Rec 'scripts/tests/static.ps1'), '', ''),
                @('273a the lint policy script', @(New-Rec 'scripts/check-lint-policy.ps1'), 'lint', 'lint'),
                @('273b the fixture script', @(New-Rec 'scripts/check-fixtures.ps1'), '', ''),
                @('273c the type generator', @(New-Rec 'scripts/gen-types.ps1'), 'types', ''),
                @('273d a near miss: .bak', @(New-Rec 'scripts/check-lint-policy.ps1.bak'), '', ''),
                @('273d a near miss: another folder', @(New-Rec 'scripts/tests/check-fixtures.ps1'), '', ''),
                @('273d a near miss: case', @(New-Rec 'scripts/Gen-Types.ps1'), '', ''),
                @('273e another loaded script', @(New-Rec 'scripts/common.ps1'), '', ''),
                @('274a ci.yml plus a crate', @((New-Rec '.github/workflows/ci.yml'), (New-Rec 'crates/d/src/lib.rs')), 'fmt,lint,rust,vite test=d', 'fmt,lint,rust,vite test=d'),
                @('274b ci.ps1 plus Cargo.lock', @((New-Rec 'scripts/ci.ps1'), (New-Rec 'Cargo.lock')), $all, 'devtools,fmt,frontend,lint,npm,prettier,rust,vite'),
                @('274c ci.ps1 plus docs', @((New-Rec 'scripts/ci.ps1'), (New-Rec 'docs/note.md')), '', ''),
                @('274d ci.ps1 plus an unclassified file', @((New-Rec 'scripts/ci.ps1'), (New-Rec 'NOTES.txt' 'A')), $all, 'devtools,fmt,frontend,lint,npm,prettier,rust,vite'),
                @('274e gen-types plus a comment-only change', @((New-Rec 'scripts/gen-types.ps1'), (New-Rec 'crates/d/src/lib.rs' 'M' 'comments')), 'fmt,lint,types', 'fmt,lint')
            )
            foreach ($k in $cases) {
                $plan = Get-Plan (Get-Selection $k[1] $synthCrates) ''
                $want = if ($m -eq 'changed') { $k[2] } else { $k[3] }
                if ((Get-PlanRuns $plan) -cne $want) { "${m}: $($k[0]): plan runs '$(Get-PlanRuns $plan)', expected '$want'" }
                if (-not $plan['static'].Run) { "${m}: $($k[0]): the static checks do not run" }
                $wantFix = $k[0] -match '273b|274b|274d'
                if ($plan['fixtures'].Run -ne $wantFix) { "${m}: $($k[0]): the fixture check runs=$($plan['fixtures'].Run), expected $wantFix" }
            }
        }
        $script:Mode = 'changed'
        $script:AppBuild = 'release'
        $plan = Get-Plan (Get-Selection @(New-Rec 'scripts/ci.ps1') $synthCrates) ''
        if (-not $plan['app'].Run -or $plan['rust'].Run) { '272: with -AppBuild release a ci change does not build the app, or runs clippy (T-P1.0-149)' }
        $script:AppBuild = 'debug'
        foreach ($p in @('.github/workflows/ci.yml', 'scripts/ci.ps1')) {
            $s = Get-Selection @(New-Rec $p) $synthCrates
            if ($s.TestScopes.Count -or @($s.ClippyCrates).Count -or $null -ne $s.TestAll) { "272 ${p}: selects crates or tests everything" }
        }
    }
    finally {
        $script:Mode = $savedMode
        $script:AppBuild = $savedApp
    }
}

# --- Less test work per pull request (11 Dec 2026): T-P1.0-294 to 351 in docs/specs/p1.0-bootstrap-tests.md, on ci.ps1's own functions.
if (-not (Test-Path variable:script:Mode)) { $script:Mode = 'changed' }
if (-not (Test-Path variable:script:AppBuild)) { $script:AppBuild = 'debug' }

function New-WTarget([string]$Name, [string]$Kind, [string]$Src) { @{ Name = $Name; Kinds = @($Kind); SrcPath = $Src; Test = $true; RequiredFeatures = @(); Doctest = $false } }
# Tree W of the tests doc: a (lib, bin, build script, t1, t2, t3, helper spy), b (depends on a; lib, t1, u) and c (lib, v).
function New-WCrates {
    @(
        @{ Name = 'a'; Dir = 'crates/a/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @((New-WTarget 'a' 'lib' 'crates/a/src/lib.rs'), (New-WTarget 'a' 'bin' 'crates/a/src/main.rs'), (New-WTarget 'build-script-build' 'custom-build' 'crates/a/build.rs'), (New-WTarget 't1' 'test' 'crates/a/tests/t1.rs'), (New-WTarget 't2' 'test' 'crates/a/tests/t2/main.rs'), (New-WTarget 't3' 'test' 'crates/a/tests/t3/main.rs'), (New-WTarget 'spy' 'test' 'crates/a/tests/spy.rs')) },
        @{ Name = 'b'; Dir = 'crates/b/'; Edition = '2024'; Deps = @('a'); NormalDeps = @('a'); Targets = @((New-WTarget 'b' 'lib' 'crates/b/src/lib.rs'), (New-WTarget 't1' 'test' 'crates/b/tests/t1/main.rs'), (New-WTarget 'u' 'test' 'crates/b/tests/u.rs')) },
        @{ Name = 'c'; Dir = 'crates/c/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @((New-WTarget 'c' 'lib' 'crates/c/src/lib.rs'), (New-WTarget 'v' 'test' 'crates/c/tests/v.rs')) }
    )
}
function New-WFiles {
    $f = @{}
    foreach ($p in @('crates/a/src/lib.rs', 'crates/a/src/main.rs', 'crates/a/build.rs', 'crates/a/tests/t1.rs', 'crates/a/tests/t3/main.rs', 'crates/a/tests/spy.rs', 'crates/a/tests/t2/h.rs', 'crates/b/src/lib.rs', 'crates/b/tests/t1/main.rs', 'crates/b/tests/u.rs', 'crates/c/src/lib.rs', 'crates/c/tests/v.rs')) { $f[$p] = "//! W.`n" }
    $f['crates/a/tests/t2/main.rs'] = "mod h;`n"
    $f
}
function New-FileReader($Files, [string]$ThrowFor = '') {
    { param([string]$P) if ($ThrowFor -and $P -ceq $ThrowFor) { throw "cannot read $P" }; if ($Files.ContainsKey($P)) { [string]$Files[$P] } else { $null } }.GetNewClosure()
}
# Changes are 'path' or 'path:status'; returns @{ Map; Sel; Text = 'whole=<crates> pairs=<pairs>' }.
function Get-WSelection($Files, [string[]]$Changes, $Crates = $null, $Helpers = @{ 'a' = @('spy') }, $Scanners = @{}, [string]$ThrowFor = '') {
    if ($null -eq $Crates) { $Crates = New-WCrates }
    $map = Get-TestFileMap $Crates (New-FileReader $Files $ThrowFor) $Helpers $Scanners
    $recs = @($Changes | ForEach-Object { $x = $_ -split ':'; if ($x.Count -gt 1) { New-Rec $x[0] $x[1] } else { New-Rec $x[0] } })
    $sel = Get-Selection $recs $Crates $map @{ Lock = $null; RootManifestMembersOnly = $false }
    @{ Map = $map; Sel = $sel; Text = (Get-SelText $sel) }
}
# C24.26: the crates a selection runs whole ('all'), the crates it runs only the library and binary targets of ('unit'), its pairs and whether the static scans run.
function Get-WholeCrates($Sel) { @(@($Sel.TestScopes.Keys) | Where-Object { $Sel.TestScopes[$_] -ceq 'all' } | Sort-Object) }
function Get-UnitCrates($Sel) { @(@($Sel.TestScopes.Keys) | Where-Object { $Sel.TestScopes[$_] -ceq 'unit' } | Sort-Object) }
function Get-ScopeText($Sel) { "whole=$((Get-WholeCrates $Sel) -join '+') unit=$((Get-UnitCrates $Sel) -join '+')" }
function Get-SelText($Sel) { "whole=$((Get-WholeCrates $Sel) -join '+') unit=$((Get-UnitCrates $Sel) -join '+') pairs=$((@($Sel.TestPairs) | Sort-Object) -join ',')" }
# $Whole lists a crate made whole and its dependents, as before C24.26: a listed crate that depends on another listed one now runs its unit targets only (T-P1.0-393, Q61).
function Test-Sel($Got, [string[]]$Whole, [string[]]$Pairs, [string]$Label, $Crates = $null) {
    if ($null -eq $Crates) { $Crates = New-WCrates }
    $list = @($Whole | Where-Object { $_ })
    $unit = @($list | Where-Object { $n = $_; @($list | Where-Object { $_ -cne $n -and (@(Get-WithDependents @($_) $Crates) -ccontains $n) }).Count -gt 0 } | Sort-Object)
    $all = @($list | Where-Object { $unit -cnotcontains $_ } | Sort-Object)
    $want = "whole=$($all -join '+') unit=$($unit -join '+') pairs=$((@($Pairs | Where-Object { $_ }) | Sort-Object) -join ',')"
    if ($Got.Text -cne $want) { "${Label}: $($Got.Text), expected $want" }
}

# The live workspace: crates from cargo metadata, files from disk (cached) under an overlay of added, changed ($null: deleted) files.
$script:liveTextCache = @{}
$script:liveCratesCache = $null
$script:liveMapCache = $null
function Get-LiveCrates {
    Add-ScriptCaseRead 'Cargo.toml'
    if ($null -eq $script:liveCratesCache) { $script:liveCratesCache = Get-WorkspaceCrates }
    if ($null -eq $script:liveCratesCache) { throw 'cargo metadata failed, so the live workspace cannot be read' }
    , $script:liveCratesCache
}
function New-LiveReader([hashtable]$Overlay = @{}) {
    Add-ScriptCaseRead 'crates'
    $cache = $script:liveTextCache
    $rootDir = $root
    { param([string]$P) if ($Overlay.ContainsKey($P)) { return $Overlay[$P] }; if (-not $cache.ContainsKey($P)) { $full = Join-Path $rootDir $P; $cache[$P] = if (Test-Path -LiteralPath $full -PathType Leaf) { [System.IO.File]::ReadAllText($full) } else { $null } }; $cache[$P] }.GetNewClosure()
}
function Get-LiveMap([hashtable]$Overlay = @{}, $Crates = $null) {
    if ($Overlay.Count -eq 0 -and $null -eq $Crates) {
        if ($null -eq $script:liveMapCache) { $script:liveMapCache = Get-TestFileMap (Get-LiveCrates) (New-LiveReader) $liveHelpers $liveScanners }
        return $script:liveMapCache
    }
    if ($null -eq $Crates) { $Crates = Get-LiveCrates }
    Get-TestFileMap $Crates (New-LiveReader $Overlay) $liveHelpers $liveScanners
}
# Records are New-Rec results; returns Get-Selection's result on the live workspace.
function Get-LiveSelection($Records, [hashtable]$Overlay = @{}, $Crates = $null, $Deps = $null) {
    $map = Get-LiveMap $Overlay $Crates
    if ($null -eq $Crates) { $Crates = Get-LiveCrates }
    if ($null -eq $Deps) { $Deps = @{ Lock = $null; RootManifestMembersOnly = $false } }
    Get-Selection @($Records) $Crates $map $Deps $liveHeavy
}
function Get-Reach($Map, [string]$Path) { @(@($Map['Reach'][$Path]) | Where-Object { $_ } | ForEach-Object { "$($_.Crate)/$($_.Target)" } | Sort-Object) }
function Get-LiveP2_3File {
    $dir = Join-Path $root 'crates/agent/tests/p2_3'
    if (-not (Test-Path -LiteralPath $dir -PathType Container)) { return $null }
    $map = Get-LiveMap
    foreach ($f in @(Get-ChildItem -LiteralPath $dir -Filter '*.rs' -File | Sort-Object Name)) {
        if ($f.Name -ceq 'main.rs') { continue }
        $p = "crates/agent/tests/p2_3/$($f.Name)"
        if ((@(Get-Reach $map $p) -join ',') -ceq 'svapna-agent/p2_3') { return $p }
    }
    $null
}
function Get-ProviderRuns($Sel, [string]$Target) { ((Get-WholeCrates $Sel) -ccontains 'svapna-provider') -or (@($Sel.TestPairs) -ccontains "svapna-provider/$Target") }

Test-Case -ScriptCase 'T-P1.0-294/297 (unit)' 'the base is HEAD^1 only for GitHub''s merge of the passed head: two parents, the second the head; any other shape, no head or no parents uses the passed base, with a reason; only changed mode chooses (C24.17)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $b0 = 'b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0'; $b1 = 'b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1'
    $h = '1111111111111111111111111111111111111111'; $h2 = '2222222222222222222222222222222222222222'; $k = '3333333333333333333333333333333333333333'
    $rows = @(
        @('294a M', $h, @($b1, $h), $b1),
        @('294b M2, the second parent is not the head', $h, @($b1, $h2), $b0),
        @('294c M3, an octopus merge', $h, @($b1, $h, $k), $b0),
        @('294d M4, the parents swapped', $h, @($h, $b1), $b0),
        @('294e HEAD is the head, no merge', $h, @($b1), $b0),
        @('294f no head passed', '', @($b1, $h), $b0),
        @('297a no parents (a shallow clone)', $h, @(), $b0)
    )
    foreach ($r in $rows) {
        $got = Get-RealBase $b0 $r[1] $r[2]
        if ($got.Sha -cne $r[3]) { "$($r[0]): base $($got.Sha), expected $($r[3])" }
        if (-not $got.Why) { "$($r[0]): no reason given" }
        if ($r[3] -ceq $b1 -and $got.Why -notmatch 'HEAD\^1') { "$($r[0]): the reason '$($got.Why)' does not name HEAD^1" }
        if ($r[3] -ceq $b0 -and $got.Why -notmatch 'passed base') { "$($r[0]): the reason '$($got.Why)' does not say the passed base is used" }
    }
    # 294g, 341: only changed mode calls Get-RealBase; hook, full and advisories mode keep their own base.
    $calls = @($ciAst.FindAll({ param($a) $a -is [System.Management.Automation.Language.CommandAst] -and $a.GetCommandName() -ceq 'Get-RealBase' }, $true))
    if ($calls.Count -ne 1) { "ci.ps1 calls Get-RealBase $($calls.Count) times, expected once" }
    foreach ($c in $calls) {
        $p = $c.Parent
        $guarded = $false
        while ($null -ne $p) {
            if ($p -is [System.Management.Automation.Language.IfStatementAst] -and @($p.Clauses | Where-Object { @("`$Mode -eq 'changed'", "`$Mode -eq 'changed' -or `$Mode -eq 'select'") -ccontains $_.Item1.Extent.Text }).Count) { $guarded = $true }
            $p = $p.Parent
        }
        if (-not $guarded) { '294g: Get-RealBase is called outside an if ($Mode -eq ''changed'') block' }
    }
    if ($ciPs1 -notmatch '\$headSha = \$hr\.Out\.Trim\(\)' -or $ciPs1 -notmatch "rev-list', '--parents', '-n', '1', 'HEAD'") { '297: ci.ps1 does not read the head commit and HEAD''s parents from git' }
}

Test-Case -ScriptCase 'T-P1.0-296 (static)' 'the pull request step passes base.sha as -Base and head.sha as -Head, and the checkout fetches full history (C24.17)' {
    $check = {
        param([string]$Yaml)
        $steps = @(Get-WorkflowSteps $Yaml | Where-Object { $_.Job -eq 'machine' })
        $pr = @($steps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' -and $_.Text -match '-Mode changed\b' })
        if ($pr.Count -ne 1) { 'no single pull request ci.ps1 step'; return }
        $t = $pr[0].Text
        foreach ($k in @(@('Base', 'github\.event\.pull_request\.base\.sha'), @('Head', 'github\.event\.pull_request\.head\.sha'))) {
            $m = [regex]::Match($t, "-$($k[0])\s+(%(\w+)%|\`$env:(\w+)|\`$\{\{[^}]+\}\})")
            if (-not $m.Success) { "the pull request step passes no -$($k[0])"; continue }
            $var = if ($m.Groups[2].Success) { $m.Groups[2].Value } elseif ($m.Groups[3].Success) { $m.Groups[3].Value } else { '' }
            $src = if ($var) { [regex]::Match($t, "(?m)^\s+${var}:\s*(.+?)\s*$").Groups[1].Value } else { $m.Value }
            if ($src -notmatch $k[1]) { "-$($k[0]) comes from '$src'" }
        }
        $co = @($steps | Where-Object { $_.Uses -like 'actions/checkout@*' })
        if ($co.Count -ne 1 -or $co[0].Text -notmatch '(?m)^\s+fetch-depth:\s*0\s*$') { 'the checkout does not fetch full history, so HEAD^1 or the passed base may be missing' }
    }
    $problems = @(& $check $ciYml)
    $problems
    if ($problems.Count) { return }
    foreach ($bad in @(
            @('no -Head', $ciYml.Replace(' -Head %CI_HEAD%', '')),
            @('-Head from the base', $ciYml.Replace('CI_HEAD: ${{ github.event.pull_request.head.sha }}', 'CI_HEAD: ${{ github.event.pull_request.base.sha }}')),
            @('a checkout of depth 1', [regex]::Replace($ciYml, 'fetch-depth:\s*0', 'fetch-depth: 1')))) {
        if ($bad[1] -ceq $ciYml) { "self-test: the sample '$($bad[0])' changed nothing"; continue }
        if (@(& $check $bad[1]).Count -eq 0) { "self-test: the check misses $($bad[0])" }
    }
}

Test-Case 'T-P1.0-298 (unit)' 'a test file is a .rs file under a workspace crate''s tests/ folder; other files there and elsewhere change their crate; paths outside every crate are as before (C24.18)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $crates = Get-LiveCrates
    foreach ($row in @(
            @('crates/agent/tests/p2_3/b_run.rs', $true), @('crates/policy/tests/a1_golden/fixtures.rs', $true), @('app/src-tauri/tests/relay.rs', $true),
            @('crates/agent/tests/fixtures/prompt_v4/system-v3.md', $false, 'whole'), @('crates/provider/tests/a2/fixtures/synthetic-decide-401.json', $false, 'svapna-provider/a2'),
            @('crates/agent/src/tests/x.rs', $false, 'unit'), @('crates/agent/fixtures/tests/x.rs', $false, 'unit'), @('crates/ipc/src/tests/x.rs', $false, 'whole'))) {
        $c = Find-Crate $row[0] $crates
        if ($null -eq $c) { "$($row[0]): no crate"; continue }
        if ((Test-TestFilePath $row[0] $c) -ne $row[1]) { "$($row[0]): test file = $(-not $row[1]), expected $($row[1])" }
        if (-not $row[1]) {
            # C24.26: a non-.rs file in tests/<target>/ selects that target, elsewhere under tests/ its crate whole; a source file changes its crate, heavy ones running their unit targets.
            $sel = Get-LiveSelection @(New-Rec $row[0] 'A')
            $got = if ((Get-WholeCrates $sel) -ccontains $c.Name) { 'whole' } elseif ((Get-UnitCrates $sel) -ccontains $c.Name) { 'unit' } elseif (@($sel.TestPairs) -ccontains $row[2]) { $row[2] } else { 'nothing' }
            if ($got -cne $row[2]) { "$($row[0]): $($c.Name) runs $got, expected $($row[2]) (C24.26)" }
        }
    }
    $sel = Get-LiveSelection @(New-Rec 'crates/nope/tests/x.rs' 'A')
    if ($null -eq $sel.TestAll) { 'crates/nope/tests/x.rs (no member): not every crate is tested, as before C24.18' }
    if ((Get-PathClass 'tests/x.rs') -cne 'unclassified') { 'tests/x.rs at the root is not unclassified' }
}

Test-Case 'T-P1.0-299..304 (unit)' 'the module walk: every target kind from its src_path; mod in mod-rs and other files; both candidates; #[path] files are mod-rs and resolve from the holder''s folder in every attribute form (C24.18)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $k = 'crates/a/tests/k.rs'
    foreach ($row in @(@('lib', 'crates/a/src/lib.rs', '#[path = "../tests/k.rs"] mod k;', @('a', 'b'), @()), @('bin', 'crates/a/src/main.rs', '#[path = "../tests/k.rs"] mod k;', @('a', 'b'), @()),
            @('build script', 'crates/a/build.rs', '#[path = "tests/k.rs"] mod k;', @('a', 'b'), @()), @('t1', 'crates/a/tests/t1.rs', 'mod k;', @(), @('a/t1')))) {
        $f = New-WFiles
        $f[$k] = "//! k.`n"
        $f[$row[1]] = "$($row[2])`n"
        Test-Sel (Get-WSelection $f @($k)) $row[3] $row[4] "299 $($row[0])"
    }
    $crates = New-WCrates
    $crates[0].Targets += @(New-WTarget 'run' 'test' 'crates/a/tests/other/run.rs')
    $f = New-WFiles
    $f['crates/a/tests/other/run.rs'] = "mod k2;`n"
    $f['crates/a/tests/other/k2.rs'] = "//! k2.`n"
    Test-Sel (Get-WSelection $f @('crates/a/tests/other/k2.rs') $crates) @() @('a/run') '299 a custom src_path'
    $f = New-WFiles
    $f['crates/a/tests/t2/main.rs'] = "mod h;`nmod g;`n"
    $f['crates/a/tests/t2/g/mod.rs'] = "mod k;`n"
    $f['crates/a/tests/t2/g/k.rs'] = "//! k.`n"
    $f['crates/a/tests/t2/g/g/k.rs'] = "//! not reached.`n"
    $files = @((Get-TargetFiles 'crates/a/tests/t2/main.rs' (New-FileReader $f)).Files)
    foreach ($p in @('crates/a/tests/t2/h.rs', 'crates/a/tests/t2/g/mod.rs', 'crates/a/tests/t2/g/k.rs')) { if ($files -cnotcontains $p) { "300: $p is not reached" } }
    if ($files -ccontains 'crates/a/tests/t2/g/g/k.rs') { '300: mod k in g/mod.rs resolved to g/g/k.rs' }
    $live = Get-LiveMap
    foreach ($row in @(@('crates/daemon/tests/perf_common/mod.rs', 'svapna-daemon/perf_z5'), @('crates/ipc/tests/perf_script/mod.rs', 'svapna-ipc/perf_lines'))) {
        if (@(Get-Reach $live $row[0]) -cnotcontains $row[1]) { "300 live: $($row[0]) is not reached by $($row[1])" }
    }
    $f = New-WFiles
    $f['crates/a/tests/t2/h.rs'] = "mod k;`n"
    $f['crates/a/tests/t2/h/k.rs'] = "//! k.`n"
    $f['crates/a/tests/t2/k.rs'] = "//! beside.`n"
    $w = Get-WSelection $f @('crates/a/tests/t2/h/k.rs')
    Test-Sel $w @() @('a/t2') '301 h/k.rs'
    Test-Sel (Get-WSelection $f @('crates/a/tests/t2/k.rs')) @('a', 'b') @() '301 k.rs beside h.rs is reached by no target'
    foreach ($v in @(@('302a h.rs only', @('crates/a/tests/t2/h.rs')), @('302b h/mod.rs only', @('crates/a/tests/t2/h/mod.rs')), @('302c both', @('crates/a/tests/t2/h.rs', 'crates/a/tests/t2/h/mod.rs')))) {
        $f = New-WFiles
        $f.Remove('crates/a/tests/t2/h.rs')
        foreach ($p in $v[1]) { $f[$p] = "//! h.`n" }
        foreach ($p in $v[1]) {
            $w = Get-WSelection $f @($p)
            if (@($w.Map.Unmappable).Count) { "$($v[0]): unmappable: $(@($w.Map.Unmappable) -join '; ')" }
            if (@($w.Sel.TestPairs) -cnotcontains 'a/t2' -and (Get-WholeCrates $w.Sel) -cnotcontains 'a') { "$($v[0]) ${p}: t2 does not run ($($w.Text))" }
        }
    }
    $f = New-WFiles
    $f['crates/a/tests/t3/main.rs'] = "mod f;`n"
    $f['crates/a/tests/t1.rs'] = "#[path = `"t3/f.rs`"]`nmod f;`n"
    $f['crates/a/tests/t3/f.rs'] = "mod g;`n"
    $f['crates/a/tests/t3/f/g.rs'] = "//! g under f.`n"
    $f['crates/a/tests/t3/g.rs'] = "//! g beside f.`n"
    Test-Sel (Get-WSelection $f @('crates/a/tests/t3/f/g.rs')) @() @('a/t3') '303 t3/f/g.rs'
    Test-Sel (Get-WSelection $f @('crates/a/tests/t3/g.rs')) @() @('a/t1') '303 t3/g.rs (f.rs through #[path] is mod-rs)'
    $lab = @(Get-Reach $live 'crates/agent/tests/p1_4/lab.rs')
    foreach ($t in @('svapna-agent/p1_4', 'svapna-agent/perf_probe')) { if ($lab -cnotcontains $t) { "303 live: crates/agent/tests/p1_4/lab.rs is not reached by $t" } }
    if ((@(Get-Reach $live 'crates/agent/tests/p1_4/lab_cases.rs') -join ',') -cne 'svapna-agent/p1_4,svapna-agent/p2_3') { "304 live: lab_cases.rs is reached by '$(@(Get-Reach $live 'crates/agent/tests/p1_4/lab_cases.rs') -join ', ')', expected agent p1_4 and p2_3" }
    foreach ($form in @('#[path="x.rs"] mod y;', "#[path = `"x.rs`"]`n#[expect(dead_code, reason = `"seed`")]`nmod y;", '#[path = "x.rs"] pub mod y;', '#[path = "x.rs"] pub(crate) mod y;')) {
        $f = New-WFiles
        $f['crates/a/tests/t1.rs'] = "$form`n"
        $f['crates/a/tests/x.rs'] = "//! x.`n"
        $f['crates/a/tests/y.rs'] = "//! y.`n"
        $r = Get-TargetFiles 'crates/a/tests/t1.rs' (New-FileReader $f)
        if ($r.Error -or @($r.Files) -cnotcontains 'crates/a/tests/x.rs' -or @($r.Files) -ccontains 'crates/a/tests/y.rs') { "304 '$($form.Replace("`n", ' '))': reaches '$(@($r.Files) -join ', ')' $($r.Error)" }
    }
}

Test-Case 'T-P1.0-305..307 (unit)' '#[path] may leave the crate and selects pairs in any crate; include!, include_str! and include_bytes! reach their file; a match in a comment or string only adds files (C24.18, Q38)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $live = Get-LiveMap
    if (@($live.Unmappable).Count) { "305: the live tree has unmappable targets: $(@($live.Unmappable) -join '; ')" }
    $sel = Get-LiveSelection @(New-Rec 'crates/agent/tests/p2_2/h.rs')
    $want = @('svapna-agent/a3', 'svapna-agent/catch_up', 'svapna-agent/i187', 'svapna-agent/i304', 'svapna-agent/o2', 'svapna-agent/o3', 'svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-agent/perf_probe', 'svapna-agent/perf_same', 'svapna-daemon/p2_2', 'svapna-daemon/perf_log', 'svapna-policy/a1') | Sort-Object
    if ((@($sel.TestPairs) -join ',') -cne ($want -join ',') -or @(Get-WholeCrates $sel).Count) { "305: crates/agent/tests/p2_2/h.rs selects whole '$((Get-WholeCrates $sel) -join ', ')' and pairs '$(@($sel.TestPairs) -join ', ')', expected only '$($want -join ', ')'" }
    foreach ($m in @('include!("gen/a.rs")', 'include_str!("gen/b.rs")', 'include_bytes!("gen/c.rs")')) {
        $f = New-WFiles
        $f['crates/a/tests/t1.rs'] = "fn f() {`n    let _ = $m;`n}`n"
        $target = 'crates/a/tests/gen/' + [regex]::Match($m, '"gen/(.)\.rs"').Groups[1].Value + '.rs'
        $f[$target] = "//! gen.`n"
        Test-Sel (Get-WSelection $f @($target)) @() @('a/t1') "306 $m"
    }
    $sel = Get-LiveSelection @(New-Rec 'crates/agent/tests/fixtures/prompt_v4/system-v3.md')
    if ((Get-WholeCrates $sel) -cnotcontains 'svapna-agent') { '306d: system-v3.md (not a .rs file) does not test agent whole' }
    $f = New-WFiles
    $f['crates/a/tests/t2/main.rs'] = "mod h;`n// mod old;`n// mod gone;`nconst S: &str = `"mod older;`";`n"
    $f['crates/a/tests/t2/old.rs'] = "//! old.`n"
    $f['crates/a/tests/t2/older.rs'] = "//! older.`n"
    $w = Get-WSelection $f @('crates/a/tests/t2/old.rs')
    if (@($w.Map.Unmappable).Count) { "307c/Q38: a commented mod with no file makes a target unmappable: $(@($w.Map.Unmappable) -join '; ')" }
    Test-Sel $w @() @('a/t2') '307a a mod in a comment'
    Test-Sel (Get-WSelection $f @('crates/a/tests/t2/older.rs')) @() @('a/t2') '307a a mod in a string'
    Test-Sel (Get-WSelection $f @('crates/a/tests/t2/h.rs')) @() @('a/t2') '307c the commented mod gone; changes nothing else'
    if (@(Get-Reach $live 'crates/judge/tests/a2/table.rs') -cnotcontains 'svapna-judge/a2') { '307b: judge a2 does not reach table.rs' }
    $sel = Get-LiveSelection @(New-Rec 'crates/judge/tests/a2/table.rs')
    $want = @('svapna-judge/a2', 'svapna-policy/a1', 'svapna-provider/a2') | Sort-Object
    if ((@($sel.TestPairs) -join ',') -cne ($want -join ',') -or @(Get-WholeCrates $sel).Count) { "307b: table.rs selects whole '$((Get-WholeCrates $sel) -join ', ')' and pairs '$(@($sel.TestPairs) -join ', ')', expected '$($want -join ', ')'" }
}

Test-Case -ScriptCase 'T-P1.0-308/309 (unit)' 'one unmappable target or a walk failure anywhere makes each changed test file''s own crate whole, not the unmappable crate; inline modules without file modules are fine; a cycle ends (C24.18, Q37, Q38, Q39)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $h = 'crates/a/tests/t2/h.rs'
    foreach ($row in @(
            @('308a mod missing; with no file', 'crates/a/tests/t3/main.rs', "mod missing;`n"),
            @('308b a file module in an inline block', 'crates/a/tests/t3/main.rs', "mod inner {`n    mod deeper;`n}`n"),
            @('308c #[path] to no file', 'crates/a/tests/t3/main.rs', "#[path = `"nope.rs`"]`nmod y;`n"),
            @('308d (Q37) the unmappable target is c''s v', 'crates/c/tests/v.rs', "mod missing;`n"),
            @('Q39 a path inside cfg_attr', 'crates/a/tests/t3/main.rs', "#[cfg_attr(test, path = `"x.rs`")]`nmod y;`n"),
            @('Q39 include_str! without a plain literal', 'crates/a/tests/t3/main.rs', "const S: &str = include_str!(concat!(`"a`", `".txt`"));`n"),
            @('Q38 a real include of a missing file', 'crates/a/tests/t3/main.rs', "const S: &str = include_str!(`"missing.txt`");`n"),
            @('a file module in an include!d file', 'crates/a/tests/t3/main.rs', "include!(`"inc.rs`");`n"))) {
        $f = New-WFiles
        $f[$row[1]] = $row[2]
        $f['crates/a/tests/t3/x.rs'] = "//! x.`n"
        $f['crates/a/tests/t3/inc.rs'] = "mod hidden;`n"
        $f['crates/a/tests/t3/hidden.rs'] = "//! hidden.`n"
        $w = Get-WSelection $f @($h)
        if (@($w.Map.Unmappable).Count -eq 0) { "$($row[0]): no target is unmappable" }
        Test-Sel $w @('a', 'b') @() $row[0]
    }
    $f = New-WFiles
    $f['crates/a/tests/t3/main.rs'] = "mod inner {`n    fn f() {}`n}`n"
    Test-Sel (Get-WSelection $f @($h)) @() @('a/t2') '308e an inline module with no file module'
    $sel = Get-Selection @(New-Rec 'crates/a/tests/t2/h.rs') $null $null $null
    if ($null -eq $sel.TestAll) { '309a: cargo metadata failing does not test everything' }
    $f = New-WFiles
    $f.Remove('crates/a/tests/t3/main.rs')
    Test-Sel (Get-WSelection $f @($h)) @('a', 'b') @() '309b a src_path that does not exist'
    Test-Sel (Get-WSelection (New-WFiles) @($h) -ThrowFor 'crates/a/tests/t3/main.rs') @('a', 'b') @() '309c a file that cannot be read'
    $f = New-WFiles
    $f[$h] = "#[path = `"h.rs`"]`nmod again;`n"
    $w = Get-WSelection $f @($h)
    if (@($w.Sel.TestPairs) -cnotcontains 'a/t2' -and (Get-WholeCrates $w.Sel) -cnotcontains 'a') { "309d a cycle: $($w.Text)" }
}

Test-Case 'T-P1.0-310..313 (unit)' 'a file only integration targets reach selects exactly those pairs in any crate; one a lib, bin or build script reaches, an unreached, a deleted or a renamed one makes its crate whole (C24.18)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $f = New-WFiles
    $f['crates/b/tests/u.rs'] = "#[path = `"../../a/tests/t2/h.rs`"]`nmod h;`n#[path = `"../../a/tests/only_u.rs`"]`nmod only;`n"
    $f['crates/a/tests/only_u.rs'] = "//! only u.`n"
    Test-Sel (Get-WSelection $f @('crates/a/tests/t2/h.rs')) @() @('a/t2', 'b/u') '310 reached by a''s t2 and b''s u'
    Test-Sel (Get-WSelection $f @('crates/a/tests/only_u.rs')) @() @('b/u') '310 reached by b''s u only'
    foreach ($row in @(@('311a the lib', 'crates/a/src/lib.rs', "#[cfg(test)]`n#[path = `"../tests/k.rs`"]`nmod k;`n"), @('311b the bin', 'crates/a/src/main.rs', "#[path = `"../tests/k.rs`"]`nmod k;`n"), @('311c the build script', 'crates/a/build.rs', "include!(`"tests/k.rs`");`n"))) {
        foreach ($alsoT1 in @($false, $true)) {
            $f = New-WFiles
            $f['crates/a/tests/k.rs'] = "//! k.`n"
            $f[$row[1]] = $row[2]
            if ($alsoT1) { $f['crates/a/tests/t1.rs'] = "mod k;`n" }
            Test-Sel (Get-WSelection $f @('crates/a/tests/k.rs')) @('a', 'b') @() "$($row[0])$(if ($alsoT1) { ' and t1 (311d)' })"
        }
    }
    $crates = Get-LiveCrates
    $agentWhole = @(Get-WithDependents @('svapna-agent') $crates)
    $sel = Get-LiveSelection @(New-Rec 'crates/agent/tests/p2_3/k_new.rs' 'A') @{ 'crates/agent/tests/p2_3/k_new.rs' = "//! new.`n" }
    if ((Get-ScopeText $sel) -cne "whole=svapna-agent unit=$(@($agentWhole | Where-Object { $_ -cne 'svapna-agent' }) -join '+')" -or @($sel.TestPairs | Where-Object { $_ -cne 'svapna-policy/a1' }).Count) { "312a/393a an unreached new file: $(Get-SelText $sel), expected agent whole and its dependents' unit targets (C24.26, Q61)" }
    $mainText = (New-LiveReader).Invoke('crates/agent/tests/p2_3/main.rs')[0]
    $sel = Get-LiveSelection @((New-Rec 'crates/agent/tests/p2_3/k_new.rs' 'A'), (New-Rec 'crates/agent/tests/p2_3/main.rs')) @{ 'crates/agent/tests/p2_3/k_new.rs' = "//! new.`n"; 'crates/agent/tests/p2_3/main.rs' = "$mainText`nmod k_new;`n" }
    if (@(Get-WholeCrates $sel).Count -or (@($sel.TestPairs) -join ',') -cne 'svapna-agent/p2_3,svapna-policy/a1') { "312b a new file with its mod: whole '$((Get-WholeCrates $sel) -join ', ')', pairs '$(@($sel.TestPairs) -join ', ')', expected agent p2_3 (and the a1 scanner)" }
    $c2 = @(foreach ($c in $crates) { if ($c.Name -ceq 'svapna-agent') { $x = $c.Clone(); $x.Targets = @($c.Targets) + @(New-WTarget 'p3_0' 'test' 'crates/agent/tests/p3_0.rs'); $x } else { $c } })
    $sel = Get-LiveSelection @(New-Rec 'crates/agent/tests/p3_0.rs' 'A') @{ 'crates/agent/tests/p3_0.rs' = "//! new target.`n" } $c2
    if (@(Get-WholeCrates $sel).Count -or (@($sel.TestPairs) -join ',') -cne 'svapna-agent/p3_0,svapna-policy/a1') { "312c a new target root: whole '$((Get-WholeCrates $sel) -join ', ')', pairs '$(@($sel.TestPairs) -join ', ')', expected agent p3_0 (and the a1 scanner)" }
    $f = New-WFiles
    $f.Remove('crates/a/tests/t2/h.rs')
    $f['crates/a/tests/t2/main.rs'] = "//! no mod.`n"
    Test-Sel (Get-WSelection $f @('crates/a/tests/t2/h.rs:D', 'crates/a/tests/t2/main.rs')) @('a', 'b') @('a/t2') '313a a deleted test file'
    $f = New-WFiles
    $f.Remove('crates/a/tests/t2/h.rs')
    $f['crates/a/tests/t2/h2.rs'] = "//! W.`n"
    $f['crates/a/tests/t2/main.rs'] = "mod h2;`n"
    Test-Sel (Get-WSelection $f @('crates/a/tests/t2/h.rs:D', 'crates/a/tests/t2/h2.rs:A', 'crates/a/tests/t2/main.rs')) @('a', 'b') @('a/t2') '313b a rename, as a delete and an add'
    $crates = New-WCrates
    $crates[0].Targets = @($crates[0].Targets | Where-Object { $_.Name -cne 't1' })
    $f = New-WFiles
    $f.Remove('crates/a/tests/t1.rs')
    Test-Sel (Get-WSelection $f @('crates/a/tests/t1.rs:D') $crates) @('a', 'b') @() '313d a deleted target root'
    $sel = Get-Selection @(New-Rec 'crates/a/tests/t2/h2.rs' 'R100') (New-WCrates) $null $null
    if ($null -eq $sel.All) { '313: a rename record (R100) does not fail closed' }
    $gcf = @($fnAsts | Where-Object { $_.Name -eq 'Get-ChangedFiles' })
    if ($gcf.Count -ne 1 -or $gcf[0].Extent.Text -notmatch "'--no-renames'") { '313: Get-ChangedFiles does not diff with --no-renames, so diff.renames could turn a delete and an add into a rename' }
}

Test-Case 'T-P1.0-315/317 (unit)' 'the live tree maps with no unmappable target; lab.rs reaches agent p1_4, p2_3, perf_probe and daemon p2_5; a changed helper selects itself and its users, and its crate whole only without one (C24.18, C24.33)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $live = Get-LiveMap
    if (@($live.Unmappable).Count) { "315: unmappable: $(@($live.Unmappable) -join '; ')" }
    $lab = @(Get-Reach $live 'crates/agent/tests/p1_4/lab.rs')
    foreach ($t in @('svapna-agent/p1_4', 'svapna-agent/p2_3', 'svapna-agent/perf_probe', 'svapna-daemon/p2_5')) { if ($lab -cnotcontains $t) { "315: lab.rs is not reached by $t" } }
    foreach ($row in @(
            @('crates/agent/tests/git_spy.rs', @('svapna-agent/git_spy', 'svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-agent/perf_tools')),
            @('crates/agent/tests/shell_spy.rs', @('svapna-agent/shell_spy', 'svapna-agent/p2_3')),
            @('crates/mcp/tests/mcp2_program.rs', @('svapna-mcp/mcp2_program', 'svapna-mcp/mcp2')),
            @('crates/provider/tests/ant_stand_in.rs', @('svapna-provider/ant_stand_in', 'svapna-provider/claude6')),
            @('crates/daemon/tests/stand_in.rs', @('svapna-daemon/stand_in', 'svapna-daemon/p1_1')),
            @('crates/daemon/tests/crash_stand_in.rs', @('svapna-daemon/crash_stand_in', 'svapna-daemon/look', 'svapna-daemon/o2', 'svapna-daemon/p1_5', 'svapna-daemon/perf_store')),
            @('crates/winsys/tests/p2_3_spy.rs', @('svapna-winsys/p2_3_spy', 'svapna-winsys/i280', 'svapna-winsys/p2_3_launch', 'svapna-winsys/perf_spawn')),
            @('crates/store/tests/m1_spy.rs', @('svapna-store/m1_spy', 'svapna-store/m1_git', 'svapna-store/p1_2')),
            @('crates/memory/tests/m1_cut.rs', @('svapna-memory/m1_cut', 'svapna-memory/m1')))) {
        $sel = Get-LiveSelection @(New-Rec $row[0])
        if ((Get-ScopeText $sel) -cne 'whole= unit=' -or @($sel.ClippyCrates).Count) { "317/393f $($row[0]): $(Get-SelText $sel), expected no changed crate (C24.33)" }
        foreach ($p in $row[1]) { if (@($sel.TestPairs) -cnotcontains $p) { "317/393f $($row[0]): $p does not run; $(Get-SelText $sel)" } }
    }
    $f = New-WFiles
    $f['crates/a/tests/spy.rs'] = "#[path = `"t2/h.rs`"]`nmod h;`n"
    Test-Sel (Get-WSelection $f @('crates/a/tests/t2/h.rs')) @('a', 'b') @() '317 W: t2/h.rs also in the tree of the helper spy, which has no user'
    $f['crates/a/tests/t3/main.rs'] = "n.starts_with(`"spy-`");`n"
    Test-Sel (Get-WSelection $f @('crates/a/tests/t2/h.rs')) @() @('a/spy', 'a/t2', 'a/t3') '317 W: the same with a user'
}

# C24.18: problems with a scanner list against the spec's scanners, by what each path selects.
function Test-ScannerList($Scanners) {
    $keys = @(foreach ($c in @($Scanners.Keys | Sort-Object)) { foreach ($t in @($Scanners[$c].Keys | Sort-Object)) { "$c/$t" } })
    if (($keys -join ',') -cne 'svapna-agent/look,svapna-daemon/golden,svapna-daemon/p1_3,svapna-daemon/p1_4,svapna-daemon/p1_5,svapna-daemon/p1_6,svapna-daemon/p1_6_log,svapna-daemon/p2_5,svapna-daemon/perf_log,svapna-daemon/ui2_sent,svapna-judge/a2,svapna-judge/o5,svapna-policy/a1,svapna-provider/a2,svapna-provider/p1_3') { "the scanners are '$($keys -join ', ')', expected agent look, daemon golden, p1_3 to p1_6, p1_6_log, p2_5, perf_log and ui2_sent, judge a2 and o5, policy a1, provider a2 and p1_3" }
    $rows = @(
        @('crates/provider/tests/p1_3/x.rs', 'svapna-policy/a1,svapna-provider/p1_3'), @('crates/daemon/tests/p1_1/support.rs', 'svapna-policy/a1,svapna-provider/p1_3'),
        @('crates/ipc/tests/home.rs', 'svapna-policy/a1,svapna-provider/p1_3'), @('crates/daemon/tests/fixtures/x.json', 'svapna-provider/p1_3'),
        @('Cargo.lock', 'svapna-provider/p1_3'), @('crates/agent/Cargo.toml', 'svapna-provider/a2,svapna-provider/p1_3'), @('app/src-tauri/Cargo.toml', 'svapna-provider/a2,svapna-provider/p1_3'),
        @('crates/provider/tests/a2/client.rs', 'svapna-policy/a1,svapna-provider/a2,svapna-provider/p1_3'), @('crates/provider/tests/a2_devtools.rs', 'svapna-policy/a1,svapna-provider/a2,svapna-provider/p1_3'),
        @('crates/judge/tests/a2/flow.rs', 'svapna-policy/a1,svapna-provider/a2'), @('crates/judge/tests/a2/data/x.toml', 'svapna-provider/a2'),
        @('crates/agent/src/lib.rs', 'svapna-policy/a1'), @('crates/agent/README.md', 'svapna-policy/a1'), @('crates/protocol/build_id.rs', 'svapna-policy/a1'),
        @('Cargo.toml', ''), @('app/src-tauri/src/lib.rs', ''), @('app/src-tauri/tests/relay.rs', ''), @('docs/x.md', ''), @('crates/agent/tests/fixtures/x.json', ''), @('crates/judge/src/lib.rs', 'svapna-policy/a1'),
        @('crates/agent/prompts/system.md', 'svapna-agent/look,svapna-policy/a1'), @('crates/agent/src/tools/list.rs', 'svapna-agent/look,svapna-policy/a1'), @('crates/provider/src/gemini/request.rs', 'svapna-agent/look,svapna-daemon/golden,svapna-policy/a1'),
        @('crates/store/src/config.rs', 'svapna-agent/look,svapna-daemon/golden,svapna-policy/a1'), @('crates/store/src/lib.rs', 'svapna-daemon/golden,svapna-policy/a1'),
        @('crates/dream/src/lib.rs', 'svapna-daemon/golden,svapna-policy/a1'), @('crates/dream/tests/d1/lab.rs', 'svapna-policy/a1'), @('crates/daemon/src/dreams/steps.rs', 'svapna-daemon/golden,svapna-policy/a1'), @('crates/daemon/golden/lines.json', 'svapna-daemon/golden'), @('crates/daemon/examples/golden/judge.md', 'svapna-daemon/golden,svapna-policy/a1'), @('scripts/tests/end-look/recorded/explain-1.json', 'svapna-agent/look'), @('scripts/tests/end-look.ps1', ''),
        @('crates/provider/tests/a2x/y.json', 'svapna-provider/p1_3'), @('crates/judge/Cargo.lock', ''),
        @('crates/provider/tests/fixtures/x.json', 'svapna-daemon/p1_3,svapna-daemon/p1_4,svapna-daemon/p1_5,svapna-daemon/p1_6,svapna-daemon/p1_6_log,svapna-daemon/p2_5,svapna-daemon/perf_log,svapna-daemon/ui2_sent,svapna-provider/p1_3'),
        @('crates/provider/tests/a2/fixtures/x.json', 'svapna-judge/a2,svapna-judge/o5,svapna-provider/a2,svapna-provider/p1_3')
    )
    foreach ($r in $rows) {
        $got = (@(Get-ScannerPairs $r[0] $Scanners) | Sort-Object) -join ','
        if ($got -cne $r[1]) { "$($r[0]) selects the scanners '$got', expected '$($r[1])'" }
    }
}

Test-Case 'T-P1.0-316/318/319/345 (static)' 'the helper and scanner lists match the spec and the live targets; every by-name binary lookup in a test names a listed helper; no ts-rs export outside crates/protocol/src/ (C24.18, C24.21, Q40, Q47)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $want = @{ 'svapna-daemon' = 'crash_stand_in,stand_in'; 'svapna-agent' = 'git_spy,shell_spy'; 'svapna-winsys' = 'p2_3_spy'; 'svapna-store' = 'm1_spy'; 'svapna-memory' = 'm1_cut,m1_read_spy'; 'svapna-mcp' = 'mcp2_program'; 'svapna-provider' = 'ant_stand_in' }
    $got = @(foreach ($c in @($liveHelpers.Keys | Sort-Object)) { "${c}:$((@($liveHelpers[$c]) | Sort-Object) -join ',')" })
    $exp = @(foreach ($c in @($want.Keys | Sort-Object)) { "${c}:$($want[$c])" })
    if (($got -join ' ') -cne ($exp -join ' ')) { "316: the helper list is '$($got -join ' ')', expected '$($exp -join ' ')'" }
    foreach ($p in @(Test-ScannerList $liveScanners)) { "319: $p" }
    foreach ($c in @($liveScanners.Keys)) { foreach ($t in @($liveScanners[$c].Keys)) { foreach ($d in @($liveScanners[$c][$t])) { if (-not ([string]$d).Contains('*') -and -not (Test-Path -LiteralPath (Join-Path $root $d))) { "319: the scanner path $d of $c/$t is not in the tree" } } } }
    $noJudge = $liveScanners.Clone(); $noJudge['svapna-provider'] = @{ 'p1_3' = $liveScanners['svapna-provider']['p1_3']; 'a2' = @($liveScanners['svapna-provider']['a2'] | Where-Object { $_ -cne 'crates/judge/tests/' }) }
    if (@(Test-ScannerList $noJudge).Count -eq 0) { '319 self-test: a scanner list without crates/judge/tests/ passes' }
    $crates = Get-LiveCrates
    $sources = @{}
    foreach ($p in @(& git ls-files -- '*.rs')) { $full = Join-Path $root $p; if (Test-Path -LiteralPath $full -PathType Leaf) { $sources[$p] = [System.IO.File]::ReadAllText($full) } }
    if ($sources.Count -lt 50) { "only $($sources.Count) tracked Rust files were read" }
    foreach ($p in @(Get-TestMapRuleProblems $crates $sources $liveHelpers $liveScanners)) { "316/318/345 live: $p" }
    $agentP2_3 = @{ 'svapna-daemon' = $liveHelpers['svapna-daemon']; 'svapna-agent' = @('git_spy', 'shell_spy', 'p2_3_spy'); 'svapna-winsys' = @() }
    if (-not @(Get-TestMapRuleProblems $crates @{} $agentP2_3 $liveScanners | Where-Object { $_ -match 'svapna-agent/p2_3_spy, which is no test target' }).Count) { '316 self-test: p2_3_spy listed under agent passes' }
    $noShell = @{ 'svapna-daemon' = $liveHelpers['svapna-daemon']; 'svapna-agent' = @('git_spy'); 'svapna-winsys' = $liveHelpers['svapna-winsys'] }
    if (-not @(Get-TestMapRuleProblems $crates $sources $noShell $liveScanners | Where-Object { $_ -match '^crates/agent/tests/p2_3/h\.rs finds the test binary svapna-agent/shell_spy' }).Count) { '316/318 self-test: a list without shell_spy passes' }
    $noGit = @{ 'svapna-daemon' = $liveHelpers['svapna-daemon']; 'svapna-agent' = @('shell_spy'); 'svapna-winsys' = $liveHelpers['svapna-winsys'] }
    $gitHits = @(Get-TestMapRuleProblems $crates $sources $noGit $liveScanners | Where-Object { $_ -match 'svapna-agent/git_spy' })
    foreach ($f in @('crates/agent/tests/perf_tools.rs', 'crates/agent/tests/p2_2/h.rs')) { if (-not @($gitHits | Where-Object { $_.StartsWith("$f ") }).Count) { "318 self-test: a list without git_spy does not name $f" } }
    $sample = @{ 'crates/agent/tests/x.rs' = "fn f(name: &str) -> bool { name.starts_with(`"p1_4-`") }`n" }
    if (-not @(Get-TestMapRuleProblems $crates $sample $liveHelpers $liveScanners | Where-Object { $_ -match '^crates/agent/tests/x\.rs finds the test binary svapna-agent/p1_4' }).Count) { '318 self-test: a lookup of p1_4- passes' }
    foreach ($form in @('#[ts(export)]', '#[ts(export, export_to = "x.ts")]', '#[cfg_attr(test, ts(export))]', '#[ts(export_to = "x.ts")]')) {
        foreach ($f in @('crates/agent/src/x.rs', 'crates/protocol/tests/protocol.rs', 'crates/protocol/build.rs', 'app/src-tauri/src/lib.rs')) {
            $text = "use ts_rs::TS;`n#[derive(TS)]`n$form`npub struct X;`n"
            if (-not @(Get-TestMapRuleProblems $crates @{ $f = $text } @{} @{} | Where-Object { $_.StartsWith("$f exports ts-rs bindings") }).Count) { "345 self-test: '$form' in $f passes" }
        }
        if (@(Get-TestMapRuleProblems $crates @{ 'crates/protocol/src/x.rs' = "#[derive(TS)]`n$form`npub struct X;`n" } @{} @{}).Count) { "345: '$form' in crates/protocol/src/ fails" }
    }
    if (@(Get-TestMapRuleProblems $crates @{ 'crates/agent/src/x.rs' = "use ts_rs::TS;`n#[derive(TS)]`npub struct X;`n" } @{} @{}).Count) { '345/Q47: a plain #[derive(TS)] counts as an export' }
    if (-not @(Get-TestMapRuleProblems $crates @{ 'crates/agent/src/x.rs' = "use ts_rs::TS;`nfn f() { X::export_all_to(`"out`").unwrap(); }`n" } @{} @{}).Count) { '345/Q47 self-test: a call to export_all_to in a file that names ts_rs passes' }
    if ($ciPs1 -notmatch "Select-Step \`$plan 'lint' 'test-map rules \(C24\.18, C24\.21\)'") { '316/318/345: ci.ps1 does not run the test-map rules with the lint checks' }
}

Test-Case 'T-P1.0-320..322/324 (unit)' 'scanners run on a code or text change under their paths, but a formatting-only or comment-only change selects none (Q48); a selected provider pair runs devtools clippy; a mapped daily-tier target runs only when a covered path changed (C24.18, C24.12, C24.3)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $liveP2_3 = Get-LiveP2_3File; if (-not $liveP2_3) { "no live test file under crates/agent/tests/p2_3/ (other than main.rs) is reached only by agent p2_3"; return }
    $rows = @(
        @('320a', 'crates/daemon/tests/p1_4/support.rs', 'M', $true, $false), @('320b', 'crates/ipc/tests/home.rs', 'M', $true, $false),
        @('320c', 'crates/provider/tests/a2/client.rs', 'M', $true, $true), @('320d', 'crates/judge/tests/a2/flow.rs', 'M', $false, $true),
        @('320e', 'crates/provider/tests/a2_devtools.rs', 'M', $true, $true), @('320f', $liveP2_3, 'M', $false, $false),
        @('320g', 'crates/judge/tests/a2/roles.rs', 'D', $false, $true), @('320h', 'crates/daemon/tests/p1_4_log.rs', 'D', $true, $false)
    )
    foreach ($r in $rows) {
        $ov = @{}
        if ($r[2] -ceq 'D') { $ov[$r[1]] = $null }
        $sel = Get-LiveSelection @(New-Rec $r[1] $r[2]) $ov
        if ((Get-ProviderRuns $sel 'p1_3') -ne $r[3]) { "$($r[0]) $($r[1]): provider p1_3 runs=$(-not $r[3]), expected $($r[3])" }
        if ((Get-ProviderRuns $sel 'a2') -ne $r[4]) { "$($r[0]) $($r[1]): provider a2 runs=$(-not $r[4]), expected $($r[4])" }
        if ($r[2] -ceq 'D') {
            $crate = (Find-Crate $r[1] (Get-LiveCrates)).Name
            if ((Get-WholeCrates $sel) -cnotcontains $crate) { "$($r[0]): the deleted file's crate $crate is not whole" }
        }
    }
    $savedMode = $script:Mode; $savedApp = $script:AppBuild; $savedFull = $env:SVAPNA_TESTS_FULL
    try {
        $script:Mode = 'changed'; $script:AppBuild = 'debug'; $env:SVAPNA_TESTS_FULL = $null
        foreach ($r in @(@('321a', 'crates/judge/tests/a2/flow.rs', $true), @('321b', 'crates/daemon/tests/p1_1/support.rs', $true), @('321c', $liveP2_3, $false), @('321d', 'crates/provider/src/lib.rs', $true))) {
            $plan = Get-Plan (Get-LiveSelection @(New-Rec $r[1])) ''
            if ($plan['devtools'].Run -ne $r[2]) { "$($r[0]) $($r[1]): devtools clippy runs=$($plan['devtools'].Run), expected $($r[2])" }
        }
        $crates = Get-LiveCrates
        $run = {
            param([string]$Path, [string]$FormatOnly = '')
            $recs = @(New-Rec $Path 'M' $FormatOnly)
            $sel = Get-LiveSelection $recs
            Get-TestRun $crates $sel.TestScopes @($sel.TestPairs) $(if ($sel.StaticScans) { $liveScans } else { $null }) @($recs | Where-Object { -not $_.FormatOnly } | ForEach-Object { $_.Path })
        }
        $scanPairs = @($liveScans.Keys | Sort-Object)
        $a = & $run 'crates/agent/tests/p1_4/lab.rs'
        if (@($a.Out).Count) { "322a lab.rs: left out '$(@($a.Out) -join ', ')', expected nothing: a test file selects pairs, no crate (C24.26)" }
        foreach ($t in @('svapna-agent/p1_4', 'svapna-agent/p2_3', 'svapna-agent/perf_probe', 'svapna-daemon/p2_5')) { if (@($a.Run) -cnotcontains $t -or $a.Filters.ContainsKey($t)) { "322a lab.rs: $t does not run whole" } }
        foreach ($t in $scanPairs) { if (@($a.Run) -cnotcontains $t) { "322a/397 lab.rs: the static-scan target $t does not run, whole or filtered" } }
        $g = & $run 'crates/agent/tests/p2_3/b_run.rs'
        foreach ($t in $scanPairs) { if (-not $g.Filters.ContainsKey($t) -or (@($g.Filters[$t]) -join ' ') -cne (@($liveScans[$t] | ForEach-Object { "$_::" }) -join ' ')) { "397a p2_3/b_run.rs: $t does not run filtered to its static modules: '$(@($g.Filters[$t]) -join ' ')'" } }
        $b = & $run 'crates/agent/tests/p1_4/fixture.rs'
        if (@($b.Out).Count -or @($b.Run).Count -lt 2) { "322b fixture.rs: left out '$(@($b.Out) -join ', ')', runs '$(@($b.Run) -join ', ')'" }
        $c = & $run 'crates/agent/tests/p2_2/h.rs'
        if (@($c.Out).Count -or @(@('svapna-agent/p2_2', 'svapna-agent/p2_8', 'svapna-daemon/p2_2') | Where-Object { @($c.Run) -cnotcontains $_ }).Count) { "322c p2_2/h.rs: runs '$(@($c.Run) -join ', ')', leaves out '$(@($c.Out) -join ', ')'" }
        $d = & $run 'crates/daemon/tests/p2_5/h.rs'
        if (@($d.Run) -cnotcontains 'svapna-daemon/p2_5' -or $d.Filters.ContainsKey('svapna-daemon/p2_5') -or @($d.Out).Count) { "322d/402 daemon p2_5/h.rs: runs '$(@($d.Run) -join ', ')' (filtered: $(@($d.Filters.Keys) -join ', ')), leaves out '$(@($d.Out) -join ', ')', expected p2_5 whole" }
        $f = & $run 'crates/daemon/tests/p1_1/support.rs'
        if (-not $f.Filters.ContainsKey('svapna-daemon/p2_5') -or @($f.Out) -ccontains 'svapna-daemon/p2_5') { '322f daemon p1_1/support.rs: daemon p2_5 runs more than its static scans, or is named left out' }
        foreach ($p in @($liveP2_3, 'crates/agent/tests/p1_4/fixture.rs')) {
            foreach ($fo in @('rustfmt', 'comments')) {
                $sel = Get-LiveSelection @(New-Rec $p 'M' $fo)
                if (@(Get-WholeCrates $sel).Count -or @($sel.TestPairs).Count) { "324 $p ($fo): whole '$((Get-WholeCrates $sel) -join ', ')', pairs '$(@($sel.TestPairs) -join ', ')', expected no scanner (C24.18 Scanners, Q48)" }
                if (-not $sel.Fmt -or ($fo -eq 'comments' -and -not $sel.Lint)) { "324 $p ($fo): the formatter check (or for comments the lint policy) is not selected" }
                $r = & $run $p $fo
                if (@($r.Run).Count -or @($r.Out).Count) { "324 $p ($fo): runs '$(@($r.Run) -join ', ')', leaves out '$(@($r.Out) -join ', ')'" }
            }
        }
        foreach ($p in @('crates/agent/src/lib.rs')) {
            foreach ($fo in @('rustfmt', 'comments')) {
                $sel = Get-LiveSelection @(New-Rec $p 'M' $fo)
                if (@($sel.TestPairs) -ccontains 'svapna-policy/a1') { "Q48 $p ($fo): a formatting-only or comment-only change selected the a1 scanner" }
            }
        }
        $sel = Get-LiveSelection @(New-Rec 'crates/agent/src/lib.rs')
        if (@($sel.TestPairs) -cnotcontains 'svapna-policy/a1') { 'Q48: a code change to a .rs under crates/ no longer selects svapna-policy/a1' }
        $sel = Get-LiveSelection @(New-Rec 'crates/agent/README.md')
        if (@($sel.TestPairs) -cnotcontains 'svapna-policy/a1') { 'Q48: a .md change under crates/ no longer selects svapna-policy/a1' }
    }
    finally { $script:Mode = $savedMode; $script:AppBuild = $savedApp; $env:SVAPNA_TESTS_FULL = $savedFull }
}

# Lock pair L of the tests doc: entries @{ Name; Version; Source; Checksum; Deps }, members without a source.
function New-LockL {
    $reg = 'registry+https://github.com/rust-lang/crates.io-index'
    $e = { param($n, $v, $deps, [bool]$third = $true) @{ Name = $n; Version = $v; Source = $(if ($third) { $reg } else { '' }); Checksum = $(if ($third) { ('{0:x64}' -f [Math]::Abs($n.GetHashCode())).Substring(0, 64) } else { '' }); Deps = @($deps) } }
    $l = New-Object System.Collections.Generic.List[object]
    foreach ($x in @(
            (& $e 'a' '0.1.0' @('x') $false), (& $e 'b' '0.1.0' @('a') $false), (& $e 'c' '0.1.0' @('w 1.0.0', 'z') $false), (& $e 'd' '0.1.0' @('svapna-protocol') $false),
            (& $e 'ser' '1.0.0' @()), (& $e 'svapna-protocol' '0.1.0' @('ser') $false), (& $e 'w' '1.0.0' @()), (& $e 'w' '2.0.0' @()),
            (& $e 'x' '1.0.0' @('y')), (& $e 'y' '1.0.0' @()), (& $e 'z' '1.0.0' @('zz')), (& $e 'zz' '1.0.0' @()))) { $l.Add($x) }
    , $l
}
function ConvertTo-LockText($Entries, [string]$Header = "# This file is automatically @generated by Cargo.`n# It is not intended for manual editing.`nversion = 4`n") {
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append($Header)
    foreach ($e in $Entries) {
        [void]$sb.Append("`n[[package]]`nname = `"$($e.Name)`"`nversion = `"$($e.Version)`"`n")
        if ($e.Source) { [void]$sb.Append("source = `"$($e.Source)`"`n") }
        if ($e.Checksum) { [void]$sb.Append("checksum = `"$($e.Checksum)`"`n") }
        if (@($e.Deps).Count) {
            [void]$sb.Append("dependencies = [`n")
            foreach ($d in @($e.Deps)) { [void]$sb.Append(' "' + $d + '",' + "`n") }
            [void]$sb.Append("]`n")
        }
    }
    $sb.ToString()
}
function Get-LockEntry($Entries, [string]$Name, [string]$Version = '') { @($Entries | Where-Object { $_.Name -ceq $Name -and (-not $Version -or $_.Version -ceq $Version) })[0] }
$lockMembers = @('svapna-protocol', 'a', 'b', 'c', 'd')
function Get-LockText([scriptblock]$Edit) { $l = New-LockL; if ($Edit) { & $Edit $l }; ConvertTo-LockText $l }

Test-Case -ScriptCase 'T-P1.0-325..328 (unit)' 'Cargo.lock: an added, removed or differing [[package]] entry changes every member whose own entry or transitive dependencies hold it, over the head graph and the base graph for removed entries (C24.19)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $base = Get-LockText $null
    $rows = @(
        @('325a identical', $null, ''),
        @('325b z''s version', { param($l) (Get-LockEntry $l 'z').Version = '1.1.0' }, 'c'),
        @('325c z''s checksum', { param($l) (Get-LockEntry $l 'z').Checksum = ('f' * 64) }, 'c'),
        @('325d z''s source', { param($l) (Get-LockEntry $l 'z').Source = 'registry+https://example.invalid/index' }, 'c'),
        @('325e z''s dependencies', { param($l) (Get-LockEntry $l 'z').Deps = @('y', 'zz') }, 'c'),
        @('325f/328a zz removed and dropped from z', { param($l) [void]$l.Remove((Get-LockEntry $l 'zz')); (Get-LockEntry $l 'z').Deps = @() }, 'c'),
        @('325g a new entry n nobody uses', { param($l) $l.Add(@{ Name = 'n'; Version = '1.0.0'; Source = 'registry+https://github.com/rust-lang/crates.io-index'; Checksum = ('a' * 64); Deps = @() }) }, ''),
        @('325g a new entry n that c uses', { param($l) $l.Add(@{ Name = 'n'; Version = '1.0.0'; Source = 'registry+https://github.com/rust-lang/crates.io-index'; Checksum = ('a' * 64); Deps = @() }); (Get-LockEntry $l 'c').Deps = @('n', 'w 1.0.0', 'z') }, 'c'),
        @('326 a gains y', { param($l) (Get-LockEntry $l 'a').Deps = @('x', 'y') }, 'a,b'),
        @('326 c''s own version', { param($l) (Get-LockEntry $l 'c').Version = '0.2.0' }, 'c'),
        @('327a y''s checksum', { param($l) (Get-LockEntry $l 'y').Checksum = ('b' * 64) }, 'a,b'),
        @('327b zz''s version', { param($l) (Get-LockEntry $l 'zz').Version = '1.0.1' }, 'c'),
        @('327c w 2.0.0, which no member uses', { param($l) (Get-LockEntry $l 'w' '2.0.0').Checksum = ('c' * 64) }, ''),
        @('328b y removed, only a''s base closure held it', { param($l) [void]$l.Remove((Get-LockEntry $l 'y')); (Get-LockEntry $l 'x').Deps = @() }, 'a,b')
    )
    foreach ($r in $rows) {
        $got = Get-LockAffected $base (Get-LockText $r[1]) $lockMembers
        if ($got.All) { "$($r[0]): tests everything ($($got.All))"; continue }
        if (((@($got.Crates) | Sort-Object) -join ',') -cne $r[2]) { "$($r[0]): changes members '$((@($got.Crates) | Sort-Object) -join ',')', expected '$($r[2])'" }
    }
}

Test-Case 'T-P1.0-329..332 (unit)' 'Cargo.lock: a member that is or depends on svapna-protocol adds the types check and the frontend steps; what tests everything; the live lock parses; cargo deny and the launcher file stay (C24.19, Q36, Q42, Q45)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $crates = @(
        @{ Name = 'svapna-protocol'; Dir = 'crates/protocol/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @() },
        @{ Name = 'a'; Dir = 'crates/a/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @() },
        @{ Name = 'b'; Dir = 'crates/b/'; Edition = '2024'; Deps = @('a'); NormalDeps = @('a'); Targets = @() },
        @{ Name = 'c'; Dir = 'crates/c/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @() },
        @{ Name = 'd'; Dir = 'crates/d/'; Edition = '2024'; Deps = @('e'); NormalDeps = @('e'); Targets = @() },
        @{ Name = 'e'; Dir = 'crates/e/'; Edition = '2024'; Deps = @('svapna-protocol'); NormalDeps = @('svapna-protocol'); Targets = @() }
    )
    $members = @('svapna-protocol', 'a', 'b', 'c', 'd', 'e')
    $withE = { param($l) $l.Add(@{ Name = 'e'; Version = '0.1.0'; Source = ''; Checksum = ''; Deps = @('svapna-protocol') }); (Get-LockEntry $l 'd').Deps = @('e', 'svapna-protocol') }
    $base = Get-LockText $withE
    $map = @{ Reach = @{}; Unmappable = @(); Helpers = @{}; Scanners = $liveScanners }
    $sel = {
        param([scriptblock]$RowEdit, [string]$BaseText = $base)
        $head = Get-LockText { param($l) & $withE $l; if ($RowEdit) { & $RowEdit $l } }
        Get-Selection @(New-Rec 'Cargo.lock') $crates $map @{ Lock = (Get-LockAffected $BaseText $head $members); RootManifestMembersOnly = $false }
    }
    $rows = @(
        @('329a ser', { param($l) (Get-LockEntry $l 'ser').Checksum = ('d' * 64) }, 'd+e+svapna-protocol', $true),
        @('329b z', { param($l) (Get-LockEntry $l 'z').Checksum = ('d' * 64) }, 'c', $false),
        @('329c/d (Q42) d only, which reaches svapna-protocol through e', { param($l) (Get-LockEntry $l 'd').Version = '0.2.0' }, 'd', $true),
        @('332 w 2.0.0 only', { param($l) (Get-LockEntry $l 'w' '2.0.0').Checksum = ('d' * 64) }, '', $false)
    )
    foreach ($r in $rows) {
        $s = & $sel $r[1]
        if ($s.All) { "$($r[0]): tests everything ($($s.All))"; continue }
        if (((@($s.ClippyCrates) | Sort-Object) -join '+') -cne $r[2]) { "$($r[0]): lints '$((@($s.ClippyCrates) | Sort-Object) -join '+')', expected '$($r[2])'" }
        if (((Get-WholeCrates $s) -join '+') -cne $r[2] -or @(Get-UnitCrates $s).Count) { "394 $($r[0]): runs every target of '$((Get-WholeCrates $s) -join '+')' and the unit targets of '$((Get-UnitCrates $s) -join '+')', expected every target of '$($r[2])' (C24.26)" }
        if (($null -ne $s.Types) -ne $r[3] -or ($null -ne $s.Frontend) -ne $r[3]) { "$($r[0]): the types check and the frontend steps are selected=$($null -ne $s.Types)/$($null -ne $s.Frontend), expected $($r[3])" }
        if ($null -eq $s.CargoDeps) { "$($r[0]): cargo deny is not selected (332)" }
        if ((@($s.TestPairs) -join ',') -cne 'svapna-provider/p1_3') { "$($r[0]) (Q36): the pairs are '$(@($s.TestPairs) -join ', ')', expected provider p1_3, the scanner that reads Cargo.lock" }
    }
    $hdr = "# This file is automatically @generated by Cargo.`n# It is not intended for manual editing.`n"
    $fail = @(
        @('330a version 4 to 3 in head', $base, ($base.Replace('version = 4', 'version = 3'))),
        @('330b a [metadata] table added', $base, ($base + "`n[metadata]`nx = `"y`"`n")),
        @('330c the header comment changed', $base, ($base.Replace('not intended for manual editing', 'not to be edited'))),
        @('330d version = 5 in both', ($base.Replace('version = 4', 'version = 5')), ($base.Replace('version = 4', 'version = 5'))),
        @('330e (Q45) no version line in both', (ConvertTo-LockText (New-LockL) $hdr), (ConvertTo-LockText (New-LockL) $hdr)),
        @('330f a bare reference to w, which names two entries', $base, (Get-LockText { param($l) (Get-LockEntry $l 'c').Deps = @('w', 'z') })),
        @('330g a reference to nope', $base, (Get-LockText { param($l) (Get-LockEntry $l 'c').Deps = @('nope', 'z') })),
        @('330h a reference to w 3.0.0', $base, (Get-LockText { param($l) (Get-LockEntry $l 'c').Deps = @('w 3.0.0', 'z') })),
        @('330i head is not valid TOML', $base, ($base.Replace("name = `"zz`"", "name = `"zz`"`n= = x"))),
        @('330j no Cargo.lock on the base', '', $base),
        @('330k the base lock could not be read', $null, $base)
    )
    foreach ($r in $fail) {
        $got = Get-LockAffected $r[1] $r[2] $lockMembers
        if (-not $got.All) { "$($r[0]): does not test everything (members '$(@($got.Crates) -join ',')')"; continue }
        $s = Get-Selection @(New-Rec 'Cargo.lock') $crates $map @{ Lock = $got; RootManifestMembersOnly = $false }
        if ($null -eq $s.All -or $s.All -notmatch 'Cargo\.lock') { "$($r[0]): the selection does not test everything naming Cargo.lock: '$($s.All)'" }
    }
    $live = [System.IO.File]::ReadAllText((Join-Path $root 'Cargo.lock'))
    $liveMembers = @((Get-LiveCrates) | ForEach-Object { $_.Name })
    $same = Get-LockAffected $live $live $liveMembers
    if ($same.All -or @($same.Crates).Count) { "331: the live lock against itself: all='$($same.All)' members='$(@($same.Crates) -join ',')'" }
    $deps = @{}
    foreach ($blk in @($live -split '(?m)^\[\[package\]\]\s*$' | Select-Object -Skip 1)) {
        $n = [regex]::Match($blk, '(?m)^name = "([^"]+)"').Groups[1].Value
        if (-not $deps.ContainsKey($n)) { $deps[$n] = New-Object System.Collections.Generic.List[string] }
        foreach ($d in [regex]::Matches($blk, '(?m)^ "([^" ]+)')) { $deps[$n].Add($d.Groups[1].Value) }
    }
    $want = @(foreach ($mem in $liveMembers) {
            $seen = New-Object System.Collections.Generic.HashSet[string]
            $q = New-Object System.Collections.Generic.Queue[string]
            [void]$seen.Add($mem); $q.Enqueue($mem)
            while ($q.Count) { $x = $q.Dequeue(); if ($deps.ContainsKey($x)) { foreach ($y in $deps[$x]) { if ($seen.Add($y)) { $q.Enqueue($y) } } } }
            if ($seen.Contains('brush-parser')) { $mem }
        }) | Sort-Object
    $head = [regex]::Replace($live, '(?m)(^name = "brush-parser"\r?\nversion = "[^"]+"\r?\nsource = "[^"]+"\r?\nchecksum = ")[0-9a-f]+', '${1}' + ('0' * 64))
    if ($head -ceq $live) { '331: the brush-parser checksum was not found in the live lock'; return }
    $one = Get-LockAffected $live $head $liveMembers
    if ($one.All) { "331: one changed checksum tests everything ($($one.All))" }
    elseif (((@($one.Crates) | Sort-Object) -join ',') -cne ($want -join ',') -or @($want).Count -eq 0) { "331: brush-parser's checksum changes '$((@($one.Crates) | Sort-Object) -join ',')', expected the members that reach it '$($want -join ',')'" }
    $lc = @($ciAst.FindAll({ param($a) $a -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Test-LauncherChange' }, $false))
    if ($lc.Count -ne 1) { "ci.ps1 has $($lc.Count) definitions of Test-LauncherChange" }
    else {
        . ([scriptblock]::Create($lc[0].Extent.Text))
        if (-not (Test-LauncherChange @('Cargo.lock'))) { '332: Cargo.lock is no longer a launcher file' }
    }
}

Test-Case 'T-P1.0-333 (unit)' 'the root Cargo.toml: equal after removing [workspace] members selects nothing through it, the added member by its own files; a removed member or any other difference tests everything (C24.19, Q44)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $live = [System.IO.File]::ReadAllText((Join-Path $root 'Cargo.toml')).Replace("`r`n", "`n")
    if ($live -notmatch '"crates/judge",\n') { 'the live root manifest has no "crates/judge" member line'; return }
    $add = $live.Replace("    `"crates/judge`",`n", "    `"crates/judge`",`n    `"crates/newcrate`",`n")
    $reorder = $live.Replace("    `"crates/judge`",`n", '').Replace("    `"crates/agent`",`n", "    `"crates/agent`",`n    `"crates/judge`",`n")
    $remove = $live.Replace("    `"crates/judge`",`n", '')
    $others = @(
        @('resolver', $live.Replace('resolver = "3"', 'resolver = "2"')),
        @('[workspace.lints]', $live.Replace('unsafe_code = "deny"', "unsafe_code = `"deny`"`nunused = `"warn`"")),
        @('[workspace.package]', $live.Replace('edition = "2024"', 'edition = "2021"')),
        @('a [profile]', $live.Replace("[profile.dev.package.brush-parser]`nopt-level = 3", "[profile.dev.package.brush-parser]`nopt-level = 2")),
        @('a comment outside members', $live.Replace('# M2: every crate denies unsafe code.', '# M2: every crate denies unsafe code!')),
        @('(e) a member added plus a resolver change', $add.Replace('resolver = "3"', 'resolver = "2"')),
        @('(f) not valid TOML', ($live + "`n[workspace`n")),
        @('a second members array', $live.Replace('resolver = "3"', "resolver = `"3`"`nmembers = []")),
        @('no [workspace] table', $live.Replace('[workspace]', '[package]'))
    )
    foreach ($o in $others) { if ($o[1] -ceq $live) { "self-test: the sample '$($o[0])' changed nothing" } }
    foreach ($ok in @(@('333a a member added', $add), @('333b members reordered', $reorder), @('333c a member removed (the file alone)', $remove))) {
        if (-not (Test-RootManifestMembersOnly $live $ok[1])) { "$($ok[0]): counts as a workspace-wide change" }
    }
    foreach ($o in $others) { if (Test-RootManifestMembersOnly $live $o[1]) { "333d-f $($o[0]): counts as a members-only change" } }
    $crates = @((New-WCrates) + @(@{ Name = 'newcrate'; Dir = 'crates/newcrate/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @() }))
    $map = @{ Reach = @{}; Unmappable = @(); Helpers = @{}; Scanners = @{} }
    $s = Get-Selection @((New-Rec 'Cargo.toml'), (New-Rec 'crates/newcrate/src/lib.rs' 'A')) $crates $map @{ Lock = $null; RootManifestMembersOnly = $true }
    if ($s.All -or $s.TestAll -or (Get-SelText $s) -cne 'whole=newcrate unit= pairs=') { "333a/395e: the selection tests all='$($s.All)' testAll='$($s.TestAll)' $(Get-SelText $s), expected every target of the new member alone" }
    if ($null -eq $s.CargoDeps) { '333a: cargo deny is not selected for the root manifest' }
    $s = Get-Selection @((New-Rec 'Cargo.toml'), (New-Rec 'crates/gone/src/lib.rs' 'D')) (New-WCrates) $map @{ Lock = $null; RootManifestMembersOnly = $true }
    if ($null -eq $s.TestAll) { '333c (Q44): a removed member''s deleted files do not test everything' }
    $s = Get-Selection @(New-Rec 'Cargo.toml') (New-WCrates) $map @{ Lock = $null; RootManifestMembersOnly = $false }
    if ($null -eq $s.All) { '333d: a root manifest change beyond members does not test everything' }
}

# C24.20: a plan that runs the Rust steps with the given test selection.
# A changed-mode plan that tests $Whole with every target ('all'), $Unit with their library and binary targets, the pairs $Pairs and, with -Scans, the static scans (C24.26).
function New-TestPlan([string[]]$Whole = @(), [string[]]$Pairs = @(), [string[]]$Unit = @(), [switch]$Scans) {
    $scopes = @{}
    foreach ($n in @($Unit | Where-Object { $_ })) { $scopes[$n] = 'unit' }
    foreach ($n in @($Whole | Where-Object { $_ })) { $scopes[$n] = 'all' }
    @{ fmt = @{ Run = $false; Why = 'unit' }; rust = @{ Run = $true; Why = 'unit' }; devtools = @{ Run = $false; Why = 'unit' }; judge = @{ Run = $false; Why = 'unit' }; tests = @{ Run = $true; Why = 'unit' }
        testScopes = $scopes; testPairs = @($Pairs | Where-Object { $_ }); testScans = [bool]$Scans; clippyCrates = @(@($Whole) + @($Unit) | Where-Object { $_ } | Sort-Object -Unique); testWhy = 'unit' }
}
# C24.26: a TestScopes table, $Whole crates 'all' and $Unit crates 'unit'.
function ConvertTo-Scopes([string[]]$Whole = @(), [string[]]$Unit = @()) { $t = @{}; foreach ($n in @($Unit | Where-Object { $_ })) { $t[$n] = 'unit' }; foreach ($n in @($Whole | Where-Object { $_ })) { $t[$n] = 'all' }; $t }
function New-RunCrates {
    @(
        @{ Name = 'svapna-agent'; Dir = 'crates/agent/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @((New-WTarget 'svapna_agent' 'lib' 'crates/agent/src/lib.rs'), (New-WTarget 'git_spy' 'test' 'crates/agent/tests/git_spy.rs'), (New-WTarget 'p2_2' 'test' 'crates/agent/tests/p2_2/main.rs'), (New-WTarget 'p2_3' 'test' 'crates/agent/tests/p2_3/main.rs')) },
        @{ Name = 'svapna-daemon'; Dir = 'crates/daemon/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @((New-WTarget 'svapna_daemon_lib' 'lib' 'crates/daemon/src/lib.rs'), (New-WTarget 'svapna-daemon' 'bin' 'crates/daemon/src/main.rs'), (New-WTarget 'p2_2' 'test' 'crates/daemon/tests/p2_2/main.rs')) },
        @{ Name = 'svapna-app'; Dir = 'app/src-tauri/'; Edition = '2024'; Deps = @(); NormalDeps = @(); Targets = @((New-WTarget 'relay' 'test' 'app/src-tauri/tests/relay.rs')) }
    )
}

Test-Case 'T-P1.0-334..342 (unit)' 'changed mode: one cargo test --no-run --workspace build, then only the selected binaries from cargo''s JSON, in its order, each from its crate''s folder with CARGO_MANIFEST_DIR and CARGO_PKG_NAME; it stops at the first failure, a missing executable or a failed build; full and hook mode are unchanged (C24.20, C24.13, Q41, Q46)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $liveP2_3 = Get-LiveP2_3File; if (-not $liveP2_3) { "no live test file under crates/agent/tests/p2_3/ (other than main.rs) is reached only by agent p2_3"; return }
    $uc = New-RunCrates
    $savedMode = $script:Mode; $savedFull = $env:SVAPNA_TESTS_FULL
    $build = 'test --no-run --workspace --locked --message-format=json-render-diagnostics'
    try {
        $script:Mode = 'changed'; $env:SVAPNA_TESTS_FULL = $null
        $recs = @(New-Rec $liveP2_3)
        foreach ($row in @(@('334a only agent p2_3', @(), @('svapna-agent/p2_3'), 'svapna-agent/p2_3'), @('334b agent whole', @('svapna-agent'), @(), 'svapna-agent/git_spy,svapna-agent/p2_2,svapna-agent/p2_3,svapna-agent/svapna_agent'), @('334c agent p2_3 and daemon whole (Q41)', @('svapna-daemon'), @('svapna-agent/p2_3'), 'svapna-agent/p2_3,svapna-daemon/p2_2,svapna-daemon/svapna-daemon,svapna-daemon/svapna_daemon_lib'))) {
            $t = Get-TestRun $uc (ConvertTo-Scopes $row[1]) $row[2] $null @('crates/agent/src/lib.rs')
            if ($t.Error -or ((@($t.Run) | Sort-Object) -join ',') -cne ((@($row[3] -split ',') | Sort-Object) -join ',') -or (@($t.Args) -join ' ') -cne $build) { "$($row[0]): runs '$(@($t.Run) -join ', ')' after 'cargo $(@($t.Args) -join ' ')' $($t.Error)" }
        }
        $t = Get-TestRun $uc @{} @('svapna-agent/nope') $null @()
        if (-not $t.Error) { '334: a selected pair that is no test target does not stop the run' }
        $script:Mode = 'changed'
        if (@([regex]::Matches($ciPs1, "'--no-run'")).Count -ne 1) { '334: ci.ps1 builds the tests more than once, or not with --no-run' }
        $plan = New-TestPlan @() @('svapna-daemon/p2_2', 'svapna-agent/p2_3')
        $r = Invoke-RustSteps $plan 'changed' $recs $uc
        if ((@(Get-TestCalls $r) -join ' | ') -cne $build) { "334/336: the build calls are '$(@(Get-TestCalls $r) -join ' | ')'" }
        if ((@(Get-RunPairs $r) -join ',') -cne 'svapna-agent/p2_3,svapna-daemon/p2_2') { "336/337: the binaries run are '$(@(Get-RunPairs $r) -join ', ')', expected agent p2_3 then daemon p2_2, in cargo's order" }
        foreach ($c in @($r.Calls | Where-Object { $_ -cmatch '^run \S+/\S+ \[' })) {
            $m = [regex]::Match($c, '^run (\S+)/\S+ \[(.*?)\] \[(.*?)\]$')
            $crate = @($uc | Where-Object { $_.Name -ceq $m.Groups[1].Value })[0]
            $dir = ([System.IO.Path]::GetFullPath((Join-Path $root $crate.Dir))).TrimEnd('\', '/')
            if ($m.Groups[2].Value -cne $crate.Name -or $m.Groups[3].Value -cne $dir) { "337: '$c' ran with CARGO_PKG_NAME '$($m.Groups[2].Value)' and CARGO_MANIFEST_DIR '$($m.Groups[3].Value)', expected $($crate.Name) and $dir" }
        }
        if ($env:CARGO_MANIFEST_DIR -or $env:CARGO_PKG_NAME) { '337: CARGO_MANIFEST_DIR or CARGO_PKG_NAME is left set after the run' }
        $r = Invoke-RustSteps (New-TestPlan @('svapna-agent') @()) 'changed' @(New-Rec 'crates/agent/src/lib.rs') $uc
        if ((@(Get-RunPairs $r) -join ',') -cne 'svapna-agent/svapna_agent,svapna-agent/git_spy,svapna-agent/p2_2,svapna-agent/p2_3') { "336/402: agent whole runs '$(@(Get-RunPairs $r) -join ', ')', expected its lib, git_spy, p2_2 and p2_3 (no daily tier, C24.26)" }
        $r = Invoke-RustSteps (New-TestPlan @() @('svapna-agent/p2_3', 'svapna-daemon/p2_2', 'svapna-app/relay')) 'changed' $recs $uc -FailPairs @('svapna-daemon/p2_2')
        if ((@(Get-RunPairs $r) -join ',') -cne 'svapna-agent/p2_3,svapna-daemon/p2_2' -or -not @($r.Logs | Where-Object { $_ -match '^stop \| .*svapna-daemon/p2_2' }).Count) { "338: after daemon p2_2 failed, the run went '$(@(Get-RunPairs $r) -join ', ')' and logged '$($r.Logs -join ' / ')'" }
        $r = Invoke-RustSteps $plan 'changed' $recs $uc -Omit @('svapna-agent/p2_3')
        if (@(Get-RunPairs $r).Count -or -not @($r.Logs | Where-Object { $_ -match '^stop \| no test executable was built for the selected svapna-agent/p2_3' }).Count) { "339a: a selected pair with no executable ran '$(@(Get-RunPairs $r) -join ', ')' and logged '$($r.Logs -join ' / ')'" }
        $r = Invoke-RustSteps $plan 'changed' $recs $uc -BuildCode 101
        if (@(Get-RunPairs $r).Count -or -not @($r.Logs | Where-Object { $_ -match '^stop \| step failed \(exit code 101\): cargo test --no-run' }).Count) { "340: a failed build ran '$(@(Get-RunPairs $r) -join ', ')' and logged '$($r.Logs -join ' / ')'" }
        $script:Mode = 'full'
        $r = Invoke-RustSteps (Get-Plan $null 'full mode') 'full' $null $uc 'full mode'
        if ((@(Get-TestCalls $r) -join ' | ') -cne 'test --workspace --locked --no-fail-fast' -or @(Get-RunPairs $r).Count) { "341/385a: full mode runs '$($r.Calls -join ' | ')', expected one cargo test --workspace --locked --no-fail-fast" }
        if (@($r.Lists).Count -or @($r.Skips).Count) { "358a/385a: full mode lists or skips tests: $(@($r.Lists) -join ', ') / $(@($r.Skips) -join ' | ')" }
        $script:Mode = 'hook'
        $crates = Get-LiveCrates
        foreach ($h in @(@('342a a test file', @(New-Rec $liveP2_3), $null), @('342b Cargo.lock', @(New-Rec 'Cargo.lock'), @{ Lock = @{ All = ''; Crates = @('svapna-store') }; RootManifestMembersOnly = $false }), @('342c agent''s lib', @(New-Rec 'crates/agent/src/lib.rs'), $null))) {
            $hp = Get-Plan (Get-LiveSelection $h[1] @{} $null $h[2]) ''
            $r = Invoke-RustSteps $hp 'hook' $h[1] $crates
            if (@(Get-TestCalls $r).Count -or @(Get-RunPairs $r).Count -or $hp['types'].Run) { "342 $($h[0]): hook mode builds, runs or checks types: $($r.Calls -join ' | ')" }
            if ($h[0] -match '342a') {
                $cl = @(Get-ClippyCalls $r)
                if ($cl.Count -ne 1 -or (Get-PFlags $cl[0]) -cne 'svapna-agent svapna-policy') { "342a (Q46): hook clippy is '$($cl -join ' | ')', expected -p svapna-agent (the pair's crate) and -p svapna-policy (the a1 scanner)" }
            }
        }
    }
    finally { $script:Mode = $savedMode; $env:SVAPNA_TESTS_FULL = $savedFull }
}

Test-Case -ScriptCase 'T-P1.0-339b (unit)' 'a selected pair whose executable does not exist stops the run naming the pair (C24.20)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    # 339b in a runspace of its own: a surrounding try would turn the missing command into a terminating error, which ci.ps1's loop does not have.
    $fns = @($fnAsts | Where-Object { @('Add-StepLog', 'Invoke-Step') -contains $_.Name } | ForEach-Object { $_.Extent.Text }) -join "`n"
    $exe = Join-Path $root 'target/svapna-no-such-test-0123abcd.exe'
    $body = 'Set-StrictMode -Version Latest; $ErrorActionPreference = ''Stop''; $script:stepLog = New-Object System.Collections.Generic.List[object]; $script:stepWhy = ''''; function Write-Host { }; function Stop-Ci([string]$Message) { "stop: $Message"; exit 1 }; $exePath = $args[0]; Invoke-Step ''test svapna-agent/p2_3'' { & $exePath }; @($script:stepLog | ForEach-Object { "log: $($_.Name) $($_.Status)" })'
    $ps = [powershell]::Create()
    try {
        $out = @($ps.AddScript($fns + "`n" + $body).AddArgument($exe).Invoke() | ForEach-Object { "$_" })
        if (-not @($out | Where-Object { $_ -match '^stop: .*svapna-agent/p2_3' }).Count) { "339b: a test executable that does not exist does not stop the run naming the pair; ci.ps1's Invoke-Step reports '$($out -join ' / ')'" }
    }
    finally { $ps.Dispose() }
}

Test-Case -ScriptCase 'T-P1.0-335 (unit)' 'the build''s JSON: a compiler-artifact with a test profile and an executable gives its crate (by manifest folder) and target, fresh or not; nothing else does (C24.20)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $crates = New-RunCrates
    $man = { param($dir) ConvertTo-Json -Compress -InputObject (Join-Path ([System.IO.Path]::GetFullPath((Join-Path $root $dir))) 'Cargo.toml') }
    $exe = { param($n) ConvertTo-Json -Compress -InputObject (Join-Path $root "target/debug/deps/$n-0123abcd.exe") }
    $art = { param($dir, $pkg, $name, $kind, $test, $x, $fresh = 'false') "{`"reason`":`"compiler-artifact`",`"package_id`":`"$pkg`",`"manifest_path`":$(& $man $dir),`"target`":{`"name`":`"$name`",`"kind`":[`"$kind`"]},`"profile`":{`"test`":$test},`"executable`":$x,`"fresh`":$fresh}" }
    $lines = @(
        (& $art 'crates/agent/' 'path+file:///ws/crates/agent#svapna-agent@0.1.0' 'p2_3' 'test' 'true' (& $exe 'p2_3')),
        (& $art 'crates/agent/' 'svapna-agent 0.1.0 (path+file:///ws/crates/agent)' 'p2_2' 'test' 'true' (& $exe 'p2_2') 'true'),
        (& $art 'crates/daemon/' 'path+file:///ws/crates/daemon#svapna-daemon@0.1.0' 'p2_2' 'test' 'true' (& $exe 'p2_2d')),
        (& $art 'crates/daemon/' 'path+file:///ws/crates/daemon#svapna-daemon@0.1.0' 'svapna_daemon_lib' 'lib' 'true' (& $exe 'svapna_daemon_lib')),
        (& $art 'crates/daemon/' 'path+file:///ws/crates/daemon#svapna-daemon@0.1.0' 'svapna-daemon' 'bin' 'true' (& $exe 'svapna-daemon')),
        (& $art 'crates/daemon/' 'path+file:///ws/crates/daemon#svapna-daemon@0.1.0' 'svapna-daemon' 'bin' 'false' (& $exe 'svapna-daemon-run')),
        (& $art 'crates/daemon/' 'path+file:///ws/crates/daemon#svapna-daemon@0.1.0' 'build-script-build' 'custom-build' 'false' 'null'),
        (& $art 'crates/agent/' 'path+file:///ws/crates/agent#svapna-agent@0.1.0' 'svapna_agent' 'lib' 'true' 'null'),
        (& $art 'crates/elsewhere/' 'registry+https://github.com/rust-lang/crates.io-index#serde@1.0.230' 'serde' 'lib' 'true' (& $exe 'serde')),
        '{"reason":"compiler-message","package_id":"x","message":{"rendered":"compiler-artifact"}}',
        '{"reason":"build-script-executed","package_id":"x","out_dir":"y"}',
        '{"reason":"build-finished","success":true}',
        ''
    )
    $got = @(Get-TestExecutables $lines $crates $root | ForEach-Object { "$($_.Crate)/$($_.Target)" })
    $want = 'svapna-agent/p2_3,svapna-agent/p2_2,svapna-daemon/p2_2,svapna-daemon/svapna_daemon_lib,svapna-daemon/svapna-daemon'
    if (($got -join ',') -cne $want) { "the executables are '$($got -join ', ')', expected '$want' in that order" }
}

Test-Case 'T-P1.0-343/344 (static)' 'every workspace library sets doctest = false; gen-types.ps1 runs exactly cargo test -p svapna-protocol --lib --locked export_bindings (C24.20, C24.21)' {
    $doctest = {
        param($Packages)
        foreach ($p in @($Packages)) {
            foreach ($t in @($p.targets | Where-Object { @($_.kind | Where-Object { $_ -in @('lib', 'rlib', 'dylib', 'cdylib', 'staticlib', 'proc-macro') }).Count })) {
                if ($t.doctest -ne $false) { "$($p.name): its library $($t.name) runs doc tests (no [lib] doctest = false)" }
            }
        }
    }
    $meta = Get-CargoMetadata
    $libs = @($meta.packages | Where-Object { @($_.targets | Where-Object { @($_.kind) -contains 'lib' -or @($_.kind) -contains 'rlib' }).Count })
    if ($libs.Count -lt 9) { "343: only $($libs.Count) workspace members have a library" }
    & $doctest $meta.packages
    $bad = @([pscustomobject]@{ name = 'svapna-judge'; targets = @([pscustomobject]@{ name = 'svapna_judge'; kind = @('lib'); doctest = $true }) })
    if (@(& $doctest $bad).Count -eq 0) { '343 self-test: a library with doc tests passes' }
    $check = {
        param([string]$Text)
        $calls = @($Text -split "`r?`n" | Where-Object { $_ -notmatch '^\s*#' -and $_ -match '\bcargo\b' -and $_ -notmatch 'Write-Host|throw ' })
        if ($calls.Count -ne 1 -or $calls[0].Trim() -cne '& cargo test -p svapna-protocol --lib --locked export_bindings') { "gen-types.ps1's cargo calls are '$(($calls | ForEach-Object { $_.Trim() }) -join ' | ')'" }
    }
    $gt = Read-Text 'scripts/gen-types.ps1'
    & $check $gt
    foreach ($v in @(@('--workspace', '-p svapna-protocol --lib', '--workspace --lib'), @('another -p', '-p svapna-protocol --lib', '-p svapna-protocol -p svapna-agent --lib'), @('no --lib', '--lib --locked', '--locked'))) {
        $s = $gt.Replace($v[1], $v[2])
        if ($s -ceq $gt -or @(& $check $s).Count -eq 0) { "344 self-test: the check misses $($v[0])" }
    }
}

Test-Case 'T-P1.0-346/347 (unit)' 'a test-only change skips the debug app build and, outside provider, devtools clippy; a test file under crates/protocol/tests/ selects its pair, the types check and the frontend steps (C24.21, C24.2, Q43)' {
    if ($selectionLoadError) { "could not load ci.ps1's functions: $selectionLoadError"; return }
    $liveP2_3 = Get-LiveP2_3File; if (-not $liveP2_3) { "no live test file under crates/agent/tests/p2_3/ (other than main.rs) is reached only by agent p2_3"; return }
    $savedMode = $script:Mode; $savedApp = $script:AppBuild
    try {
        $script:Mode = 'changed'
        $bRun = $liveP2_3
        foreach ($row in @(
                @('346a an agent test file', @(New-Rec $bRun), @{}, 'debug', $false, $false),
                @('346b the app''s relay test', @(New-Rec 'app/src-tauri/tests/relay.rs'), @{}, 'debug', $false, $false),
                @('346c a judge a2 test file (provider a2 scanner)', @(New-Rec 'crates/judge/tests/a2/flow.rs'), @{}, 'debug', $false, $true),
                @('346d (a) plus protocol''s lib', @((New-Rec $bRun), (New-Rec 'crates/protocol/src/lib.rs')), @{}, 'debug', $true, $true),
                @('346e an unreached new ipc test file', @(New-Rec 'crates/ipc/tests/x.rs' 'A'), @{ 'crates/ipc/tests/x.rs' = "//! new.`n" }, 'debug', $true, $true),
                @('346f (a) with -AppBuild release', @(New-Rec $bRun), @{}, 'release', $true, $false))) {
            $script:AppBuild = $row[3]
            $sel = Get-LiveSelection $row[1] $row[2]
            $plan = Get-Plan $sel ''
            if ($plan['app'].Run -ne $row[4]) { "$($row[0]): the app build runs=$($plan['app'].Run), expected $($row[4])" }
            if ($plan['devtools'].Run -ne $row[5]) { "$($row[0]): devtools clippy runs=$($plan['devtools'].Run), expected $($row[5])" }
            if ($row[0] -match '346b' -and @($plan['testPairs']) -cnotcontains 'svapna-app/relay') { '346b: svapna-app relay does not run' }
        }
        $script:AppBuild = 'debug'
        $sel = Get-LiveSelection @(New-Rec 'crates/protocol/tests/p2_2.rs')
        if (@(Get-WholeCrates $sel).Count -or @($sel.TestPairs) -cnotcontains 'svapna-protocol/p2_2' -or @($sel.TestPairs | Where-Object { $_ -cne 'svapna-protocol/p2_2' -and $_ -cne 'svapna-policy/a1' }).Count) { "347: whole '$((Get-WholeCrates $sel) -join ', ')', pairs '$(@($sel.TestPairs) -join ', ')', expected protocol p2_2 (and the a1 scanner)" }
        if ($null -eq $sel.Types -or $null -eq $sel.Frontend) { '347 (Q43): a protocol test file does not select the types check and the frontend steps' }
    }
    finally { $script:Mode = $savedMode; $script:AppBuild = $savedApp }
}

# --- A daily test run (22 Dec 2026): T-P1.0-352 to 386 in docs/specs/p1.0-bootstrap-tests.md, on ci.ps1's own functions.

# C24.22: the spec's daily list, by 'crate/target' (Paril, 22 Dec 2026).
$specDailyTests = [ordered]@{
    'svapna-agent/p1_4'          = @('perf_fsinfo::perf70_tag_query_only_for_reparse_points', 'perf_search::perf79_relative_path_only_on_match')
    'svapna-agent/p2_2'          = @('j_perf::perf14_exec_path_timeout', 'j_perf::perf14_store_timeout', 'j_perf::perf14_workspace_timeout', 'j_perf::perf15_cancel_latency', 'j_perf::perf16_large_output_drains', 'j_perf::perf17_exec_path_runs_once',
        'perf_copy::seams::perf94_endless_growth_hits_the_deadline', 'perf_copy::seams::perf97_cancel_mid_copy', 'perf_copy::seams::perf98_deadline_mid_copy',
        'perf_dirs::perf111_a', 'perf_dirs::perf111_b_many_in_existing_folder', 'perf_dirs::seams::perf112_one_create_per_distinct_parent',
        'perf_status::perf89_h', 'perf_status::seams::perf90_listings_and_metadata_counts', 'perf_status::seams::perf91_failed_listing_once', 'perf_status::seams::perf92_exact_parent_key',
        'perf_walk::seams::perf84_matcher_before_entries_and_subfolders', 'perf_walk::seams::perf85_no_gitignore_no_probe', 'perf_walk::seams::perf85_probes_only_where_listed', 'perf_walk::seams::perf86_one_listing_alive_in_a_deep_tree')
    'svapna-agent/p2_3'          = @('i_perf::perf17_exec_path_only_without_registry_install', 'i_perf::perf18_live_detection_skips_exec_path')
    'svapna-agent/perf_same'     = @('rows::perf22_config_rows', 'rows::perf23_config_read_fails', 'rows::perf24_object_format_and_base', 'rows::perf25_shared_diff', 'rows::perf26_one_hash_object', 'rows::perf27_batched_commit_check', 'rows::perf28_version_once_per_operation', 'rows::perf29_calls_per_close')
    'svapna-daemon/golden'       = @('g_real::daily_t01_the_set_is_fixed_bytes', 'g_real::daily_t18_the_whole_recording_twice', 'g_real::daily_t24_the_whole_run_with_bait', 'g_real::daily_t24_the_whole_run_with_right_answers',
        'h_live::daily_t28_a_provider_that_is_full', 'h_live::daily_t30_a_look_that_was_not_read', 'h_live::daily_t31_a_look_that_was_not_read', 'h_live::daily_t31_no_looks_after_an_unread_chat', 'h_live::daily_t30_a_trap_that_falls_in_the_first_look', 'h_live::daily_t30_stopped_once_and_cut_short', 'h_live::daily_t31_looks_that_find_too_little', 'h_live::daily_t31_more_looks_are_replayed',
        'h_live::daily_t32_a_recording_that_cannot_be_written', 'h_live::daily_t33_a_model_that_learns_nothing', 'h_live::daily_t33_a_worse_prompt_is_caught', 'h_live::daily_t33_rubbish_with_traps')
    'svapna-daemon/mcp2'         = @('sign_in::s40_a_call', 'sign_in::s40_a_lookup', 'sign_in::s41_a_card_that_waited', 'sign_in::s41_remembered_tools', 'sign_in::s42_secrets')
    'svapna-daemon/perf_log'     = @('a_workspace::perf01_prepare_line', 'a_workspace::perf02_close_lines', 'a_workspace::perf03_git_calls_edges', 'b_probe::perf04_probe_line', 'c_model::perf06_fields_and_times', 'c_model::perf07_retries_and_edges', 'c_model::perf08_one_line_per_call', 'd_session::perf09_session_lines')
    'svapna-daemon/perf_z5_seams' = @('perf50_list_does_not_read_the_transcript')
    'svapna-dream/d1'            = @('heavy::t51_many_random_nights', 'heavy::t70_size', 'heavy::t72_c_a_state_over_the_snapshots_cap')
    'svapna-dream/d10a'          = @('random::t03_no_sentence_of_a_model_in_any_note', 'random::t48_random_days')
    'svapna-dream/d2'            = @('limits::heavy_t48_too_much_text', 'random::heavy_t60_random_histories')
    'svapna-dream/d7'            = @('random::t26_t27_many_random_histories')
    'svapna-dream/d8'            = @('eight::t25_eight_weeks_of_real_nights', 'random::t20_many_ledgers', 'whole::t23_the_program')
    'svapna-ipc/perf_buffer'     = @('perf64_buffer_stays_bounded', 'perf64_stalled_reader_does_not_grow_the_buffer')
    'svapna-mcp/mcp2'            = @('p_find::s61_many_rights_before_the_link', 'p_net::s17_not_taken_at_a_renewal', 'p_net::s17_not_taken_at_the_exchange', 'p_net::s17_taken_at_a_renewal', 'p_net::s17_taken_at_the_exchange')
    'svapna-store/m1_git'        = @('history::heavy_ten_seconds_at_most')
    'svapna-store/p1_2'          = @('perf_probe::perf33_spawns_per_probe', 'perf_stream::perf44_marked_file_is_not_reparsed')
    'svapna-winsys/perf_spawn'   = @('perf11_in_job_from_the_start', 'perf13_returns_at_exit', 'perf13_cancel_and_deadline')
}

Test-Case 'T-P1.0-352 (static)' 'the daily list in ci.ps1 is the spec''s 86 tests in 18 targets, each with the file that defines it; every crate a member, every target a test target; perf05 and perf13_callers_use_the_helper stay on pull requests (C24.22)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $got = @($liveDailyTests.Keys | Sort-Object)
    $want = @($specDailyTests.Keys | Sort-Object)
    if (($got -join ',') -cne ($want -join ',')) { "the daily list names the targets '$($got -join ', ')', expected '$($want -join ', ')'" }
    $total = 0
    $meta = Get-CargoMetadata
    foreach ($pair in $want) {
        if (-not $liveDailyTests.ContainsKey($pair)) { continue }
        $rows = @($liveDailyTests[$pair])
        $total += $rows.Count
        $names = @($rows | ForEach-Object { $_.Name })
        if ((@($names | Sort-Object) -join ',') -cne (@($specDailyTests[$pair] | Sort-Object) -join ',')) { "${pair}: lists '$($names -join ', ')', expected '$($specDailyTests[$pair] -join ', ')'" }
        if (@($names | Sort-Object -Unique).Count -ne $names.Count) { "${pair}: a name is listed twice" }
        $crate, $target = $pair -split '/', 2
        $pkg = @($meta.packages | Where-Object { $_.name -ceq $crate })
        if ($pkg.Count -ne 1) { "$crate is not a workspace member"; continue }
        $t = @($pkg[0].targets | Where-Object { $_.name -ceq $target -and @($_.kind) -ccontains 'test' })
        if ($t.Count -ne 1) { "$crate has no test target $target"; continue }
        $src = (Get-RelPath $t[0].src_path).Replace('\', '/')
        foreach ($row in $rows) {
            $parts = @($row.Name -split '::')
            $file = if ($src.EndsWith('/main.rs') -and $parts.Count -gt 1) { $src.Substring(0, $src.Length - 7) + $parts[0] + '.rs' } else { $src }
            if ($row.File -cne $file) { "${pair} $($row.Name): its file is '$($row.File)', expected $file" }
            if ($parts.Count -eq 1 -and $src.EndsWith('/main.rs')) { "${pair} $($row.Name): a bare name in a target with a module tree" }
            if (-not (Test-Path -LiteralPath (Join-Path $root $row.File) -PathType Leaf)) { continue }
            $text = Read-Text $row.File
            if ($text -notmatch "\b$([regex]::Escape($parts[-1]))\b") { "${pair} $($row.Name): $($row.File) does not name $($parts[-1])" }
            if ($parts.Count -gt 2 -and $text -notmatch "(?m)^\s*mod\s+$([regex]::Escape($parts[1]))\b") { "${pair} $($row.Name): $($row.File) has no mod $($parts[1])" }
        }
    }
    if ($total -ne 86) { "the daily list holds $total tests, expected 86" }
    foreach ($keep in @(@('svapna-daemon/perf_log', 'perf05_no_path_or_text'), @('svapna-winsys/perf_spawn', 'perf13_callers_use_the_helper'))) {
        if ($liveDailyTests.ContainsKey($keep[0]) -and @($liveDailyTests[$keep[0]] | Where-Object { $_.Name -match [regex]::Escape($keep[1]) }).Count) { "$($keep[0]) lists $($keep[1]), which stays on pull requests" }
    }
    foreach ($h in @($liveHelpers.Keys)) { foreach ($t in @($liveHelpers[$h])) { if ($liveDailyTests.ContainsKey("$h/$t")) { "the helper target $h/$t is listed" } } }
}

Test-Case 'T-P1.0-353 (static)' 'the test-map rules fail when a listed file does not exist, naming the target and the path; the live list passes; ci.ps1 passes its list to them (C24.22)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $crates = Get-LiveCrates
    $sources = @{}
    foreach ($p in @(& git ls-files -- '*.rs')) { $full = Join-Path $root $p; if (Test-Path -LiteralPath $full -PathType Leaf) { $sources[$p] = [System.IO.File]::ReadAllText($full) } }
    foreach ($p in @(Get-TestMapRuleProblems $crates $sources $liveHelpers $liveScanners $liveDailyTests)) { "live: $p" }
    $with = { param([string]$Pair, [string]$Old, [string]$New) $d = @{}; foreach ($k in $liveDailyTests.Keys) { $d[$k] = @($liveDailyTests[$k] | ForEach-Object { if ($k -ceq $Pair -and $_.File -ceq $Old) { @{ Name = $_.Name; File = $New } } else { $_ } }) }; $d }
    $without = { param([string]$Path) $s = @{}; foreach ($k in $sources.Keys) { if ($k -cne $Path) { $s[$k] = $sources[$k] } }; $s }
    $samples = @(
        @('(a) perf_spawn.rs renamed to perf_spawn2.rs', (& $without 'crates/winsys/tests/perf_spawn.rs'), $liveDailyTests, 'svapna-winsys/perf_spawn', 'crates/winsys/tests/perf_spawn.rs'),
        @('(b) perf_log/d_session.rs deleted', (& $without 'crates/daemon/tests/perf_log/d_session.rs'), $liveDailyTests, 'svapna-daemon/perf_log', 'crates/daemon/tests/perf_log/d_session.rs'),
        @('(c) a listed path with a typo', $sources, (& $with 'svapna-ipc/perf_buffer' 'crates/ipc/tests/perf_buffer.rs' 'crates/ipc/tests/perf_bufer.rs'), 'svapna-ipc/perf_buffer', 'crates/ipc/tests/perf_bufer.rs'),
        @('(d) a listed file that is a folder', $sources, (& $with 'svapna-agent/p2_2' 'crates/agent/tests/p2_2/perf_dirs.rs' 'crates/agent/tests/p2_2'), 'svapna-agent/p2_2', 'crates/agent/tests/p2_2')
    )
    foreach ($k in $samples) {
        $hits = @(Get-TestMapRuleProblems $crates $k[1] $liveHelpers $liveScanners $k[2] | Where-Object { $_.Contains($k[3]) -and $_.Contains($k[4]) -and $_ -match 'does not exist' })
        if ($hits.Count -ne 1) { "$($k[0]): the rules do not fail once naming $($k[3]) and $($k[4])" }
    }
    if ($ciPs1.IndexOf('Get-TestMapRuleProblems $all $sources $helperTargets $scannerTargets $dailyTests') -lt 0) { 'ci.ps1 does not pass its daily list to the test-map rules' }
}

# C24.22: the arguments each test binary got in an Invoke-RustSteps run: pair -> @{ Exact; Names; Other; Count }.
function Get-RunSkips($Run) {
    $h = @{}
    foreach ($l in @($Run.Skips)) {
        $p, $a = $l -split ' :: ', 2
        $parts = @("$a" -split ' ' | Where-Object { $_ })
        $names = @(for ($i = 0; $i -lt $parts.Count; $i++) { if ($parts[$i] -ceq '--skip' -and $i + 1 -lt $parts.Count) { $parts[$i + 1]; $i++ } })
        $other = @(for ($i = 0; $i -lt $parts.Count; $i++) { if ($parts[$i] -ceq '--skip') { $i++ } elseif ($parts[$i] -cne '--exact') { $parts[$i] } })
        $h[$p] = @{ Exact = ($parts -ccontains '--exact'); Names = $names; Other = $other; Count = $parts.Count }
    }
    $h
}
# Problems with the skip arguments of $Pair in $Run: $Want the names it should skip ($null: it must not run).
function Test-RunSkips($Run, [string]$Pair, $Want, [string]$Label) {
    $all = Get-RunSkips $Run
    if ($null -eq $Want) { if ($all.ContainsKey($Pair)) { "${Label}: $Pair ran" }; return }
    if (-not $all.ContainsKey($Pair)) { "${Label}: $Pair did not run; ran '$(@($all.Keys | Sort-Object) -join ', ')' and logged '$($Run.Logs -join ' / ')'"; return }
    $g = $all[$Pair]
    $w = @($Want)
    if ((@($g.Names | Sort-Object) -join ',') -cne (@($w | Sort-Object) -join ',')) { "${Label}: $Pair skips '$($g.Names -join ', ')', expected '$($w -join ', ')'" }
    if (@($g.Names | Sort-Object -Unique).Count -ne @($g.Names).Count) { "${Label}: $Pair gets a --skip twice" }
    if ($g.Exact -ne ($w.Count -gt 0)) { "${Label}: $Pair has --exact=$($g.Exact) with $($w.Count) skips" }
    if (@($g.Other).Count) { "${Label}: $Pair gets other arguments: $($g.Other -join ' ')" }
}
# C24.26: problems unless $Pair ran with exactly its static-scan filters ('<module>::' each), no --exact and no --skip.
function Test-RunScan($Run, [string]$Pair, [string]$Label) {
    $all = Get-RunSkips $Run
    if (-not $all.ContainsKey($Pair)) { "${Label}: the static scans of $Pair did not run; ran '$(@($all.Keys | Sort-Object) -join ', ')'"; return }
    $want = @($liveScans[$Pair] | ForEach-Object { "$_::" })
    $g = $all[$Pair]
    if ($g.Exact -or @($g.Names).Count -or (@($g.Other) -join ' ') -cne ($want -join ' ')) { "${Label}: $Pair ran with '$(@($g.Other) -join ' ')' (exact=$($g.Exact), skips $(@($g.Names).Count)), expected exactly '$($want -join ' ')' (C24.26, Q63)" }
}
function Get-DailyNames([string]$Pair, [string]$NotFile = '') { @($liveDailyTests[$Pair] | Where-Object { -not $NotFile -or $_.File -cne $NotFile } | ForEach-Object { $_.Name }) }
# A changed-mode Invoke-RustSteps run of the live workspace for $Records, as ci.ps1 plans it.
function Invoke-LiveChanged($Records, [hashtable]$Overlay = @{}, [hashtable]$Lists = @{}) {
    $script:Mode = 'changed'
    $plan = Get-Plan (Get-LiveSelection @($Records) $Overlay) ''
    Invoke-RustSteps $plan 'changed' @($Records) (Get-LiveCrates) -Lists $Lists
}

Test-Case 'T-P1.0-354..359 (unit)' 'changed mode runs each listed binary with --exact and one --skip per daily test, bare names in a single-file target; a test whose own file changed runs, a format- or comment-only edit does not count; nothing is skipped with the switch at 1, on unknown paths or with an unclassified file; a daily-tier target chosen by its covered paths still skips (C24.22, C24.12, Q49, Q50)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    if ($liveDailyTests.Count -eq 0) { 'ci.ps1 has no daily list'; return }
    $dailyTests = $liveDailyTests
    $savedMode = $script:Mode; $savedFull = $env:SVAPNA_TESTS_FULL; $savedApp = $script:AppBuild
    try {
        $env:SVAPNA_TESTS_FULL = $null
        $script:AppBuild = 'debug'
        $r = Invoke-LiveChanged @(New-Rec 'crates/winsys/src/lib.rs')
        Test-RunSkips $r 'svapna-winsys/perf_spawn' @('perf11_in_job_from_the_start', 'perf13_returns_at_exit', 'perf13_cancel_and_deadline') '354a'
        Test-RunSkips $r 'svapna-winsys/p2_3_spy' @() '354a'
        # C24.26: agent is heavy, so its source change runs its unit targets and the static scans, not p1_4, p2_2, p2_3 or perf_same.
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/src/lib.rs')
        foreach ($p in @('svapna-agent/p1_4', 'svapna-agent/p2_3', 'svapna-agent/perf_same', 'svapna-agent/p2_2')) { Test-RunSkips $r $p $null '354b/389b (heavy agent)' }
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/Cargo.toml')
        foreach ($p in @('svapna-agent/p1_4', 'svapna-agent/p2_3', 'svapna-agent/perf_same', 'svapna-agent/p2_2')) { Test-RunSkips $r $p (Get-DailyNames $p) '354b/395b (agent''s own Cargo.toml)' }
        $r = Invoke-LiveChanged @(New-Rec 'crates/ipc/src/lib.rs')
        Test-RunSkips $r 'svapna-ipc/perf_buffer' (Get-DailyNames 'svapna-ipc/perf_buffer') '354c'
        foreach ($p in @((Get-RunSkips $r).Keys)) { if ($liveScans.ContainsKey($p)) { Test-RunScan $r $p '354c/397a' } elseif (-not $liveDailyTests.ContainsKey($p)) { Test-RunSkips $r $p @() '354c unlisted' } }
        $p22 = 'svapna-agent/p2_2'
        $rows = @(
            @('356a perf_dirs.rs', @(New-Rec 'crates/agent/tests/p2_2/perf_dirs.rs'), @(@{ P = $p22; W = (Get-DailyNames $p22 'crates/agent/tests/p2_2/perf_dirs.rs') })),
            @('356b perf_spawn.rs', @(New-Rec 'crates/winsys/tests/perf_spawn.rs'), @(@{ P = 'svapna-winsys/perf_spawn'; W = @() })),
            @('356c perf_log/d_session.rs', @(New-Rec 'crates/daemon/tests/perf_log/d_session.rs'), @(@{ P = 'svapna-daemon/perf_log'; W = (Get-DailyNames 'svapna-daemon/perf_log' 'crates/daemon/tests/perf_log/d_session.rs') })),
            @('356d perf_same/rows.rs', @(New-Rec 'crates/agent/tests/perf_same/rows.rs'), @(@{ P = 'svapna-agent/perf_same'; W = @() })),
            @('356e p2_2/main.rs, not a listed file', @(New-Rec 'crates/agent/tests/p2_2/main.rs'), @(@{ P = $p22; W = (Get-DailyNames $p22) })),
            @('356f p2_2/h.rs, a helper module of listed tests', @(New-Rec 'crates/agent/tests/p2_2/h.rs'), @(@{ P = $p22; W = (Get-DailyNames $p22) }, @{ P = 'svapna-agent/perf_same'; W = (Get-DailyNames 'svapna-agent/perf_same') })),
            @('356g (a) and (b) together', @((New-Rec 'crates/agent/tests/p2_2/perf_dirs.rs'), (New-Rec 'crates/winsys/tests/perf_spawn.rs')), @(@{ P = $p22; W = (Get-DailyNames $p22 'crates/agent/tests/p2_2/perf_dirs.rs') }, @{ P = 'svapna-winsys/perf_spawn'; W = @() })),
            @('357a rustfmt-only perf_spawn.rs and winsys code', @((New-Rec 'crates/winsys/tests/perf_spawn.rs' 'M' 'rustfmt'), (New-Rec 'crates/winsys/src/lib.rs')), @(@{ P = 'svapna-winsys/perf_spawn'; W = (Get-DailyNames 'svapna-winsys/perf_spawn') })),
            @('357b a comment in perf_dirs.rs and agent''s Cargo.toml', @((New-Rec 'crates/agent/tests/p2_2/perf_dirs.rs' 'M' 'comments'), (New-Rec 'crates/agent/Cargo.toml')), @(@{ P = $p22; W = (Get-DailyNames $p22) })),
            @('357c a doc comment in perf_spawn.rs counts as code', @(New-Rec 'crates/winsys/tests/perf_spawn.rs'), @(@{ P = 'svapna-winsys/perf_spawn'; W = @() })),
            @('358g a select-everything change (Q50)', @((New-Rec '.gitattributes'), (New-Rec 'crates/agent/src/lib.rs')), @(@{ P = 'svapna-agent/p1_4'; W = (Get-DailyNames 'svapna-agent/p1_4') })),
            @('359a/402b workspace/mod.rs (no covered paths now)', @(New-Rec 'crates/agent/src/workspace/mod.rs'), @(@{ P = $p22; W = $null }, @{ P = 'svapna-agent/p2_8'; W = $null })),
            @('359b the shared lab fixture', @(New-Rec 'crates/agent/tests/p1_4/fixture.rs'), @(@{ P = 'svapna-agent/p1_4'; W = (Get-DailyNames 'svapna-agent/p1_4') }, @{ P = $p22; W = (Get-DailyNames $p22) })),
            @('359c/389a daemon code', @(New-Rec 'crates/daemon/src/lib.rs'), @(@{ P = 'svapna-daemon/perf_log'; W = $null }, @{ P = 'svapna-daemon/perf_z5_seams'; W = $null }, @{ P = 'svapna-daemon/o3'; W = $null })),
            @('359d perf_walk.rs', @(New-Rec 'crates/agent/tests/p2_2/perf_walk.rs'), @(@{ P = $p22; W = (Get-DailyNames $p22 'crates/agent/tests/p2_2/perf_walk.rs') }))
        )
        foreach ($k in $rows) {
            $r = Invoke-LiveChanged $k[1]
            foreach ($w in $k[2]) { Test-RunSkips $r $w.P $w.W $k[0] }
            if ($k[0] -match '^359c') { Test-RunScan $r 'svapna-daemon/p2_5' '359c/389a/402b'; Test-RunScan $r 'svapna-daemon/o5' '359c/389a' }
        }
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/tests/p2_2/perf_dirs.rs' 'M' 'comments')
        if (@(Get-RunPairs $r).Count -or @($r.Lists).Count) { "357d: a comment-only change of a listed file runs '$(@(Get-RunPairs $r) -join ', ')'" }
        $newName = 'perf_new::perf999_new_daily_test'
        $dailyTests = @{}
        foreach ($k in $liveDailyTests.Keys) { $dailyTests[$k] = @($liveDailyTests[$k]) }
        $dailyTests[$p22] = @($liveDailyTests[$p22]) + @(@{ Name = $newName; File = 'crates/agent/tests/p2_2/perf_new.rs' })
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/tests/p2_2/perf_new.rs' 'A') @{ 'crates/agent/tests/p2_2/perf_new.rs' = "#[test]`nfn perf999_new_daily_test() {}`n" } @{ $p22 = @(Get-DailyNames $p22) + @($newName) }
        Test-RunSkips $r $p22 (Get-DailyNames $p22) '356h a new daily test in a new file'
        $dailyTests = $liveDailyTests
        $env:SVAPNA_TESTS_FULL = '1'
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/Cargo.toml')
        foreach ($p in @('svapna-agent/p1_4', 'svapna-agent/p2_3', 'svapna-agent/perf_same', $p22)) { Test-RunSkips $r $p @() '358b SVAPNA_TESTS_FULL=1' }
        foreach ($v in @('0', 'true', 'TRUE', 'yes', ' 1', '1 ', '01')) {
            $env:SVAPNA_TESTS_FULL = $v
            $r = Invoke-LiveChanged @(New-Rec 'crates/agent/Cargo.toml')
            Test-RunSkips $r 'svapna-agent/p1_4' (Get-DailyNames 'svapna-agent/p1_4') "358c SVAPNA_TESTS_FULL='$v'"
        }
        $env:SVAPNA_TESTS_FULL = $null
        $script:Mode = 'changed'
        $r = Invoke-RustSteps (Get-Plan $null 'fail closed: the diff could not be computed') 'changed' $null (Get-LiveCrates) 'fail closed: the diff could not be computed'
        foreach ($p in @($liveDailyTests.Keys)) { Test-RunSkips $r $p @() '358d unknown paths' }
        if (@($r.Logs | Where-Object { $_ -match '^daily tests \(' -and $_ -match 'the changed paths are unknown' }).Count -lt 1) { "358d: no daily-test line says the changed paths are unknown: $($r.Logs -join ' / ')" }
        $r = Invoke-RustSteps (Get-Plan (Get-Selection @(New-Rec 'crates/agent/src/lib.rs') $null) '') 'changed' @(New-Rec 'crates/agent/src/lib.rs') $null
        if (@($r.Skips | Where-Object { $_ -match '--skip' }).Count -or (@(Get-TestCalls $r) -join ' | ') -cne 'test --workspace --locked') { "358e (Q49): with cargo metadata failing the run is '$($r.Calls -join ' | ')'" }
        $recs = @((New-Rec 'NOTES.txt'), (New-Rec 'crates/agent/src/lib.rs'))
        if ($recs[0].Class -cne 'unclassified') { "358f: NOTES.txt is class '$($recs[0].Class)', not unclassified" }
        $r = Invoke-LiveChanged $recs
        foreach ($p in @((Get-RunSkips $r).Keys)) { Test-RunSkips $r $p @() '358f an unclassified file (Q50)' }
        if (-not @((Get-RunSkips $r).Keys | Where-Object { $liveDailyTests.ContainsKey($_) }).Count) { '358f: no listed target ran' }
    }
    finally { $script:Mode = $savedMode; $env:SVAPNA_TESTS_FULL = $savedFull; $script:AppBuild = $savedApp }
}

Test-Case 'T-P1.0-360/361/364..366 (unit)' 'before a listed binary runs, ci.ps1 lists its tests, also with the switch on, and no other binary; a listed name missing from the list stops the run there; the log gives each listed target''s skipped count, 0 included, and says when a target runs none; full and hook mode list, skip and log none (C24.22, C24.5, C24.13, Q51, Q53, Q54)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    if ($liveDailyTests.Count -eq 0) { 'ci.ps1 has no daily list'; return }
    $dailyTests = $liveDailyTests
    $spawn = 'svapna-winsys/perf_spawn'
    $savedMode = $script:Mode; $savedFull = $env:SVAPNA_TESTS_FULL; $savedApp = $script:AppBuild
    $dailyLines = { param($Run) @($Run.Logs | Where-Object { $_ -match '^daily tests \(' }) }
    try {
        $env:SVAPNA_TESTS_FULL = $null
        $script:AppBuild = 'debug'
        foreach ($sw in @($null, '1')) {
            $env:SVAPNA_TESTS_FULL = $sw
            $r = Invoke-LiveChanged @(New-Rec 'crates/winsys/src/lib.rs')
            $winsysLists = @($r.Lists | Where-Object { $_.StartsWith('svapna-winsys/') })
            if (($winsysLists -join ',') -cne $spawn) { "360a/c switch '$sw': winsys lists '$($winsysLists -join ', ')', expected perf_spawn only" }
            $li = [array]::IndexOf($r.Calls, "list $spawn")
            $ri = @(for ($i = 0; $i -lt $r.Calls.Count; $i++) { if ($r.Calls[$i].StartsWith("run $spawn ")) { $i } })
            if ($li -lt 0 -or $ri.Count -ne 1 -or $ri[0] -lt $li) { "360a/c switch '$sw': perf_spawn is not listed once before it runs once: $($r.Calls -join ' | ')" }
            foreach ($p in @($r.Lists)) { if (-not $liveDailyTests.ContainsKey($p) -and -not $liveScans.ContainsKey($p)) { "360: the unlisted $p was listed" } }
            foreach ($p in @($liveScans.Keys)) { if (@($r.Lists) -cnotcontains $p) { "397d/398 switch '$sw': the static-scan target $p is not listed before its filtered run (C24.26)" } }
            if (@($r.Lists | Sort-Object -Unique).Count -ne @($r.Lists).Count) { "360 switch '$sw': a target was listed twice" }
        }
        $env:SVAPNA_TESTS_FULL = $null
        $r = Invoke-LiveChanged @(New-Rec 'crates/ipc/src/lib.rs')
        if (@($r.Lists | Where-Object { $_.StartsWith('svapna-ipc/') }) -join ',' -cne 'svapna-ipc/perf_buffer') { "360b: ipc lists '$(@($r.Lists) -join ', ')', expected perf_buffer only" }
        $others = @('other_test', 'perf13_callers_use_the_helper')
        foreach ($k in @(
                @('361a perf13_returns_at_exit missing', (@('perf11_in_job_from_the_start', 'perf13_cancel_and_deadline') + $others), $true),
                @('361b perf13_returns_at_exit_v2 instead', (@('perf11_in_job_from_the_start', 'perf13_returns_at_exit_v2', 'perf13_cancel_and_deadline') + $others), $true),
                @('361c the name is listed (an ignored test is listed too)', (@('perf11_in_job_from_the_start', 'perf13_returns_at_exit', 'perf13_cancel_and_deadline') + $others), $false),
                @('361d an extra unlisted test', (@('perf11_in_job_from_the_start', 'perf13_returns_at_exit', 'perf13_cancel_and_deadline', 'perf13_new_one') + $others), $false))) {
            $r = Invoke-LiveChanged @((New-Rec 'crates/winsys/src/lib.rs'), (New-Rec 'crates/ipc/src/lib.rs')) @{} @{ $spawn = $k[1] }
            $stop = @($r.Logs | Where-Object { $_ -match '^stop \| ' })
            if ($k[2]) {
                if ($stop.Count -ne 1 -or $stop[0] -notmatch [regex]::Escape("$spawn does not list the daily tests perf13_returns_at_exit")) { "$($k[0]): the run does not stop naming $spawn and perf13_returns_at_exit: $($r.Logs -join ' / ')" }
                if (@(Get-RunPairs $r) -ccontains $spawn) { "$($k[0]): perf_spawn ran" }
                if ($r.Calls[-1] -cne "list $spawn") { "$($k[0]): calls went on after the stop: $($r.Calls[-1])" }
            }
            else {
                if ($stop.Count) { "$($k[0]): the run stopped: $($stop -join ' / ')" }
                Test-RunSkips $r $spawn (Get-DailyNames $spawn) $k[0]
            }
        }
        $count = { param($Run, [string]$Pair) @($Run.Logs | Where-Object { $_.StartsWith("daily tests ($Pair) | ") }) }
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/Cargo.toml') @{} @{ 'svapna-agent/perf_same' = @(Get-DailyNames 'svapna-agent/perf_same') }
        foreach ($k in @(@('svapna-agent/p1_4', 2), @('svapna-agent/p2_3', 2))) {
            $l = @(& $count $r $k[0])
            if ($l.Count -ne 1 -or $l[0] -notmatch "^daily tests \($([regex]::Escape($k[0]))\) \| $($k[1]) skipped \| $($k[1]) of its $($k[1]) daily tests skipped; they run in the daily full run \(C24\.22\)$") { "364a: $($k[0]) logs '$($l -join ' / ')', expected one line with $($k[1]) skipped" }
        }
        $l = @(& $count $r 'svapna-agent/perf_same')
        if ($l.Count -ne 1 -or $l[0] -cne 'daily tests (svapna-agent/perf_same) | 8 skipped | ran none: all its 8 tests are daily tests, which run in the daily full run (C24.22)') { "365a: perf_same logs '$($l -join ' / ')'" }
        Test-RunSkips $r 'svapna-agent/perf_same' (Get-DailyNames 'svapna-agent/perf_same') '365a (Q54: the binary runs with eight --skip)'
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/tests/perf_same/main.rs') @{} @{ 'svapna-agent/perf_same' = @(Get-DailyNames 'svapna-agent/perf_same') }
        if (@(& $count $r 'svapna-agent/perf_same') -join '' -notmatch '\| 8 skipped \| ran none: all its 8 tests are daily tests') { "365b: perf_same/main.rs alone logs '$(@(& $count $r 'svapna-agent/perf_same') -join ' / ')'" }
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/tests/perf_same/rows.rs') @{} @{ 'svapna-agent/perf_same' = @(Get-DailyNames 'svapna-agent/perf_same') }
        $l = @(& $count $r 'svapna-agent/perf_same')
        if ($l.Count -ne 1 -or $l[0] -match 'ran none' -or $l[0] -notmatch '\| 0 skipped \| 0 of its 8 daily tests skipped; .*; 8 run: the change touches their files$') { "365c: rows.rs logs '$($l -join ' / ')', expected 0 skipped and 8 run" }
        $r = Invoke-LiveChanged @((New-Rec 'crates/agent/tests/p2_2/perf_dirs.rs'), (New-Rec 'crates/winsys/tests/perf_spawn.rs'))
        $l = @(& $count $r 'svapna-agent/p2_2')
        if ($l.Count -ne 1 -or $l[0] -notmatch '^daily tests \(svapna-agent/p2_2\) \| 17 skipped \| 17 of its 20 daily tests skipped; they run in the daily full run \(C24\.22\); 3 run: the change touches their files$') { "364b: p2_2 logs '$($l -join ' / ')'" }
        $l = @(& $count $r $spawn)
        if ($l.Count -ne 1 -or $l[0] -notmatch '\| 0 skipped \| 0 of its 3 daily tests skipped; .*; 3 run: the change touches their files$') { "364b (Q53): perf_spawn logs '$($l -join ' / ')', expected its count of 0" }
        $env:SVAPNA_TESTS_FULL = '1'
        $r = Invoke-LiveChanged @(New-Rec 'crates/agent/Cargo.toml')
        foreach ($l in (& $dailyLines $r)) { if ($l -notmatch '\| 0 skipped \| .*SVAPNA_TESTS_FULL is 1$') { "364c: with the switch at 1 a target logs '$l'" } }
        if (-not @(& $dailyLines $r).Count) { '364c (Q53): with the switch at 1 no listed target logs its count of 0' }
        $env:SVAPNA_TESTS_FULL = $null
        $script:Mode = 'full'
        $r = Invoke-RustSteps (Get-Plan $null 'full mode') 'full' $null (Get-LiveCrates) 'full mode'
        if (@(& $dailyLines $r).Count -or @($r.Lists).Count -or @($r.Skips).Count) { "364d: full mode lists, skips or logs daily tests: $(@($r.Lists) -join ', ') / $((& $dailyLines $r) -join ' / ')" }
        $script:Mode = 'hook'
        foreach ($p in @('crates/winsys/src/lib.rs', 'crates/agent/tests/p2_2/perf_dirs.rs')) {
            $hr = @(New-Rec $p)
            $r = Invoke-RustSteps (Get-Plan (Get-LiveSelection $hr) '') 'hook' $hr (Get-LiveCrates)
            if (@(Get-TestCalls $r).Count -or @($r.Lists).Count -or @($r.Skips).Count -or @(& $dailyLines $r).Count) { "366 ${p}: hook mode tests, lists, skips or logs: $($r.Calls -join ' | ') / $($r.Logs -join ' / ')" }
            if (-not @(Get-ClippyCalls $r).Count) { "366 ${p}: hook mode runs no clippy" }
        }
    }
    finally { $script:Mode = $savedMode; $env:SVAPNA_TESTS_FULL = $savedFull; $script:AppBuild = $savedApp }
}

Test-Case -ScriptCase 'T-P1.0-360/361 (unit, --list)' 'ci.ps1 runs a listed binary with exactly --list --format terse from its crate''s folder and keeps the names of its tests; a call that fails, is missing or lists no test stops the run naming the target (C24.22, Q51, Q52)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $d = New-TempDir 'list'
    $savedLoc = Get-Location
    try {
        $fake = Join-Path $d 'fake.ps1'
        $log = Join-Path $d 'log.txt'
        [System.IO.File]::WriteAllText($fake, "[IO.File]::WriteAllText('$($log.Replace("'", "''"))', ((@(`$args) -join ' ') + '|' + (Get-Location).Path))`nforeach (`$l in @(`$env:SVAPNA_FAKE_LIST -split '~' | Where-Object { `$_ })) { `$l }`nexit [int]`$env:SVAPNA_FAKE_CODE`n")
        $crateDir = Join-Path $d 'crate'
        [void](New-Item -ItemType Directory -Force -Path $crateDir)
        function Stop-Ci([string]$Message) { throw "STOP-CI: $Message" }
        $run = {
            param([string]$List, [int]$Code, [string]$Exe = $fake)
            $env:SVAPNA_FAKE_LIST = $List
            $env:SVAPNA_FAKE_CODE = "$Code"
            if (Test-Path -LiteralPath $log) { Remove-Item -LiteralPath $log -Force }
            $msg = ''
            $names = @()
            try { $names = @(Get-ListedTests 'svapna-x/t9' $Exe $crateDir) } catch { $msg = $_.Exception.Message }
            @{ Names = $names; Stop = $msg; Log = $(if (Test-Path -LiteralPath $log) { [System.IO.File]::ReadAllText($log) } else { '' }) }
        }
        $r = & $run "a::x: test~b: test`r~bench_y: benchmark~" 0
        if ($r.Stop -or ($r.Names -join ',') -cne 'a::x,b') { "the names of 'a::x: test', 'b: test' and a benchmark are '$($r.Names -join ',')' $($r.Stop)" }
        $args0, $cwd = $r.Log -split '\|', 2
        if ($args0 -cne '--list --format terse') { "360: the list call got '$args0', expected exactly --list --format terse" }
        if ($cwd.TrimEnd('\', '/') -cne $crateDir.TrimEnd('\', '/')) { "360: the list call ran in '$cwd', expected the crate's folder $crateDir" }
        if ((Get-Location).Path.TrimEnd('\', '/') -cne [System.IO.Path]::GetFullPath($root).TrimEnd('\', '/')) { "360: the list call left the folder at '$((Get-Location).Path)'" }
        foreach ($k in @(@('361e/Q52 exit 101 with no output', '', 101, 'failed \(exit code 101\)'), @('Q52 exit 0 with no test', '', 0, 'holds no test'), @('Q52 only a benchmark', 'bench_y: benchmark', 0, 'holds no test'), @('Q52 a list, then exit 101', 'a: test', 101, 'failed \(exit code 101\)'))) {
            $r = & $run $k[1] $k[2]
            if ($r.Stop -notmatch '^STOP-CI: ' -or $r.Stop -notmatch 'svapna-x/t9' -or $r.Stop -notmatch $k[3]) { "$($k[0]): '$($r.Stop)', expected a stop naming svapna-x/t9" }
        }
        # In a runspace of its own, as in 339b: a surrounding try would turn the missing command into a terminating error, which ci.ps1's loop does not have.
        $fn = @($fnAsts | Where-Object { $_.Name -eq 'Get-ListedTests' } | ForEach-Object { $_.Extent.Text }) -join "`n"
        $body = 'Set-StrictMode -Version Latest; $ErrorActionPreference = ''Stop''; $root = $args[2]; function Stop-Ci([string]$Message) { throw "STOP-CI: $Message" }; $n = @(Get-ListedTests ''svapna-x/t9'' $args[0] $args[1]); "names: $($n -join '','')"'
        $ps = [powershell]::Create()
        try {
            $out = @()
            $errs = @()
            try { $out = @($ps.AddScript($fn + "`n" + $body).AddArgument((Join-Path $d 'no-such-binary.exe')).AddArgument($crateDir).AddArgument($root).Invoke() | ForEach-Object { "$_" }) }
            catch { $errs += "$($_.Exception.GetBaseException().Message)" }
            $errs += @($ps.Streams.Error | ForEach-Object { "$_" })
            if (-not @($errs | Where-Object { $_ -match '^STOP-CI: .*svapna-x/t9.*failed' }).Count) { "Q52 a missing binary: ci.ps1's Get-ListedTests gives '$($out -join ' / ')', errors '$($errs -join ' / ')', expected a stop naming svapna-x/t9" }
        }
        finally { $ps.Dispose() }
    }
    finally {
        Set-Location -LiteralPath $savedLoc
        $env:SVAPNA_FAKE_LIST = $null; $env:SVAPNA_FAKE_CODE = $null
        Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Test-Case -ScriptCase 'T-P1.0-372/373/385 (unit)' 'full mode runs cargo test --workspace --locked --no-fail-fast with SVAPNA_TESTS_FULL exactly 1 and every other call with the earlier value, which is back after the run, unset included, also after a failed test step; changed and hook mode never set it; changed mode keeps stopping at the first failure (C24.23, C24.24, C24.20, Q57)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $dailyTests = $liveDailyTests
    $uc = New-RunCrates
    $full = 'test --workspace --locked --no-fail-fast'
    $savedMode = $script:Mode; $savedFull = $env:SVAPNA_TESTS_FULL; $savedApp = $script:AppBuild
    $shown = { param($v) if ($null -eq $v) { '<unset>' } else { "'$v'" } }
    try {
        $script:AppBuild = 'debug'
        foreach ($k in @(@('372a unset', $null, @()), @('372b 0', '0', @()), @('372c 1', '1', @()), @('372d true', 'true', @()), @('372e unset, the test step fails', $null, @("cargo $full")))) {
            $env:SVAPNA_TESTS_FULL = $k[1]
            $script:Mode = 'full'
            $r = Invoke-RustSteps (Get-Plan $null 'full mode') 'full' $null $uc 'full mode' -FailPairs $k[2]
            $after = [Environment]::GetEnvironmentVariable('SVAPNA_TESTS_FULL', 'Process')
            if ((& $shown $after) -cne (& $shown $k[1])) { "$($k[0]): after the run the switch is $(& $shown $after), expected $(& $shown $k[1])" }
            if ((@($r.Envs | Where-Object { $_.StartsWith("cargo $full :: ") }) -join '|') -cne "cargo $full :: '1'") { "$($k[0]): the test step saw '$(@($r.Envs | Where-Object { $_ -match 'cargo test' }) -join ' | ')', expected '1' once" }
            $rest = @($r.Envs | Where-Object { -not $_.StartsWith("cargo $full :: ") })
            if (-not $rest.Count) { "$($k[0]): no other cargo call ran, so nothing shows the switch is off outside the test step" }
            foreach ($e in $rest) { if (-not $e.EndsWith(" :: $(& $shown $k[1])")) { "$($k[0]): '$e', expected the earlier value $(& $shown $k[1])" } }
            if ($k[2].Count -and -not @($r.Logs | Where-Object { $_ -match '^stop \| step failed \(exit code 101\): cargo test' }).Count) { "$($k[0]): the failed test step did not stop the run: $($r.Logs -join ' / ')" }
        }
        foreach ($sw in @($null, '1')) {
            $env:SVAPNA_TESTS_FULL = $sw
            foreach ($m in @('changed', 'hook')) {
                $script:Mode = $m
                $recs = @(New-Rec 'crates/agent/src/lib.rs')
                $r = Invoke-RustSteps (Get-Plan (Get-Selection $recs $uc) '') $m $recs $uc
                foreach ($e in @($r.Envs)) { if (-not $e.EndsWith(" :: $(& $shown $sw)")) { "373 $m, switch $(& $shown $sw): '$e'" } }
                if (-not @($r.Envs).Count) { "373 ${m}: no call ran" }
                $after = [Environment]::GetEnvironmentVariable('SVAPNA_TESTS_FULL', 'Process')
                if ((& $shown $after) -cne (& $shown $sw)) { "373 ${m}: after the run the switch is $(& $shown $after)" }
                if (@($r.Calls | Where-Object { $_ -match '--no-fail-fast' }).Count) { "385c ${m}: a call has --no-fail-fast: $($r.Calls -join ' | ')" }
            }
        }
        $env:SVAPNA_TESTS_FULL = $null
        $script:Mode = 'changed'
        $r = Invoke-RustSteps (New-TestPlan @() @('svapna-agent/p2_3', 'svapna-daemon/p2_2')) 'changed' @(New-Rec 'crates/agent/src/lib.rs') $uc -FailPairs @('svapna-agent/p2_3')
        if ((@(Get-RunPairs $r) -join ',') -cne 'svapna-agent/p2_3') { "385c: after agent p2_3 failed, changed mode ran '$(@(Get-RunPairs $r) -join ', ')'" }
    }
    finally { $script:Mode = $savedMode; $env:SVAPNA_TESTS_FULL = $savedFull; $script:AppBuild = $savedApp }
}

# --- P1.2 static checks (docs/specs/p1.2-storage-tests.md) -----------------

Test-Case 'T-P1.2-100' 'no database engine in the dependency graph (N4)' {
    $engines = @('rusqlite', 'libsqlite3-sys', 'sqlx', 'diesel', 'sea-orm', 'sled', 'redb', 'rocksdb', 'librocksdb-sys', 'lmdb', 'lmdb-rkv', 'heed', 'duckdb', 'surrealdb', 'fjall', 'native_db', 'polodb')
    $lock = Read-Text 'Cargo.lock'
    foreach ($e in $engines) {
        if ($lock -match ('(?m)^name = "' + [regex]::Escape($e) + '"\r?$')) { "Cargo.lock has the database crate $e" }
    }
}

Test-Case 'T-P1.2-86 (static)' 'generated TypeScript types exist for every P1.2 wire type (S1, S28, S37, S43)' {
    $need = @('ProjectResolveParams', 'ProjectResolveResult', 'ProjectAskParams', 'ProjectCandidate', 'ProjectAnswerParams', 'ProjectAnswerResult', 'ProjectWarningParams', 'ProjectWarningReason', 'FolderGitState', 'ConfigWarningParams', 'InvalidParamsData', 'InvalidParamsReason', 'StoreDamagedData', 'StoreDamagedReason')
    foreach ($n in $need) {
        if (-not (Test-Path -LiteralPath "app/src/generated/$n.ts")) { "app/src/generated/$n.ts is missing" }
    }
    $d = 'app/src/generated/StoreDamagedData.ts'
    if ((Test-Path -LiteralPath $d) -and (Read-Text $d) -notmatch '\breason\b') { 'StoreDamagedData has no reason field (S43)' }
    $c = 'app/src/generated/ConfigWarningParams.ts'
    if ((Test-Path -LiteralPath $c) -and (Read-Text $c) -notmatch '\bunreadable\b') { 'ConfigWarningParams has no unreadable field (S43)' }
}

Test-Case 'T-P1.2-01 (static)' 'P1.2 tests never point a store or daemon at the real svapna home' {
    foreach ($f in (Get-RustFiles 'crates/store/tests/') + (Get-RustFiles 'crates/daemon/tests/p1_2/')) {
        $t = Read-Text $f
        if ($t -match 'current_home\s*\(') { "${f}: resolves the current home (could be the real one)" }
        if ($t -match 'Store::open\s*\(\s*(svapna_ipc::home::)?default_home') { "${f}: opens a store on the default home" }
        if ($t -match 'set_var\s*\(\s*"SVAPNA_HOME"') { "${f}: sets SVAPNA_HOME on the test process" }
    }
}

$a2Commands = @('daemon_request', 'set_key', 'daemon_status', 'attach_events', 'ack_events', 'daemon_restart', 'quit_old_daemon', 'open_diagnostics_log', 'pick_folder', 'open_url')
# A4 W1, PR2: the one command A4 adds, granted as allow-notify-waiting.
$a2Commands += 'notify_waiting'
# B4 NT4: the page says whether the window's next close asks first.
$a2Commands += 'hold_close'

function Get-QuotedList([string]$Text, [string]$Pattern) {
    $m = [regex]::Match($Text, $Pattern)
    if (-not $m.Success) { return $null }
    return @([regex]::Matches($m.Groups[1].Value, '"([a-z_]+)"') | ForEach-Object { $_.Groups[1].Value })
}

function Get-AppSources {
    @(& git ls-files --cached --others --exclude-standard 'app/src' | Where-Object { $_ -match '\.(ts|tsx)$' -and $_ -notmatch '^app/src/(generated|tests)/' })
}

Test-Case 'T-P1.6-96' 'the window is granted exactly the relay commands; CSP as P1.0 C7 (A2, A4, C3, C26)' {
    $want = ($a2Commands | Sort-Object) -join ','
    $conf = (Read-Text 'app/src-tauri/tauri.conf.json') | ConvertFrom-Json
    $caps = @($conf.app.security.capabilities)
    if (($caps -join ',') -ne 'main') { "app.security.capabilities is '$($caps -join ', ')', expected only main" }
    $capFiles = @(& git ls-files --cached --others --exclude-standard 'app/src-tauri/capabilities')
    if (($capFiles -join ',') -ne 'app/src-tauri/capabilities/main.json') { "capability files: $($capFiles -join ', ')" }
    $main = (Read-Text 'app/src-tauri/capabilities/main.json') | ConvertFrom-Json
    if ((@($main.windows) -join ',') -ne 'main') { "main.json windows: $(@($main.windows) -join ', ')" }
    $perms = @($main.permissions | ForEach-Object { "$_" })
    foreach ($p in $perms) { if ($p -match ':') { "main.json grants a core or plugin permission: $p" } }
    $granted = @($perms | ForEach-Object { if ($_ -match '^allow-([a-z-]+)$') { $Matches[1].Replace('-', '_') } else { "not-a-command:$_" } } | Sort-Object)
    if (($granted -join ',') -ne $want) { "main.json grants '$($granted -join ', ')', expected '$want'" }
    $declared = Get-QuotedList (Read-Text 'app/src-tauri/build.rs') '(?s)const COMMANDS: &\[&str\] = &\[(.*?)\];'
    if ($null -eq $declared -or (($declared | Sort-Object) -join ',') -ne $want) { "build.rs COMMANDS is '$($declared -join ', ')', expected '$want'" }
    $lib = Read-Text 'app/src-tauri/src/lib.rs'
    $libCmds = Get-QuotedList $lib '(?s)pub const COMMANDS: \[&str; \d+\] = \[(.*?)\];'
    if ($null -eq $libCmds -or (($libCmds | Sort-Object) -join ',') -ne $want) { "lib.rs COMMANDS is '$($libCmds -join ', ')'" }
    $handler = [regex]::Match($lib, '(?s)generate_handler!\[(.*?)\]\)').Groups[1].Value
    $handler = $handler -replace '#\[cfg\(feature = "test-seam"\)\]\s*test_drop_connection,?', ''
    $handled = @([regex]::Matches($handler, '([a-z_]+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
    if (($handled -join ',') -ne $want) { "generate_handler! registers '$($handled -join ', ')' outside the test-seam feature" }
    if ($lib -notmatch '#\[cfg\(feature = "test-seam"\)\]\s*app\.add_capability') { 'the test-seam capability is not added only under the test-seam feature' }
    $seam = (Read-Text 'app/src-tauri/test-seam-capability.json') | ConvertFrom-Json
    if ((@($seam.permissions) -join ',') -ne 'allow-test-drop-connection') { "test-seam capability grants $(@($seam.permissions) -join ', ')" }
    $csp = $conf.app.security.csp
    $expect = [ordered]@{ 'default-src' = "'self'"; 'script-src' = "'self'"; 'object-src' = "'none'"; 'base-uri' = "'none'"; 'frame-ancestors' = "'none'"; 'form-action' = "'none'"; 'connect-src' = 'http://ipc.localhost http://tauri.localhost' }
    foreach ($k in $expect.Keys) {
        $v = $csp.PSObject.Properties[$k]
        $got = if ($null -ne $v) { "$($v.Value)" } else { '' }
        if ($got -ne $expect[$k]) { "production CSP $k is '$got', expected '$($expect[$k])'" }
    }
}

Test-Case 'T-P1.6-172' 'no raw HTML paths in the frontend; markdown with raw HTML off and GFM on (N1, S4)' {
    foreach ($f in (Get-AppSources)) {
        $t = Read-Text $f
        foreach ($bad in @('dangerouslySetInnerHTML', '.innerHTML', '.outerHTML', 'insertAdjacentHTML', 'document.write', 'eval(', 'new Function(', 'rehype-raw', 'allowDangerousHtml', 'skipHtml={false}')) {
            if ($t.Contains($bad)) { "${f}: uses $bad" }
        }
        if ($t -match 'set(Timeout|Interval)\(\s*["''`]') { "${f}: string setTimeout or setInterval" }
    }
    $md = Read-Text 'app/src/ui/Markdown.tsx'
    if ($md -notmatch '\bskipHtml\b') { 'Markdown.tsx does not set skipHtml (raw HTML off)' }
    if ($md -notmatch 'remarkGfm') { 'Markdown.tsx does not use remark-gfm' }
    if ((Read-Text 'app/index.html') -match '<script[^>]+src\s*=\s*["'']https?:') { 'index.html loads a remote script' }
    foreach ($d in (Get-NpmDeps 'dependencies')) { if ($d.Name -in @('rehype-raw', 'rehype-react')) { "raw HTML renderer dependency: $($d.Name)" } }
}

Test-Case 'T-P1.6-173' 'the window invokes only the relay commands; no Tauri plugin APIs; both allow-lists hold P2.6 L1, the two from O6, the two from O9, M4''s 28, catch-up''s chat.moveBranch, D10b''s 26, MCP1''s seven, pol6''s chat.rename, B2''s four, Claude''s three, B4''s two, B7''s plan.accept and MCP6''s three (N2, A2, A7; P2.6 L1; O6 P8; O9 L3, RW4; M4 WT5; catch-up M1; V2.5 D10b; V2.6 MCP1; Claude C3 K2, C4 S1, J1)' {
    foreach ($f in (Get-AppSources)) {
        $t = Read-Text $f
        foreach ($m in [regex]::Matches($t, 'invoke(<[^>]*>)?\(\s*"([^"]+)"')) {
            if ($a2Commands -notcontains $m.Groups[2].Value) { "${f}: invokes $($m.Groups[2].Value)" }
        }
        if ($t -match '@tauri-apps/plugin-') { "${f}: imports a Tauri plugin" }
        if ($t -match '@tauri-apps/api/(event|window|webview|path|app|menu|tray)') { "${f}: imports a Tauri API beyond core invoke and Channel" }
        if ($t -match '"chat\.get"') { "${f}: names chat.get (A7)" }
        if ($t -match '"daemon\.shutdown"|"provider\.setKey"') { "${f}: names a method outside the allow-list" }
    }
    # P1.6 A2's list plus P2.6 L1 (the card slice's two, then the rest of the package's six), then P2.8 A2, then A3 M5 and S8, then O1 P7, then O3 P8, then O6 P8, then O9 L3 and RW4, then M4 WT5 (PR1's nine, then PR2's 17, then PR3's two), then catch-up M1, then V2.5 D10b (the 26 of D6, D9 and D10a), then V2.6 MCP1 (the seven for tool servers), then B2 (find, search and files), then Claude C3 K2 and C4 S1, J1 (the keys and the models), then B4 (a task's changes), then B7 PL5 (plan.accept), then B5 TL2 (chat.setThinkingLevel); a later package adds its methods here.
    $l1 = @(
        'chat.cancel', 'chat.create', 'chat.list', 'chat.queue', 'chat.resume', 'chat.send', 'chat.subscribe', 'chat.toolResult', 'chat.unqueue', 'chat.unsubscribe', 'project.answer', 'project.resolve', 'provider.hasKey'
        'permission.answer', 'rules.remove'
        'chat.delete', 'chat.setMode', 'rules.acknowledge', 'task.markDone', 'task.close', 'task.discard'
        'task.bringBack'
        'autoNotice.acknowledge', 'permission.scriptText'
        'projectConfig.acknowledge', 'projectConfig.get', 'projectConfig.set'
        'gate.answer', 'onboarding.start', 'plan.accept'
        'review.answer', 'review.diff'
        'rules.add', 'rules.list'
        'memory.deleted', 'memory.getStatus', 'memory.graph', 'memory.history', 'memory.node', 'memory.outsideChange', 'memory.outsideFile', 'memory.scopes', 'memory.version'
        'memory.acknowledge', 'memory.cancelCheck', 'memory.checkCodeRefs', 'memory.checkOutside', 'memory.create', 'memory.delete', 'memory.deletePreview', 'memory.edit', 'memory.group', 'memory.head', 'memory.pin', 'memory.recheck', 'memory.relink', 'memory.restore', 'memory.restorePreview', 'memory.revert', 'memory.startFresh'
        'memory.chatNotices', 'memory.counts'
        'chat.moveBranch'
        'chat.rename'
        'chat.files', 'chat.find', 'chat.search', 'chat.stopSearch'
        'task.changes', 'task.diff'
        'dream.now', 'dream.status', 'pending.add', 'pending.drop', 'pending.list', 'project.preferences', 'project.setPreferences'
        'dream.notes', 'dream.noteSeen', 'dream.runs', 'dream.run', 'dream.marks', 'dream.memory', 'dream.items', 'dream.report'
        'dream.consent', 'dream.settings', 'dream.setSettings', 'dream.stop', 'dream.startFresh'
        'dream.reject', 'dream.dropRejection', 'dream.accept', 'dream.undoPreview', 'dream.undo', 'chat.deletePreview'
        'toolServers.acceptChange', 'toolServers.add', 'toolServers.edit', 'toolServers.list', 'toolServers.putBack', 'toolServers.refresh', 'toolServers.remove', 'toolServers.setOn', 'toolServers.tools'
        'chat.setModel', 'models.set', 'provider.removeKey'
        'chat.setThinkingLevel'
        'toolServers.signIn', 'toolServers.cancelSignIn', 'toolServers.signOut'
    )
    $want = @($l1 | Sort-Object)
    $types = Read-Text 'app/src/relay/types.ts'
    $allowed = @([regex]::Matches([regex]::Match($types, '(?s)ALLOWED_METHODS = \[(.*?)\]').Groups[1].Value, '"([a-zA-Z.]+)"') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
    if (($allowed -join ',') -ne ($want -join ',')) { "types.ts ALLOWED_METHODS is '$($allowed -join ', ')', not '$($want -join ', ')'" }
    # O9 L3: a daemon PR's methods are on the Rust list first; each moves up to $l1 when the app first sends it.
    $rustFirst = @()
    $wantRust = @($want + $rustFirst | Sort-Object)
    $rust = Read-Text 'app/src-tauri/src/relay.rs'
    $rustList = [regex]::Match($rust, '(?s)pub const ALLOWED_METHODS: \[&str; (\d+)\] = \[(.*?)\];')
    if (-not $rustList.Success) { 'relay.rs has no ALLOWED_METHODS list' }
    else {
        $consts = @([regex]::Matches($rustList.Groups[2].Value, 'method::([A-Z_]+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
        $wantConsts = @($wantRust | ForEach-Object { ($_ -creplace '([a-z])([A-Z])', '$1_$2' -replace '\.', '_').ToUpperInvariant() } | Sort-Object)
        if ($rustList.Groups[1].Value -ne [string]$wantRust.Count) { "relay.rs ALLOWED_METHODS has $($rustList.Groups[1].Value) entries, not $($wantRust.Count)" }
        if (($consts -join ',') -ne ($wantConsts -join ',')) { "relay.rs ALLOWED_METHODS is '$($consts -join ', ')', not '$($wantConsts -join ', ')'" }
        if ($rustList.Groups[2].Value -match 'SHUTDOWN|SET_KEY|CHAT_GET|HELLO') { 'relay.rs ALLOWED_METHODS holds a forbidden method' }
    }
}

Test-Case 'T-P2.8-39' 'bringing work back never writes the checkout''s .git: no apply --index, --cached, --3way, --reject or --unsafe-paths, no hash-object -w, no fetch, update-ref, update-index, add or checkout (P2.8 N2, W1, B5)' {
    foreach ($f in @('crates/agent/src/workspace/apply.rs', 'crates/agent/src/workspace/bring.rs')) {
        $t = Read-Text $f
        foreach ($bad in @('"--index"', '"--cached"', '"--3way"', '"-3"', '"--reject"', '"--unsafe-paths"', '"-w"')) {
            if ($t.Contains($bad)) { "${f}: names $bad" }
        }
        # The subcommand is the first string of each git argument list.
        foreach ($m in [regex]::Matches($t, '(Call::new\(|&)\[\s*(std::ffi::OsString::from\()?"([a-z-]+)"')) {
            if (@('fetch', 'update-ref', 'update-index', 'add', 'checkout', 'stash', 'commit', 'reset') -contains $m.Groups[3].Value) { "${f}: runs git $($m.Groups[3].Value)" }
        }
    }
}

Test-Case 'T-P1.6-55' 'each P1.6 addition has its own tests in its own crate (A14)' {
    $where = [ordered]@{
        'I1' = 'crates/ipc/tests'; 'I2' = 'crates/ipc/tests'; 'I3' = 'crates/ipc/tests'
        'I4' = 'crates/daemon/tests/p1_6'; 'I5' = 'crates/daemon/tests/p1_6'; 'I6' = 'crates/daemon/tests/p1_6'; 'I7' = 'crates/daemon/tests/p1_6'; 'I8' = 'crates/daemon/tests/p1_6'
        'I9' = 'crates/protocol/tests'
        'Q1' = 'crates/daemon/tests/p1_6'; 'Q2' = 'crates/daemon/tests/p1_6'; 'Q3' = 'crates/daemon/tests/p1_6'; 'Q4' = 'crates/daemon/tests/p1_6'; 'Q5' = 'crates/daemon/tests/p1_6'; 'Q6' = 'crates/daemon/tests/p1_6'; 'Q7' = 'crates/daemon/tests/p1_6'; 'Q8' = 'crates/daemon/tests/p1_6'
        'Q9' = 'app/src/tests'
    }
    foreach ($rule in $where.Keys) {
        $files = @(& git ls-files --cached --others --exclude-standard $where[$rule] | Where-Object { $_ -match '\.(rs|ts|tsx)$' })
        $hit = $false
        foreach ($f in $files) { if ((Read-Text $f) -match "\b$rule\b") { $hit = $true; break } }
        if (-not $hit) { "$rule has no test in $($where[$rule])" }
    }
    if ((Read-Text 'docs/specs/p1.6-app.md') -notmatch 'Q10 Live check') { 'Q10 (the live check) is no longer in the spec' }
}

function Get-PolicySources {
    @(& git ls-files --cached --others --exclude-standard 'crates/policy/src' | Where-Object { $_ -match '\.rs$' })
}

Test-Case 'T-P2.1-055' 'svapna-policy has no I/O dependency and calls no I/O API (N1, I1, P1)' {
    $ci = Read-Text 'scripts/ci.ps1'
    $list = [regex]::Match($ci, '(?s)\$policyAllowedCrates = @\((.*?)\)')
    if (-not $list.Success) { 'ci.ps1 has no $policyAllowedCrates allow list' }
    else {
        $allowed = @([regex]::Matches($list.Groups[1].Value, "'([^']+)'") | ForEach-Object { $_.Groups[1].Value })
        foreach ($io in @('tokio', 'mio', 'reqwest', 'hyper', 'windows', 'windows-sys', 'winreg', 'dirs', 'tempfile', 'walkdir', 'ignore', 'notify', 'socket2', 'getrandom')) {
            if ($allowed -contains $io) { "the policy allow list holds the I/O crate $io" }
        }
    }
    if ($ci -notmatch "Invoke-Step 'policy purity check \(P2\.1 N1\)' \{ Test-PolicyPurity \}") { 'ci.ps1 does not run Test-PolicyPurity as a step' }
    $sections = Get-TomlSections 'crates/policy/Cargo.toml'
    $deps = @($sections['dependencies'] | ForEach-Object { ($_ -split '=')[0].Trim() } | Where-Object { $_ })
    $extra = @($deps | Where-Object { @('brush-parser', 'serde', 'uuid') -notcontains $_ })
    if ($extra.Count -gt 0) { "svapna-policy has normal dependencies beyond brush-parser, serde and uuid: $($extra -join ', ')" }
    $banned = 'std::fs|std::env|std::process|std::net|SystemTime::now|Instant::now|std::io::stdin|\bFile::|#\[link'
    foreach ($f in Get-PolicySources) {
        $hits = @((Read-Text $f) -split "`n" | Select-String -Pattern $banned)
        foreach ($h in $hits) { "${f}: $($h.Line.Trim())" }
    }
    $md = Get-VersionsMd
    $lock = @(Get-CargoLockVersion 'brush-parser')
    if ($lock.Count -ne 1) { "Cargo.lock has $($lock.Count) brush-parser versions" }
    elseif (-not (Test-VersionRow $md 'brush-parser' $lock[0])) { "docs/versions.md has no brush-parser $($lock[0]) row" }
    if ($md -notmatch 'brush-parser maintenance check \(P1\)') { 'docs/versions.md has no brush-parser maintenance check row' }
    if ($md -notmatch "brush-parser's dependency tree does no I/O") { 'docs/versions.md has no no-I/O row for brush-parser' }
}

Test-Case 'T-P2.1-077' 'nothing in svapna-policy claims to be a security boundary (N6)' {
    foreach ($f in Get-PolicySources) {
        $text = (Read-Text $f) -replace '(?i)not a security boundary', '' -replace '(?i)not a guarantee', ''
        foreach ($claim in @('sandbox', 'security boundary', 'secure boundary', 'prevents all', 'guarantee')) {
            if ($text -match ('(?i)' + [regex]::Escape($claim))) { "${f} says '$claim'" }
        }
    }
}

Test-Case 'T-P2.1-078' 'the bash parser stays behind svapna-policy''s own tree (P1)' {
    $lib = Read-Text 'crates/policy/src/lib.rs'
    foreach ($line in ($lib -split "`n" | Where-Object { $_ -match '^\s*pub\s+use' })) {
        if ($line -match 'brush') { "lib.rs re-exports a parser item: $($line.Trim())" }
    }
    if ($lib -match '(?m)^\s*pub\s+mod\s+shell') { 'lib.rs makes the shell module public' }
    foreach ($f in Get-PolicySources) {
        $hits = @((Read-Text $f) -split "`n" | Where-Object { $_ -match '^\s*pub\s' -and $_ -match 'brush_parser' })
        foreach ($h in $hits) { "${f}: public item names brush_parser: $($h.Trim())" }
    }
}

Test-Case -ScriptCase 'T-P1.6-188' 'the dev script starts the workspace daemon itself, detached, before pnpm tauri dev, only when none serves (F2, A9, C29)' {
    $dev = Read-Text 'scripts/dev-app.ps1'
    $rebuild = Read-Text 'scripts/dev-rebuild-daemon.ps1'
    foreach ($rule in @('$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root ''target'' }', '$daemon = [System.IO.Path]::GetFullPath((Join-Path $target ''debug\svapna-daemon.exe''))')) {
        if (-not $dev.Contains($rule)) { "dev-app.ps1 does not build the daemon path as dev-rebuild-daemon.ps1 does: $rule" }
        if (-not $rebuild.Contains($rule)) { "dev-rebuild-daemon.ps1 changed its daemon path rule: $rule" }
    }
    $starts = @([regex]::Matches($dev, '(?m)^.*Start-Process\b.*$') | ForEach-Object { $_.Value })
    if ($starts.Count -ne 1) { "dev-app.ps1 has $($starts.Count) Start-Process lines, expected 1" }
    foreach ($s in $starts) {
        if ($s -notmatch '-FilePath\s+\$daemon\b') { "the daemon start is not of `$daemon: $s" }
        foreach ($bad in @('-Wait', '-NoNewWindow', '-RedirectStandard', '-Environment', '-UseNewEnvironment', '-Credential')) {
            if ($s -match [regex]::Escape($bad)) { "the daemon start uses ${bad}: $s" }
        }
        if ($s -notmatch '-WindowStyle\s+Hidden') { "the daemon start shows a window: $s" }
    }
    $iRebuild = $dev.IndexOf('dev-rebuild-daemon.ps1')
    $iStart = $dev.IndexOf('Start-Process')
    $iCheck = $dev.IndexOf('if (Test-DaemonServing')
    $iTauri = $dev.IndexOf('& pnpm tauri dev')
    if (-not ($iRebuild -ge 0 -and $iRebuild -lt $iCheck -and $iCheck -lt $iStart -and $iStart -lt $iTauri)) { "order is not rebuild, serving check, start, pnpm tauri dev ($iRebuild, $iCheck, $iStart, $iTauri)" }
    if ($dev -match 'Remove-Item\s+(-Path\s+|-LiteralPath\s+)?[''"]?env:') { 'dev-app.ps1 removes a variable the daemon inherits' }
    # Launcher L9 sets SVAPNA_HOME and WEBVIEW2_USER_DATA_FOLDER only when unset; T-L-33 checks the guards.
    foreach ($m in [regex]::Matches($dev, '(?m)^.*\$env:(?!SVAPNA_HOME\b|WEBVIEW2_USER_DATA_FOLDER\b)\w+\s*=(?!=).*$')) { "dev-app.ps1 changes the environment the daemon inherits: $($m.Value.Trim())" }
    if ($dev -notmatch 'GetFullPath\(\$env:SVAPNA_HOME\)') { 'the serving check ignores SVAPNA_HOME' }
}

Test-Case -ScriptCase 'T-P1.6-203' 'the e2e script and its helpers write only under the folders they create; nothing names E:\svapna-test (F4, A20)' {
    $texts = [ordered]@{}
    foreach ($name in @('p1.6-e2e.ps1', 'e2e-lib.ps1')) { $texts[$name] = Read-Text "scripts/tests/$name" }
    $e2e = $texts.Values -join "`n"
    $reads = @('C:\\Windows\\win.ini')
    foreach ($name in $texts.Keys) {
        if ($texts[$name] -match '(?i)svapna-test') { "$name names svapna-test" }
        foreach ($m in [regex]::Matches($texts[$name], '(?i)(?<![A-Za-z])[A-Z]:\\[^''"\s)]*')) {
            if ($reads -notcontains $m.Value) { "${name}: absolute path literal: $($m.Value)" }
        }
        if ($texts[$name] -match '[''"]\\\\[A-Za-z]') { "${name}: a UNC path literal" }
        foreach ($line in ($texts[$name] -split "`n")) {
            if ($line -match 'WriteAllText\(|New-Item\b|Copy-Item\b|Set-Content\b|Add-Content\b|Out-File\b|Move-Item\b' -and $line -notmatch '\$run\.') { "${name}: writes outside the run: $($line.Trim())" }
            if ($line -match 'Remove-Item\b' -and $line -notmatch '\$Run\.Base\b') { "${name}: removes something other than the run base: $($line.Trim())" }
        }
    }
    if ($e2e -notmatch '\$base\s*=\s*Join-Path\s+\$script:tempRoot\b') { 'the run base is not under the temp root' }
    if ($e2e -notmatch '\$script:tempRoot\s*=\s*\[System\.IO\.Path\]::GetTempPath\(\)') { 'the temp root is not GetTempPath()' }
    if ($e2e -notmatch 'F\s*=\s*Join-Path\s+\$base\b') { 'the chat folder is not under the run base' }
}

# --- Launcher (#64): the static cases of docs/specs/launcher-tests.md.
function Get-JsonFile([string]$Path) { Read-Text $Path | ConvertFrom-Json }
function Get-Prop($Obj, [string]$Name) {
    if ($null -eq $Obj -or $Obj -isnot [System.Management.Automation.PSCustomObject]) { return $null }
    $p = $Obj.PSObject.Properties[$Name]
    if ($p) { , $p.Value } else { $null }
}
function Get-PropNames($Obj) {
    if ($null -eq $Obj -or $Obj -isnot [System.Management.Automation.PSCustomObject]) { return @() }
    @($Obj.PSObject.Properties | ForEach-Object { $_.Name })
}
function ConvertTo-JsonText($Value) { if ($null -eq $Value) { 'null' } else { ConvertTo-Json -InputObject $Value -Compress -Depth 10 } }
# Problems for keys outside the allow list, case-sensitive as Tauri reads them.
function Test-OnlyKeys($Obj, [string]$Where, [string[]]$Allowed) {
    if ($Obj -isnot [System.Management.Automation.PSCustomObject]) { return "$Where is not an object" }
    foreach ($k in (Get-PropNames $Obj)) { if ($Allowed -cnotcontains $k) { "$Where.$k is not allowed" } }
}
function Get-TauriCliText {
    $pin = "$(Get-Prop (Get-Prop (Get-JsonFile 'app/package.json') 'devDependencies') '@tauri-apps/cli')".TrimStart('^', '~', '=')
    $node = Join-Path $root "app/node_modules/.pnpm/@tauri-apps+cli-win32-x64-msvc@$pin/node_modules/@tauri-apps/cli-win32-x64-msvc/cli.win32-x64-msvc.node"
    if (-not (Test-Path -LiteralPath $node)) { throw "the pinned Tauri CLI binary $node is not installed (pnpm install first)" }
    [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($node))
}
$script:tauriCliText = $null
function Get-CachedTauriCliText { if ($null -eq $script:tauriCliText) { $script:tauriCliText = Get-TauriCliText }; $script:tauriCliText }

Test-Case 'T-L-38' 'the installer release config holds only the allowed keys and values (L2, L1, L4, LC19)' {
    $c = Get-JsonFile 'app/src-tauri/tauri.release.conf.json'
    Test-OnlyKeys $c 'release config' @('$schema', 'mainBinaryName', 'bundle')
    $schema = Get-Prop $c '$schema'
    if ($null -ne $schema -and $schema -isnot [string]) { '$schema is not a string' }
    if ((ConvertTo-JsonText (Get-Prop $c 'mainBinaryName')) -cne '"svapna"') { 'mainBinaryName is not "svapna"' }
    $b = Get-Prop $c 'bundle'
    Test-OnlyKeys $b 'bundle' @('active', 'targets', 'externalBin', 'publisher', 'windows')
    $want = [ordered]@{ active = 'true'; targets = '["nsis"]'; externalBin = '["binaries/svapna-daemon"]' }
    foreach ($k in $want.Keys) { if ((ConvertTo-JsonText (Get-Prop $b $k)) -cne $want[$k]) { "bundle.$k is $(ConvertTo-JsonText (Get-Prop $b $k)), expected $($want[$k])" } }
    $w = Get-Prop $b 'windows'
    Test-OnlyKeys $w 'bundle.windows' @('webviewInstallMode', 'nsis')
    $wv = Get-Prop $w 'webviewInstallMode'
    Test-OnlyKeys $wv 'webviewInstallMode' @('type', 'silent')
    if ((ConvertTo-JsonText (Get-Prop $wv 'type')) -cne '"downloadBootstrapper"') { 'webviewInstallMode.type is not "downloadBootstrapper"' }
    if ((ConvertTo-JsonText (Get-Prop $wv 'silent')) -cne 'true') { 'webviewInstallMode.silent is not true' }
    $n = Get-Prop $w 'nsis'
    Test-OnlyKeys $n 'nsis' @('installMode', 'compression', 'installerHooks', 'installerIcon', 'uninstallerIcon', 'headerImage', 'sidebarImage', 'customLanguageFiles')
    $wantN = [ordered]@{ installMode = '"currentUser"'; compression = '"zlib"'; installerHooks = '"installer-hooks.nsh"'; installerIcon = '"icons/icon.ico"'; uninstallerIcon = '"icons/icon.ico"'; headerImage = '"icons/installer-header.bmp"'; sidebarImage = '"icons/installer-side.bmp"'; customLanguageFiles = '{"English":"installer-english.nsh"}' }
    foreach ($k in $wantN.Keys) { if ((ConvertTo-JsonText (Get-Prop $n $k)) -cne $wantN[$k]) { "nsis.$k is $(ConvertTo-JsonText (Get-Prop $n $k)), expected $($wantN[$k])" } }
    foreach ($f in @('app/src-tauri/installer-hooks.nsh', 'app/src-tauri/installer-english.nsh', 'app/src-tauri/icons/icon.ico', 'app/src-tauri/icons/installer-header.bmp', 'app/src-tauri/icons/installer-side.bmp')) { if (-not (Test-Path -LiteralPath (Join-Path $root $f))) { "$f is missing" } }
}

# ci.ps1's Test-ReleaseConfig, loaded from its AST and run against fixture folders.
$releaseCheckLoadError = $null
try {
    $ciAst2 = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $root 'scripts/ci.ps1'), [ref]$null, [ref]$null)
    $rc = @($ciAst2.FindAll({ param($a) $a -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Test-ReleaseConfig' }, $false))
    if ($rc.Count -ne 1) { throw "ci.ps1 has $($rc.Count) definitions of Test-ReleaseConfig" }
    . ([scriptblock]::Create($rc[0].Extent.Text))
}
catch { $releaseCheckLoadError = $_.Exception.Message }

# Runs Test-ReleaseConfig on a fixture app/src-tauri; returns 'pass' or 'fail: ...'.
function Invoke-ReleaseConfigCheck($ConfigText, [string[]]$ExtraFiles = @()) {
    $dir = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-relcfg-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $src = Join-Path $dir 'app/src-tauri'
    [void](New-Item -ItemType Directory -Force -Path $src)
    try {
        if ($null -ne $ConfigText) { [System.IO.File]::WriteAllText((Join-Path $src 'tauri.release.conf.json'), $ConfigText) }
        foreach ($e in $ExtraFiles) { [System.IO.File]::WriteAllText((Join-Path $src $e), '{}') }
        $root = $dir
        function Stop-Ci([string]$Message) { throw "stop-ci: $Message" }
        try { Test-ReleaseConfig 6>$null | Out-Null; 'pass' } catch { "fail: $($_.Exception.Message)" }
    }
    finally { Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case 'T-L-39 (unit)' 'ci.ps1''s release config check passes the committed file and rejects what L2 forbids (L2, N1, LC19)' {
    if ($releaseCheckLoadError) { "could not load Test-ReleaseConfig: $releaseCheckLoadError"; return }
    $committed = Read-Text 'app/src-tauri/tauri.release.conf.json'
    $r = Invoke-ReleaseConfigCheck $committed
    if ($r -ne 'pass') { "the committed release config fails: $r" }
    $add = { param($o, $name, $value) $o | Add-Member -NotePropertyName $name -NotePropertyValue $value -Force }
    $variants = [ordered]@{
        'app.security.csp'                      = { param($o) & $add $o 'app' ([pscustomobject]@{ security = [pscustomobject]@{ csp = $null } }) }
        'bundle.resources'                      = { param($o) & $add $o.bundle 'resources' @('x.txt') }
        'bundle.fileAssociations'               = { param($o) & $add $o.bundle 'fileAssociations' @() }
        'targets nsis and msi'                  = { param($o) $o.bundle.targets = @('nsis', 'msi') }
        'targets as a string'                   = { param($o) $o.bundle.targets = 'nsis' }
        'installMode perMachine'                = { param($o) $o.bundle.windows.nsis.installMode = 'perMachine' }
        'installMode both'                      = { param($o) $o.bundle.windows.nsis.installMode = 'both' }
        'compression lzma'                      = { param($o) $o.bundle.windows.nsis.compression = 'lzma' }
        'nsis.template'                         = { param($o) & $add $o.bundle.windows.nsis 'template' 'custom.nsi' }
        'windows.signCommand'                   = { param($o) & $add $o.bundle.windows 'signCommand' 'sign.cmd %1' }
        'windows.certificateThumbprint'         = { param($o) & $add $o.bundle.windows 'certificateThumbprint' 'ab' }
        'bundle.createUpdaterArtifacts'         = { param($o) & $add $o.bundle 'createUpdaterArtifacts' $true }
        'plugins'                               = { param($o) & $add $o 'plugins' ([pscustomobject]@{}) }
        'identifier'                            = { param($o) & $add $o 'identifier' 'x.y' }
        'build.beforeBuildCommand'              = { param($o) & $add $o 'build' ([pscustomobject]@{ beforeBuildCommand = 'calc' }) }
        'webviewInstallMode embedBootstrapper'  = { param($o) $o.bundle.windows.webviewInstallMode.type = 'embedBootstrapper' }
        'webviewInstallMode not silent'         = { param($o) $o.bundle.windows.webviewInstallMode.silent = $false }
        'mainBinaryName other'                  = { param($o) $o.mainBinaryName = 'other' }
        'active as a string'                    = { param($o) $o.bundle.active = 'true' }
        'externalBin another binary'            = { param($o) $o.bundle.externalBin = @('binaries/svapna-daemon', 'binaries/other') }
        'installerHooks another file'           = { param($o) $o.bundle.windows.nsis.installerHooks = 'other.nsh' }
        'installerIcon another file'            = { param($o) $o.bundle.windows.nsis.installerIcon = 'other.ico' }
        'uninstallerIcon another file'          = { param($o) $o.bundle.windows.nsis.uninstallerIcon = 'other.ico' }
        'headerImage another file'              = { param($o) $o.bundle.windows.nsis.headerImage = '../other.bmp' }
        'sidebarImage another file'             = { param($o) $o.bundle.windows.nsis.sidebarImage = 'other.bmp' }
        'a second language file'                = { param($o) & $add $o.bundle.windows.nsis.customLanguageFiles 'French' 'fr.nsh' }
        'empty publisher'                       = { param($o) $o.bundle.publisher = ' ' }
        'version'                               = { param($o) & $add $o 'version' '9.9.9' }
    }
    foreach ($name in $variants.Keys) {
        $o = $committed | ConvertFrom-Json
        & $variants[$name] $o
        $r = Invoke-ReleaseConfigCheck (ConvertTo-Json -InputObject $o -Depth 10)
        if ($r -notlike 'fail:*') { "a release config with $name passes the check" }
    }
    if ((Invoke-ReleaseConfigCheck $null) -notlike 'fail:*') { 'a missing release config passes' }
    if ((Invoke-ReleaseConfigCheck '{ not json') -notlike 'fail:*') { 'an invalid release config passes' }
    foreach ($f in @('tauri.windows.conf.json', 'tauri.windows.conf.json5', 'Tauri.windows.toml')) {
        if ((Invoke-ReleaseConfigCheck $committed @($f)) -notlike 'fail:*') { "a $f beside the release config passes" }
    }
}

Test-Case 'T-L-40' 'release settings stay in the release config: no Windows-merged config, one --config caller, base config and .gitignore (L2, L7, LC19)' {
    $tauriDir = Join-Path $root 'app/src-tauri'
    foreach ($f in @(Get-ChildItem -LiteralPath $tauriDir -File -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.FullName -notmatch '\\(gen|binaries|target)\\' -and $_.Name -imatch '^tauri\.windows\.conf\.json5?$|^tauri\.windows\.toml$' })) { "$($f.FullName) exists; Tauri merges it into every Windows build" }
    foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $root 'scripts') -Filter '*.ps1' -Recurse -File)) {
        if ($f.Name -in @('static.ps1', 'launcher-on-demand.ps1', 'launcher-la2.ps1')) { continue }
        $t = [System.IO.File]::ReadAllText($f.FullName)
        if ($f.Name -ne 'build-installer.ps1' -and $t -match 'tauri\s+build[^\r\n]*--config|--config[^\r\n]*tauri\.release') { "$($f.Name) passes a --config to tauri build; only build-installer.ps1 may" }
    }
    foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $root '.github') -File -Recurse)) { if ([System.IO.File]::ReadAllText($f.FullName) -match 'tauri\.release') { "$($f.Name) names the release config" } }
    $pkg = Read-Text 'app/package.json'
    if ($pkg -match 'tauri\.release|--config') { 'app/package.json passes a Tauri config' }
    $base = Get-JsonFile 'app/src-tauri/tauri.conf.json'
    Test-OnlyKeys $base 'tauri.conf.json' @('$schema', 'productName', 'identifier', 'build', 'app', 'bundle')
    if ((ConvertTo-JsonText (Get-Prop $base 'bundle')) -cne '{"active":false,"icon":["icons/icon.ico"]}') { "tauri.conf.json bundle changed: $(ConvertTo-JsonText (Get-Prop $base 'bundle'))" }
    if ((ConvertTo-JsonText (Get-Prop $base 'productName')) -cne '"svapna"') { 'tauri.conf.json productName is not svapna' }
    if ((ConvertTo-JsonText (Get-Prop $base 'identifier')) -cne '"io.github.parilsanghvi.svapna"') { 'tauri.conf.json identifier changed' }
    if (@((Read-Text '.gitignore') -split "`r?`n") -notcontains '/app/src-tauri/binaries/') { '.gitignore lacks /app/src-tauri/binaries/' }
}

Test-Case 'T-L-41' 'one version, 0.1.0, from the workspace (L3)' {
    $ws = (Get-TomlSections 'Cargo.toml')['workspace.package']
    if ($ws -notcontains 'version = "0.1.0"') { '[workspace.package] version is not "0.1.0"' }
    $lock = Read-Text 'Cargo.lock'
    $members = @([regex]::Matches($lock, '(?m)^name = "(svapna[^"]*)"\r?\nversion = "([^"]+)"\r?\n(?!source)'))
    if ($members.Count -lt 5) { "found only $($members.Count) workspace packages in Cargo.lock" }
    foreach ($m in $members) { if ($m.Groups[2].Value -ne '0.1.0') { "Cargo.lock has $($m.Groups[1].Value) at $($m.Groups[2].Value)" } }
    foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $root 'crates') -Filter 'Cargo.toml' -Recurse -File) + @(Get-Item -LiteralPath (Join-Path $root 'app/src-tauri/Cargo.toml'))) {
        $t = [System.IO.File]::ReadAllText($f.FullName)
        if ($t -match '(?m)^\[package\]' -and $t -notmatch '(?m)^version\.workspace\s*=\s*true') { "$($f.FullName) does not take the workspace version" }
    }
    foreach ($f in @('app/src-tauri/tauri.conf.json', 'app/src-tauri/tauri.release.conf.json')) { if ($null -ne (Get-Prop (Get-JsonFile $f) 'version')) { "$f sets a version" } }
}

Test-Case 'T-L-42' 'build-installer.ps1''s environment, commands, order and checks (L7, L4, LC7-LC11, LC22, P1.6 C26)' {
    $s = Read-Text 'scripts/build-installer.ps1'
    $rules = [ordered]@{
        'a child powershell (LC7)'                    = '-File\s*[''"]?,?\s*\$PSCommandPath[^\r\n]*-ChildProcess'
        'CARGO_INCREMENTAL=0'                         = '\$env:CARGO_INCREMENTAL\s*=\s*[''"]0[''"]'
        'crt-static appended to RUSTFLAGS (LC9)'      = '\$env:RUSTFLAGS\s*=[^\r\n]*\$env:RUSTFLAGS[^\r\n]*\+\s*[''"]\s*-C target-feature=\+crt-static'
        'its own CARGO_TARGET_DIR (LC8)'              = '\$env:CARGO_TARGET_DIR\s*=\s*\$TargetDir\b'
        'target\installer by default'                 = 'Join-Path\s+\$root\s+[''"]target\\installer[''"]'
        'setup folder under the target (LC10)'        = '\$outDir\s*=\s*Join-Path\s+\$TargetDir\s+[''"]setup[''"]'
        'NSIS_PATH cleared'                           = 'Remove-Item\s+-LiteralPath\s+[''"]Env:NSIS_PATH[''"]'
        'makensis dropped from PATH'                  = '\$env:PATH\s*=[^\r\n]*Test-Makensis'
        'pnpm install --frozen-lockfile'              = 'pnpm\s+--dir\s+app\s+install\s+--frozen-lockfile'
        'cargo build --release --locked -p daemon'    = 'cargo\s+build\s+--release\s+--locked\s+-p\s+svapna-daemon\b'
        'tauri build with the release config, locked' = 'tauri\s+build\s+--config\s+\$releaseConfig\s+[''"]--[''"]\s+--locked'
        'dumpbin through vswhere (LC11)'              = 'vswhere\.exe[\s\S]*-find\s+[''"]VC\\Tools\\MSVC\\\*\*\\bin\\Hostx64\\x64\\dumpbin\.exe'
        'dumpbin /dependents'                         = '/dependents'
        'the test-seam string check (LC22)'           = 'test_drop_connection'
        'the test sign-in''s texts, in the daemon (Claude C6 R8)' = '[''"]print-credentials[''"],\s*[''"]oauth-2025-04-20[''"]\)[\s\S]{0,80}Get-ExeText\s+\$sidecar'
        'the setup deleted on a failed check (LC10)'  = 'Remove-Item\s+-LiteralPath\s+\$tauriSetup'
    }
    foreach ($k in $rules.Keys) { if ($s -notmatch $rules[$k]) { "missing: $k" } }
    foreach ($bad in @('--features', '--all-features', '--debug', '--no-bundle', '--bundles', 'STATIC_VCRUNTIME', 'tauri.windows')) { if ($s.Contains($bad)) { "build-installer.ps1 contains $bad" } }
    if ($s -match '(?m)^[^#\r\n]*[''"\s]-F[''"\s]') { 'build-installer.ps1 passes cargo -F (features)' }
    foreach ($m in [regex]::Matches($s, '(?m)^[^#\r\n]*\$env:CARGO_TARGET_DIR\b[^\r\n]*$')) { if ($m.Value -notmatch '^\s*\$env:CARGO_TARGET_DIR\s*=\s*\$TargetDir\s*$') { "reads an inherited CARGO_TARGET_DIR: $($m.Value.Trim())" } }
    foreach ($dll in @('vcruntime140', 'msvcp140', 'concrt140', 'vccorlib140', 'webview2loader')) { if ($s -notmatch "$dll") { "the forbidden-import list lacks $dll" } }
    $order = @("Assert-Clean 'before the build'", 'install --frozen-lockfile', 'cargo build --release', 'Copy-Item -LiteralPath $daemon -Destination $sidecar', 'exec tauri build', 'Test-BuildId $exe $hash', "Assert-Clean 'after the build'", 'Copy-Item -LiteralPath $tauriSetup -Destination $setup')
    $at = @($order | ForEach-Object { $s.IndexOf($_) })
    for ($i = 0; $i -lt $order.Count; $i++) {
        if ($at[$i] -lt 0) { "missing step: $($order[$i])" }
        elseif ($i -gt 0 -and $at[$i] -le $at[$i - 1]) { "step out of order: $($order[$i]) comes before $($order[$i - 1])" }
    }
    $build = Read-Text 'app/src-tauri/build.rs'
    if ($build -match '(?i)static_vcruntime|STATIC_VCRUNTIME') { 'app/src-tauri/build.rs touches the static VC runtime setting' }
}

Test-Case -ScriptCase 'T-L-30' 'update-app.ps1''s shape: HKCU install folder, full-path running checks before fetch, detached worktree, /S /UPDATE (L8, LC5, LC7, LC20)' {
    $s = Read-Text 'scripts/update-app.ps1'
    $rules = [ordered]@{
        'WorktreePath defaults to E:\svapna-update (LC5)'  = '\[string\]\$WorktreePath\s*=\s*[''"]E:\\svapna-update[''"]'
        'a TargetDir parameter (LC5)'                    = '\[string\]\$TargetDir\b'
        'a child powershell (LC7)'                       = '\$PSCommandPath[^\r\n]*-ChildProcess'
        'the HKCU uninstall key'                         = '[''"]HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\svapna[''"]'
        'InstallLocation with quotes stripped'           = 'InstallLocation[\s\S]*Trim\([''"]{1}"[''"]{1}\)'
        'running processes matched by full path'         = 'GetFullPath\(\$_\.Path\)'
        'a detached worktree add'                        = '''worktree'',\s*''add'',\s*''--detach'''
        'a detached checkout'                            = '''checkout'',\s*''--detach'''
        'HEAD compared with origin/main'                 = '\$head\s+-ne\s+\$main'
        'Start-Process /S /UPDATE -Wait -PassThru'       = 'Start-Process\s+-FilePath\s+\S+\s+-ArgumentList\s+''/S'',\s*''/UPDATE''\s+-Wait\s+-PassThru'
        'a non-zero installer exit fails'                = '\.ExitCode\s+-ne\s+0'
        'build-installer.ps1 run in the worktree'        = 'Join-Path\s+\$Worktree\s+[''"]scripts\\build-installer\.ps1[''"]'
        'the new build id checked on both installed exes' = 'svapna\.exe[''"],\s*[''"]svapna-daemon\.exe[''"]\)\s*\|\s*ForEach-Object\s*\{\s*Get-BuildIdProblem'
    }
    foreach ($k in $rules.Keys) { if ($s -notmatch $rules[$k]) { "missing: $k" } }
    if ($s -match '(?i)HKLM:') { 'update-app.ps1 reads HKLM' }
    foreach ($bad in @('''push''', '''reset''', '''pull''', '''merge''', '''rebase''', '''switch''', '''branch''', '-f''', 'clean''')) { if ($s.Contains($bad)) { "update-app.ps1 runs git $bad" } }
    foreach ($m in [regex]::Matches($s, "'checkout',\s*'([^']+)'")) { if ($m.Groups[1].Value -ne '--detach') { "a checkout that is not detached: $($m.Value)" } }
    $order = @('$install = Get-InstallFolder', "Assert-NotRunning `$install 'now'", "'fetch', 'origin'", 'build-installer.ps1', "Assert-NotRunning `$install 'after the build'", 'Start-Process -FilePath')
    $at = @($order | ForEach-Object { $s.IndexOf($_) })
    for ($i = 0; $i -lt $order.Count; $i++) {
        if ($at[$i] -lt 0) { "missing step: $($order[$i])" }
        elseif ($i -gt 0 -and $at[$i] -le $at[$i - 1]) { "step out of order: $($order[$i]) comes before $($order[$i - 1])" }
    }
}

Test-Case -ScriptCase 'T-L-33' 'dev-app.ps1 sets its own home and WebView2 folder only when unset or empty, before the daemon and pnpm (L9, LC14, LC15)' {
    $s = Read-Text 'scripts/dev-app.ps1'
    $homeSets = @([regex]::Matches($s, '(?m)^.*\$env:SVAPNA_HOME\s*=(?!=).*$') | ForEach-Object { $_.Value.Trim() })
    if ($homeSets.Count -ne 1 -or $homeSets[0] -notmatch '^if \(-not \$env:SVAPNA_HOME\) \{ \$env:SVAPNA_HOME = Join-Path \$profileDir ''\.svapna-dev'' \}$') { "SVAPNA_HOME is not set exactly once under an unset-or-empty guard to .svapna-dev: $($homeSets -join ' | ')" }
    if ($s -notmatch '(?m)^\$profileDir = \[Environment\]::GetFolderPath\(''UserProfile''\)\s*$') { 'the profile folder does not come from the Known Folder API' }
    $wvSets = @([regex]::Matches($s, '(?m)^.*\$env:WEBVIEW2_USER_DATA_FOLDER\s*=(?!=).*$') | ForEach-Object { $_.Value.Trim() })
    if ($wvSets.Count -ne 1 -or $wvSets[0] -notmatch '^if \(-not \$env:WEBVIEW2_USER_DATA_FOLDER\) \{ \$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path \(\[Environment\]::GetFolderPath\(''LocalApplicationData''\)\) ''svapna-dev\\webview2'' \}$') { "WEBVIEW2_USER_DATA_FOLDER is not set exactly once under a guard to %LOCALAPPDATA%\svapna-dev\webview2: $($wvSets -join ' | ')" }
    $iHome = $s.IndexOf('$env:SVAPNA_HOME = ')
    $iWv = $s.IndexOf('$env:WEBVIEW2_USER_DATA_FOLDER = ')
    foreach ($later in @('dev-rebuild-daemon.ps1', 'function Get-DaemonPipeName', 'Start-Process', '& pnpm tauri dev')) {
        $i = $s.IndexOf($later)
        if ($i -lt 0) { "missing: $later" }
        elseif ($i -lt $iHome -or $i -lt $iWv) { "$later comes before the home and WebView2 folder are set" }
    }
    if ($s -match 'Join-Path[^\r\n]*''\.svapna''') { 'the pipe computation still falls back to .svapna' }
}

Test-Case 'T-L-35' 'build-installer, update-app and dev-app never name the real data folder or the key; the hooks only refuse it (LA7, L5, LC18)' {
    foreach ($f in @('scripts/build-installer.ps1', 'scripts/update-app.ps1', 'scripts/dev-app.ps1')) {
        $t = Read-Text $f
        $allowed = if ($f -like '*dev-app.ps1') { @('.svapna-dev') } else { @() }
        foreach ($m in [regex]::Matches($t, '(?<![\w.])\.svapna[\w-]*')) { if ($allowed -notcontains $m.Value) { "${f} names $($m.Value)" } }
        # Claude C6 R8: the text the build looks for in the daemon, which must not hold our own test sign-in.
        foreach ($m in [regex]::Matches($t.Replace("'print-credentials'", "''"), '(?i)cmdkey|CredRead|CredWrite|CredDelete|CredEnum|vaultcmd|keyring|Credential')) { "${f} mentions $($m.Value)" }
        foreach ($m in [regex]::Matches($t, '(?im)^.*(\$env:USERPROFILE|\$HOME\b|\$PROFILE\b|GetFolderPath\(''UserProfile''\)|\$profileDir).*$')) {
            $line = $m.Value.Trim()
            $ok = $f -like '*dev-app.ps1' -and ($line -eq '$profileDir = [Environment]::GetFolderPath(''UserProfile'')' -or $line -match '\$profileDir\s+''\.svapna-dev''')
            if (-not $ok) { "${f} uses the profile folder: $line" }
        }
    }
    $h = Read-Text 'app/src-tauri/installer-hooks.nsh'
    foreach ($line in ($h -split "`r?`n")) {
        $l = $line.Trim()
        if ($l -match '\.svapna' -and $l -notmatch '^!define SVAPNA_\w+_MESSAGE ' -and $l -notmatch '^!insertmacro SVAPNA_INSIDE "\$PROFILE\\\.svapna(-dev)?" \$R7$' -and $l -notmatch '^MessageBox ') { "the hooks use the data folder outside a message or the LC18 refusal: $l" }
        if ($l -match '^(Delete|RMDir|RmDir)\b' -and $l -ne 'Delete "$DESKTOP\${PRODUCTNAME}.lnk"') { "the hooks delete something other than the desktop shortcut: $l" }
        if ($l -match '(?i)^(WriteReg|DeleteReg)' -and $l -cne 'DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "svapna"') { "the hooks write the registry: $l" }
    }
}

Test-Case 'T-D6-50' 'a real uninstall removes the entry that starts this install at login, an update never does (V2.5 D6 L5)' {
    $h = (Read-Text 'app/src-tauri/installer-hooks.nsh') -replace "`r`n", "`n"
    $run = 'HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "svapna"'
    $macro = @(
        '!macro SVAPNA_REMOVE_LOGIN_ENTRY'
        "  ReadRegStr `$R7 $run"
        '  ${If} $R7 == ''"$INSTDIR\svapna-daemon.exe"'''
        "    DeleteRegValue $run"
        '  ${EndIf}'
        '!macroend'
    ) -join "`n"
    if (-not $h.Contains($macro)) { 'the hook doesn''t remove the entry, or not only when it names this install' }
    if ([regex]::Matches($h, 'DeleteReg').Count -ne 1) { 'the hooks delete more than one thing from the registry' }
    if ([regex]::Matches($h, '!insertmacro SVAPNA_REMOVE_LOGIN_ENTRY').Count -ne 1) { 'the entry isn''t removed in exactly one place' }
    $hook = [regex]::Match($h, '(?s)!macro NSIS_HOOK_POSTUNINSTALL\n(.*?)!macroend').Groups[1].Value
    if ($hook -notmatch '(?s)^  \$\{If\} \$UpdateMode <> 1\n    !insertmacro SVAPNA_REMOVE_LOGIN_ENTRY\n.*\n  \$\{EndIf\}\n$') { 'the entry isn''t removed only on a real uninstall' }
}

# L10, LC16: every script that launches the app sets both variables, itself or through e2e-lib.ps1; daemon-only scripts set SVAPNA_HOME; new launchers must be classified here.
$launcherKinds = [ordered]@{
    'dev-app.ps1' = 'app'; 'tests/window-test.ps1' = 'app'; 'tests/p1.6-e2e.ps1' = 'app'; 'tests/launcher-on-demand.ps1' = 'app'; 'tests/launcher-la2.ps1' = 'app'
    'tests/e2e-lib.ps1' = 'app'; 'tests/end-look.ps1' = 'app'
    'tests/p1.1-on-demand.ps1' = 'daemon'; 'tests/p1.6-dev-app.ps1' = 'daemon'
    'update-app.ps1' = 'none'; 'ci.ps1' = 'none'; 'common.ps1' = 'none'; 'tests/static.ps1' = 'none'; 'tests/ui-shots.ps1' = 'none'; 'tests/ci-modes-harness.ps1' = 'none'
}
Test-Case -ScriptCase 'T-L-36' 'every script that launches the app or a daemon gives it an isolated home (L10, LC16, LC17)' {
    $scripts = Join-Path $root 'scripts'
    $starts = 'Start-Process|tauri dev|ProcessStartInfo'
    $lib = Read-Text 'scripts/tests/e2e-lib.ps1'
    foreach ($f in @(Get-ChildItem -LiteralPath $scripts -Filter '*.ps1' -Recurse -File)) {
        $rel = $f.FullName.Substring($scripts.Length + 1).Replace('\', '/')
        if ($rel.StartsWith('node_modules/')) { continue }
        $t = [System.IO.File]::ReadAllText($f.FullName)
        if ($t -notmatch "$starts|e2e-lib\.ps1|\bStart-Run\b") { continue }
        if (-not $launcherKinds.Contains($rel)) { "scripts/$rel starts processes but is not classified in T-L-36 (app, daemon or none)"; continue }
        $kind = $launcherKinds[$rel]
        # A script that starts nothing itself launches through Start-Run, so the library's folders are the ones that count.
        if ($kind -ne 'none' -and $t -notmatch $starts -and $t -match '(?m)^\. \(Join-Path \$PSScriptRoot ''e2e-lib\.ps1''\)\s*$') {
            if ($t -match '(SVAPNA_HOME|SVAPNA_TEST_CLONES|WEBVIEW2_USER_DATA_FOLDER)\s*=') { "scripts/$rel launches through e2e-lib.ps1 but sets $($Matches[1]) itself" }
            $t = $lib
        }
        if ($kind -ne 'none' -and $t -notmatch 'SVAPNA_HOME\s*=') { "scripts/$rel launches the $kind without setting SVAPNA_HOME" }
        if ($kind -eq 'app' -and $t -notmatch 'WEBVIEW2_USER_DATA_FOLDER\s*=') { "scripts/$rel launches the app without setting WEBVIEW2_USER_DATA_FOLDER" }
    }
    foreach ($rel in $launcherKinds.Keys) { if (-not (Test-Path -LiteralPath (Join-Path $scripts $rel))) { "scripts/$rel is classified but missing" } }
    $libStart = $lib.IndexOf('Start-Process')
    foreach ($set in @('$env:SVAPNA_HOME = $Run.H', '$env:SVAPNA_TEST_CLONES = Join-Path $Run.Base ', '$env:WEBVIEW2_USER_DATA_FOLDER = $Run.W')) {
        $i = $lib.IndexOf($set)
        if ($i -lt 0 -or $libStart -lt $i) { "e2e-lib.ps1 does not run '$set' before it starts a process" }
    }
    foreach ($dir in @("H = Join-Path `$base 'home'", "W = Join-Path `$base 'webview'")) { if (-not $lib.Contains($dir)) { "e2e-lib.ps1's run folder lacks: $dir" } }
    $w = Read-Text 'scripts/tests/window-test.ps1'
    $iHome = $w.IndexOf('$env:SVAPNA_HOME = Join-Path $runDir')
    $iWv = $w.IndexOf('$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $runDir')
    $iStart = $w.IndexOf('Start-Process -FilePath $ExePath')
    if ($iHome -lt 0 -or $iWv -lt 0 -or $iStart -lt $iHome -or $iStart -lt $iWv) { 'window-test.ps1 does not set a temp home and WebView2 folder before launching the app' }
    if ($w -notmatch '\$runDir\s*=\s*Join-Path\s+\(\[System\.IO\.Path\]::GetTempPath\(\)\)') { 'window-test.ps1''s run folder is not under the temp folder' }
    if ($w -notmatch '-ieq\s+\$daemonPath' -or $w -notmatch 'Stop-Process -Id \$_\.Id') { 'window-test.ps1 does not stop the daemon it caused by full path (LC17)' }
    if ($w -notmatch 'Remove-Item\s+-LiteralPath\s+\$runDir\s+-Recurse') { 'window-test.ps1 does not remove its temp folders (LC17)' }
}

Test-Case 'T-L-48' 'the installer hooks refuse by full path, kill nothing, and handle shortcuts and the message as L6 says (L6, L5, LC12, LC13, LC18)' {
    $h = Read-Text 'app/src-tauri/installer-hooks.nsh'
    $body = @{}
    foreach ($m in [regex]::Matches($h, '(?ms)^!macro (\w+)[^\r\n]*\r?\n(.*?)^!macroend')) { $body[$m.Groups[1].Value] = $m.Groups[2].Value }
    foreach ($k in @('NSIS_HOOK_PREINSTALL', 'NSIS_HOOK_PREUNINSTALL', 'NSIS_HOOK_PREFINISHPAGE', 'NSIS_HOOK_POSTINSTALL', 'NSIS_HOOK_POSTUNINSTALL')) { if (-not $body.ContainsKey($k)) { "$k is not defined" } }
    if ($body.Count -lt 5) { return }
    if ($body['NSIS_HOOK_PREINSTALL'] -notmatch 'SVAPNA_REFUSE_DATA_FOLDER' -or $body['NSIS_HOOK_PREINSTALL'] -notmatch 'SVAPNA_REFUSE_IF_RUNNING') { 'PREINSTALL does not refuse a data-folder install and a running svapna' }
    if ($body['NSIS_HOOK_PREUNINSTALL'] -notmatch 'SVAPNA_REFUSE_IF_RUNNING') { 'PREUNINSTALL does not refuse a running svapna' }
    if ($h -notmatch [regex]::Escape('!define SVAPNA_RUNNING_MESSAGE "Open svapna, choose Quit daemon, close it, then run this again."')) { 'the running message is not the spec''s' }
    $run = "$($body['SVAPNA_REFUSE_IF_RUNNING'])"
    foreach ($exe in @('"$INSTDIR\${MAINBINARYNAME}.exe"', '"$INSTDIR\svapna-daemon.exe"')) { if (-not $run.Contains("RestartManager_RegisterFile `$R9 $exe")) { "the running check does not register $exe by full path" } }
    if ($run -notmatch 'RmGetList') { 'the running check does not ask the Restart Manager for processes' }
    if ($h -match '(?i)FindProcess|KillProcess|taskkill|nsProcess|TerminateProcess') { 'the hooks find or kill processes by name' }
    $refuse = "$($body['SVAPNA_REFUSE'])"
    if ($refuse -notmatch '\$\{If\} \$\{Silent\}\s+!insertmacro WriteErrorToConsole' -or $refuse -notmatch 'SetErrorLevel 2' -or $refuse -notmatch '\bAbort\b') { 'a refusal does not write to the console under /S, exit 2 and abort (LC12)' }
    $data = "$($body['SVAPNA_REFUSE_DATA_FOLDER'])"
    foreach ($d in @('$PROFILE\.svapna"', '$PROFILE\.svapna-dev"')) { if (-not $data.Contains($d)) { "the data-folder refusal does not cover $d (LC18)" } }
    $post = $body['NSIS_HOOK_POSTINSTALL']
    if ($post -notmatch '(?s)\$\{If\} \$UpdateMode <> 1.*\$\{If\} \$PassiveMode = 1\s+\$\{OrIf\} \$\{Silent\}.*IsShortcutTarget "\$DESKTOP\\\$\{PRODUCTNAME\}\.lnk" "\$INSTDIR\\\$\{MAINBINARYNAME\}\.exe".*\$\{If\} \$ShortcutTargetMatches = 1\s+Delete "\$DESKTOP\\\$\{PRODUCTNAME\}\.lnk"') { 'POSTINSTALL does not delete only a desktop link to this install, only under /S or /P without /UPDATE' }
    if ($body['NSIS_HOOK_PREFINISHPAGE'] -notmatch '!undef MUI_FINISHPAGE_SHOWREADME\b') { 'PREFINISHPAGE does not remove the finish page''s desktop-shortcut box' }
    $postUn = $body['NSIS_HOOK_POSTUNINSTALL']
    if ($postUn -notmatch '\$\{If\} \$UpdateMode <> 1\s+(?:!insertmacro SVAPNA_REMOVE_LOGIN_ENTRY[ \t]*\r?\n\s*)?MessageBox [^\r\n]*/SD IDOK') { 'POSTUNINSTALL''s message is not skipped under /UPDATE or lacks /SD IDOK' }
}

Test-Case 'T-L-49' 'the relabelled box and the after-uninstall message; the other installer strings are Tauri''s own (L5)' {
    $lang = Read-Text 'app/src-tauri/installer-english.nsh'
    $ours = @{}
    foreach ($m in [regex]::Matches($lang, '(?m)^LangString (\w+) \$\{LANG_ENGLISH\} "(.*)"\s*$')) { $ours[$m.Groups[1].Value] = $m.Groups[2].Value }
    if (-not $ours.ContainsKey('deleteAppData')) { 'deleteAppData is not relabelled'; return }
    if ($ours['deleteAppData'] -notmatch '(?i)browser cache') { "deleteAppData does not say it removes only the browser cache: $($ours['deleteAppData'])" }
    $cli = Get-CachedTauriCliText
    $theirs = @{}
    foreach ($m in [regex]::Matches($cli, 'LangString (\w+) \$\{LANG_ENGLISH\} "([^"\r\n]*(?:\$\\"[^"\r\n]*)*)"')) { if (-not $theirs.ContainsKey($m.Groups[1].Value)) { $theirs[$m.Groups[1].Value] = $m.Groups[2].Value } }
    if ($theirs.Count -lt 10) { "found only $($theirs.Count) English strings in the pinned Tauri CLI"; return }
    foreach ($k in $theirs.Keys) {
        if (-not $ours.ContainsKey($k)) { "installer-english.nsh lacks Tauri's $k" }
        elseif ($k -ne 'deleteAppData' -and $ours[$k] -cne $theirs[$k]) { "installer-english.nsh changes Tauri's $k" }
    }
    foreach ($k in $ours.Keys) { if (-not $theirs.ContainsKey($k)) { "installer-english.nsh adds $k, which Tauri doesn't have" } }
    $h = Read-Text 'app/src-tauri/installer-hooks.nsh'
    $msg = [regex]::Match($h, '(?m)^\s*MessageBox MB_ICONINFORMATION "([^"]*)"')
    if (-not $msg.Success -or $msg.Groups[1].Value -notmatch '\.svapna' -or $msg.Groups[1].Value -notmatch 'Credential Manager' -or $msg.Groups[1].Value -notmatch '(?i)kept|stay') { 'the after-uninstall message does not say the data folder and key stay' }
}

Test-Case 'T-L-52' 'the publisher is set and is not Tauri''s default (L11)' {
    $p = Get-Prop (Get-Prop (Get-JsonFile 'app/src-tauri/tauri.release.conf.json') 'bundle') 'publisher'
    if ($p -isnot [string] -or -not $p.Trim()) { 'bundle.publisher is not a non-empty string' }
    elseif ($p.Trim() -ieq 'github') { 'bundle.publisher is Tauri''s default "github"' }
    elseif ($p -cne 'svapna') { "bundle.publisher is '$p', not Paril's choice 'svapna'" }
}

Test-Case 'T-L-53' 'docs/launcher.md covers build, SmartScreen, update, uninstall, dev data and x64 (L12)' {
    $d = Read-Text 'docs/launcher.md'
    foreach ($w in @('build-installer.ps1', 'svapna-setup-', 'SmartScreen', 'More info', 'Run anyway', 'Smart App Control', 'Quit daemon', 'update-app.ps1', 'Installed apps', '%USERPROFILE%\.svapna', '.svapna-dev', 'key again', 'x64', 'svapna-app.exe', 'Credential Manager')) {
        if (-not $d.Contains($w)) { "docs/launcher.md does not mention $w" }
    }
}

Test-Case 'T-L-54' 'no signing, updater, MSI or per-machine install (N1)' {
    foreach ($f in @('app/src-tauri/tauri.conf.json', 'app/src-tauri/tauri.release.conf.json', 'app/src-tauri/installer-hooks.nsh', 'scripts/build-installer.ps1', 'scripts/update-app.ps1')) {
        $t = Read-Text $f
        foreach ($m in [regex]::Matches($t, '(?i)signCommand|certificateThumbprint|timestampUrl|signtool|createUpdaterArtifacts|updater|\bmsi\b|\bwix\b|perMachine|RequestExecutionLevel\s+admin|UserInfo::GetAccountType')) { "${f} mentions $($m.Value)" }
    }
}

Test-Case 'T-L-56' 'the NSIS downloads are recorded and match the pinned CLI (N3)' {
    $md = Get-VersionsMd
    $nsis = [regex]::Match($md, '(?m)^\| NSIS \| 3\.13 \|.*$').Value
    $utils = [regex]::Match($md, '(?m)^\| nsis_tauri_utils \| ([0-9.]+) \|.*$')
    if (-not $nsis) { 'versions.md has no NSIS 3.13 row' }
    if (-not $utils.Success) { 'versions.md has no nsis_tauri_utils row' }
    foreach ($row in @($nsis, $utils.Value) | Where-Object { $_ }) {
        foreach ($w in @('pinned by the CLI', '%LOCALAPPDATA%\tauri\', 'https://github.com/tauri-apps/')) { if (-not $row.Contains($w)) { "a row lacks '$w': $($row.Substring(0, [Math]::Min(40, $row.Length)))" } }
        if ($row -notmatch 'SHA-(1|256) `?[0-9A-Fa-f]{40,64}') { "a row lacks a hash with its algorithm: $($row.Substring(0, [Math]::Min(40, $row.Length)))" }
    }
    if ($nsis -and $nsis -notmatch 'zlib/libpng') { 'the NSIS row lacks its licence zlib/libpng' }
    if ($utils.Success -and $utils.Value -notmatch '(?i)MIT OR Apache-2\.0|Apache-2\.0 OR MIT') { 'the nsis_tauri_utils row lacks its licence' }
    $cli = Get-CachedTauriCliText
    foreach ($url in [regex]::Matches(($nsis + $utils.Value), 'https://github\.com/tauri-apps/[^\s`,;)]+\.zip')) { if (-not $cli.Contains($url.Value)) { "the pinned CLI does not download $($url.Value)" } }
    $nsisHash = [regex]::Match($nsis, 'SHA-1 `?([0-9A-Fa-f]{40})`? of the zip')
    if ($nsisHash.Success -and -not $cli.ToUpperInvariant().Contains($nsisHash.Groups[1].Value.ToUpperInvariant())) { 'the NSIS zip hash in versions.md is not the pinned CLI''s' }
    $utilsHash = [regex]::Match($utils.Value, 'SHA-256 `?([0-9A-Fa-f]{64})')
    if ($utilsHash.Success -and -not $cli.ToUpperInvariant().Contains($utilsHash.Groups[1].Value.ToUpperInvariant())) { 'the nsis_tauri_utils hash in versions.md is not the pinned CLI''s' }
}

# --- Launcher #66 (10 Dec): the install tests in the daily and manual full runs (C24.24); T-L-19, T-L-20, T-L-59.
$launcherStep = @($ciSteps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' -and $_.Text -match (Get-ModeRx 'launcher') })
$launcherEnv = if ($launcherStep.Count -eq 1) { [regex]::Match($launcherStep[0].Text, '(?m)^\s+(\w+):\s*\$\{\{\s*steps\.([\w-]+)\.outputs\.sha\s*\}\}\s*$') } else { $null }
$launcherBaseId = if ($launcherEnv -and $launcherEnv.Success) { $launcherEnv.Groups[2].Value } else { '' }
$launcherBaseStep = @(if ($launcherBaseId) { $ciSteps | Where-Object { $_.Id -eq $launcherBaseId } })

# The lines of a step's run: | block, dedented.
function Get-StepScript($Step) {
    $lines = @($Step.Text -split "`r?`n")
    $i = 0
    while ($i -lt $lines.Count -and $lines[$i] -notmatch '^\s+run:\s*\|\s*$') { $i++ }
    if ($i -ge $lines.Count - 1) { return '' }
    $ind = [regex]::Match($lines[$i], '^\s*').Length + 2
    $body = New-Object System.Collections.Generic.List[string]
    foreach ($l in $lines[($i + 1)..($lines.Count - 1)]) {
        if ($l.Trim() -eq '') { $body.Add(''); continue }
        if ($l.Length -lt $ind -or $l.Substring(0, $ind).Trim() -ne '') { break }
        $body.Add($l.Substring($ind))
    }
    $body -join "`n"
}

# Runs the baseline step's script with Invoke-RestMethod stubbed; returns the GITHUB_OUTPUT lines and the URIs it asked for.
function Invoke-BaselineStep([string]$Script, $Response, [string]$Throw) {
    $out = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-tl19-' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.txt')
    $names = @('GITHUB_OUTPUT', 'GITHUB_WORKFLOW_REF', 'GITHUB_API_URL', 'GITHUB_REPOSITORY', 'GH_TOKEN')
    $saved = @{}
    foreach ($n in $names) { $saved[$n] = [Environment]::GetEnvironmentVariable($n, 'Process') }
    $uris = New-Object System.Collections.Generic.List[string]
    try {
        $env:GITHUB_OUTPUT = $out
        $env:GITHUB_WORKFLOW_REF = 'o/r/.github/workflows/ci.yml@refs/heads/prelive'
        $env:GITHUB_API_URL = 'https://api.invalid'
        $env:GITHUB_REPOSITORY = 'o/r'
        $env:GH_TOKEN = 'not-a-token'
        $sb = [scriptblock]::Create($Script)
        $err = ''
        try {
            & {
                function Invoke-RestMethod { param($Uri, $Headers, [switch]$UseBasicParsing) $uris.Add("$Uri"); if ($Throw) { throw $Throw }; $Response }
                & $sb
            } 6>$null | Out-Null
        }
        catch { $err = $_.Exception.Message }
        $lines = if (Test-Path -LiteralPath $out) { @([System.IO.File]::ReadAllLines($out)) } else { @() }
        @{ Lines = $lines; Uris = @($uris); Error = $err }
    }
    finally {
        foreach ($n in $names) { [Environment]::SetEnvironmentVariable($n, $saved[$n], 'Process') }
        Remove-Item -LiteralPath $out -Force -ErrorAction SilentlyContinue
    }
}

# Runs the launcher step's script in a child powershell with powershell stubbed to log its arguments and exit with $Code.
function Invoke-LauncherStep([string]$Script, [string]$EnvName, [string]$Value, [int]$Code) {
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-tl19-step-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    [void](New-Item -ItemType Directory -Force -Path $tmp)
    $saved = [Environment]::GetEnvironmentVariable($EnvName, 'Process')
    try {
        $step = Join-Path $tmp 'step.ps1'
        $harness = Join-Path $tmp 'harness.ps1'
        $log = Join-Path $tmp 'args.txt'
        [System.IO.File]::WriteAllText($step, $Script)
        [System.IO.File]::WriteAllText($harness, @'
param([string]$Step, [string]$Log, [int]$Code)
function powershell { [IO.File]::WriteAllText($Log, ($args -join "`n")); $global:LASTEXITCODE = $Code }
. ([scriptblock]::Create([IO.File]::ReadAllText($Step)))
'@)
        [Environment]::SetEnvironmentVariable($EnvName, $Value, 'Process')
        $r = Invoke-Native 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $harness, '-Step', $step, '-Log', $log, '-Code', "$Code")
        $argv = if (Test-Path -LiteralPath $log) { @([System.IO.File]::ReadAllText($log) -split "`n") } else { @() }
        @{ Code = $r.Code; Args = $argv }
    }
    finally {
        [Environment]::SetEnvironmentVariable($EnvName, $saved, 'Process')
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Test-Case 'T-L-19/380' 'the launcher install tests run only in the daily and manual full runs, on machine 1 after its full step passed, against the last passing daily or weekly full run; no NSIS cache (L13, LC2, LC3, LC4, C24.1b, C24.15, C24.24, C24.27)' {
    $p10 = Read-Text 'docs/specs/p1.0-bootstrap.md'
    if ($p10 -notmatch '(?m)^- \*\*C6 \(launcher L13, LC3\):\*\*.*weekly and manual full runs.*only when launcher files changed') { 'P1.0 lacks the C6 addendum for the conditional bundling step in the weekly and manual full runs' }
    $yml = Read-Text '.github/workflows/ci.yml'
    if ($yml -match '(?i)\\tauri\\|NSIS-|LOCALAPPDATA') { 'the workflow caches the NSIS download (LC2 says no NSIS cache)' }
    foreach ($c in @($ciSteps | Where-Object { $_.Uses -like 'actions/cache*' })) { if ($c.Text -match '(?i)nsis|tauri[\\/]|AppData') { "$($c.Name): caches the NSIS download or Tauri's tool folder (LC2)" } }
    if ($yml -match 'build-installer\.ps1|launcher-la2\.ps1') { 'the workflow names build-installer.ps1 or launcher-la2.ps1 itself; only ci.ps1 -Mode launcher runs them' }
    if ($launcherStep.Count -ne 1) { "expected one ci.ps1 -Mode launcher step, found $($launcherStep.Count)"; return }
    $lau = $launcherStep[0]
    if ($lau.Text -notmatch '(?m)^\s+shell:\s*powershell\s*$') { 'the launcher step does not run under Windows PowerShell 5.1 (shell: powershell)' }
    if (-not $launcherBaseId) { 'the launcher step reads no steps.<id>.outputs.sha into its environment'; return }
    $stepScript = Get-StepScript $lau
    if (-not $stepScript) { 'the launcher step has no run: | script'; return }
    $envName = $launcherEnv.Groups[1].Value
    # An empty baseline goes to ci.ps1 as no -Base at all; an empty native argument would be dropped by PowerShell 5.1.
    foreach ($k in @(@('', 0, ''), @('', 7, ''), @('0123456789abcdef0123456789abcdef01234567', 0, ' -Base 0123456789abcdef0123456789abcdef01234567'), @('abc123', 3, ' -Base abc123'))) {
        $r = Invoke-LauncherStep $stepScript $envName $k[0] $k[1]
        $label = if ($k[0]) { "baseline '$($k[0])'" } else { 'no baseline' }
        $got = ($r.Args -join ' ')
        if ($got -notmatch "^-NoProfile -ExecutionPolicy Bypass -File scripts[\\/]ci\.ps1 -Mode launcher$([regex]::Escape($k[2]))$") { "launcher step, ${label}: ran powershell '$got', expected -NoProfile -ExecutionPolicy Bypass -File scripts\ci.ps1 -Mode launcher$($k[2])" }
        if ($r.Code -ne $k[1]) { "launcher step, ${label}: exited $($r.Code) when ci.ps1 exited $($k[1]), so the run's result is not ci.ps1's (LC4)" }
    }
    if ($launcherBaseStep.Count -ne 1) { "no single step with id $launcherBaseId"; return }
    $bs = $launcherBaseStep[0]
    $iFull = if ($fullStep.Count -eq 1) { [array]::IndexOf($ciSteps, $fullStep[0]) } else { -1 }
    $iBase = [array]::IndexOf($ciSteps, $bs)
    $iLau = [array]::IndexOf($ciSteps, $lau)
    if (-not ($iFull -ge 0 -and $iFull -lt $iBase -and $iBase -lt $iLau)) { "steps out of order: full $iFull, baseline $iBase, launcher $iLau; expected full, then the baseline, then the launcher step" }
    foreach ($x in @($bs, $lau)) {
        if ($x.If -cne "matrix.machine == 1 && steps.$fullId.outcome == 'success'") { "$($x.Name): if is '$($x.If)', expected only matrix.machine == 1 && steps.$fullId.outcome == 'success' (C24.27)" }
        if ($x.Text -match '(?m)^\s+continue-on-error:') { "$($x.Name): continues on error, so a failure would not fail the run (LC4)" }
    }
    foreach ($o in @($ciSteps | Where-Object { $_ -ne $lau -and $_.Text -match (Get-ModeRx 'launcher') })) { "$($o.Name) also passes -Mode launcher" }
    $saveTarget = @($ciSteps | Where-Object { $_.Uses -like 'actions/cache/save@*' -and $_.Text -match '(?m)^\s+path:\s*target/?\s*$' })
    $prune = @($ciSteps | Where-Object { $_.Name -eq 'Prune the target folder' })
    if ($saveTarget.Count -eq 1 -and [array]::IndexOf($ciSteps, $saveTarget[0]) -gt $iLau -and -not ($prune.Count -eq 1 -and $prune[0].Text -match 'target/installer')) { 'the launcher step runs before the target cache is saved and the prune keeps target/installer, so the installer''s release build is saved for pull requests that never use it (C24.4c)' }
    $kinds = @{}
    foreach ($st in (Get-StepStates)) {
        $want = $st.Vars['matrix.machine'] -eq '1' -and $st.Status.success -and $st.Vars["steps.$fullId.outcome"] -eq 'success'
        foreach ($x in @($bs, $lau)) {
            try { $got = Test-ActionsIf $x.If $st.Vars $st.Status } catch { return "$($x.Name): $($_.Exception.Message)" }
            if ($got -ne $want) { return "$($x.Name): runs=$got for ($($st.Label)), expected $want" }
        }
        if ($want) { $kinds["$($st.Vars['github.event_name']) $($st.Vars['github.event.schedule']) skip=$($st.Vars['steps.daily.outputs.skip'])"] = $true }
    }
    $ran = @($kinds.Keys | Sort-Object)
    foreach ($k in $ran) { if ($k -notmatch "^(workflow_dispatch  skip=|schedule $([regex]::Escape($dailyCron)) skip=(|false))$") { "the launcher steps run in '$k', outside the daily full run that ran in full and the manual run" } }
    if (-not ($ran -match '^workflow_dispatch')) { 'the launcher steps never run in a manual run' }
    if (-not ($ran -match '^schedule')) { 'the launcher steps never run in the daily full run' }
    if ($bs.Text -notmatch '(?m)^\s+shell:\s*powershell\s*$') { 'the baseline step does not run under Windows PowerShell 5.1' }
    if ($bs.Text -notmatch '(?m)^\s+GH_TOKEN:\s*\$\{\{\s*github\.token\s*\}\}\s*$') { 'the baseline step does not read runs with the workflow''s own token' }
    $script = Get-StepScript $bs
    if (-not $script) { 'the baseline step has no run: | script'; return }
    $runs = { param($List) [pscustomobject]@{ workflow_runs = @($List | ForEach-Object { [pscustomobject]@{ display_title = $_[0]; head_sha = $_[1] } }) } }
    $cases = @(
        @('380a a daily full run newer than a weekly one', (& $runs @(@('CI daily advisory checks', 'a1'), @('CI daily full run', 'c3'), @('CI weekly full run', 'b2'))), '', 'c3'),
        @('380b only weekly full runs', (& $runs @(@('CI daily advisory checks', 'a1'), @('CI weekly full run', 'b2'), @('CI weekly full run', 'c3'))), '', 'b2'),
        @('380c a daily full run, then newer advisory and manual runs', (& $runs @(@('CI daily advisory checks', 'a1'), @('CI manual full run', 'd4'), @('CI daily full run', 'b2'))), '', 'b2'),
        @('380d near titles, advisory runs and CI only', (& $runs @(@('CI manual full run', 'd4'), @('ci weekly full run', 'e5'), @('CI weekly full run ', 'f6'), @('ci daily full run', 'e6'), @('CI daily full run (old)', 'e7'), @('CI daily full runs', 'e8'), @('CI daily advisory checks', 'a1'), @('CI', 'e9'))), '', ''),
        @('no runs', (& $runs @()), '', ''),
        @('the API fails', $null, 'HTTP 500', '')
    )
    foreach ($c in $cases) {
        $r = Invoke-BaselineStep $script $c[1] $c[2]
        if ($r.Error) { "baseline step, $($c[0]): it failed ($($r.Error)); it must write an empty sha instead"; continue }
        $sha = @($r.Lines | Where-Object { $_ -match '^sha=' })
        if ($sha.Count -ne 1 -or $sha[0] -cne "sha=$($c[3])") { "baseline step, $($c[0]): wrote '$($r.Lines -join ' | ')', expected 'sha=$($c[3])'" }
        foreach ($u in $r.Uris) {
            if ($u -notmatch '/repos/o/r/actions/workflows/ci\.yml/runs\?' -or $u -notmatch '[?&]event=schedule(&|$)' -or $u -notmatch '[?&]status=success(&|$)') { "baseline step asks '$u', not this workflow's successful scheduled runs" }
        }
        if ($r.Uris.Count -eq 0) { "baseline step, $($c[0]): it never read the runs" }
    }
    $bf = Test-FullRunFilter $script 'display_title'
    if ($bf) { "380: the baseline's title filter: $bf" }
    $bfm = [regex]::Match($script, "Where-Object\s*\{[^{}]*\`$_\.display_title\b[^{}]*\}")
    foreach ($n in @(@('the daily name alone', 0), @('the weekly name alone', 1))) {
        $neg = $script.Replace($bfm.Value, (Get-FullRunFilterNegatives 'display_title')[$n[1]][1])
        if (-not $bfm.Success -or $neg -ceq $script) { "380 self-test: could not build the baseline step with $($n[0])"; continue }
        $missed = $true
        foreach ($c in @($cases | Select-Object -First 2)) { if (@((Invoke-BaselineStep $neg $c[1] $c[2]).Lines) -cnotcontains "sha=$($c[3])") { $missed = $false } }
        if ($missed) { "380 self-test: cases 380a and 380b miss a baseline step with $($n[0])" }
    }
    $la2 = Read-Text 'scripts/tests/launcher-la2.ps1'
    if ($la2 -notmatch '\$env:GITHUB_ACTIONS\s+-ne\s+''true''' -or $la2 -notmatch '\$env:RUNNER_ENVIRONMENT\s+-ne\s+''github-hosted''') { 'launcher-la2.ps1 lacks its GitHub-hosted runner guard' }
    $top = @(($la2 -split "`r?`n") | Where-Object { $_ -match '^\S' -and $_ -notmatch '^(#|function |\}|\)|\[CmdletBinding\(\)\]|param\(|Set-StrictMode |\$ErrorActionPreference |\$OutputEncoding )' })
    if ($top.Count -eq 0 -or $top[0] -ne 'Assert-GitHubHostedRunner') { "launcher-la2.ps1's first top-level statement is not its guard: $(if ($top.Count) { $top[0] })" }
}

Test-Case -ScriptCase 'T-L-60 (static)' 'launcher-la2.ps1 points origin at a local copy whose main is the tested commit before it records refs or runs update-app, and puts GitHub''s URL back (C24.31, LA4)' {
    $la2 = Read-Text 'scripts/tests/launcher-la2.ps1'
    $body = $la2.Substring($la2.IndexOf("`nAssert-GitHubHostedRunner`n"))
    $at = foreach ($n in @('clone --quiet --bare $script:root $localOrigin', 'update-ref refs/heads/main $hash', 'remote set-url origin $localOrigin', 'Get-RefState', 'Start-Update', 'remote set-url origin $githubOrigin')) {
        $i = $body.IndexOf($n)
        if ($i -lt 0) { "launcher-la2.ps1 lacks '$n'" }
        $i
    }
    $at | Where-Object { $_ -is [string] }
    $pos = @($at | Where-Object { $_ -is [int] })
    if ((@($pos | Sort-Object) -join ',') -cne ($pos -join ',')) { "launcher-la2.ps1's steps are out of order: $($pos -join ', ')" }
    if ($la2 -match '\bgit\b[^\r\n]*\spush\b') { 'launcher-la2.ps1 pushes' }
}

# ci.ps1's Test-LauncherChange, loaded from its AST.
$launcherCheckLoadError = $null
try {
    $lc = @($ciAst2.FindAll({ param($a) $a -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Test-LauncherChange' }, $false))
    if ($lc.Count -ne 1) { throw "ci.ps1 has $($lc.Count) definitions of Test-LauncherChange" }
    . ([scriptblock]::Create($lc[0].Extent.Text))
}
catch { $launcherCheckLoadError = $_.Exception.Message }

# Runs the gate step's script with Invoke-RestMethod answering as GitHub would: the runs of $Runs (T title, S sha, C conclusion, E event) that match the asked head_sha, status and event; returns the GITHUB_OUTPUT lines, the summary, the URIs and any error.
function Invoke-GateStep([string]$Script, $Runs, [string]$Throw = '', [string]$Head = 'hhhh000') {
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-gate-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    [void](New-Item -ItemType Directory -Force -Path $tmp)
    $out = Join-Path $tmp 'out.txt'
    $sum = Join-Path $tmp 'summary.md'
    $names = @('GITHUB_OUTPUT', 'GITHUB_STEP_SUMMARY', 'GITHUB_SHA', 'GITHUB_WORKFLOW_REF', 'GITHUB_API_URL', 'GITHUB_REPOSITORY', 'GH_TOKEN')
    $saved = @{}
    foreach ($n in $names) { $saved[$n] = [Environment]::GetEnvironmentVariable($n, 'Process') }
    $uris = New-Object System.Collections.Generic.List[string]
    try {
        $env:GITHUB_OUTPUT = $out
        $env:GITHUB_STEP_SUMMARY = $sum
        $env:GITHUB_SHA = $Head
        $env:GITHUB_WORKFLOW_REF = 'o/r/.github/workflows/ci.yml@refs/heads/prelive'
        $env:GITHUB_API_URL = 'https://api.invalid'
        $env:GITHUB_REPOSITORY = 'o/r'
        $env:GH_TOKEN = 'not-a-token'
        $sb = [scriptblock]::Create($Script)
        $err = ''
        try {
            & {
                function Invoke-RestMethod {
                    param($Uri, $Headers, [switch]$UseBasicParsing)
                    $uris.Add("$Uri")
                    if ($Throw) { throw $Throw }
                    $q = "$Uri"
                    $sha = [regex]::Match($q, '[?&]head_sha=([^&]*)').Groups[1].Value
                    $ok = $q -match '[?&]status=success(&|$)'
                    $sched = $q -match '[?&]event=schedule(&|$)'
                    $kept = @(@($Runs) | Where-Object { (-not $sha -or $_.S -ceq $sha) -and (-not $ok -or $_.C -ceq 'success') -and (-not $sched -or $_.E -ceq 'schedule') })
                    [pscustomobject]@{ workflow_runs = @($kept | ForEach-Object { [pscustomobject]@{ display_title = $_.T; head_sha = $_.S; conclusion = $_.C; event = $_.E; html_url = "https://github.example/o/r/actions/runs/$($_.S)"; created_at = '2026-12-21T18:11:00Z' } }) }
                }
                & $sb
            } 6>$null | Out-Null
        }
        catch { $err = $_.Exception.Message }
        $lines = if (Test-Path -LiteralPath $out) { @([System.IO.File]::ReadAllLines($out)) } else { @() }
        $text = if (Test-Path -LiteralPath $sum) { [System.IO.File]::ReadAllText($sum) } else { '' }
        @{ Lines = $lines; Summary = $text; Uris = @($uris); Error = $err }
    }
    finally {
        foreach ($n in $names) { [Environment]::SetEnvironmentVariable($n, $saved[$n], 'Process') }
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# T-P1.0-378 (b) and T-P1.0-384: the gate's own script against runs as GitHub's API lists them.
Test-Case -ScriptCase 'T-P1.0-378/384 (unit)' 'the daily full run gate skips only after a successful scheduled run at prelive''s HEAD titled exactly CI daily full run or CI weekly full run, so the first daily run after the change skips at a HEAD that passed a weekly one; otherwise and on an API failure it runs in full (C24.1, C24.7, C24.24)' {
    $gate = @($gateSteps | Where-Object { $_.Id -eq 'daily' })
    if ($gate.Count -ne 1) { 'no gate step with id: daily in the gate job'; return }
    $script = Get-StepScript $gate[0]
    if (-not $script) { 'the gate step has no run: | script'; return }
    $run = { param([string]$T, [string]$S = 'hhhh000', [string]$C = 'success', [string]$E = 'schedule') [pscustomobject]@{ T = $T; S = $S; C = $C; E = $E } }
    $adv = & $run 'CI daily advisory checks'
    $cases = @(
        @('378b1 a successful CI daily full run', @($adv, (& $run 'CI daily full run')), 'true'),
        @('378b2/384 a successful CI weekly full run from before the change', @($adv, (& $run 'CI weekly full run')), 'true'),
        @('378b3 a successful advisory run only', @($adv), 'false'),
        @('378b4 a successful manual run only', @((& $run 'CI manual full run' 'hhhh000' 'success' 'workflow_dispatch')), 'false'),
        @('378b5 a failed CI daily full run', @($adv, (& $run 'CI daily full run' 'hhhh000' 'failure')), 'false'),
        @('378b6 a successful CI daily full run at another commit', @($adv, (& $run 'CI daily full run' 'gggg999')), 'false'),
        @('378b7 near titles', @((& $run 'ci daily full run'), (& $run 'CI daily full run (old)'), (& $run 'CI daily full runs'), (& $run 'CI weekly full run ')), 'false'),
        @('378b8 a pre-rename run titled CI', @((& $run 'CI')), 'false'),
        @('no runs', @(), 'false')
    )
    foreach ($k in $cases) {
        $r = Invoke-GateStep $script $k[1]
        if ($r.Error) { "$($k[0]): the gate failed: $($r.Error)"; continue }
        if ((@($r.Lines) -join '|') -cne "skip=$($k[2])") { "$($k[0]): the gate wrote '$(@($r.Lines) -join ' | ')', expected 'skip=$($k[2])'" }
        if ($k[2] -eq 'true' -and ($r.Summary -notmatch 'skipped' -or $r.Summary -notmatch 'hhhh000' -or $r.Summary -notmatch [regex]::Escape('https://github.example/o/r/actions/runs/hhhh000'))) { "$($k[0]): the summary does not say why the full run was skipped: $($r.Summary)" }
        if ($k[2] -eq 'false' -and $r.Summary) { "$($k[0]): the summary says '$($r.Summary)' although the full run goes ahead" }
        foreach ($u in $r.Uris) { if ($u -notmatch '/repos/o/r/actions/workflows/ci\.yml/runs\?' -or $u -notmatch '[?&]head_sha=hhhh000(&|$)') { "$($k[0]): the gate asks '$u', not this workflow's runs at prelive's HEAD" } }
    }
    $r = Invoke-GateStep $script @((& $run 'CI daily full run')) 'HTTP 500'
    if ($r.Error -or (@($r.Lines) -join '|') -cne 'skip=false') { "the gate does not fail closed on an API error: '$(@($r.Lines) -join ' | ')' $($r.Error)" }
    $f = [regex]::Match($script, "Where-Object\s*\{[^{}]*\`$_\.display_title\b[^{}]*\}")
    if (-not $f.Success) { 'self-test: could not find the gate''s title filter'; return }
    foreach ($n in @(@(0, 1), @(1, 0))) {
        $neg = (Get-FullRunFilterNegatives 'display_title')[$n[0]]
        $r = Invoke-GateStep $script.Replace($f.Value, $neg[1]) $cases[$n[1]][1]
        if ((@($r.Lines) -join '|') -ceq 'skip=true') { "378 self-test: case $($cases[$n[1]][0]) misses a gate with $($neg[0])" }
    }
}

Test-Case -ScriptCase 'T-L-20 (unit)' 'the launcher-change check: each launcher file counts, other files do not, no baseline counts (L13, LC3, C24.2)' {
    if ($launcherCheckLoadError) { "could not load Test-LauncherChange: $launcherCheckLoadError"; return }
    $yes = @('scripts/build-installer.ps1', 'scripts/update-app.ps1', 'scripts/dev-app.ps1', 'scripts\dev-app.ps1', 'scripts/tests/launcher-la2.ps1', 'app/src-tauri/tauri.conf.json', 'app/src-tauri/tauri.release.conf.json', 'app/src-tauri/installer-hooks.nsh', 'app/src-tauri/installer-english.nsh', 'app/src-tauri/installer-french.nsh', 'Cargo.lock', 'app/package.json', 'app/pnpm-lock.yaml', 'scripts\build-installer.ps1', 'app\src-tauri\installer-hooks.nsh', 'app\src-tauri\tauri.release.conf.json', 'app\pnpm-lock.yaml')
    foreach ($p in $yes) { if ((Test-LauncherChange @($p)) -ne $true) { "$p alone: false, expected true" } }
    $no = @('docs/x.md', 'crates/agent/src/lib.rs', 'app/src-tauri/Cargo.toml', 'app/src-tauri/tauri.windows.conf.json', 'app/src-tauri/src/installer-hooks.nsh', 'crates/x/Cargo.lock', 'app/node_modules/x/package.json', 'scripts/tests/launcher-on-demand.ps1', 'docs/launcher.md', 'docs/specs/launcher.md')
    foreach ($p in $no) { if ((Test-LauncherChange @($p)) -ne $false) { "$p alone: true, expected false" } }
    if ((Test-LauncherChange @('docs/x.md', 'crates/agent/src/lib.rs')) -ne $false) { 'docs/x.md with crates/agent/src/lib.rs: true, expected false' }
    if ((Test-LauncherChange @('docs/x.md', 'app/package.json', 'crates/agent/src/lib.rs')) -ne $true) { 'a launcher file among others: false, expected true' }
    if ((Test-LauncherChange @()) -ne $false) { 'an empty list (no change since the baseline): true, expected false' }
    if ((Test-LauncherChange $null) -ne $true) { '$null (no baseline): false, expected true (fail closed)' }
}

# Runs ci.ps1's launcher-mode block in a child powershell, in a scratch repo, with the steps stubbed; returns the log lines and exit code.
function Invoke-LauncherMode([string]$Repo, [string]$Base) {
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-tl59-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    [void](New-Item -ItemType Directory -Force -Path $tmp)
    try {
        $harness = Join-Path $tmp 'harness.ps1'
        $log = Join-Path $tmp 'log.txt'
        [System.IO.File]::WriteAllText($harness, @'
param([string]$Root, [string]$Repo, [string]$Log, [string]$Base = '')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $Root 'scripts/common.ps1')
$ast = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $Root 'scripts/ci.ps1'), [ref]$null, [ref]$null)
$fn = @($ast.FindAll({ param($a) $a -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Test-LauncherChange' }, $false))
. ([scriptblock]::Create($fn[0].Extent.Text))
$blk = @($ast.EndBlock.Statements | Where-Object { $_ -is [System.Management.Automation.Language.IfStatementAst] -and $_.Clauses[0].Item1.Extent.Text -eq "`$Mode -eq 'launcher'" })
if ($blk.Count -ne 1) { [IO.File]::AppendAllText($Log, "blocks=$($blk.Count)`n"); exit 3 }
function Add-StepLog([string]$Name, [string]$Status, $Seconds, [string]$Why) { [IO.File]::AppendAllText($Log, "log:${Status}:$Name`n") }
function Invoke-Step([string]$Name, [scriptblock]$Command) { [IO.File]::AppendAllText($Log, "step:$($Command.ToString().Trim())|why:$($script:stepWhy)`n"); $script:stepWhy = '' }
function Write-Summary { }
function Stop-Ci([string]$Message) { [IO.File]::AppendAllText($Log, "stop:$Message`n"); exit 1 }
$script:stepWhy = ''
$script:summary = @{ Mode = 'launcher'; Base = ''; FailClosed = ''; Records = @(); Result = '' }
$Mode = 'launcher'
Set-Location -LiteralPath $Repo
. ([scriptblock]::Create($blk[0].Extent.Text))
[IO.File]::AppendAllText($Log, "fell-through`n")
exit 4
'@)
        $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $harness, '-Root', $root, '-Repo', $Repo, '-Log', $log)
        if ($Base) { $argList += @('-Base', $Base) }
        $r = Invoke-Native 'powershell' $argList
        $lines = if (Test-Path -LiteralPath $log) { @([System.IO.File]::ReadAllLines($log)) } else { @() }
        @{ Code = $r.Code; Lines = $lines }
    }
    finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case 'T-L-59 (unit)' 'ci.ps1 -Mode launcher: no, unreadable, unknown or pre-launcher-tests baseline runs the tests; build-installer then launcher-la2 only when a launcher file changed; otherwise a reported skip (L13, LC3, LC4, C24.2)' {
    $ciText = Read-Text 'scripts/ci.ps1'
    if ($ciText -notmatch "\[ValidateSet\([^)]*'launcher'[^)]*\)\]\[string\]\`$Mode") { 'ci.ps1 -Mode does not accept launcher' }
    $inv = @($ciAst2.FindAll({ param($a) $a -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Invoke-Step' }, $false))
    if ($inv.Count -ne 1 -or $inv[0].Extent.Text -notmatch '\$code\s*=\s*\$LASTEXITCODE' -or $inv[0].Extent.Text -notmatch '(?s)if \(\$code -ne 0\).*Stop-Ci') { 'Invoke-Step does not stop ci.ps1 on a non-zero exit code, so a failed install test would not fail the run (LC4)' }
    $blk = @($ciAst2.EndBlock.Statements | Where-Object { $_ -is [System.Management.Automation.Language.IfStatementAst] -and $_.Clauses[0].Item1.Extent.Text -eq '$Mode -eq ''launcher''' })
    if ($blk.Count -ne 1) { "ci.ps1 has $($blk.Count) top-level 'if (`$Mode -eq 'launcher')' blocks, expected 1"; return }
    $bt = $blk[0].Extent.Text
    if ($bt -match '\b(cargo|pnpm)\b') { 'the launcher block runs cargo or pnpm itself; only build-installer.ps1 builds' }
    $ci = Read-Text 'docs/ci.md'
    if ($ci -notmatch '(?m)^- `-Mode launcher -Base <commit>`:.*fail') { 'docs/ci.md does not describe -Mode launcher and its fail-closed baseline' }
    $repo = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-tl59-repo-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    [void](New-Item -ItemType Directory -Force -Path (Join-Path $repo 'docs'))
    try {
        $git = { param([string[]]$A) $r = Invoke-Native 'git' (@('-c', 'user.name=t', '-c', 'user.email=t@invalid', '-c', 'commit.gpgsign=false', '-c', 'core.autocrlf=false') + $A) $null $repo; if ($r.Code -ne 0) { throw "git $($A -join ' ') failed ($($r.Code))" }; $r.Out }
        $commit = { param([string]$Path, [string]$Text) $f = Join-Path $repo $Path; [void](New-Item -ItemType Directory -Force -Path (Split-Path $f)); [System.IO.File]::WriteAllText($f, $Text); & $git @('add', '-A') | Out-Null; & $git @('commit', '-q', '-m', $Path) | Out-Null; "$(& $git @('rev-parse', 'HEAD'))".Trim() }
        & $git @('init', '-q') | Out-Null
        $noCi = & $commit 'README.md' 'r'
        $oldCi = & $commit 'scripts/ci.ps1' '# a ci.ps1 from before the launcher install tests'
        & $commit 'scripts/ci.ps1' 'function Test-LauncherChange($Paths) { }' | Out-Null
        $a = & $commit 'docs/x.md' 'a'
        & $commit 'docs/x.md' 'b' | Out-Null
        $c = & $commit 'crates/agent/src/lib.rs' 'c'
        & $commit 'Cargo.lock' 'd' | Out-Null
        $tree = "$(& $git @('rev-parse', 'HEAD^{tree}'))".Trim()
        $runsBoth = { param($R, [string]$Label)
            $steps = @($R.Lines | Where-Object { $_ -like 'step:*' })
            if ($R.Code -ne 0) { "${Label}: exit $($R.Code), expected 0 with the steps stubbed: $($R.Lines -join ' | ')" }
            elseif ($steps.Count -ne 2 -or $steps[0] -notmatch 'scripts[\\/]build-installer\.ps1' -or $steps[1] -notmatch 'scripts[\\/]tests[\\/]launcher-la2\.ps1') { "${Label}: ran '$($R.Lines -join ' | ')', expected build-installer.ps1 then launcher-la2.ps1" }
            elseif ($steps[0] -notmatch '\|why:\S' -or $steps[1] -notmatch '\|why:\S') { "${Label}: a step has no reason: $($steps -join ' | ')" }
        }
        $closed = [ordered]@{ 'no baseline' = @('', 'no passing scheduled full run'); 'a baseline git does not have' = @('deadbeefdeadbeefdeadbeefdeadbeefdeadbeef', 'not available'); 'a baseline that is not a commit' = @($tree, 'not available'); 'a baseline that is not a revision' = @('not a commit', 'not available'); 'a baseline with no scripts/ci.ps1' = @($noCi, 'predates the launcher install tests'); 'a baseline whose ci.ps1 has no Test-LauncherChange' = @($oldCi, 'predates the launcher install tests') }
        foreach ($label in $closed.Keys) {
            $r = Invoke-LauncherMode $repo $closed[$label][0]
            & $runsBoth $r $label
            $first = @($r.Lines | Where-Object { $_ -like 'step:*' })
            if ($first.Count -eq 0 -or $first[0] -notmatch "why:fail closed: .*$([regex]::Escape($closed[$label][1]))") { "${label}: the reason does not say it failed closed because of '$($closed[$label][1])': $($r.Lines -join ' | ')" }
        }
        foreach ($k in @(@('Cargo.lock changed since the baseline', $c), @('a launcher file among other changes', $a))) {
            $r = Invoke-LauncherMode $repo $k[1]
            & $runsBoth $r $k[0]
            if (@($r.Lines | Where-Object { $_ -like 'step:*why:launcher files changed*' }).Count -ne 2) { "$($k[0]): the reason does not name the changed launcher files: $($r.Lines -join ' | ')" }
        }
        & $commit 'docs/y.md' 'e' | Out-Null
        $head1 = "$(& $git @('rev-parse', 'HEAD~1'))".Trim()
        foreach ($k in @(@('only docs changed since the baseline', $head1), @('the baseline is HEAD', "$(& $git @('rev-parse', 'HEAD'))".Trim()))) {
            $r = Invoke-LauncherMode $repo $k[1]
            if ($r.Code -ne 0) { "$($k[0]): exit $($r.Code), expected 0: $($r.Lines -join ' | ')" }
            if (@($r.Lines | Where-Object { $_ -like 'step:*' }).Count) { "$($k[0]): ran $($r.Lines -join ' | '), expected the tests skipped" }
            if (-not @($r.Lines | Where-Object { $_ -like 'log:skipped:*' }).Count) { "$($k[0]): the skip is not reported in the summary log" }
            if (@($r.Lines | Where-Object { $_ -eq 'fell-through' }).Count) { "$($k[0]): launcher mode went on into the other steps" }
        }
        $r = Invoke-LauncherMode $repo $c
        if (@($r.Lines | Where-Object { $_ -eq 'fell-through' }).Count) { 'after the install tests, launcher mode went on into the other steps' }
    }
    finally { Remove-Item -LiteralPath $repo -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case 'T-A2-31' 'the class table check fails a changed classes.toml whose version was not raised, against copies and a merge base; ci.ps1 runs it given a base, fails an unavailable base, skips with none (A2 T1)' {
    $check = Join-Path $root 'scripts/check-class-table.ps1'
    $table = Read-Text 'crates/judge/data/classes.toml'
    if ($table -notmatch '(?m)^version = (\d+)\r?$') { 'the shipped classes.toml has no integer version line (version = N), so no copies can be built from it'; return }
    $version = [int]$Matches[1]
    $withVersion = { param([string]$Text, [string]$Value) $Text -replace '(?m)^version = \d+', "version = $Value" }
    $changed = $table.Replace('meaning = "Any download"', 'meaning = "Any download at all"')
    $d = New-TempDir 'a2-classes'
    try {
        $copies = [ordered]@{
            'the same file'                    = @($table, 0)
            'a changed meaning, same version'  = @($changed, 1)
            'a changed meaning, version + 1'   = @((& $withVersion $changed ($version + 1)), 0)
            'a lower version'                  = @((& $withVersion $changed ($version - 1)), 1)
            'no integer version'               = @((& $withVersion $changed "`"$($version + 1)`""), 1)
        }
        $previous = Join-Path $d 'previous.toml'
        [System.IO.File]::WriteAllText($previous, $table)
        foreach ($label in $copies.Keys) {
            $current = Join-Path $d 'current.toml'
            [System.IO.File]::WriteAllText($current, $copies[$label][0])
            $r = Invoke-Native 'powershell.exe' @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', $check, '-Current', $current, '-Previous', $previous)
            if ($r.Code -ne $copies[$label][1]) { "copies, ${label}: exit $($r.Code), expected $($copies[$label][1]) ($($r.Out -join ' '))" }
        }
        $repo = Join-Path $d 'repo'
        New-Item -ItemType Directory -Force -Path (Join-Path $repo 'crates/judge/data') | Out-Null
        $git = { param([string[]]$GitArgs) $r = Invoke-Native 'git' (@('-c', 'user.name=t', '-c', 'user.email=t@invalid', '-c', 'commit.gpgsign=false') + $GitArgs) -WorkDir $repo; if ($r.Code -ne 0) { throw "git $($GitArgs -join ' ') failed" } }
        $tablePath = Join-Path $repo 'crates/judge/data/classes.toml'
        [System.IO.File]::WriteAllText((Join-Path $repo 'README'), 'x')
        foreach ($a in @(@('init', '-q', '-b', 'main'), @('add', '-A'), @('commit', '-q', '-m', 'no table yet'))) { & $git $a }
        & $git @('branch', 'empty-base')
        [System.IO.File]::WriteAllText($tablePath, $table)
        foreach ($a in @(@('add', '-A'), @('commit', '-q', '-m', 'table'), @('checkout', '-q', '-b', 'work'))) { & $git $a }
        $run = { param([string]$Base) Invoke-Native 'powershell.exe' @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', $check, '-Base', $Base) -WorkDir $repo }
        $r = & $run 'main'
        if ($r.Code -ne 0) { "merge base, unchanged: exit $($r.Code) ($($r.Out -join ' '))" }
        [System.IO.File]::WriteAllText($tablePath, $changed)
        $r = & $run 'main'
        if ($r.Code -ne 1) { "merge base, changed without a raised version: exit $($r.Code) ($($r.Out -join ' '))" }
        [System.IO.File]::WriteAllText($tablePath, (& $withVersion $changed ($version + 1)))
        $r = & $run 'main'
        if ($r.Code -ne 0) { "merge base, changed with version + 1: exit $($r.Code) ($($r.Out -join ' '))" }
        $r = & $run 'empty-base'
        if ($r.Code -ne 0) { "merge base with no class table: exit $($r.Code) ($($r.Out -join ' '))" }
        $r = & $run 'no-such-base'
        if ($r.Code -ne 1) { "an unavailable base: exit $($r.Code) ($($r.Out -join ' '))" }
    }
    finally { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
    $ci = Read-Text 'scripts/ci.ps1'
    if ($ci -notmatch [regex]::Escape("if (-not `$baseSha -and -not (`$changed -and `$Base)) {")) { 'ci.ps1 does not skip the class table check only when it has no base' }
    if ($ci -notmatch [regex]::Escape("--- skipped: class table version check (A2 T1) (no base commit to compare with)")) { 'ci.ps1 does not say it skipped the class table check' }
    if ($ci -notmatch [regex]::Escape("check-class-table.ps1') -Base `$baseSha")) { 'ci.ps1 does not run the class table check against the resolved base' }
    if ($ci -notmatch [regex]::Escape("check-class-table: the base commit '`$Base' is not available.")) { 'ci.ps1 does not fail a changed-mode run whose base is not available' }
}

# UI-4's [S] cases (docs/specs/ui4-limits-and-checks-tests.md).
Test-Case 'U4 (static)' 'the browser checks: one list of states, fixed limits, one CI step, nothing in the app, nothing real, readable colours and sound exceptions (U4-17, 30, 42, 43, 45, 47 to 50, 57 to 63, 90, 93)' {
    $r = Invoke-Native 'node' @('--test', '--test-reporter=tap', 'scripts/tests/ui-checks-static.test.mjs')
    if ($r.Code -ne 0) { $r.Out | Where-Object { $_ -match '^\s*not ok|^\s+(error|\d+): ' } }
    if (-not ($r.Out -match '^# pass [1-9]')) { 'no static case of UI-4 passed' }
}

# UI-4 step 3's cases that need no browser (docs/specs/ui4-speed-tests.md).
Test-Case 'U4-117 to U4-119' "the speed check's sums, and that neither CI nor the app has it" {
    $r = Invoke-Native 'node' @('--test', '--test-reporter=tap', 'scripts/tests/ui-speed-static.test.mjs')
    if ($r.Code -ne 0) { $r.Out | Where-Object { $_ -match '^\s*not ok|^\s+(error|\d+): ' } }
    if (-not ($r.Out -match '^# pass [1-9]')) { 'no case of the speed check passed' }
}

function Get-UiRuns([string]$PlanText) {
    . ([scriptblock]::Create($PlanText))
    foreach ($m in @('full', 'changed', 'hook')) {
        $script:Mode = $m
        "$m=$((Get-Plan $null 'every check runs')['ui'].Run)"
        if ($m -ne 'full') { "$m, docs only=$((Get-Plan (Get-Selection @(New-Rec 'docs/x.md') $synthCrates) '')['ui'].Run)" }
    }
    "advisories=$((Get-AdvisoriesPlan)['ui'].Run)"
}
Test-Case -ScriptCase 'U4-43 (unit)' 'the browser checks are planned in full mode only, not when a pull request fails closed (UI-4 BC1)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $wasMode = $script:Mode
    try {
        $text = @($fnAsts | Where-Object { $_.Name -eq 'Get-Plan' })[0].Extent.Text
        $want = 'full=True; changed=False; changed, docs only=False; hook=False; hook, docs only=False; advisories=False'
        $got = @(Get-UiRuns $text) -join '; '
        if ($got -cne $want) { "the plan is '$got', expected '$want'" }
        $bad = $text.Replace("Run = ($([char]36)Mode -eq 'full'); Why = 'the browser", "Run = [bool]$([char]36)FullWhy; Why = 'the browser")
        if ($bad -ceq $text) { 'self-test: the plan line was not found' }
        elseif ((@(Get-UiRuns $bad) -join '; ') -ceq $want) { 'self-test: a step that a failing-closed pull request reaches is missed' }
    }
    finally { $script:Mode = $wasMode }
}

Test-Case -ScriptCase 'U4-47 (unit)' 'the shots are kept when the checks fail and never for a pull request (UI-4 BC5)' {
    $keep = @($ciSteps | Where-Object { $_.Text -match 'svapna-ui-checks' })
    if ($keep.Count -ne 1) { "$($keep.Count) steps keep the shots"; return }
    Test-SaveCondition $keep[0]
    if ($keep[0].Text -match 'continue-on-error') { 'a failed upload is hidden' }
    foreach ($if in @("steps.$fullId.outcome == 'success'", 'always()')) {
        if (-not (Test-SaveCondition (Copy-StepWithIf $keep[0] $if))) { "self-test: the condition '$if' is missed" }
    }
}

# --- Pull requests test what they change (24 Dec 2026): T-P1.0-387 to 431 in docs/specs/p1.0-bootstrap-tests.md.

# C24.26: exactly daemon and agent, each a workspace member.
function Test-HeavyList([string[]]$List, [string[]]$Members) {
    $want = @('svapna-agent', 'svapna-daemon')
    foreach ($n in @($List)) {
        if ($Members -cnotcontains $n) { "the heavy list names $n, which is no workspace member" }
        elseif ($want -cnotcontains $n) { "the heavy list names $n, which C24.26 calls light" }
    }
    foreach ($n in $want) { if (@($List) -cnotcontains $n) { "the heavy list lacks $n" } }
    if (@($List | Sort-Object -Unique).Count -ne @($List).Count) { 'the heavy list names a crate twice' }
}

Test-Case 'T-P1.0-387 (static)' 'the heavy list is exactly svapna-daemon and svapna-agent, written as literals; every other member is light (C24.26)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $members = @((Get-LiveCrates) | ForEach-Object { $_.Name })
    Test-HeavyList @($liveHeavy) $members
    if ($ciPs1 -cnotmatch "(?m)^\`$heavyCrates = @\('svapna-daemon', 'svapna-agent'\)\s*$") { 'ci.ps1 does not write the heavy list as the literal @(''svapna-daemon'', ''svapna-agent'')' }
    foreach ($k in @(@('a list naming svapna-nope', @('svapna-daemon', 'svapna-agent', 'svapna-nope')), @('the list without svapna-agent', @('svapna-daemon')), @('svapna-store made heavy', @('svapna-daemon', 'svapna-agent', 'svapna-store')), @('Svapna-daemon', @('Svapna-daemon', 'svapna-agent')))) {
        if (-not (Test-HeavyList $k[1] $members)) { "self-test: the check misses $($k[0])" }
    }
}

# C24.26: the eight static modules S8, each in a heavy crate's test target and declared in its root.
$s8 = @{ 'svapna-daemon/m3_1' = 's_static'; 'svapna-daemon/p2_5' = 's_static'; 'svapna-daemon/o6' = 'h_statics'; 'svapna-daemon/p2_4' = 's_static'; 'svapna-daemon/m4' = 's_static'; 'svapna-daemon/o5' = 'statics'; 'svapna-agent/o2' = 's_static'; 'svapna-agent/a3' = 's_static' }
function Test-ScanList($Scans, $Crates, [string[]]$Heavy) {
    $got = @($Scans.Keys | ForEach-Object { "$_::$(@($Scans[$_]) -join '+')" })
    $want = @($s8.Keys | ForEach-Object { "$_::$($s8[$_])" })
    foreach ($g in $got) { if ($want -cnotcontains $g) { "the static scan list names $g, which is not one of the eight modules of C24.26" } }
    foreach ($w in $want) { if ($got -cnotcontains $w) { "the static scan list lacks $w" } }
    foreach ($pair in @($Scans.Keys)) {
        $cn, $tn = $pair -split '/', 2
        if (@($Heavy) -cnotcontains $cn) { "${pair}: its crate is not heavy" }
        $c = @($Crates | Where-Object { $_.Name -ceq $cn })
        $t = @(if ($c.Count) { $c[0].Targets | Where-Object { $_.Name -ceq $tn -and @($_.Kinds) -ccontains 'test' } })
        if ($t.Count -ne 1) { "${pair}: no such test target"; continue }
        $src = [string]$t[0].SrcPath
        if ([System.IO.Path]::IsPathRooted($src)) { $src = $src.Substring($root.Length).TrimStart('\', '/') }
        $text = if (Test-Path -LiteralPath (Join-Path $root $src) -PathType Leaf) { Read-Text $src } else { '' }
        foreach ($m in @($Scans[$pair])) { if ($text -cnotmatch "(?m)^\s*(pub(\([^)]*\))?\s+)?mod\s+$([regex]::Escape($m))\s*;") { "${pair}: $src does not declare mod $m;" } }
    }
}

Test-Case 'T-P1.0-396 (static)' 'the static scan list is exactly the eight modules, each declared in a heavy crate''s test target root (C24.26)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $crates = Get-LiveCrates
    Test-ScanList $liveScans $crates @($liveHeavy)
    $with = { param($Key, $Value) $t = @{}; foreach ($k in $liveScans.Keys) { $t[$k] = $liveScans[$k] }; if ($null -eq $Value) { $t.Remove($Key) } else { $t[$Key] = $Value }; $t }
    foreach ($k in @(@('a ninth entry in svapna-store', (& $with 'svapna-store/p1_2' @('s_static'))), @('o5::static, a typo', (& $with 'svapna-daemon/o5' @('static'))), @('an entry in daemon p2_9, no such target', (& $with 'svapna-daemon/p2_9' @('s_static'))), @('agent a3 left out', (& $with 'svapna-agent/a3' $null)))) {
        if (-not (Test-ScanList $k[1] $crates @($liveHeavy))) { "self-test: the check misses $($k[0])" }
    }
}

# C24.26, Q68: the static-module rule of Get-TestMapRuleProblems on the live heavy and store test sources, with one file changed.
function Get-StaticRuleProblems([hashtable]$Change = @{}) {
    $sources = @{}
    foreach ($dir in @('crates/daemon', 'crates/agent', 'crates/store')) {
        foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $root $dir) -Recurse -File -Filter '*.rs' | Where-Object { $_.FullName -notmatch '[\\/]target[\\/]' })) {
            $rel = $f.FullName.Substring($root.Length).TrimStart('\', '/').Replace('\', '/')
            $sources[$rel] = [System.IO.File]::ReadAllText($f.FullName)
        }
    }
    foreach ($k in $Change.Keys) { $sources[$k] = $Change[$k] }
    @(Get-TestMapRuleProblems (Get-LiveCrates) $sources @{} @{} @{} $liveScans @($liveHeavy) $null | Where-Object { $_ -match 'static scan list' })
}

Test-Case 'T-P1.0-399 (static)' 'an unlisted module whose name holds static, in any .rs file under a heavy crate''s tests/, fails the static check; capitals, light crates and library modules do not; a comment counts (C24.26, Q68)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $live = @(Get-StaticRuleProblems)
    if ($live.Count) { "the live tree fails: $($live -join ' | ')" }
    $o3 = Read-Text 'crates/daemon/tests/o3/main.rs'
    $p23 = Read-Text 'crates/agent/tests/p2_3/main.rs'
    $o3Sub = @(Get-ChildItem -LiteralPath (Join-Path $root 'crates/daemon/tests/o3') -File -Filter '*.rs' | Where-Object { $_.Name -cne 'main.rs' } | Sort-Object Name)
    $samples = @(
        @('a', 'mod s_static; in daemon o3', @{ 'crates/daemon/tests/o3/main.rs' = "$o3`nmod s_static;`n" }, 's_static', 'svapna-daemon/o3'),
        @('b', 'mod statics_more; in agent p2_3', @{ 'crates/agent/tests/p2_3/main.rs' = "$p23`nmod statics_more;`n" }, 'statics_more', 'svapna-agent/p2_3'),
        @('c', 'pub mod static_rules;', @{ 'crates/agent/tests/p2_3/main.rs' = "$p23`npub mod static_rules;`n" }, 'static_rules', 'svapna-agent/p2_3'),
        @('d', '#[path] mod unstatic;', @{ 'crates/daemon/tests/o3/main.rs' = "$o3`n#[path = `"x.rs`"]`nmod unstatic;`n" }, 'unstatic', 'svapna-daemon/o3'),
        @('f', 'an inline mod s_static { }', @{ 'crates/daemon/tests/o3/main.rs' = "$o3`nmod s_static {`n    fn x() {}`n}`n" }, 's_static', 'svapna-daemon/o3'),
        @('j', 'a commented-out mod s_static; (a false alarm Q68 accepts)', @{ 'crates/daemon/tests/o3/main.rs' = "$o3`n// mod s_static;`n" }, 's_static', 'svapna-daemon/o3')
    )
    if ($o3Sub.Count) { $samples += , @('e', "mod s_static; in the submodule file o3/$($o3Sub[0].Name)", @{ "crates/daemon/tests/o3/$($o3Sub[0].Name)" = "$([System.IO.File]::ReadAllText($o3Sub[0].FullName))`nmod s_static;`n" }, 's_static', 'svapna-daemon/o3') }
    else { 'self-test: daemon o3 has no submodule file for (e)' }
    foreach ($k in $samples) {
        $p = @(Get-StaticRuleProblems $k[2])
        if (@($p | Where-Object { $_.Contains($k[3]) -and $_.Contains($k[4]) }).Count -eq 0) { "399 ($($k[0])) $($k[1]): the check passes, or does not name $($k[4]) and $($k[3]): $($p -join ' | ')" }
    }
    $store = Read-Text 'crates/store/tests/p1_2/main.rs'
    $lib = Read-Text 'crates/daemon/src/lib.rs'
    foreach ($k in @(
            @('g', 'mod Static_x; (no lowercase static)', @{ 'crates/daemon/tests/o3/main.rs' = "$o3`nmod Static_x;`n" }),
            @('h', 'mod s_static; in the light crate store', @{ 'crates/store/tests/p1_2/main.rs' = "$store`nmod s_static;`n" }),
            @('i', 'mod static_cfg; in daemon''s library', @{ 'crates/daemon/src/lib.rs' = "$lib`nmod static_cfg;`n" }))) {
        $p = @(Get-StaticRuleProblems $k[2])
        if ($p.Count) { "399 ($($k[0])) $($k[1]) fails: $($p -join ' | ')" }
    }
}

# C24.27, Q72: Read-TestTimes and the key check on a table; returns the problems, the read error included.
function Get-TimeTableProblems([string]$Json, [switch]$Missing) {
    $dir = New-TempDir 'times'
    $path = Join-Path $dir 'ci-test-times.json'
    if (-not $Missing) { [System.IO.File]::WriteAllText($path, $Json) }
    try { $t = Read-TestTimes $path }
    catch { return "cannot be read: $($_.Exception.Message)" }
    @(Get-TestMapRuleProblems (Get-LiveCrates) @{} @{} @{} @{} @{} @() $t | Where-Object { $_ -match 'ci-test-times' })
}

Test-Case 'T-P1.0-409 (static)' 'the time table: every key crate/target of a target cargo test runs, case-sensitive, every value a positive number; an invalid, duplicated or missing table fails (C24.27, Q72)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $live = Read-Text 'scripts/ci-test-times.json'
    $p = @(Get-TimeTableProblems $live)
    if ($p.Count) { "the live table fails: $($p -join ' | ')" }
    $fails = @(
        @('a', '{ "svapna-daemon/o99": 10 }', 'svapna-daemon/o99'),
        @('b', '{ "svapna-nope/p1": 10 }', 'svapna-nope/p1'),
        @('d', '{ "svapna-daemon/O3": 10 }', 'svapna-daemon/O3'),
        @('e', '{ "svapna-daemon\\o3": 10 }', 'o3'),
        @('e', '{ "svapna-daemon o3": 10 }', 'svapna-daemon o3'),
        @('f', '{ "svapna-daemon/o3": "300" }', 'svapna-daemon/o3'),
        @('f', '{ "svapna-daemon/o3": -1 }', 'svapna-daemon/o3'),
        @('f', '{ "svapna-daemon/o3": 0 }', 'svapna-daemon/o3'),
        @('f', '{ "svapna-daemon/o3": null }', 'svapna-daemon/o3'),
        @('g', '{ "svapna-daemon/o3": 10, "svapna-daemon/o3": 20 }', 'svapna-daemon/o3'),
        @('h', '{ "svapna-daemon/o3": 10, }x', ''),
        @('h', '[ 10 ]', '')
    )
    foreach ($k in $fails) {
        $p = @(Get-TimeTableProblems $k[1])
        if ($p.Count -eq 0) { "409 ($($k[0])) $($k[1]) passes" }
        elseif ($k[2] -and @($p | Where-Object { $_.Contains($k[2]) }).Count -eq 0) { "409 ($($k[0])) $($k[1]) fails without naming $($k[2]): $($p -join ' | ')" }
    }
    if (@(Get-TimeTableProblems '' -Missing).Count -eq 0) { '409 (i) a missing table passes' }
    foreach ($k in @(@('c', '{ "svapna-daemon/svapna_daemon_lib": 1 }'), @('c', '{ "svapna-daemon/svapna-daemon": 1 }'), @('j', '{ "svapna-daemon/stand_in": 1 }'), @('', '{ "svapna-daemon/o3": 0.5 }'))) {
        $p = @(Get-TimeTableProblems $k[1])
        if ($p.Count) { "409 ($($k[0])) $($k[1]) fails: $($p -join ' | ')" }
    }
}

# The live changed-mode test run for $Records: Run, Filters and Out of Get-TestRun, as ci.ps1 works them out.
function Get-LiveTestRun($Records, [hashtable]$Overlay = @{}) {
    $script:Mode = 'changed'
    $plan = Get-Plan (Get-LiveSelection @($Records) $Overlay) ''
    if (-not $plan['tests'].Run) { return @{ Run = @(); Filters = @{}; Out = @(); Plan = $plan } }
    $scopes = $plan['testScopes']
    $pairs = @($plan['testPairs'])
    $scans = if ($plan['testScans']) { $liveScans } else { $null }
    if ($scopes.Count -eq 0 -and $pairs.Count -eq 0 -and $null -eq $scans) { $scopes = @{}; foreach ($c in (Get-LiveCrates)) { $scopes[$c.Name] = 'all' }; $pairs = @() }
    $r = Get-TestRun (Get-LiveCrates) $scopes $pairs $scans @($Records | ForEach-Object { $_.Path })
    if ($r.Error) { throw $r.Error }
    @{ Run = @($r.Run); Filters = $r.Filters; Out = @($r.Out); Plan = $plan }
}
function Get-LiveTargets([string]$Crate, [switch]$Unit) {
    $c = @((Get-LiveCrates) | Where-Object { $_.Name -ceq $Crate })[0]
    @(Get-TestableTargets $c | Where-Object { -not $Unit -or @($_.Kinds) -cnotcontains 'test' } | ForEach-Object { "$Crate/$($_.Name)" })
}
# Problems unless the run holds each of $Want (whole, unfiltered) and none of $Not; $Scans also checks S8 runs filtered, or whole where selected.
function Test-LiveRun($R, [string]$Label, [string[]]$Want = @(), [string[]]$Not = @(), [switch]$Scans, [switch]$NoScans) {
    foreach ($p in @($Want)) {
        if (@($R.Run) -cnotcontains $p) { "${Label}: $p does not run" }
        elseif ($R.Filters.ContainsKey($p)) { "${Label}: $p runs filtered to $(@($R.Filters[$p]) -join ' '), not whole" }
    }
    foreach ($p in @($Not)) { if (@($R.Run) -ccontains $p -and -not $R.Filters.ContainsKey($p)) { "${Label}: $p runs whole" } }
    if ($Scans) {
        foreach ($k in @($s8.Keys)) {
            if (@($R.Run) -cnotcontains $k) { "${Label}: the static scan $k does not run (T-P1.0-397)" }
            elseif ($R.Filters.ContainsKey($k) -and (@($R.Filters[$k]) -join ' ') -cne "$($s8[$k])::") { "${Label}: $k runs with the filter '$(@($R.Filters[$k]) -join ' ')', expected '$($s8[$k])::' (Q63)" }
        }
    }
    if ($NoScans -and $R.Filters.Count) { "${Label}: static scans run ($(@($R.Filters.Keys | Sort-Object) -join ', ')) though no .rs file changed" }
}

Test-Case 'T-P1.0-388..391 (unit)' 'a changed light crate runs every target, a changed heavy crate its unit targets and S8, a dependent its unit targets, a changed test file its pair whole, on the live map (C24.26)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $savedFull = $env:SVAPNA_TESTS_FULL
    try {
        $env:SVAPNA_TESTS_FULL = $null
        $daemonInt = @(Get-LiveTargets 'svapna-daemon' | Where-Object { @(Get-LiveTargets 'svapna-daemon' -Unit) -cnotcontains $_ })
        $agentInt = @(Get-LiveTargets 'svapna-agent' | Where-Object { @(Get-LiveTargets 'svapna-agent' -Unit) -cnotcontains $_ })
        $r = Get-LiveTestRun @(New-Rec 'crates/ipc/src/lib.rs')
        Test-LiveRun $r '388a ipc' (Get-LiveTargets 'svapna-ipc') -Scans
        $r = Get-LiveTestRun @(New-Rec 'crates/winsys/src/lib.rs')
        Test-LiveRun $r '388b/390a winsys' (Get-LiveTargets 'svapna-winsys') @('svapna-ipc/p1_6', 'svapna-ipc/perf_buffer', 'svapna-store/p1_2', 'svapna-memory/m1', 'svapna-provider/a2', 'svapna-daemon/o3', 'svapna-agent/p2_2', 'svapna-app/relay') -Scans
        foreach ($c in @('svapna-ipc', 'svapna-provider', 'svapna-store', 'svapna-memory', 'svapna-judge', 'svapna-agent', 'svapna-daemon', 'svapna-app', 'svapna-judge-eval')) { Test-LiveRun $r "390a winsys, dependent $c" (Get-LiveTargets $c -Unit) }
        $r = Get-LiveTestRun @(New-Rec 'app/src-tauri/src/lib.rs')
        Test-LiveRun $r '388c svapna-app' (Get-LiveTargets 'svapna-app') -Scans
        foreach ($k in @(@('389a daemon lib.rs', 'crates/daemon/src/lib.rs'), @('389d daemon build.rs', 'crates/daemon/build.rs'))) {
            if (-not (Test-Path -LiteralPath (Join-Path $root $k[1]))) { continue }
            $r = Get-LiveTestRun @(New-Rec $k[1])
            Test-LiveRun $r $k[0] (@(Get-LiveTargets 'svapna-daemon' -Unit) + @(Get-LiveTargets 'svapna-app' -Unit)) (@($daemonInt) + @('svapna-app/relay', 'svapna-app/a4_notify')) -Scans
        }
        $r = Get-LiveTestRun @(New-Rec 'crates/daemon/src/new.rs' 'A') @{ 'crates/daemon/src/new.rs' = 'pub fn x() {}' }
        Test-LiveRun $r '389e a new daemon file' (Get-LiveTargets 'svapna-daemon' -Unit) $daemonInt -Scans
        $r = Get-LiveTestRun @(New-Rec 'crates/agent/src/lib.rs')
        Test-LiveRun $r '389b/390c agent lib.rs' (@(Get-LiveTargets 'svapna-agent' -Unit) + @(Get-LiveTargets 'svapna-daemon' -Unit) + @(Get-LiveTargets 'svapna-app' -Unit) + @(Get-LiveTargets 'svapna-judge-eval' -Unit)) (@($agentInt) + @($daemonInt) + @('svapna-judge-eval/a5')) -Scans
        $r = Get-LiveTestRun @(New-Rec 'crates/protocol/src/lib.rs')
        Test-LiveRun $r '390b protocol' (Get-LiveTargets 'svapna-protocol') @('svapna-ipc/p1_6', 'svapna-store/p1_2', 'svapna-daemon/o3') -Scans
        $r = Get-LiveTestRun @((New-Rec 'crates/winsys/src/lib.rs'), (New-Rec 'crates/ipc/src/lib.rs'))
        Test-LiveRun $r '390f winsys and ipc' (@(Get-LiveTargets 'svapna-winsys') + @(Get-LiveTargets 'svapna-ipc')) @('svapna-store/p1_2', 'svapna-memory/m1')
        $o3 = @(Get-ChildItem -LiteralPath (Join-Path $root 'crates/daemon/tests/o3') -File -Filter '*.rs' | Where-Object { $_.Name -cne 'main.rs' } | Sort-Object Name | ForEach-Object { "crates/daemon/tests/o3/$($_.Name)" } | Where-Object { (@(Get-Reach (Get-LiveMap) $_) -join ',') -ceq 'svapna-daemon/o3' })
        if ($o3.Count) {
            $r = Get-LiveTestRun @((New-Rec 'crates/daemon/src/lib.rs'), (New-Rec $o3[0]))
            Test-LiveRun $r "391a daemon lib.rs and $($o3[0])" @('svapna-daemon/o3') -Scans
            $r = Get-LiveTestRun @((New-Rec 'crates/winsys/src/lib.rs'), (New-Rec $o3[0]))
            Test-LiveRun $r '391d winsys and the o3 file' @('svapna-daemon/o3')
            $r = Get-LiveTestRun @((New-Rec 'crates/daemon/src/lib.rs'), (New-Rec $o3[0] 'M' 'rustfmt'))
            Test-LiveRun $r '391e daemon lib.rs and a formatting-only o3 file' @() @('svapna-daemon/o3') -Scans
        }
        else { '391: no daemon o3 file reached by o3 alone' }
    }
    finally { $env:SVAPNA_TESTS_FULL = $savedFull }
}

Test-Case 'T-P1.0-392 (unit)' 'a non-.rs file under tests/<target>/ selects that target, case-sensitive and also for a single-file target; one elsewhere under tests/ or in a helper''s folder selects its crate whole, no dependent (C24.26, Q64, Q65, Q66)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $script:Mode = 'changed'
    $rows = @(
        @('a m1/gold', 'crates/memory/tests/m1/gold/new.json', 'whole= unit= pairs=svapna-memory/m1'),
        @('b m3_1', 'crates/daemon/tests/m3_1/new.txt', 'whole= unit= pairs=svapna-daemon/m3_1,svapna-provider/p1_3'),
        @('c a2 fixture', 'crates/provider/tests/a2/fixtures/new.json', 'whole= unit= pairs=svapna-judge/a2,svapna-judge/o5,svapna-provider/a2,svapna-provider/p1_3'),
        @('d fixtures/o7', 'crates/agent/tests/fixtures/o7/new.json', 'whole=svapna-agent unit= pairs='),
        @('f perf_common', 'crates/daemon/tests/perf_common/notes.txt', 'whole=svapna-daemon unit= pairs=svapna-provider/p1_3'),
        @('g tests/README.md', 'crates/agent/tests/README.md', 'whole=svapna-agent unit= pairs=svapna-policy/a1'),
        @('h p1_6/, beside the single-file p1_6.rs (Q66)', 'crates/ipc/tests/p1_6/data.txt', 'whole= unit= pairs=svapna-ipc/p1_6,svapna-provider/p1_3'),
        @('h P1_6/, another case (Q66)', 'crates/ipc/tests/P1_6/data.txt', 'whole=svapna-ipc unit= pairs=svapna-provider/p1_3'),
        @('i p2_2.txt beside the folder', 'crates/agent/tests/p2_2.txt', 'whole=svapna-agent unit= pairs='),
        @('j helper stand_in''s folder, the helper rule (Q65, Q61)', 'crates/daemon/tests/stand_in/x.txt', 'whole=svapna-daemon unit=svapna-app pairs=svapna-provider/p1_3')
    )
    foreach ($k in $rows) {
        $sel = Get-LiveSelection @(New-Rec $k[1] 'A')
        $got = Get-SelText $sel
        if ($got -cne $k[2]) { "392 ($($k[0])): $got, expected $($k[2])" }
        if ($sel.StaticScans) { "392 ($($k[0])): the static scans run, though no .rs file changed" }
    }
    $w = Get-WSelection (New-WFiles) @('crates/a/tests/t3/data/x.json:A')
    if ($w.Text -cne 'whole= unit= pairs=a/t3') { "392 (j) W2 t3/data: $($w.Text), expected whole= unit= pairs=a/t3" }
    $w = Get-WSelection (New-WFiles) @('crates/a/tests/spy/x.txt:A')
    if ($w.Text -cne 'whole=a unit=b pairs=') { "392 (j) W2 helper spy's folder: $($w.Text), expected whole=a unit=b pairs= (Q65, Q61)" }
}

Test-Case 'T-P1.0-397 (unit)' 'any changed .rs file runs each of the eight static modules filtered by <module>::; no .rs change, a formatting-only or a comment-only one runs none; a selected scan target runs whole (C24.26, Q62, Q63, Q67)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    foreach ($k in @(@('protocol lib.rs', @(New-Rec 'crates/protocol/src/lib.rs')), @('winsys perf_spawn.rs', @(New-Rec 'crates/winsys/tests/perf_spawn.rs')), @('app lib.rs', @(New-Rec 'app/src-tauri/src/lib.rs')), @('a deleted ipc test file (Q67)', @(New-Rec 'crates/ipc/tests/home.rs' 'D')))) {
        $r = Get-LiveTestRun $k[1]
        Test-LiveRun $r "397a $($k[0])" -Scans
    }
    $o6 = @(Get-ChildItem -LiteralPath (Join-Path $root 'crates/daemon/tests/o6') -File -Filter '*.rs' | Where-Object { $_.Name -cne 'main.rs' } | Sort-Object Name | ForEach-Object { "crates/daemon/tests/o6/$($_.Name)" } | Where-Object { (@(Get-Reach (Get-LiveMap) $_) -join ',') -ceq 'svapna-daemon/o6' })
    if ($o6.Count) {
        $r = Get-LiveTestRun @(New-Rec $o6[0])
        if ($r.Filters.ContainsKey('svapna-daemon/o6') -or @($r.Run) -cnotcontains 'svapna-daemon/o6') { "397a $($o6[0]): o6 does not run once, whole and unfiltered" }
        Test-LiveRun $r "397a $($o6[0]), the other scans" @() @() 
        foreach ($p in @($s8.Keys | Where-Object { $_ -cne 'svapna-daemon/o6' })) { if (-not $r.Filters.ContainsKey($p)) { "397a $($o6[0]): $p does not run its static scan" } }
    }
    foreach ($k in @(@('agent fixtures/o7', @(New-Rec 'crates/agent/tests/fixtures/o7/new.json' 'A')), @('Cargo.lock', @(New-Rec 'Cargo.lock')), @('ipc Cargo.toml', @(New-Rec 'crates/ipc/Cargo.toml')), @('app/src', @(New-Rec 'app/src/App.tsx')), @('docs/ci.md', @(New-Rec 'docs/ci.md')), @('evals/judge/results.json', @(New-Rec 'evals/judge/results.json')), @('397c formatting-only (Q62)', @(New-Rec 'crates/protocol/src/lib.rs' 'M' 'rustfmt')), @('397c comment-only (Q62)', @(New-Rec 'crates/protocol/src/lib.rs' 'M' 'comments')))) {
        $sel = Get-LiveSelection $k[1]
        if ($sel.StaticScans) { "397b $($k[0]): the static scans run ($($sel.StaticScans))" }
    }
}

Test-Case 'T-P1.0-400 (unit)' 'evals/judge/ runs the results check, every svapna-judge-eval target and the vite build, no fmt or clippy; the root .gitignore runs only the checks that always run (C24.26, Q69)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $script:Mode = 'changed'
    foreach ($k in @(@('a results.json', 'evals/judge/results.json', 'M'), @('a2 results-claude.json', 'evals/judge/results-claude.json', 'A'), @('b a new dev fixture', 'evals/judge/fixtures/dev/c1/new.json', 'A'), @('c heldout.json', 'evals/judge/heldout.json', 'M'))) {
        $sel = Get-LiveSelection @(New-Rec $k[1] $k[2])
        $plan = Get-Plan $sel ''
        # Claude C6 M1: the judge's build reads the results files, so the judge and the daemon are tested with it.
        $want = if ($k[1] -cmatch '/results') { 'svapna-daemon+svapna-judge+svapna-judge-eval' } else { 'svapna-judge-eval' }
        if ((Get-SelText $sel) -cne "whole=$want unit= pairs=") { "400 ($($k[0])): $(Get-SelText $sel), expected every target of $want and nothing else" }
        foreach ($s in @('judge', 'tests', 'vite')) { if (-not $plan[$s].Run) { "400 ($($k[0])): $s does not run" } }
        foreach ($s in @('fmt', 'rust', 'app', 'types', 'frontend')) { if ($plan[$s].Run) { "400 ($($k[0])): $s runs (Q69: no fmt, no clippy)" } }
        if ($sel.StaticScans) { "400 ($($k[0])): the static scans run" }
    }
    $plan = Get-Plan (Get-LiveSelection @(New-Rec '.gitignore')) ''
    foreach ($s in @('tests', 'rust', 'fmt', 'judge', 'vite', 'app', 'frontend', 'types')) { if ($plan[$s].Run) { "400 (d) .gitignore: $s runs" } }
    if (-not $plan['static'].Run) { '400 (d) .gitignore: the static checks do not run' }
    $sel = Get-LiveSelection @(New-Rec 'crates/agent/.gitignore' 'A')
    if ((Get-ScopeText $sel) -cne 'whole= unit=svapna-agent+svapna-app+svapna-daemon+svapna-judge-eval' -or $sel.StaticScans) { "400 (f) crates/agent/.gitignore: $(Get-SelText $sel) scans='$($sel.StaticScans)', expected agent as a changed heavy crate without S8" }
    foreach ($k in @('evals/other/x.json', 'evals/judgex/a.json')) {
        $r = Get-LiveTestRun @(New-Rec $k 'A')
        $every = @((Get-LiveCrates) | ForEach-Object { Get-LiveTargets $_.Name })
        $miss = @($every | Where-Object { @($r.Run) -cnotcontains $_ })
        if ($miss.Count) { "400 (g, h) ${k}: not everything runs; missing $($miss[0]) and $($miss.Count - 1) more" }
    }
    $sel = Get-LiveSelection @((New-Rec 'evals/judge/results.json'), (New-Rec '.gitignore'))
    if ((Get-SelText $sel) -cne 'whole=svapna-daemon+svapna-judge+svapna-judge-eval unit= pairs=') { "400 (i) results.json and .gitignore: $(Get-SelText $sel)" }
}

Test-Case 'T-P1.0-401 (unit)' 'select-everything and fail-closed changes run every target of every member, daemon and agent included, and leave nothing out (C24.26, Q70)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $every = @((Get-LiveCrates) | ForEach-Object { Get-LiveTargets $_.Name })
    foreach ($k in @(@('a', 'rust-toolchain.toml', 'M'), @('b', '.cargo/config.toml', 'M'), @('c', 'clippy.toml', 'M'), @('d', '.gitattributes', 'M'), @('f', 'NOTES.txt', 'A'))) {
        $r = Get-LiveTestRun @(New-Rec $k[1] $k[2])
        $miss = @($every | Where-Object { @($r.Run) -cnotcontains $_ })
        if ($miss.Count) { "401 ($($k[0])) $($k[1]): $($miss.Count) targets do not run, $($miss[0]) first" }
        if (@($r.Out).Count) { "401 ($($k[0])) $($k[1]): the summary leaves out $(@($r.Out) -join ', ')" }
        if ($r.Filters.Count) { "401 ($($k[0])) $($k[1]): targets run filtered: $(@($r.Filters.Keys) -join ', ')" }
    }
}

# C24.26: the retired daily tier leaves no trace in ci.ps1.
function Test-NoTier([string]$Text) {
    foreach ($w in @('daily tier', 'weekly tier', 'dailyTier', 'Get-TierOut', 'Test-DailyTierNames', 'coveredPaths', 'CoveredPaths')) { if ($Text.Contains($w)) { "ci.ps1 still holds '$w' (C24.26 retires the daily tier)" } }
}

Test-Case 'T-P1.0-402 (unit, static)' 'the daily tier is retired: no tier list, covered paths or tier text; workspace/mod.rs no longer runs p2_2 or p2_8; a daemon change runs p2_5 only through its static scan (C24.26)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    Test-NoTier $ciPs1
    if (-not (Test-NoTier ($ciPs1 + "`nAdd-StepLog 'cargo test' 'skipped' `$null 'daily tier: runs in the daily full run'"))) { 'self-test: the check misses a daily tier summary line' }
    if (Test-Path -LiteralPath (Join-Path $root 'crates/agent/src/workspace/mod.rs')) {
        $r = Get-LiveTestRun @(New-Rec 'crates/agent/src/workspace/mod.rs')
        Test-LiveRun $r '402b workspace/mod.rs' @() @('svapna-agent/p2_2', 'svapna-agent/p2_8') -Scans
    }
    $r = Get-LiveTestRun @(New-Rec 'crates/daemon/src/lib.rs')
    if (-not $r.Filters.ContainsKey('svapna-daemon/p2_5')) { '402b daemon lib.rs: daemon p2_5 runs whole, not only its static scan' }
    $p25 = @(Get-ChildItem -LiteralPath (Join-Path $root 'crates/daemon/tests/p2_5') -File -Filter '*.rs' | Where-Object { $_.Name -cne 'main.rs' -and $_.Name -cne 's_static.rs' } | Sort-Object Name | ForEach-Object { "crates/daemon/tests/p2_5/$($_.Name)" } | Where-Object { (@(Get-Reach (Get-LiveMap) $_) -join ',') -ceq 'svapna-daemon/p2_5' })
    if ($p25.Count) {
        $r = Get-LiveTestRun @(New-Rec $p25[0])
        Test-LiveRun $r "402b $($p25[0])" @('svapna-daemon/p2_5')
    }
}

Test-Case 'T-P1.0-403 (unit)' 'SVAPNA_TESTS_FULL unset, 1 or 0 gives the same pairs, filtered static runs and left-out entries (C24.26, Q51)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $saved = $env:SVAPNA_TESTS_FULL
    try {
        foreach ($k in @(@('389a', @(New-Rec 'crates/daemon/src/lib.rs')), @('389b', @(New-Rec 'crates/agent/src/lib.rs')), @('390a', @(New-Rec 'crates/winsys/src/lib.rs')), @('391b', @((New-Rec 'crates/agent/src/lib.rs'), (New-Rec 'crates/agent/tests/p2_2/perf_dirs.rs'))), @('392d', @(New-Rec 'crates/agent/tests/fixtures/o7/new.json' 'A')))) {
            $texts = foreach ($v in @($null, '1', '0')) {
                $env:SVAPNA_TESTS_FULL = $v
                $r = Get-LiveTestRun $k[1]
                "run=$(@($r.Run | Sort-Object) -join ',') filters=$(@($r.Filters.Keys | Sort-Object | ForEach-Object { "$_ $($r.Filters[$_] -join ' ')" }) -join ',') out=$(@($r.Out | Sort-Object) -join ',')"
            }
            if ($texts[0] -cne $texts[1] -or $texts[0] -cne $texts[2]) { "403 $($k[0]): the selection changes with SVAPNA_TESTS_FULL" }
        }
    }
    finally { $env:SVAPNA_TESTS_FULL = $saved }
}

Test-Case 'T-P1.0-404 (unit)' 'the summary names, per heavy or dependent crate, the integration targets that did not run whole, as daily full run (C24.26); never helpers, static-only targets or an unchanged crate (C24.26, Q71)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $helpers = @($liveHelpers.Keys | ForEach-Object { $c = $_; @($liveHelpers[$c]) | ForEach-Object { "$c/$_" } })
    $intOf = { param($Crate) @(Get-LiveTargets $Crate | Where-Object { @(Get-LiveTargets $Crate -Unit) -cnotcontains $_ -and $helpers -cnotcontains $_ }) }
    $r = Get-LiveTestRun @(New-Rec 'crates/daemon/src/lib.rs')
    $want = @(@(& $intOf 'svapna-daemon') + @(& $intOf 'svapna-app') | Where-Object { @($r.Run) -cnotcontains $_ } | Sort-Object)
    if ((@($r.Out | Sort-Object) -join ',') -cne ($want -join ',')) { "404a daemon lib.rs: left out '$(@($r.Out | Sort-Object) -join ', ')', expected '$($want -join ', ')'" }
    foreach ($h in $helpers) { if (@($r.Out) -ccontains $h) { "404a: the helper $h is named as left out (Q71)" } }
    foreach ($p in @($s8.Keys)) { if (@($r.Out) -ccontains $p) { "404a: the static-only target $p is named as left out (Q71)" } }
    $r = Get-LiveTestRun @(New-Rec 'crates/winsys/src/lib.rs')
    if (@($r.Out | Where-Object { $_.StartsWith('svapna-winsys/') }).Count) { '404b winsys: winsys, which ran all its targets, is named as left out' }
    foreach ($c in @('svapna-ipc', 'svapna-store', 'svapna-daemon', 'svapna-app')) { foreach ($p in @(& $intOf $c)) { if (@($r.Run) -cnotcontains $p -and @($r.Out) -cnotcontains $p) { "404b winsys: the dependent's $p is not named as left out" } } }
    $r = Get-LiveTestRun @(New-Rec 'crates/daemon/Cargo.toml')
    if (@($r.Out | Where-Object { $_.StartsWith('svapna-daemon/') }).Count) { "404c daemon Cargo.toml: daemon is named as left out: $(@($r.Out) -join ', ')" }
    if (@($r.Out) -cnotcontains 'svapna-app/relay') { '404c daemon Cargo.toml: svapna-app''s relay is not named as left out' }
    $p23 = Get-LiveP2_3File
    if ($p23) { $r = Get-LiveTestRun @(New-Rec $p23); if (@($r.Out).Count) { "404d ${p23}: left out '$(@($r.Out) -join ', ')', expected nothing (Q71: no crate changed)" } }
    $x = Invoke-LiveChanged @(New-Rec 'crates/daemon/src/lib.rs')
    $lines = @($x.Logs | Where-Object { $_ -cmatch '^cargo test \(svapna-[\w-]+: [^)]+\) \| skipped \| daily full run \(C24\.26\)$' })
    if ($lines.Count -ne 2) { "404a: the log has $($lines.Count) left-out lines 'cargo test (<crate>: <targets>) | skipped | daily full run (C24.26)', expected one for daemon and one for svapna-app" }
    if (@($ciPs1 -split "`r?`n" | Where-Object { $_.Contains('Write-Host "--- skipped: cargo test ($($group.Name): $left) (daily full run, C24.26)"') }).Count -ne 1) { '404: ci.ps1 does not print --- skipped: cargo test (<crate>: <targets>) (daily full run, C24.26)' }
}


# C24.27: assignment entries from ('crate/target', seconds) pairs, and the four shares as text.
function New-ShareEntries([object[]]$Pairs) { @(foreach ($p in $Pairs) { @{ Key = [string]$p[0]; Seconds = [double]$p[1] } }) }
function Get-ShareText($A, [int]$Machines = 4) { (@(1..$Machines | ForEach-Object { "m${_}=$(@($A.Shares[$_]) -join ',')" }) -join ' ') }
$sharesP5 = @(@('x/t01', 500), @('x/t02', 400), @('x/t03', 400), @('x/t04', 300), @('x/t05', 300), @('x/t06', 300), @('x/t07', 120), @('x/t08', 60), @('x/t09', 60), @('x/t10', 60), @('x/t11', 10), @('x/t12', 10))
$sharesP7 = @(1..12 | ForEach-Object { , @(('x/t{0:D2}' -f $_), 100) })

Test-Case -ScriptCase 'T-P1.0-410..413 (unit)' 'the assignment: a missing time counts 60 s and is marked; longest first to the least-loaded machine, the lower number on a tie, ordinal; machine 1 starts at 600 s on a pull request; up to 900 s machine 1 runs every test (C24.27, Q73, Q74)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $rules = $liveShareRules
    if ($rules.DefaultSeconds -ne 60 -or $rules.ScanSeconds -ne 5 -or $rules.FirstMachineStart -ne 600 -or $rules.OneMachineAtMost -ne 900) { "the share rules are '$(@($rules.Keys | Sort-Object | ForEach-Object { "$_=$($rules[$_])" }) -join ', ')', expected 60 s default, 5 s per static-only run, 600 s start, 900 s on one machine (C24.27, Q75)" }
    $full5 = 'm1= m2=x/t01,x/t06,x/t10 m3=x/t02,x/t04,x/t07,x/t11 m4=x/t03,x/t05,x/t08,x/t09,x/t12'
    $rows = @(
        @('411a P5 full', $sharesP5, $true, $full5),
        @('411b P7 full', $sharesP7, $true, 'm1= m2=x/t01,x/t04,x/t07,x/t10 m3=x/t02,x/t05,x/t08,x/t11 m4=x/t03,x/t06,x/t09,x/t12'),
        @('411c P5 reversed', @($sharesP5[11..0]), $true, $full5),
        @('411d equal time and name in two crates (Q73)', @(@('svapna-daemon/p2_2', 300), @('svapna-agent/p2_2', 300)), $true, 'm1= m2=svapna-agent/p2_2 m3=svapna-daemon/p2_2 m4='),
        @('411d ordinal, not culture order (Q73)', @(@('x/b', 50), @('x/B', 50), @('x/a_1', 50), @('x/a1', 50)), $true, 'm1= m2=x/B,x/b m3=x/a1 m4=x/a_1'),
        @('412a P5 changed', $sharesP5, $false, 'm1=x/t07,x/t10 m2=x/t01,x/t06 m3=x/t02,x/t04,x/t08,x/t11 m4=x/t03,x/t05,x/t09,x/t12'),
        @('412b 700, 650 and 100 s', @(@('x/a', 700), @('x/b', 650), @('x/c', 100)), $false, 'm1= m2=x/a m3=x/b m4=x/c'),
        @('412c one target of 1,000 s (Q74)', @(, @('x/a', 1000)), $false, 'm1= m2=x/a m3= m4='),
        @('412d P5 full', $sharesP5, $true, $full5),
        @('413a P1 empty', @(), $false, 'm1= m2= m3= m4='),
        @('413a P2 one target of 30 s', @(, @('x/a', 30)), $false, 'm1=x/a m2= m3= m4='),
        @('413a P3 900 s exactly', @(1..5 | ForEach-Object { , @("x/p$_", 180) }), $false, 'm1=x/p1,x/p2,x/p3,x/p4,x/p5 m2= m3= m4='),
        @('413a P4 901 s', @(@(1..5 | ForEach-Object { , @("x/p$_", 180) }) + @(, @('x/q', 1))), $false, 'm1= m2=x/p1,x/p4 m3=x/p2,x/p5 m4=x/p3,x/q'),
        @('413b one target of 901 s', @(, @('x/a', 901)), $false, 'm1= m2=x/a m3= m4=')
    )
    foreach ($k in $rows) {
        $a = Get-TestShares @(New-ShareEntries $k[1]) 4 $k[2] $rules
        $got = Get-ShareText $a
        if ($got -cne $k[3]) { "$($k[0]): $got, expected $($k[3])" }
    }
    $rand = New-Object System.Random 411
    $shuffled = @($sharesP5 | Sort-Object { $rand.Next() })
    if ((Get-ShareText (Get-TestShares @(New-ShareEntries $shuffled) 4 $true $rules)) -cne $full5) { '411c P5 shuffled: the input order changes the shares' }
    $a = Get-TestShares @(New-ShareEntries $sharesP5) 4 $false $rules
    if ($a.Loads[1] -ne 780) { "412a: machine 1's load is $($a.Loads[1]), expected 600 + 180 = 780" }
    if ($a.Total -ne 2520) { "412a: the total is $($a.Total), expected 2,520 s; the 600 s start never counts in it" }
    $one = Get-TestShares @(New-ShareEntries @(1..5 | ForEach-Object { , @("x/p$_", 180) })) 4 $false $rules
    if ($one.Why -notmatch '900 s or less: machine 1 runs every test') { "413a: the reason is '$($one.Why)', expected it to say 900 s or less: machine 1 runs every test" }
    # T-P1.0-410: ci.ps1 weighs a target missing from the table at 60 s and a static-only run at 5 s, and marks both in the share text.
    $times = @{ 'svapna-agent/p2_2' = 1000 }
    $crates = New-RunCrates
    $seen = @{}
    $shareOf = @{}
    foreach ($m in 1..4) {
        $x = Invoke-RustSteps (New-TestPlan @('svapna-agent')) 'changed' @(New-Rec 'crates/agent/src/lib.rs') $crates -MachineNo $m -MachineCount 4 -Times $times -ScanTable @{} -SharesOnly
        $line = @($x.Logs | Where-Object { $_ -cmatch '^test shares \(machine' })
        $shareOf[$m] = @(($x.Shares | Where-Object { $_ -like 'share | *' }) -replace '^share \| ', '' -split ',' | Where-Object { $_ })
        if ($line.Count -ne 1) { "410: machine $m logs $($line.Count) test-share lines"; continue }
        if ($line[0] -notmatch '1,180 s of selected tests') { "410: machine ${m}: '$($line[0])' does not give the total 1,180 s (1,000 + 3 x 60)" }
        foreach ($t in @([regex]::Matches($line[0], '(svapna-agent/\w+) \((\d[\d,]*) s(, [^)]+)?\)'))) { $seen[$t.Groups[1].Value] = "$($t.Groups[2].Value)$($t.Groups[3].Value)" }
    }
    foreach ($p in @('svapna-agent/svapna_agent', 'svapna-agent/git_spy', 'svapna-agent/p2_3')) { if ($seen[$p] -cne '60, not in the table') { "410: $p is shown as '$($seen[$p])', expected '60, not in the table'" } }
    if ($seen['svapna-agent/p2_2'] -cne '1,000') { "410: svapna-agent/p2_2 is shown as '$($seen['svapna-agent/p2_2'])', expected '1,000'" }
    # 412b end to end: machine 1 with an empty share and machines with one target each still run their Rust steps.
    foreach ($m in 1..4) {
        try { $x = Invoke-RustSteps (New-TestPlan @('svapna-agent')) 'changed' @(New-Rec 'crates/agent/src/lib.rs') $crates -MachineNo $m -MachineCount 4 -Times $times -ScanTable @{} }
        catch { "412b machine $m of 4 ($(@($shareOf[$m]).Count) target(s) in its share): ci.ps1's Rust steps threw: $($_.Exception.Message)"; continue }
        $share = @($shareOf[$m])
        if ((@(Get-RunPairs $x | Sort-Object) -join ',') -cne (@($share | Sort-Object) -join ',')) { "412b machine ${m}: ran '$(@(Get-RunPairs $x) -join ', ')', its share is '$($share -join ', ')'" }
    }
}

# C24.27, Q75: problems unless the shares are disjoint, cover the entries exactly, keep the seconds, and leave machine 1 empty in full mode and machines 2 to 4 empty at 900 s or less.
function Test-Partition($Entries, [bool]$Full, [string]$Label) {
    $a = Get-TestShares $Entries 4 $Full $liveShareRules
    $all = @(1..4 | ForEach-Object { @($a.Shares[$_]) })
    $keys = @($Entries | ForEach-Object { $_.Key })
    if (@($all | Sort-Object -Unique).Count -ne $all.Count) { "${Label}: a run is on two machines" }
    if ((@($all | Sort-Object) -join ',') -cne (@($keys | Sort-Object) -join ',')) { "${Label}: the shares are not the selection" }
    $sum = 0.0; foreach ($e in $Entries) { $sum += $e.Seconds }
    $loads = 0.0; foreach ($m in 1..4) { $loads += $a.Loads[$m] }
    $start = if (-not $Full -and $sum -gt $liveShareRules.OneMachineAtMost) { $liveShareRules.FirstMachineStart } else { 0 }
    if ([Math]::Abs($loads - $start - $sum) -gt 0.001) { "${Label}: the shares hold $($loads - $start) s, the selection $sum s" }
    if ($Full -and @($a.Shares[1]).Count) { "${Label}: machine 1 has a share in full mode" }
    if (-not $Full -and $sum -le $liveShareRules.OneMachineAtMost -and @(2..4 | ForEach-Object { @($a.Shares[$_]) }).Count) { "${Label}: machines 2 to 4 have shares at $sum s" }
}

Test-Case 'T-P1.0-414 (unit)' 'the four shares are disjoint and together the selection, with its seconds, for P1 to P7 and 200 random selections from seed 414, in changed and full mode (C24.27, Q75)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $live = @((Get-LiveCrates) | ForEach-Object { Get-LiveTargets $_.Name })
    $table = Read-TestTimes (Join-Path $root 'scripts/ci-test-times.json')
    $p6 = @($live | ForEach-Object { , @($_, $(if ($table.ContainsKey($_)) { $table[$_] } else { 60 })) })
    $sets = @(
        @('P1', @()), @('P2', @(, @('x/a', 30))), @('P3', @(1..5 | ForEach-Object { , @("x/p$_", 180) })), @('P4', @(@(1..5 | ForEach-Object { , @("x/p$_", 180) }) + @(, @('x/q', 1)))),
        @('P5', $sharesP5), @('P6', $p6), @('P7', $sharesP7)
    )
    foreach ($k in $sets) { foreach ($full in @($false, $true)) { Test-Partition @(New-ShareEntries $k[1]) $full "414 $($k[0]) $(if ($full) { 'full' } else { 'changed' })" } }
    $rand = New-Object System.Random 414
    for ($i = 0; $i -lt 200; $i++) {
        $n = $rand.Next(0, 40)
        $pick = @($live | Sort-Object { $rand.Next() } | Select-Object -First $n)
        $entries = @(New-ShareEntries @($pick | ForEach-Object { , @($_, $(if ($rand.Next(0, 4) -eq 0) { 5 } else { $rand.Next(1, 700) })) }))
        $p = @(Test-Partition $entries ($rand.Next(0, 2) -eq 1) "414 random selection $i (seed 414)")
        if ($p.Count) { $p; break }
    }
}

Test-Case 'T-P1.0-416/418/419 (unit)' 'machine 1 alone runs the non-test steps; machines 2 to 4 run one --no-run build and their share; in full mode they share every target whole at full strength with no --list, and machine 1 builds the tests without running them (C24.27, Q76, Q77)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $script:Mode = 'changed'
    $recs = @((New-Rec 'crates/protocol/src/lib.rs'), (New-Rec 'app/src/App.tsx'), (New-Rec 'Cargo.lock'))
    $sel = Get-LiveSelection $recs
    $Machine = 2; $Machines = 4
    $plan = Get-Plan $sel ''
    Set-MachinePlan $plan
    foreach ($k in @($plan.Keys)) {
        if ($plan[$k] -isnot [hashtable] -or -not $plan[$k].ContainsKey('Run')) { continue }
        if (@('tests', 'pnpm', 'vite') -ccontains $k) { if (-not $plan[$k].Run) { "416a machine 2: $k does not run" } }
        elseif ($plan[$k].Run) { "416a machine 2: $k runs; machine 1 alone runs it" }
    }
    $plan = Get-Plan $sel ''
    $plan['tests'] = @{ Run = $false; Why = 'none' }
    Set-MachinePlan $plan
    if ($plan['pnpm'].Run -or $plan['vite'].Run) { '416a machine 2 with no test: pnpm or vite still runs' }
    $times = @{}
    foreach ($p in @((Get-LiveCrates) | ForEach-Object { Get-LiveTargets $_.Name })) { $times[$p] = 100 }
    $union = @()
    foreach ($m in 1..4) {
        $script:Mode = 'changed'
        $x = Invoke-RustSteps (Get-Plan $sel '') 'changed' $recs (Get-LiveCrates) -MachineNo $m -MachineCount 4 -Times $times
        $other = @($x.Calls | Where-Object { $_ -notmatch '^(run |list |test --no-run --workspace --locked --message-format=json-render-diagnostics$)' })
        if ($m -eq 1) { foreach ($c in @('fmt --all --check', 'clippy --workspace --all-targets --locked -D warnings')) { if (@($x.Calls) -cnotcontains $c) { "416a machine 1 does not run $c" } } }
        elseif ($other.Count) { "416a machine ${m}: runs $($other -join ' | ') beside its share" }
        $union += @(Get-RunPairs $x)
    }
    $Machine = 0; $Machines = 0
    $sel1 = @(Get-RunPairs (Invoke-RustSteps (Get-Plan $sel '') 'changed' $recs (Get-LiveCrates)))
    if ((@($union | Sort-Object) -join ',') -cne (@($sel1 | Sort-Object) -join ',')) { '416a: the four machines together do not run what one machine runs' }
    if (@($union | Sort-Object -Unique).Count -ne $union.Count) { '416a: a test target runs on two machines' }
    $every = @((Get-LiveCrates) | ForEach-Object { Get-LiveTargets $_.Name })
    $fullUnion = @()
    $saved = $env:SVAPNA_TESTS_FULL
    try {
        $env:SVAPNA_TESTS_FULL = $null
        foreach ($m in 1..4) {
            $script:Mode = 'full'
            $x = Invoke-RustSteps (Get-Plan (Get-LiveSelection @()) 'full mode') 'full' @() (Get-LiveCrates) 'full mode' -MachineNo $m -MachineCount 4
            $runs = @(Get-RunPairs $x)
            if ($m -eq 1) {
                if ($runs.Count) { "419a machine 1 runs test binaries: $($runs[0]) and $($runs.Count - 1) more" }
                if (@($x.Calls) -cnotcontains 'test --no-run --workspace --locked') { '419a machine 1 does not build every test target with cargo test --no-run --workspace --locked' }
                foreach ($c in @('fmt --all --check', 'clippy --workspace --all-targets --locked -D warnings')) { if (@($x.Calls) -cnotcontains $c) { "419a machine 1 does not run $c" } }
                continue
            }
            $fullUnion += $runs
            if (@($x.Calls)[0] -cne 'test --no-run --workspace --locked --message-format=json-render-diagnostics') { "418a machine ${m}: the first cargo call is '$(@($x.Calls)[0])'" }
            if (@($x.Calls | Where-Object { $_ -match '--no-fail-fast' }).Count) { "418a machine ${m}: runs cargo test --no-fail-fast, the single-machine form" }
            if (@($x.Lists).Count) { "418d machine ${m}: lists the tests of $(@($x.Lists) -join ', ') in full mode (Q77)" }
            foreach ($s in @($x.Skips)) { if ($s -notmatch ' :: $') { "418a machine ${m}: $s runs with arguments" } }
            foreach ($e in @($x.Envs | Where-Object { $_ -cmatch '^run ' })) { if ($e -notmatch ":: '1'$") { "418c machine ${m}: $e, not at full strength" } }
            if ($null -ne $env:SVAPNA_TESTS_FULL) { "418c machine ${m}: SVAPNA_TESTS_FULL is '$env:SVAPNA_TESTS_FULL' after the run" }
        }
    }
    finally { $env:SVAPNA_TESTS_FULL = $saved }
    if ((@($fullUnion | Sort-Object) -join ',') -cne (@($every | Sort-Object) -join ',')) { "418a: machines 2 to 4 together run $($fullUnion.Count) targets, not every test target ($($every.Count))" }
    if (@($fullUnion | Sort-Object -Unique).Count -ne $fullUnion.Count) { '418a: a test target runs on two machines' }
    $script:Mode = 'changed'
    $one = Invoke-RustSteps (Get-Plan $sel '') 'changed' $recs (Get-LiveCrates)
    if (@($one.Logs | Where-Object { $_ -match '^test shares' }).Count) { '425a: with no machine number ci.ps1 works out shares' }
    if ((Read-Text 'scripts/ci-like.ps1') -match '-Machines?\b') { '425d: scripts/ci-like.ps1 passes a machine argument' }
}

# C24.27, Q79: ci.ps1's machine-argument block, run alone with its parameters bound as ci.ps1 binds them.
function Invoke-MachineArgs([hashtable]$Bound) {
    $m = [regex]::Match($ciPs1, '(?ms)^\$machineArgs = .*?(?=^\$shared = \$Machines -gt 1)')
    if (-not $m.Success) { throw 'ci.ps1 has no machine-argument block before $shared' }
    $f = [scriptblock]::Create("param([string]`$Mode = 'full', [int]`$Machine = 0, [int]`$Machines = 0)`n`$out = New-Object System.Collections.Generic.List[string]`nfunction Write-Host([string]`$T) { `$out.Add(`$T) }`nfunction Stop-Ci([string]`$M) { throw `"STOP: `$M`" }`n$($m.Value)`n@{ Machine = `$Machine; Machines = `$Machines; Out = @(`$out) }")
    try { & $f @Bound } catch { @{ Stop = $_.Exception.Message } }
}

Test-Case -ScriptCase 'T-P1.0-425/426 (unit)' 'machine arguments: both or neither, 1 to the count, a count of 1 or more; 1 of 1 is one machine; hook, advisories and launcher ignore them with a message (C24.27, Q79)' {
    $rows = @(
        @('machine 0 of 4', @{ Mode = 'changed'; Machine = 0; Machines = 4 }, 'STOP: -Machine 0 is outside 1 to 4 (C24.27).'),
        @('5 of 4', @{ Mode = 'changed'; Machine = 5; Machines = 4 }, 'STOP: -Machine 5 is outside 1 to 4 (C24.27).'),
        @('1 of 0', @{ Mode = 'full'; Machine = 1; Machines = 0 }, 'STOP: -Machines 0 is not a machine count: give 1 or more (C24.27).'),
        @('a number and no count', @{ Mode = 'changed'; Machine = 2 }, 'STOP: -Machine was given without -Machines: give both (C24.27).'),
        @('a count and no number', @{ Mode = 'select'; Machines = 4 }, 'STOP: -Machines was given without -Machine: give both (C24.27).'),
        @('2 of 4 in hook mode', @{ Mode = 'hook'; Machine = 2; Machines = 4 }, '0 0 ci.ps1: -Machine and -Machines are ignored in hook mode.'),
        @('2 of 4 in advisories mode', @{ Mode = 'advisories'; Machine = 2; Machines = 4 }, '0 0 ci.ps1: -Machine and -Machines are ignored in advisories mode.'),
        @('2 of 4 in launcher mode', @{ Mode = 'launcher'; Machine = 2; Machines = 4 }, '0 0 ci.ps1: -Machine and -Machines are ignored in launcher mode.'),
        @('1 of 1', @{ Mode = 'changed'; Machine = 1; Machines = 1 }, '0 0 '),
        @('2 of 4', @{ Mode = 'full'; Machine = 2; Machines = 4 }, '2 4 '),
        @('none', @{ Mode = 'changed' }, '0 0 ')
    )
    foreach ($k in $rows) {
        try { $r = Invoke-MachineArgs $k[1] } catch { "426: $($_.Exception.Message)"; return }
        $got = if ($r.ContainsKey('Stop')) { $r.Stop } else { "$($r.Machine) $($r.Machines) $(@($r.Out) -join ' | ')" }
        if ($got -cne $k[2]) { "426 $($k[0]): '$got', expected '$($k[2])'" }
    }
    $r = Invoke-MachineArgs @{ Mode = 'changed'; Machine = 'two'; Machines = 4 }
    if (-not $r.ContainsKey('Stop')) { '426 a machine number that is not a number is accepted' }
}


# C24.27, Q78: the machine job runs on every event unless the gate job failed or the run was cancelled; machines 2 to 4 are idle on the advisory run and a skipped day.
function Test-MachineJob([string]$Yaml) {
    $jobs = Get-WorkflowJobs $Yaml
    if (-not $jobs.Contains('machine')) { return 'no machine job' }
    $j = $jobs['machine']
    if ($j.Needs -notmatch '^\[?\s*gate\s*\]?$') { "the machine job needs '$($j.Needs)', expected gate" }
    $idle = [regex]::Match($j.Head, '(?m)^ {6}IDLE:\s*(.+?)\s*$').Groups[1].Value
    if (-not $idle) { 'the machine job sets no IDLE'; return }
    foreach ($ev in @('pull_request', 'schedule', 'workflow_dispatch')) {
        foreach ($cron in $runCrons[$ev]) {
            $gates = if ($ev -eq 'schedule' -and $cron -ceq $dailyCron) { @('success:false', 'success:true', 'failure:') } else { @('skipped:') }
            foreach ($g in $gates) {
                $res, $skip = $g -split ':', 2
                foreach ($cancel in @($false, $true)) {
                    $vars = @{ 'github.event_name' = $ev; 'github.event.schedule' = $cron; 'github.ref' = 'refs/heads/prelive'; 'needs.gate.result' = $res; 'needs.gate.outputs.skip' = $skip }
                    $want = $res -ne 'failure' -and -not $cancel
                    try { $got = Test-ActionsIf $j.IfExpr $vars @{ success = ($res -eq 'success' -and -not $cancel); failure = ($res -eq 'failure'); cancelled = $cancel } }
                    catch { return "the machine job's if: $($_.Exception.Message)" }
                    if ($got -ne $want) { return "the machine job runs=$got on $ev '$cron' with the gate $res$(if ($cancel) { ', cancelled' }), expected $want (C24.27, Q78)" }
                    if ($cancel) { continue }
                    foreach ($m in 1..4) {
                        $wantIdle = $m -ne 1 -and $ev -eq 'schedule' -and ($cron -cne $dailyCron -or $skip -eq 'true')
                        try { $gotIdle = Test-GhTruthy (Invoke-GhExpr $idle @{ 'matrix.machine' = $m; 'github.event_name' = $ev; 'github.event.schedule' = $cron; 'needs.gate.outputs.skip' = $skip }) }
                        catch { return "IDLE: $($_.Exception.Message)" }
                        if ($gotIdle -ne $wantIdle) { return "IDLE is $gotIdle for machine $m on $ev '$cron' with skip='$skip', expected $wantIdle (C24.27, Q78)" }
                    }
                }
            }
        }
    }
}

Test-Case -ScriptCase 'T-P1.0-421 (static)' 'the gate is a first job the machines need; every leg runs on every event unless the gate failed; machines 2 to 4 are idle on the advisory run and a skipped day, and succeed (C24.27, C24.1, Q78)' {
    Test-MachineJob $ciYml
    $if = [regex]::Match($ciYml, '(?m)^    if: \$\{\{ !cancelled\(\) && needs\.gate\.result != ''failure'' \}\}\s*$').Value
    $idle = [regex]::Match($ciYml, '(?m)^      IDLE: .*$').Value
    if (-not $if -or -not $idle) { 'self-test: the machine job''s if or IDLE line was not found'; return }
    foreach ($k in @(
            @('a machine if of needs.gate.outputs.run == ''true'' alone', $if, "    if: needs.gate.outputs.run == 'true'"),
            @('a bare needs, no status function', $if, "    if: needs.gate.result != 'failure'"),
            @('legs that run after a failed gate', $if, '    if: ${{ always() }}'),
            @('machines 2 to 4 idle on a skipped day only, not on the advisory run', $idle, "      IDLE: `${{ matrix.machine != 1 && needs.gate.outputs.skip == 'true' }}"),
            @('every machine idle on a skipped day', $idle, "      IDLE: `${{ github.event_name == 'schedule' && (github.event.schedule != '11 18 * * *' || needs.gate.outputs.skip == 'true') }}"))) {
        $y = $ciYml.Replace($k[1], $k[2])
        if ($y -ceq $ciYml) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-MachineJob $y)) { "self-test: the check misses $($k[0])" }
    }
    # Q78: an idle leg runs only its message step, so it ends success.
    $idleSteps = @($ciSteps | Where-Object { $_.IfExpr -ceq "env.IDLE == 'true'" })
    if ($idleSteps.Count -ne 1 -or $idleSteps[0].Text -match 'ci\.ps1|exit 1') { 'the idle message step is not the one step an idle leg runs, or it can fail' }
    foreach ($s in $ciSteps) {
        if ($s -eq $idleSteps[0]) { continue }
        foreach ($m in 2..4) {
            $v = @{ 'github.event_name' = 'schedule'; 'github.event.schedule' = $advisoryCron; 'github.ref' = 'refs/heads/prelive'; 'github.ref_name' = 'prelive'; 'matrix.machine' = "$m"; 'env.IDLE' = 'true'; 'needs.gate.outputs.skip' = ''; 'steps.select.outputs.share' = ''; "steps.$fullId.outputs.build_ok" = ''; "steps.$fullId.outcome" = 'skipped' }
            try { if (Test-ActionsIf $s.If $v @{ success = $true; failure = $false; cancelled = $false }) { "machine $m runs '$(if ($s.Name) { $s.Name } else { $s.Uses })' on the advisory run, where it is idle (Q78)" } } catch { "$($s.Name): $($_.Exception.Message)" }
        }
    }
}

# C24.27, EL16: the ci job needs the machines and the look, runs always, and its step passes only when the machines succeeded and the look did too, or was skipped in a run that has none.
function Test-CiJob([string]$Yaml) {
    $jobs = Get-WorkflowJobs $Yaml
    if (-not $jobs.Contains('ci')) { return 'no ci job' }
    $j = $jobs['ci']
    if ($j.Needs -notmatch '^\[\s*machine\s*,\s*look\s*\]$') { return "the ci job needs '$($j.Needs)', expected [machine, look]" }
    foreach ($res in @('success', 'failure', 'cancelled', 'skipped')) {
        foreach ($cancel in @($false, $true)) {
            try { $got = Test-ActionsIf $(if ($j.IfExpr) { $j.IfExpr } else { 'success()' }) @{ 'needs.machine.result' = $res; 'needs.look.result' = 'skipped'; 'github.event_name' = 'pull_request' } @{ success = ($res -eq 'success' -and -not $cancel); failure = ($res -eq 'failure'); cancelled = $cancel } }
            catch { return "the ci job's if: $($_.Exception.Message)" }
            if (-not $got) { return "the ci job does not run when the machines ended $res$(if ($cancel) { ' in a cancelled run' }), so the required check is missing (C24.27)" }
        }
    }
    $steps = @(Get-WorkflowSteps $Yaml | Where-Object { $_.Job -eq 'ci' })
    if ($steps.Count -ne 1) { "the ci job has $($steps.Count) steps, expected one"; return }
    foreach ($e in @(@('RESULT', 'needs.machine.result'), @('LOOK', 'needs.look.result'), @('EVENT', 'github.event_name'))) {
        if ($steps[0].Text -notmatch "(?m)^\s+$($e[0]):\s*\`$\{\{\s*$([regex]::Escape($e[1]))\s*\}\}\s*`$") { "the ci step does not read $($e[1])"; return }
    }
    $script = Get-StepScript $steps[0]
    $exe = (Get-Process -Id $PID).Path
    $all = @('success', 'failure', 'cancelled', 'skipped')
    $rows = @(foreach ($res in $all) { , @($res, 'success', 'workflow_dispatch') })
    $rows += , @('success', 'skipped', 'workflow_dispatch')
    foreach ($ev in @('pull_request', 'schedule', 'workflow_dispatch')) { foreach ($look in $all) { if ($ev -ne 'workflow_dispatch' -or @('success', 'skipped') -cnotcontains $look) { $rows += , @('success', $look, $ev) } } }
    $rows += , @('failure', 'skipped', 'pull_request')
    $rows += , @('failure', 'failure', 'schedule')
    foreach ($k in $rows) {
        $enc = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes("`$env:RESULT = '$($k[0])'; `$env:LOOK = '$($k[1])'; `$env:EVENT = '$($k[2])'`n$script`nexit 0"))
        $null = & $exe -NoProfile -NonInteractive -EncodedCommand $enc *>&1 | Out-String
        $want = $k[0] -eq 'success' -and ($k[1] -eq 'success' -or ($k[1] -eq 'skipped' -and $k[2] -ne 'workflow_dispatch'))
        if (($LASTEXITCODE -eq 0) -ne $want) { return "the ci step exits $LASTEXITCODE on $($k[2]) when the machines ended $($k[0]) and the look $($k[1]) (C24.27, EL16)" }
    }
    if ($j.Text -match 'ci\.ps1|actions/cache|actions/checkout' -or $null -ne $j.Permissions) { 'the ci job runs checks, caches, checks out code or sets permissions' }
}

Test-Case -ScriptCase 'T-P1.0-422 (static)' 'the ci job needs the machines and the look, runs whatever their result and fails unless all succeeded; a skipped look passes but on a manual run; no leg reports as ci (C24.27, C24.5, EL16)' {
    Test-CiJob $ciYml
    if ($ciYml -notmatch '(?m)^    name: machine \$\{\{ matrix\.machine \}\}\s*$') { 'the machine legs are not named machine N, so a leg could report as ci' }
    $head = [regex]::Match($ciYml, '(?m)^  ci:\s*\r?\n    needs: \[machine, look\]\s*\r?\n    if: always\(\)').Value
    $cond = [regex]::Match($ciYml, "if \(\`$env:RESULT -ne 'success'\) \{").Value
    $lookCond = [regex]::Match($ciYml, "if \(\`$env:LOOK -ne 'success' .*\{").Value
    if (-not $head -or -not $cond -or -not $lookCond) { 'self-test: the ci job lines were not found'; return }
    foreach ($k in @(
            @('if: success()', $head, "  ci:`n    needs: [machine, look]`n    if: success()"),
            @('if: !cancelled()', $head, "  ci:`n    needs: [machine, look]`n    if: `${{ !cancelled() }}"),
            @('no if', $head, "  ci:`n    needs: [machine, look]"),
            @('a ci job that needs only the gate', $head, "  ci:`n    needs: gate`n    if: always()"),
            @('a ci job that does not need the look', $head, "  ci:`n    needs: [machine]`n    if: always()"),
            @('a step that passes any skipped look', $lookCond, "if (`$env:LOOK -ne 'success' -and `$env:LOOK -ne 'skipped') {"),
            @('a step that passes a cancelled look', $lookCond, "if (`$env:LOOK -eq 'failure' -or (`$env:LOOK -eq 'skipped' -and `$env:EVENT -eq 'workflow_dispatch')) {"),
            @('a step that fails a pull request without a look', $lookCond, "if (`$env:LOOK -ne 'success') {"),
            @('a step that does not read the look''s result', 'LOOK: ${{ needs.look.result }}', 'LOOK: success'),
            @('a step that passes on skipped', $cond, "if (`$env:RESULT -ne 'success' -and `$env:RESULT -ne 'skipped') {"),
            @('a step that fails only on failure', $cond, "if (`$env:RESULT -eq 'failure') {"))) {
        $y = $ciYml.Replace($k[1], $k[2])
        if ($y -ceq $ciYml) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-CiJob $y)) { "self-test: the check misses $($k[0])" }
    }
}

Test-Case -ScriptCase 'T-P1.0-424 (static)' 'a newer push cancels every leg of the older run through the one workflow group; no job has its own concurrency group (C24.1, C24.27)' {
    $check = { param([string]$Yaml) foreach ($j in (Get-WorkflowJobs $Yaml).Values) { if ($j.Head -match '(?m)^ {4}concurrency:') { "job $($j.Name) has its own concurrency group, which could cancel the legs of one run (C24.27)" } } }
    & $check $ciYml
    $bad = $ciYml.Replace("  machine:`n    name:", "  machine:`n    concurrency:`n      group: pr-`${{ github.event.pull_request.number }}`n      cancel-in-progress: true`n    name:")
    if ($bad -ceq $ciYml) { 'self-test: the job-level group sample changed nothing' }
    elseif (-not (& $check $bad)) { 'self-test: the check misses a job-level group on the machine job' }
}

# The hooks and the scripts outside scripts/tests/, as repo paths.
function Get-RepoScripts { @(& git ls-files -- .githooks scripts | Where-Object { $_ -notlike 'scripts/tests/*' }) }

# C24.31, Q80: the promote job alone holds contents: write and statuses: write, beside read scopes; the notify job's issues: write is the only other write; the top level stays read-only.
function Test-PromoteJob([string]$Yaml) {
    $top = [regex]::Match($Yaml, '(?m)^permissions:[ \t]*(\S[^\r\n]*)?\r?\n((?:[ \t]+[^\r\n]*\r?\n)*)')
    if ($top.Success -and ($top.Groups[1].Value -match 'write' -or $top.Groups[2].Value -match ':\s*write')) { 'the top-level permissions can write' }
    $jobs = Get-WorkflowJobs $Yaml
    if (-not $jobs.Contains('promote')) { return 'no promote job' }
    foreach ($j in $jobs.Values) {
        $p = @($j.Permissions | Where-Object { $_ })
        $writes = @($p | Where-Object { $_ -notmatch '=read$' } | Sort-Object)
        if ($j.Name -eq 'promote') { if (($writes -join ',') -cne 'contents=write,statuses=write') { "the promote job's write permissions are '$($writes -join ', ')', expected contents: write and statuses: write alone (C24.31, Q80)" } }
        elseif ($j.Name -eq 'notify') { if (($writes -join ',') -cne 'issues=write') { "the notify job's write permissions are '$($writes -join ', ')', expected issues: write alone" } }
        elseif ($writes.Count) { "job $($j.Name) can write: $($writes -join ', ')" }
    }
    $t = $jobs['promote']
    if ($t.Needs -notmatch '\bci\b') { "the promote job needs '$($t.Needs)', not the ci job" }
    if ($t.RunsOn -notmatch '^windows-[\w.-]+$') { "the promote job runs on '$($t.RunsOn)'" }
    if ($t.Text -match 'ci\.ps1|actions/cache|actions/checkout|secrets\.') { 'the promote job runs checks, caches, checks out code or reads a secret' }
    if ($t.Text -notmatch 'GH_TOKEN:\s*\$\{\{\s*github\.token\s*\}\}') { 'the promote job does not use github.token' }
}

Test-Case 'T-P1.0-435 (static)' 'the promote job''s only write permissions are contents and statuses, with github.token; no other job can write them; the top level stays read-only; nothing names the daily-green tag (C24.31, C24.4, Q80)' {
    Test-PromoteJob $ciYml
    foreach ($f in @($workflowFiles) + @(Get-RepoScripts)) { if ((Read-Text $f) -match 'daily-green') { "${f}: still names the retired daily-green tag" } }
    $perms = "    permissions:`n      contents: write`n      statuses: write`n"
    foreach ($k in @(
            @('contents: write at top level', "permissions:`n  contents: read`n  actions: read", "permissions:`n  contents: write`n  actions: read"),
            @('statuses: write at top level', "permissions:`n  contents: read`n  actions: read", "permissions:`n  contents: read`n  actions: read`n  statuses: write"),
            @('permissions: write-all at top level', "permissions:`n  contents: read`n  actions: read", 'permissions: write-all'),
            @('contents: write on the machine job', "  machine:`n    name:", "  machine:`n    permissions:`n      contents: write`n    name:"),
            @('statuses: write on the machine job', "  machine:`n    name:", "  machine:`n    permissions:`n      statuses: write`n    name:"),
            @('promote with issues: write too', $perms, "${perms}      issues: write`n"),
            @('promote without statuses: write', $perms, "    permissions:`n      contents: write`n"),
            @('promote with a secret', "GH_TOKEN: `${{ github.token }}`n          GH_REPO: `${{ github.repository }}`n          TESTED_SHA", "GH_TOKEN: `${{ secrets.PROMOTE }}`n          GH_REPO: `${{ github.repository }}`n          TESTED_SHA"))) {
        $y = $ciYml.Replace($k[1], $k[2])
        if ($y -ceq $ciYml) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-PromoteJob $y)) { "self-test: the check misses $($k[0])" }
    }
    if (Test-PromoteJob $ciYml.Replace($perms, "${perms}      actions: read`n")) { 'self-test: the check rejects a read scope beside the two writes (Q80)' }
}

# C24.31, Q81: main moves only after a green daily full run whose gate said run, or a manual run, on refs/heads/prelive.
function Test-PromoteIf([string]$If) {
    foreach ($ev in @('pull_request', 'schedule', 'workflow_dispatch')) {
        foreach ($cron in $runCrons[$ev]) {
            foreach ($ref in @($runRefs.workflow_dispatch) + @($runRefs.pull_request)) {
                foreach ($skip in $(if ($ev -eq 'schedule' -and $cron -ceq $dailyCron) { @('false', 'true') } else { @('') })) {
                    $gate = if ($ev -eq 'schedule' -and $cron -ceq $dailyCron) { 'success' } else { 'skipped' }
                    foreach ($res in @('success', 'failure', 'cancelled', 'skipped')) {
                        $want = $res -eq 'success' -and $ref -ceq 'refs/heads/prelive' -and ($ev -eq 'workflow_dispatch' -or ($ev -eq 'schedule' -and $cron -ceq $dailyCron -and $skip -ne 'true'))
                        $vars = @{ 'github.event_name' = $ev; 'github.event.schedule' = $cron; 'github.ref' = $ref; 'needs.ci.result' = $res; 'needs.gate.result' = $gate; 'needs.gate.outputs.skip' = $skip }
                        try { $got = Test-ActionsIf $If $vars @{ success = ($res -eq 'success' -and $gate -eq 'success'); failure = ($res -eq 'failure'); cancelled = ($res -eq 'cancelled') } }
                        catch { return "the promote job's if: $($_.Exception.Message)" }
                        if ($got -ne $want) { return "the promote job runs=$got on $ev '$cron' $ref, skip='$skip', ci $res; expected $want (C24.31, Q81)" }
                    }
                }
            }
        }
    }
}

Test-Case -ScriptCase 'T-P1.0-436 (static)' 'main moves only after a green daily full run whose gate said run, or a manual run, on prelive; never on a pull request, the advisory run, another branch, main included, or a skipped day (C24.31, Q81)' {
    if (-not $ciJobs.Contains('promote')) { 'no promote job'; return }
    Test-PromoteIf $ciJobs['promote'].IfExpr
    $kinds = "(github.event_name == 'workflow_dispatch' || (github.event_name == 'schedule' && github.event.schedule == '$dailyCron' && needs.gate.outputs.skip != 'true'))"
    foreach ($k in @(
            @('no ref check', "!cancelled() && needs.ci.result == 'success' && $kinds"),
            @('main as the ref', "!cancelled() && needs.ci.result == 'success' && github.ref == 'refs/heads/main' && $kinds"),
            @('true for the advisory cron', "!cancelled() && needs.ci.result == 'success' && github.ref == 'refs/heads/prelive' && github.event_name != 'pull_request'"),
            @('always()', "always() && github.ref == 'refs/heads/prelive' && $kinds"),
            @('!cancelled() alone', '!cancelled()'),
            @('github.event_name == ''schedule'' alone', "github.event_name == 'schedule'"),
            @('Q81 a skipped day moves main', "!cancelled() && needs.ci.result == 'success' && github.ref == 'refs/heads/prelive' && (github.event_name == 'workflow_dispatch' || (github.event_name == 'schedule' && github.event.schedule == '$dailyCron'))"))) {
        if (-not (Test-PromoteIf $k[1])) { "self-test: the check misses $($k[0])" }
    }
}

# The promote stub (T-P1.0-437 to 439): GitHub's answers in order, the last one repeating; a comparison asked the other way round is answered the other way round.
$promoteStub = @'
$ErrorActionPreference = 'stop'
$global:stubCompares = @($env:STUB_COMPARES -split ',')
$global:stubMoves = @($env:STUB_MOVES -split ',')
$global:stubC = 0
$global:stubM = 0
function gh {
    $line = $args -join ' '
    Add-Content -LiteralPath $env:STUB_LOG -Value $line
    $global:LASTEXITCODE = 0
    if ($line -match '/compare/(\S+?)\.\.\.') {
        $fromMain = $Matches[1] -ceq 'main'
        $a = $global:stubCompares[[Math]::Min($global:stubC, $global:stubCompares.Count - 1)]
        $global:stubC++
        if ($a -ceq 'refused') { $global:LASTEXITCODE = 1; return '{"message":"Server Error","status":"502"}' }
        if (-not $fromMain) { $a = switch ($a) { 'ahead' { 'behind' } 'behind' { 'ahead' } default { $a } } }
        return $a
    }
    if ($line -match '/git/refs/heads/main\b') {
        $a = $global:stubMoves[[Math]::Min($global:stubM, $global:stubMoves.Count - 1)]
        $global:stubM++
        if ($a -ceq 'refused') { $global:LASTEXITCODE = 1 }
        return
    }
    if ($line -match '/statuses/') { $global:LASTEXITCODE = [int]$env:STUB_STATUS }
}
function git { Add-Content -LiteralPath $env:STUB_LOG -Value "git $($args -join ' ')"; $global:LASTEXITCODE = 1 }
function Start-Sleep { Add-Content -LiteralPath $env:STUB_LOG -Value "sleep $($args -join ' ')" }
'@

# Runs the promote step as GitHub does, against the stub, and returns the problems of one case: the wanted comparisons, moves, sleeps and exit.
function Test-PromoteStep([string]$Script, $Case) {
    $name, $compares, $moves, $status, $wantC, $wantM, $wantS, $wantOk = $Case
    $d = New-TempDir 'promote'
    try {
        $log = Join-Path $d 'calls.log'
        $url = 'https://github.example/o/r/actions/runs/42'
        $tail = 'if ((Test-Path -LiteralPath variable:\LASTEXITCODE)) { exit $LASTEXITCODE }'
        $r = Invoke-StepScript "$promoteStub`n$Script`n$tail`n" $d @{ STUB_LOG = $log; STUB_COMPARES = $compares; STUB_MOVES = $moves; STUB_STATUS = "$status"; GH_TOKEN = 'not-a-token'; GH_REPO = 'o/r'; TESTED_SHA = 'aaaa111'; RUN_URL = $url; GITHUB_SHA = 'aaaa111'; GITHUB_REF = 'refs/heads/prelive' }
        $calls = @(if (Test-Path -LiteralPath $log) { [System.IO.File]::ReadAllLines($log) })
        $kinds = @(foreach ($c in $calls) {
                if ($c -match '^api repos/o/r/compare/(main\.\.\.aaaa111|aaaa111\.\.\.main) ') { 'compare' }
                elseif ($c -match '^api -X POST repos/o/r/statuses/aaaa111 ') {
                    'status'
                    foreach ($f in @('state=success', 'context=full-run', "target_url=$url")) { if (" $c " -notmatch "\s$([regex]::Escape($f))\s") { "${name}: the status lacks ${f}: $c" } }
                }
                elseif ($c -match '^api -X PATCH repos/o/r/git/refs/heads/main ') {
                    'move'
                    if (" $c " -notmatch '\ssha=aaaa111\s' -or $c -match 'force=(?!false\b)') { "${name}: main is not moved to the tested commit without force: $c" }
                }
                elseif ($c -match '^sleep\b.*\b15$') { 'sleep' }
                else { "${name}: an unexpected call: $c" }
            })
        $kinds | Where-Object { $_ -notin @('compare', 'status', 'move', 'sleep') }
        $n = { param($k) @($kinds | Where-Object { $_ -ceq $k }).Count }
        $got = "$(& $n 'compare') comparisons, $(& $n 'move') moves, $(& $n 'sleep') sleeps, $(if ($r.Code -eq 0) { 'exit 0' } else { 'a failure' })"
        if ($null -eq $wantC) { $wantC = & $n 'compare' }
        $want = "$wantC comparisons, $wantM moves, $wantS sleeps, $(if ($wantOk) { 'exit 0' } else { 'a failure' })"
        if ($got -cne $want) { "${name}: $got, expected ${want}: $($calls -join ' | ')" }
        $firstMove = [array]::IndexOf($kinds, 'move')
        if ($firstMove -ge 0 -and ((& $n 'status') -ne 1 -or [array]::IndexOf($kinds, 'status') -gt $firstMove)) { "${name}: main moves without the one full-run status before it: $($calls -join ' | ')" }
        if ($name -ceq '439a' -and $r.Text -notmatch 'main into prelive') { "${name}: the message does not say to take main into prelive: $($r.Text)" }
    }
    finally { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case -ScriptCase 'T-P1.0-437/438/439 (unit)' 'the promote step gives the tested commit the full-run status, then moves main forward to it, never by force; a refusal is tried 3 times, 15 s apart, comparing anew; a diverged main or a failed status fails it at once (C24.31)' {
    $steps = @(Get-WorkflowSteps $ciYml | Where-Object { $_.Job -eq 'promote' })
    if ($steps.Count -ne 1) { "the promote job has $($steps.Count) steps, expected one"; return }
    if ($steps[0].Text -notmatch '(?m)^\s+TESTED_SHA:\s*\$\{\{\s*github\.sha\s*\}\}\s*$') { 'the promote step does not take the tested commit from github.sha' }
    if ($steps[0].Text -notmatch '(?m)^\s+RUN_URL:\s*\$\{\{\s*github\.server_url\s*\}\}/\$\{\{\s*github\.repository\s*\}\}/actions/runs/\$\{\{\s*github\.run_id\s*\}\}\s*$') { 'the promote step''s RUN_URL is not this run''s link' }
    $script = Get-StepScript $steps[0]
    if ($script -match '\$\{\{') { 'the promote script interpolates ${{ }} expressions instead of reading env' }
    # Each case: name, the comparisons' answers, the moves' answers, the status call's exit code, then the wanted comparisons ($null: any), moves, sleeps and success.
    $cases = [ordered]@{
        '437a' = @('437a', 'ahead', 'ok', 0, 1, 1, 0, $true)
        '437b' = @('437b', 'identical', 'ok', 0, 1, 0, 0, $true)
        '437c' = @('437c', 'behind', 'ok', 0, 1, 0, 0, $true)
        '438a' = @('438a', 'refused,ahead', 'ok', 0, 2, 1, 1, $true)
        '438b' = @('438b', 'refused', 'ok', 0, 3, 0, 2, $false)
        '438c' = @('438c', 'ahead', 'refused,ok', 0, 2, 2, 1, $true)
        '438d' = @('438d', 'ahead', 'refused', 0, 3, 3, 2, $false)
        '438e' = @('438e', 'ahead,identical', 'refused', 0, 2, 1, 1, $true)
        '438f' = @('438f', 'odd', 'ok', 0, 1, 0, 0, $false)
        '439a' = @('439a', 'diverged', 'ok', 0, 1, 0, 0, $false)
        '439b' = @('439b', 'ahead,diverged', 'refused', 0, 2, 1, 1, $false)
        '439c' = @('439c', 'ahead', 'ok', 1, $null, 0, 0, $false)
    }
    foreach ($c in $cases.Values) { Test-PromoteStep $script $c }
    foreach ($k in @(
            @('a forced move', '437a', 'force=false', 'force=true'),
            @('two tries', '438d', '1..3', '1..2'),
            @('a failed status let through', '439c', 'if ($LASTEXITCODE -ne 0) { Write-Host "Setting', 'if ($false) { Write-Host "Setting'),
            @('a diverged main moved', '439a', "if (`$status -cne 'ahead')", "if (`$status -ceq 'odd')"))) {
        $bad = $script.Replace($k[2], $k[3])
        if ($bad -ceq $script) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-PromoteStep $bad $cases[$k[1]])) { "self-test: the check misses $($k[0])" }
    }
}

# C24.31, Q84: scheduled runs happen on prelive, so a run query that names another branch reads a list that no longer grows.
function Test-RunQueryBranches([string]$Yaml) {
    foreach ($m in [regex]::Matches($Yaml, '(?:[?&]branch=|--branch[ =])([^&\s"'']+)')) { if ($m.Groups[1].Value -cne 'prelive') { "a run query reads the branch '$($m.Groups[1].Value)', not prelive" } }
}
Test-Case 'T-P1.0-440 (static)' 'the workflow''s run queries filter on the branch prelive or on none (C24.31, C24.9, C24.24)' {
    foreach ($f in $workflowFiles) { Test-RunQueryBranches (Read-Text $f) }
    foreach ($bad in @('runs?event=schedule&branch=main&per_page=100"', 'gh run list --branch main --limit 100')) { if (-not (Test-RunQueryBranches $bad)) { "self-test: the check misses '$bad'" } }
}

Test-Case 'T-P1.0-442 (static)' 'commits-check counts from origin/prelive; of the hooks and scripts only update-app.ps1 names origin/main (C24.31)' {
    if ((Read-Text 'scripts/tests/commits-check.ps1') -notmatch '(?m)^param\(\[string\]\$Base = ''origin/prelive''\)$') { 'commits-check.ps1''s default base is not origin/prelive' }
    $named = @(Get-RepoScripts | Where-Object { (Read-Text $_) -match 'origin/main\b' })
    if (($named -join ',') -cne 'scripts/update-app.ps1') { "origin/main is named in '$($named -join ', ')', expected scripts/update-app.ps1 alone" }
}


# --- End look on GitHub (EL16, EL17): the cases EL-T40 to EL-T43 of docs/specs/end-look-tests.md.
# Every start the look can meet: event, cron, the gate's result and output, cancelled or not.
function Get-LookStarts {
    foreach ($ev in @('pull_request', 'schedule', 'workflow_dispatch')) {
        foreach ($cron in $runCrons[$ev]) {
            foreach ($g in $(if ($ev -eq 'schedule' -and $cron -ceq $dailyCron) { @('success:false', 'success:', 'success:true', 'failure:') } else { @('skipped:') })) {
                $res, $skip = $g -split ':', 2
                foreach ($ref in $runRefs[$ev]) {
                    foreach ($cancel in @($false, $true)) {
                        @{
                            Vars = @{ 'github.event_name' = $ev; 'github.event.schedule' = $cron; 'github.ref' = $ref; 'needs.gate.result' = $res; 'needs.gate.outputs.skip' = $skip; 'matrix.machine' = '1'; 'env.IDLE' = 'false' }
                            Status = @{ success = ($res -eq 'success' -and -not $cancel); failure = ($res -eq 'failure'); cancelled = $cancel }
                            Want = -not $cancel -and $res -ne 'failure' -and $skip -ne 'true' -and ($ev -eq 'workflow_dispatch' -or ($ev -eq 'schedule' -and $cron -ceq $dailyCron))
                            Label = "$ev '$cron' on $ref with the gate $res, skip='$skip'$(if ($cancel) { ', cancelled' })"
                        }
                    }
                }
            }
        }
    }
}

function Test-LookJob([string]$Yaml, [int[]]$ExitCodes = @(0, 1)) {
    $jobs = Get-WorkflowJobs $Yaml
    foreach ($n in @('look', 'machine')) { if (-not $jobs.Contains($n)) { return "no $n job" } }
    $j = $jobs['look']
    if ($j.Needs -notmatch '^\[?\s*gate\s*\]?$') { "the look job needs '$($j.Needs)', expected gate" }
    if ($j.RunsOn -cne $jobs['machine'].RunsOn) { "the look job runs on '$($j.RunsOn)', not the machines' image" }
    $limit = [regex]::Match($j.Head, '(?m)^ {4}timeout-minutes:\s*(\d+)\s*$')
    if (-not $limit.Success -or [int]$limit.Groups[1].Value -gt 60) { "the look job's time limit is '$($limit.Groups[1].Value)' minutes, expected one of at most 60" }
    if ($null -ne $j.Permissions) { 'the look job sets its own permissions' }
    foreach ($m in [regex]::Matches($j.Text, '(?i)\bsecrets\b|github\.token|\bGH_TOKEN\b|\bGITHUB_TOKEN\b')) { "the look job names $($m.Value)" }
    if ($j.Text -match '(?i)actions/cache|rust-cache|(?m)^\s+cache:|package-manager-cache:\s*true') { 'the look job uses a cache' }
    $full = @(Get-WorkflowSteps $Yaml | Where-Object { $_.Job -eq 'machine' -and $_.Text -match '-Mode full\b' })
    if ($full.Count -ne 1) { return 'no single full step in the machine job' }
    foreach ($s in @(Get-LookStarts)) {
        try {
            $got = Test-ActionsIf $j.IfExpr $s.Vars $s.Status
            $runsFull = (Test-ActionsIf $jobs['machine'].IfExpr $s.Vars $s.Status) -and (Test-ActionsIf $full[0].If $s.Vars @{ success = $true; failure = $false; cancelled = $false })
        }
        catch { return "the look job's if: $($_.Exception.Message)" }
        if ($got -ne $s.Want) { "the look runs=$got on $($s.Label), expected $($s.Want)"; break }
        if ($got -ne $runsFull) { "the look runs=$got where the full step runs=$runsFull, on $($s.Label)"; break }
    }
    $steps = @(Get-WorkflowSteps $Yaml | Where-Object { $_.Job -eq 'look' })
    foreach ($s in $steps) {
        $label = if ($s.Name) { $s.Name } else { $s.Uses }
        if ($s.Text -match '(?m)^\s+continue-on-error:') { "'$label' continues on an error" }
        # The condition of the older tests' step is EL-T43's.
        if ($s.If -and $s.Text -notmatch 'p1\.6-e2e\.ps1' -and -not ($s.Uses -like 'actions/upload-artifact@*' -and $s.IfExpr -ceq '!cancelled()')) { "'$label' runs only if $($s.If)" }
        if ($s.Uses -like 'actions/checkout@*' -and $s.Text -notmatch '(?m)^\s+persist-credentials:\s*false\s*$') { 'the checkout keeps its credentials' }
        if (-not $s.Uses) { continue }
        $name, $sha = $s.Uses -split '@', 2
        foreach ($o in @(Get-WorkflowSteps $Yaml | Where-Object { $_.Job -ne 'look' -and $_.Uses -like "$name@*" })) { if ($o.Uses -cne $s.Uses) { "the look uses $name at $sha, the $($o.Job) job another commit"; break } }
    }
    $node = @($j.Text, $jobs['machine'].Text | ForEach-Object { [regex]::Match($_, 'node-version:\s*(\S+)').Groups[1].Value })
    if (-not $node[0] -or $node[0] -cne $node[1]) { "the look's Node is '$($node[0])', the machines' is '$($node[1])'" }
    $installs = @([regex]::Matches($j.Text, 'cargo install\b[^;\r\n]*') | ForEach-Object { $_.Value })
    $version = [regex]::Match("$installs", '--version\s+(\S+)').Groups[1].Value
    if ($installs.Count -ne 1 -or $installs[0] -notmatch '^cargo install tauri-driver\s' -or $installs[0] -notmatch '\s--locked(\s|$)') { "the look installs '$($installs -join ' | ')', expected tauri-driver alone, with --locked" }
    elseif (-not (Test-VersionRow (Get-VersionsMd) 'tauri-driver' $version)) { "tauri-driver '$version' is not the version in docs/versions.md" }
    $look = @($steps | Where-Object { $_.Text -match 'end-look\.ps1' })
    if ($look.Count -ne 1) { return "$($look.Count) steps run end-look.ps1, expected one" }
    $saved = $env:LOOK_DRIVER
    try {
        $env:LOOK_DRIVER = 'X:\chosen\msedgedriver.exe'
        foreach ($code in $ExitCodes) {
            $r = Invoke-LauncherStep (Get-StepScript $look[0]) 'RUNNER_TEMP' ([System.IO.Path]::GetTempPath()) $code
            if ($r.Code -ne $code) { "the look's step exits $($r.Code) when end-look.ps1 exits $code" }
        }
    }
    finally { [Environment]::SetEnvironmentVariable('LOOK_DRIVER', $saved, 'Process') }
    $a = @($r.Args)
    if (($a -join ' ') -notmatch '^-NoProfile -ExecutionPolicy Bypass -File scripts[\\/]tests[\\/]end-look\.ps1 ') { "the look's step runs powershell '$($a -join ' ')'" }
    if ($a -cnotcontains '-AllPlants') { 'the look runs without -AllPlants' }
    foreach ($x in $a) { if ($x -match '^-([A-Za-z]+)' -and @('Only', 'Judge', 'Live', 'MoneyList', 'Recorded' | Where-Object { $_.StartsWith($Matches[1], 'OrdinalIgnoreCase') }).Count) { "the look runs with $x" } }
    foreach ($m in [regex]::Matches($Yaml, '(?i)GEMINI_API_KEY')) { "the workflow names $($m.Value)"; break }
    $i = [array]::IndexOf($a, '-EdgeDriver')
    if ($i -lt 0 -or $a[$i + 1] -cne 'X:\chosen\msedgedriver.exe') { 'the look does not use the driver that was checked (LOOK_DRIVER)' }
}

Test-Case 'EL-T40 (static)' 'the look runs exactly when the full step runs, in the daily full and the manual run; no secret, permission or cache, a time limit, the versions of the other jobs; -AllPlants and the whole list (EL16, EL2, N2)' {
    Test-LookJob $ciYml
    if (-not $ciJobs.Contains('look')) { return }
    $text = $ciJobs['look'].Text
    $if = [regex]::Match($text, '(?m)^    if: .*$').Value
    $daily = "github.event_name == 'schedule' && github.event.schedule == '$dailyCron'"
    foreach ($k in @(
            @('a look on pull requests', $if, "    if: `${{ !cancelled() && needs.gate.result != 'failure' && needs.gate.outputs.skip != 'true' && github.event.schedule != '$advisoryCron' }}"),
            @('a look on the advisory run', " && github.event.schedule == '$dailyCron'", ''),
            @('a look on a skipped day', " && needs.gate.outputs.skip != 'true'", ''),
            @('a look after a failed gate', " && needs.gate.result != 'failure'", ''),
            @('no look on a manual run', $if, "    if: `${{ !cancelled() && needs.gate.result != 'failure' && needs.gate.outputs.skip != 'true' && $daily }}"),
            @('no status function, so none on a manual run', '!cancelled() && ', ''),
            @('no time limit', '    timeout-minutes: 40', ''),
            @('permissions of its own', '    timeout-minutes: 40', "    timeout-minutes: 40`n    permissions:`n      contents: read"),
            @('a secret', '    timeout-minutes: 40', "    timeout-minutes: 40`n    env:`n      KEY: `${{ secrets.GEMINI }}"),
            @('a cache', 'package-manager-cache: false', 'package-manager-cache: true'),
            @('another commit of an action', 'actions/checkout@3d3c42e5', 'actions/checkout@00000000'),
            @('another Node', 'node-version: 2', 'node-version: 1'),
            @('another tauri-driver', 'tauri-driver --version 2', 'tauri-driver --version 1'),
            @('a tauri-driver built without --locked', ' --locked --root', ' --root'),
            @('-Only', '-AllPlants', '-AllPlants -Only E1'),
            @('-O, a short form of -Only', '-AllPlants', '-AllPlants -O E1'),
            @('-Live', '-AllPlants', '-AllPlants -Live -MoneyList x'),
            @('-L, a short form of -Live', '-AllPlants', '-AllPlants -L'),
            @('answers from another folder', '-AllPlants', '-AllPlants -Recorded x'),
            @('the key''s variable', '    timeout-minutes: 40', "    timeout-minutes: 40`n    env:`n      GEMINI_API_KEY: x"),
            @('no -AllPlants', ' -AllPlants', ''),
            @('-AllPlants:$false', '-AllPlants', '-AllPlants:$false'),
            @('a driver that was not checked', '-EdgeDriver $env:LOOK_DRIVER', '-EdgeDriver "$env:EDGEWEBDRIVER\msedgedriver.exe"'),
            @('an exit code that is always 0', 'exit $LASTEXITCODE', 'exit 0'),
            @('a condition on the look''s step', '- name: Look at every ending', "- name: Look at every ending`n        if: github.ref == 'refs/heads/prelive'"))) {
        $bad = $text.Replace($k[1], $k[2])
        if ($bad -ceq $text) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-LookJob $ciYml.Replace($text, $bad) @(1))) { "self-test: the check misses $($k[0])" }
    }
}

# EL17: the older real-app tests after the look, with the look's programs; $ExitCodes are the script's results to try.
function Test-OlderTests([string]$Yaml, [int[]]$ExitCodes = @(0, 1)) {
    $all = @(Get-WorkflowSteps $Yaml)
    $old = @($all | Where-Object { $_.Text -match '(?m)^(?!\s*#).*p1\.6-e2e\.ps1' })
    if ($old.Count -ne 1 -or $old[0].Job -cne 'look') { return "the steps that run p1.6-e2e.ps1 are in '$(@($old | ForEach-Object { $_.Job }) -join ', ')', expected one in the look job" }
    $old = $old[0]
    $steps = @($all | Where-Object { $_.Job -eq 'look' })
    $look = @($steps | Where-Object { $_.Text -match 'end-look\.ps1' })
    if ($look.Count -ne 1) { return "$($look.Count) steps run end-look.ps1, expected one" }
    $look = $look[0]
    if ([array]::IndexOf($steps, $old) -le [array]::IndexOf($steps, $look)) { 'the older tests do not come after the look' }
    if ("$($old.Text)`n$((Get-WorkflowJobs $Yaml)['look'].Head)" -match '(?m)^\s+(- )?continue-on-error:') { 'the older tests or their job continue on an error' }
    foreach ($m in [regex]::Matches($old.Text, '(?i)\bsecrets\b|github\.token|\w*(TOKEN|API_?KEY)\b|(?m)^\s+(env|permissions):')) { "the older tests' step names $($m.Value.Trim())" }
    foreach ($k in @(@('success', $false, $true), @('failure', $false, $true), @('skipped', $false, $false), @('success', $true, $false), @('failure', $true, $false), @('cancelled', $true, $false), @('skipped', $true, $false))) {
        $vars = @{}
        if ($look.Id) { foreach ($n in @('outcome', 'conclusion')) { $vars["steps.$($look.Id).$n"] = $k[0] } }
        $label = "the look ended $($k[0])$(if ($k[1]) { ' in a cancelled run' })"
        try { $got = Test-ActionsIf $(if ($old.IfExpr) { $old.IfExpr } else { 'success()' }) $vars @{ success = ($k[0] -eq 'success' -and -not $k[1]); failure = (@('failure', 'skipped') -ccontains $k[0]); cancelled = $k[1] } }
        catch { return "the older tests' if: $($_.Exception.Message)" }
        if ($got -ne $k[2]) { "the older tests run=$got when $label, expected $($k[2])" }
    }
    $script = Get-StepScript $old
    if ([regex]::Matches($script, 'powershell\b').Count -ne 1) { "the older tests' step does not start powershell once" }
    $saved = $env:LOOK_DRIVER
    try {
        $env:LOOK_DRIVER = 'X:\chosen\msedgedriver.exe'
        foreach ($code in $ExitCodes) {
            $r = Invoke-LauncherStep $script 'RUNNER_TEMP' ([System.IO.Path]::GetTempPath()) $code
            if ($r.Code -ne $code) { "the older tests' step exits $($r.Code) when p1.6-e2e.ps1 exits $code" }
        }
        $want = @((Invoke-LauncherStep (Get-StepScript $look) 'RUNNER_TEMP' ([System.IO.Path]::GetTempPath()) 0).Args)
    }
    finally { [Environment]::SetEnvironmentVariable('LOOK_DRIVER', $saved, 'Process') }
    $a = @($r.Args)
    if (($a -join ' ') -notmatch '^-NoProfile -ExecutionPolicy Bypass -File scripts[\\/]tests[\\/]p1\.6-e2e\.ps1 ') { "the older tests' step runs powershell '$($a -join ' ')'" }
    $programs = @('-AppExe', '-StandIn', '-TauriDriver', '-EdgeDriver')
    foreach ($p in $programs) {
        $i = [array]::IndexOf($a, $p); $w = [array]::IndexOf($want, $p)
        if ($i -lt 0 -or $w -lt 0 -or $a[$i + 1] -cne $want[$w + 1]) { "the older tests' $p is not the look's" }
    }
    if ($a.Count -ne 5 + 2 * $programs.Count) { "the older tests run with more or less than the four programs: '$($a -join ' ')'" }
}

Test-Case -ScriptCase 'EL-T43 (static)' 'the older real-app tests run after the look, also when it failed but not when it was skipped or cancelled; the look''s own programs, every case, and a failure fails the job (EL17)' {
    Test-OlderTests $ciYml
    $old = @(Get-WorkflowSteps $ciYml | Where-Object { $_.Text -match '(?m)^(?!\s*#).*p1\.6-e2e\.ps1' })
    if ($old.Count -ne 1) { return }
    $text = ($old[0].Text -split "`n" | Where-Object { $_ -notmatch '^\s*#' }) -join "`n"
    $if = [regex]::Match($text, '(?m)^        if: .*$').Value
    $name = '- name: Run the older real-app tests'
    $first = '      - name: Look at every ending'
    $yaml = $ciYml.Replace("`r`n", "`n")
    foreach ($k in @(
            @('no step', $text, ''),
            @('no condition, so a failed look hides it', "$if`n", ''),
            @('always()', $if, '        if: always()'),
            @('!cancelled() alone', $if, '        if: ${{ !cancelled() }}'),
            @('only after a failed look', $if, '        if: failure()'),
            @('only after a look that passed', "!= 'skipped'", "== 'success'"),
            @('no !cancelled()', '!cancelled() && ', 'always() && '),
            @('a step that continues on an error', $name, "$name`n        continue-on-error: true"),
            @('a job that continues on an error', '    timeout-minutes: 40', "    timeout-minutes: 40`n    continue-on-error: true"),
            @('a look without its id', "        id: look`n", ''),
            @('an exit code that is always 0', 'exit $LASTEXITCODE', 'exit 0'),
            @('-Only', '-EdgeDriver $env:LOOK_DRIVER', '-EdgeDriver $env:LOOK_DRIVER -Only T-P1.6-01'),
            @('-O, a short form of -Only', '-EdgeDriver $env:LOOK_DRIVER', '-EdgeDriver $env:LOOK_DRIVER -O T-P1.6-01'),
            @('another app', '$out\svapna-app.exe', 'target\debug\svapna-app.exe'),
            @('another stand-in', '$out\stand-in.exe', '$out\other.exe'),
            @('another tauri-driver', '$out\driver\bin\tauri-driver.exe', 'tauri-driver.exe'),
            @('a driver that was not checked', '-EdgeDriver $env:LOOK_DRIVER', '-EdgeDriver "$env:EDGEWEBDRIVER\msedgedriver.exe"'),
            @('a secret', $name, "$name`n        env:`n          KEY: `${{ secrets.GEMINI }}"))) {
        $at = if ($text.Contains($k[1])) { $text } else { $ciJobs['look'].Text.Replace("`r`n", "`n") }
        $bad = $yaml.Replace($at, $at.Replace($k[1], $k[2]))
        if ($bad -ceq $yaml) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-OlderTests $bad @(1))) { "self-test: the check misses $($k[0])" }
    }
    $bad = $yaml.Replace($text, '').Replace($first, "$($text.TrimEnd())`n`n$first")
    $order = @(Test-OlderTests $bad @(1))
    if ($order.Count -ne 1 -or $order[0] -notmatch 'after the look') { "self-test: the older tests before the look give '$($order -join '; ')'" }
}

# Runs the step that chooses the driver with everything it reads replaced by $Case; returns the addresses it loaded, the files whose signature it read, what it wrote and its error.
function Invoke-DriverStep([string]$Script, [hashtable]$Case) {
    $log = @{ Urls = @(); Checked = @(); Out = @() }
    $err = ''
    $saved = @{}
    foreach ($n in @('EDGEWEBDRIVER', 'RUNNER_TEMP', 'GITHUB_ENV')) { $saved[$n] = [Environment]::GetEnvironmentVariable($n, 'Process') }
    try {
        $env:EDGEWEBDRIVER = Join-Path $env:SystemRoot 'look-own'
        $env:RUNNER_TEMP = Join-Path $env:SystemRoot 'look-temp'
        $env:GITHUB_ENV = 'look-env'
        & {
            Set-StrictMode -Off
            function Get-ItemProperty { param($Path) if ("$Path" -notlike 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') { throw "the step reads '$Path'" }; [pscustomobject]@{ pv = $Case.WebView2 } }
            function Test-Path { [bool]$Case.Own }
            function Get-Item { [pscustomobject]@{ VersionInfo = [pscustomobject]@{ ProductVersion = $Case.Own } } }
            function New-Item { }
            function Expand-Archive { }
            function Write-Host { }
            function Invoke-WebRequest { param([switch]$UseBasicParsing, $Uri, $OutFile) $log.Urls += "$Uri"; if ($Case['Offline']) { throw 'no network' } }
            function Get-AuthenticodeSignature { param($LiteralPath, $FilePath) $log.Checked += "$LiteralPath$FilePath"; [pscustomobject]@{ Status = $Case.Status; SignerCertificate = [pscustomobject]@{ Subject = $Case.Signer } } }
            function Out-File { param([switch]$Append, $Encoding, $FilePath) process { $log.Out += "${FilePath}: $_" } }
            . ([scriptblock]::Create($Script))
        } | Out-Null
    }
    catch { $err = $_.Exception.Message }
    finally { foreach ($n in $saved.Keys) { [Environment]::SetEnvironmentVariable($n, $saved[$n], 'Process') } }
    @{ Urls = @($log.Urls); Checked = @($log.Checked); Out = @($log.Out); Error = $err }
}

function Test-DriverStep([string]$Script) {
    $v = '159.0.4402.78'
    $ms = 'CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US'
    $own = Join-Path $env:SystemRoot 'look-own\msedgedriver.exe'
    $loaded = Join-Path $env:SystemRoot 'look-temp\edgedriver\files\msedgedriver.exe'
    $url = "https://msedgedriver.microsoft.com/$v/edgedriver_win64.zip"
    $rows = @(
        @('the machine''s driver fits', @{ WebView2 = $v; Own = $v; Status = 'Valid'; Signer = $ms }, '', $own),
        @('the machine''s driver is older', @{ WebView2 = $v; Own = '158.0.4000.1'; Status = 'Valid'; Signer = $ms }, $url, $loaded),
        @('the machine has no driver', @{ WebView2 = $v; Own = ''; Status = 'Valid'; Signer = $ms }, $url, $loaded),
        @('the download fails', @{ WebView2 = $v; Own = ''; Status = 'Valid'; Signer = $ms; Offline = $true }, $url, ''),
        @('no WebView2 version', @{ WebView2 = ''; Own = ''; Status = 'Valid'; Signer = $ms }, '', ''),
        @('a word for a version', @{ WebView2 = 'latest'; Own = ''; Status = 'Valid'; Signer = $ms }, '', ''),
        @('a version with a path', @{ WebView2 = "$v/x"; Own = ''; Status = 'Valid'; Signer = $ms }, '', '')
    )
    foreach ($s in @(
            @('not signed', 'NotSigned', ''), @('changed after signing', 'HashMismatch', $ms), @('not trusted', 'UnknownError', $ms),
            @('another company''s', 'Valid', 'CN=Evil, O=Evil, C=US'),
            @('a longer company name''s', 'Valid', 'CN=x, O=Microsoft Corporation Services, C=US'),
            @('Microsoft''s by the certificate''s name only', 'Valid', 'CN=Microsoft Corporation, O=Evil, C=US'))) {
        $rows += , @("the machine's driver is $($s[0])", @{ WebView2 = $v; Own = $v; Status = $s[1]; Signer = $s[2] }, '', '')
        $rows += , @("the downloaded driver is $($s[0])", @{ WebView2 = $v; Own = ''; Status = $s[1]; Signer = $s[2] }, $url, '')
    }
    foreach ($k in $rows) {
        $r = Invoke-DriverStep $Script $k[1]
        if (($r.Urls -join ', ') -cne $k[2]) { "$($k[0]): it loaded '$($r.Urls -join ', ')', expected '$($k[2])'" }
        $want = if ($k[3]) { "look-env: LOOK_DRIVER=$($k[3])" } else { '' }
        if (($r.Out -join ' | ') -cne $want) { "$($k[0]): it wrote '$($r.Out -join ' | ')', expected '$want'" }
        if ([bool]$r.Error -eq [bool]$k[3]) { "$($k[0]): it ended with the error '$($r.Error)'" }
        if ($k[3] -and ($r.Checked -join ', ') -cne $k[3]) { "$($k[0]): it read the signature of '$($r.Checked -join ', ')', not of the driver it chose" }
    }
}

Test-Case -ScriptCase 'EL-T41 (static)' 'the driver is the machine''s own when it fits WebView2, else that version from msedgedriver.microsoft.com, and either only with a valid signature of Microsoft Corporation (EL16)' {
    $steps = @(Get-WorkflowSteps $ciYml | Where-Object { $_.Job -eq 'look' })
    $find = @($steps | Where-Object { $_.Text -match 'LOOK_DRIVER=' })
    if ($find.Count -ne 1) { "$($find.Count) steps choose the driver, expected one"; return }
    $script = Get-StepScript $find[0]
    Test-DriverStep $script
    foreach ($s in $steps) {
        if ($s -eq $find[0]) { continue }
        if ($s.Text -match '(?i)msedgedriver|EDGEWEBDRIVER|https?://|Invoke-WebRequest|Invoke-RestMethod|Start-BitsTransfer|WebClient|\bcurl\b|\bwget\b') { "the step '$($s.Name)$($s.Uses)' names a driver or downloads something: $($Matches[0])" }
    }
    $check = [regex]::Match($script, '(?s)\$signature = .*?\{ throw .*?\}').Value
    $load = [regex]::Match($script, '(?sm)^\$driver = Join-Path.*?^\}').Value
    if (-not $check -or -not $load) { 'self-test: the signature check or the download was not found'; return }
    foreach ($k in @(
            @('no signature check', $check, ''),
            @('only Valid', $check, $check.Replace(' -or $signature.SignerCertificate.Subject -notmatch ''O=Microsoft Corporation,''', '')),
            @('only the company', $check, $check.Replace('$signature.Status -ne ''Valid'' -or ', '')),
            @('the certificate''s name for the company', $check, $check.Replace('O=Microsoft Corporation,', 'Microsoft Corporation')),
            @('the check before the download', "$load`n$check", "`$driver = Join-Path `"`$env:EDGEWEBDRIVER`" 'msedgedriver.exe'`n$check`n$load"),
            @('another address', 'https://msedgedriver.microsoft.com/', 'https://msedgedriver.example.invalid/'),
            @('plain http', 'https://', 'http://'),
            @('a fixed version', 'microsoft.com/$version/', 'microsoft.com/158.0.4000.1/'),
            @('any version text', 'if ($version -notmatch', 'if ($false -and $version -notmatch'),
            @('the machine''s driver whatever its version', ' -or (Get-Item -LiteralPath $driver).VersionInfo.ProductVersion -ne $version', ''))) {
        $bad = $script.Replace($k[1], $k[2])
        if ($bad -ceq $script) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-DriverStep $bad)) { "self-test: the check misses $($k[0])" }
    }
}

$hklmRx = '(?i)\bHKLM(:|[\\/])|HKEY_LOCAL_MACHINE|\bLocalMachine\b'
$hklmWriters = '^(?i)(((New|Set|Remove|Clear|Rename|Copy|Move)-Item(Property)?)|Set-Acl|New-PSDrive|(Set|Push)-Location|Set-ExecutionPolicy|ni|si|sp|ri|rp|cli|clp|rni|ren|rnp|cpi|cp|copy|cpp|mi|mv|move|mp|del|erase|rd|rm|rmdir|md|mkdir|cd|chdir|sl|pushd|ndr|mount)$'
$hklmShells = '^(?i)(cmd|powershell|pwsh|regedit|Start-Process|saps|start|Invoke-Expression|iex)$'

# EL16: each place where PowerShell text writes under HKLM, following the path through variables, loops, pipelines and the text's own functions.
function Get-HklmWrites([string]$Text) {
    if ($Text -notmatch "$hklmRx|\bsetx\b|SetEnvironmentVariable") { return }
    $ns = 'System.Management.Automation.Language.'
    $ast = [System.Management.Automation.Language.Parser]::ParseInput($Text, [ref]$null, [ref]$null)
    $uses = @{}
    $functions = @{}
    $queue = New-Object System.Collections.Queue
    $found = [ordered]@{}
    $say = { param($n) $found["line $($n.Extent.StartLineNumber): $((($n.Extent.Text -split "`r?`n")[0]).Trim())"] = $true }
    $nodes = $ast.FindAll({ param($a) $a -is [System.Management.Automation.Language.VariableExpressionAst] -or $a -is [System.Management.Automation.Language.StringConstantExpressionAst] -or $a -is [System.Management.Automation.Language.ExpandableStringExpressionAst] -or $a -is [System.Management.Automation.Language.FunctionDefinitionAst] -or $a -is [System.Management.Automation.Language.CommandAst] -or $a -is [System.Management.Automation.Language.InvokeMemberExpressionAst] }, $true)
    foreach ($n in $nodes) {
        switch ($n.GetType().FullName) {
            "${ns}VariableExpressionAst" { $v = $n.VariablePath.UserPath -replace '^\w+:', ''; if (-not $uses.ContainsKey($v)) { $uses[$v] = New-Object System.Collections.Generic.List[object] }; $uses[$v].Add($n) }
            "${ns}FunctionDefinitionAst" { $functions[$n.Name] = $n }
            "${ns}CommandAst" { if ("$($n.GetCommandName())" -match '(?i)(^|[\\/])setx(\.exe)?$' -and $n.Extent.Text -match '(?i)\s[/-]m\b') { & $say $n } }
            "${ns}InvokeMemberExpressionAst" { if ($n.Member.Extent.Text -match 'SetEnvironmentVariable' -and @($n.Arguments).Count -ge 3 -and $n.Arguments[2].Extent.Text -match '(?i)Machine') { & $say $n } }
            default { if ($n.Extent.Text -match $hklmRx) { $queue.Enqueue($n) } }
        }
    }
    $tainted = @{}
    $taint = {
        param([string]$Name, $Scope)
        $key = "$Name|$($Scope.Extent.StartOffset)|$($Scope.Extent.EndOffset)"
        if ($tainted.ContainsKey($key) -or -not $uses.ContainsKey($Name)) { return }
        $tainted[$key] = $true
        foreach ($u in $uses[$Name]) { if ($u.Extent.StartOffset -ge $Scope.Extent.StartOffset -and $u.Extent.EndOffset -le $Scope.Extent.EndOffset) { $queue.Enqueue($u) } }
    }
    $scopeOf = { param($n) $q = $n.Parent; while ($q.Parent -and $q -isnot [System.Management.Automation.Language.ScriptBlockAst]) { $q = $q.Parent }; $q }
    $command = {
        param($c)
        $name = "$($c.GetCommandName())"
        $leaf = ($name -split '[\\/]')[-1] -replace '(?i)\.exe$', ''
        if ($leaf -match $hklmWriters -or $leaf -match $hklmShells) { & $say $c }
        elseif (-not $name -and $c.Extent.Text -match '(?i)\s[''"]?(add|delete|import|restore|load|unload|copy)\b|\b(New|Set|Remove|Clear|Rename|Copy|Move)-Item') { & $say $c }
        elseif ($leaf -eq 'reg' -and $c.Extent.Text -notmatch '(?i)^\S+\s+(query|export|compare)\s') { & $say $c }
        if ($functions.ContainsKey($name)) {
            $f = $functions[$name]
            $ps = @($f.Parameters) + @(if ($f.Body.ParamBlock) { $f.Body.ParamBlock.Parameters })
            foreach ($p in $ps) { if ($p) { & $taint $p.Name.VariablePath.UserPath $f.Body } }
            & $taint 'args' $f.Body
        }
    }
    while ($queue.Count -gt 0) {
        $n = $queue.Dequeue()
        $p = $n
        while ($p.Parent -and $p -isnot [System.Management.Automation.Language.ScriptBlockAst]) {
            $prev = $p
            $p = $p.Parent
            if ($p -is [System.Management.Automation.Language.CommandAst]) { & $command $p }
            elseif ($p -is [System.Management.Automation.Language.PipelineAst] -and $p.PipelineElements.Count -gt 1) {
                $after = $false
                foreach ($e in $p.PipelineElements) {
                    if ($after -and $e -is [System.Management.Automation.Language.CommandAst]) { & $command $e; & $taint '_' $e; & $taint 'PSItem' $e }
                    if ($e -eq $prev) { $after = $true }
                }
            }
            elseif ($p -is [System.Management.Automation.Language.InvokeMemberExpressionAst]) {
                $m = $p.Member.Extent.Text
                if ($m -match '(?i)^(SetValue|CreateSubKey|DeleteSubKey|DeleteSubKeyTree|DeleteValue|SetAccessControl)$' -or ($m -match '(?i)^OpenSubKey$' -and @($p.Arguments).Count -gt 1 -and $p.Arguments[1].Extent.Text -match '(?i)true|Write')) { & $say $p }
            }
            elseif ($p -is [System.Management.Automation.Language.AssignmentStatementAst] -and $prev -eq $p.Right) {
                foreach ($v in $p.Left.FindAll({ param($a) $a -is [System.Management.Automation.Language.VariableExpressionAst] }, $true)) { & $taint ($v.VariablePath.UserPath -replace '^\w+:', '') $(if ($v.VariablePath.UserPath -match '^(script|global):') { $ast } else { & $scopeOf $p }) }
            }
            elseif ($p -is [System.Management.Automation.Language.ForEachStatementAst] -and $prev -eq $p.Condition) { & $taint $p.Variable.VariablePath.UserPath (& $scopeOf $p) }
            elseif ($p -is [System.Management.Automation.Language.ParameterAst]) { & $taint $p.Name.VariablePath.UserPath (& $scopeOf $p) }
        }
    }
    @($found.Keys)
}

function Test-ScriptHklm([string]$Rel, [string]$Text) {
    if ($Rel -match '(?i)\.(ps1|psm1|psd1)$') { foreach ($w in @(Get-HklmWrites $Text)) { "$Rel writes under HKLM: $w (EL16)" } }
    elseif ($Text -match $hklmRx) { "$Rel names HKLM; only a PowerShell file may, to read it (EL16)" }
}

# The one step that may write there, its guard run alone for each kind of machine, and the value it writes.
function Test-PolicyStep([string]$Yaml) {
    $writers = @(foreach ($s in @(Get-WorkflowSteps $Yaml)) {
            $script = Get-StepScript $s
            if (-not $script) { $script = [regex]::Match($s.Text, '(?m)^\s+run:\s*(.+)$').Groups[1].Value }
            if (@(Get-HklmWrites $script).Count -gt 0 -or ($s.Text -notmatch '(?m)^\s+shell:\s*powershell\s*$' -and $s.Text -match $hklmRx)) { , @($s, $script) }
        })
    if ($writers.Count -ne 1 -or $writers[0][0].Job -ne 'look') { return "the steps that write under HKLM are '$(@($writers | ForEach-Object { "$($_[0].Job): $($_[0].Name)" }) -join ', ')', expected one, in look" }
    $script = $writers[0][1]
    $statements = @([System.Management.Automation.Language.Parser]::ParseInput($script, [ref]$null, [ref]$null).EndBlock.Statements)
    $first = -1
    for ($i = 0; $i -lt $statements.Count -and $first -lt 0; $i++) { if (@(Get-HklmWrites (@($statements[0..$i] | ForEach-Object { $_.Extent.Text }) -join "`n")).Count -gt 0) { $first = $i } }
    $guards = @($statements | Select-Object -First $first | Where-Object { $_ -is [System.Management.Automation.Language.IfStatementAst] -and $_.Extent.Text -match 'RUNNER_ENVIRONMENT' })
    if ($guards.Count -ne 1) { return 'no single guard on RUNNER_ENVIRONMENT stands before the first write under HKLM' }
    $saved = $env:RUNNER_ENVIRONMENT
    try {
        foreach ($k in @(@('github-hosted', $false), @('self-hosted', $true), @('other', $true), @('', $true))) {
            $env:RUNNER_ENVIRONMENT = $k[0]
            $stopped = $false
            try { & ([scriptblock]::Create($guards[0].Extent.Text)) | Out-Null } catch { $stopped = $true }
            if ($stopped -ne $k[1]) { "the guard stops=$stopped when RUNNER_ENVIRONMENT is '$($k[0])', expected $($k[1])" }
        }
    }
    finally { [Environment]::SetEnvironmentVariable('RUNNER_ENVIRONMENT', $saved, 'Process') }
    $paths = @([regex]::Matches($script, 'HKLM:[^''"]*') | ForEach-Object { $_.Value })
    if (($paths -join ', ') -cne 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments') { "the step names '$($paths -join ', ')'" }
    $values = @([regex]::Matches($script, 'New-ItemProperty\b.*') | ForEach-Object { $_.Value })
    if ($values.Count -ne 1 -or $values[0] -notmatch '-Name ''svapna-app\.exe'' -Value ''--remote-debugging-port=0''(\s|$)') { "the step sets '$($values -join ' | ')', expected svapna-app.exe with --remote-debugging-port=0 alone" }
}

Test-Case -ScriptCase 'EL-T42 (static)' 'no script under scripts/ writes under HKLM; the workflow sets the one WebView2 policy value, only on a machine GitHub hosts (EL16)' {
    $dir = Join-Path $root 'scripts'
    foreach ($f in @(Get-ChildItem -LiteralPath $dir -Recurse -File -Force)) {
        $rel = $f.FullName.Substring($dir.Length + 1).Replace('\', '/')
        if ($rel -match '(^|/)node_modules/') { continue }
        Test-ScriptHklm "scripts/$rel" ([System.IO.File]::ReadAllText($f.FullName))
    }
    $h = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
    foreach ($k in @(
            @('New-Item with the path', "New-Item -Force -Path '$h' | Out-Null"),
            @('the policy value through a variable', "`$key = '$h'`nNew-ItemProperty -Force -Path `$key -Name 'svapna-app.exe' -Value 'x' | Out-Null"),
            @('a variable of a variable', "`$a = '$h'`n`$b = `"`$a\x`"`nif (`$true) { Set-ItemProperty -Path `$b -Name x -Value 1 }"),
            @('a loop', "foreach (`$k in @('HKCU:\x', 'HKLM:\x')) { Remove-Item -LiteralPath `$k }"),
            @('a pipeline', "'HKLM:\x' | ForEach-Object { New-Item -Path `$_ }"),
            @('a pipeline straight into the cmdlet', "Get-Item 'HKLM:\x' | Remove-ItemProperty -Name y"),
            @('a function of the script', "function Set-It([string]`$Where) { New-Item -Path `$Where }`nSet-It 'HKLM:\x'"),
            @('a default value', "param([string]`$Key = 'HKLM:\x')`nSet-ItemProperty -Path `$Key -Name a -Value b"),
            @('a member of a table', "`$t = @{ Path = 'HKLM:\x' }`nNew-Item @t"),
            @('an alias', "sp 'HKLM:\x' a b"),
            @('the long name', "New-Item 'Registry::HKEY_LOCAL_MACHINE\SOFTWARE\x'"),
            @('a location there', "Set-Location HKLM:\SOFTWARE`nNew-Item x"),
            @('reg add', 'reg add HKLM\SOFTWARE\x /v a /d b /f'),
            @('reg.exe by its path', '& "$env:SystemRoot\System32\reg.exe" delete HKLM\SOFTWARE\x /f'),
            @('reg named by a variable', "& `$reg add 'HKLM\SOFTWARE\x' /f"),
            @('reg with a list', "`$a = @('add', 'HKLM\x')`nreg @a"),
            @('cmd', 'cmd /c "reg add HKLM\SOFTWARE\x /f"'),
            @('an elevated powershell', "Start-Process powershell -Verb RunAs -ArgumentList `"New-Item HKLM:\x`""),
            @('.NET SetValue', "[Microsoft.Win32.Registry]::SetValue('HKEY_LOCAL_MACHINE\SOFTWARE\x', 'a', 'b')"),
            @('.NET CreateSubKey', "[Microsoft.Win32.Registry]::LocalMachine.CreateSubKey('x')"),
            @('.NET through a variable', "`$k = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('x', `$true)`n`$k.DeleteValue('a')"),
            @('a variable for the whole machine', "[Environment]::SetEnvironmentVariable('A', 'b', 'Machine')"),
            @('setx /M', 'setx A b /M'))) {
        if (-not (Test-ScriptHklm 'scripts/x.ps1' $k[1])) { "self-test: the check misses $($k[0])" }
    }
    foreach ($k in @(
            @('a read', "`$v = (Get-ItemProperty '$h').pv`nif (`$v) { Set-Content -LiteralPath out.txt -Value 'x' }"),
            @('Test-Path in a loop', "foreach (`$k in @('HKLM:\x')) { Test-Path -LiteralPath `$k }"),
            @('reg query', 'reg query HKLM\SOFTWARE\x'),
            @('.NET GetValue', "[Microsoft.Win32.Registry]::GetValue('HKEY_LOCAL_MACHINE\x', 'a', `$null)"),
            @('a write under HKCU beside a read', "function Get-It { `$k = 'HKLM:\x'; Test-Path `$k }`nfunction Set-It { `$k = 'HKCU:\x'; New-Item `$k }"),
            @('a variable for this process', "[Environment]::SetEnvironmentVariable('A', 'b', 'Process')"))) {
        $e = Test-ScriptHklm 'scripts/x.ps1' $k[1]
        if ($e) { "self-test: the check refuses $($k[0]): $e" }
    }
    if (-not (Test-ScriptHklm 'scripts/x.cmd' 'reg add HKLM\SOFTWARE\x')) { 'self-test: the check misses a .cmd file' }

    Test-PolicyStep $ciYml
    $guard = [regex]::Match($ciYml, '(?m)^ +if \(\$env:RUNNER_ENVIRONMENT .*\n').Value
    $write = [regex]::Match($ciYml, '(?m)^ +New-Item -Force -Path \$key .*\n').Value
    if (-not $guard -or -not $write) { 'self-test: the guard or the write was not found'; return }
    foreach ($k in @(
            @('no guard', $guard, ''),
            @('a guard that only prints', $guard, $guard.Replace('throw', 'Write-Verbose')),
            @('a guard that also lets a self-hosted machine through', $guard, $guard.Replace("-ne 'github-hosted'", "-notlike '*-hosted'")),
            @('a write before the guard', $guard, "          New-Item -Force -Path 'HKLM:\SOFTWARE\Policies\x' | Out-Null`n$guard"),
            @('another value', '--remote-debugging-port=0', '--remote-debugging-port=0 --no-sandbox'),
            @('every app', "-Name 'svapna-app.exe'", "-Name '*'"),
            @('a second write in the machine job', "      - name: Find the pnpm store`n", "      - name: Second`n        shell: powershell`n        run: |`n          New-Item 'HKLM:\SOFTWARE\x'`n`n      - name: Find the pnpm store`n"),
            @('a second write through cmd', "      - name: Find the pnpm store`n", "      - name: Second`n        shell: cmd`n        run: reg add HKLM\SOFTWARE\x /f`n`n      - name: Find the pnpm store`n"))) {
        $y = $ciYml.Replace($k[1], $k[2])
        if ($y -ceq $ciYml) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not (Test-PolicyStep $y)) { "self-test: the check misses $($k[0])" }
    }
}

# --- The end look's live mode, the script's half: the cases EL-T29, EL-T34, EL-T35 and EL-T39 of docs/specs/end-look-tests.md. Parts of the scripts run with stand-ins; nothing here starts the live mode.
$lookText = Read-Text 'scripts/tests/end-look.ps1'
$lookLib = Read-Text 'scripts/tests/e2e-lib.ps1'

function Get-LookCode([string]$Text) {
    $ast = [System.Management.Automation.Language.Parser]::ParseInput($Text, [ref]$null, [ref]$null)
    $functions = @{}
    $top = @(foreach ($s in $ast.EndBlock.Statements) { if ($s -is [System.Management.Automation.Language.FunctionDefinitionAst]) { $functions[$s.Name] = $s } else { $s } })
    @{ Ast = $ast; Functions = $functions; Top = $top }
}

# Runs $Body as a script file of its own with these variables, and puts the environment back; returns its exit code, what it printed and the key's variable as it left it.
function Invoke-LookPart([string]$Body, [hashtable]$Vars = @{}) {
    $file = Join-Path ([System.IO.Path]::GetTempPath()) "svapna-look-part-$([guid]::NewGuid().ToString('N')).ps1"
    $names = @('GEMINI_API_KEY', 'CI', 'SVAPNA_TEST_MARKS')
    $saved = @{}
    foreach ($n in $names) { $saved[$n] = [Environment]::GetEnvironmentVariable($n, 'Process') }
    try {
        foreach ($n in $names) { [Environment]::SetEnvironmentVariable($n, $(if ($Vars.ContainsKey($n)) { $Vars[$n] } else { $null }), 'Process') }
        [System.IO.File]::WriteAllText($file, $Body, (New-Object System.Text.UTF8Encoding $true))
        $global:LASTEXITCODE = 0
        $out = @(& $file 6>&1 | ForEach-Object { "$_" })
        @{ Code = $LASTEXITCODE; Out = $out; Key = [Environment]::GetEnvironmentVariable('GEMINI_API_KEY', 'Process') }
    }
    finally {
        foreach ($n in $names) { [Environment]::SetEnvironmentVariable($n, $saved[$n], 'Process') }
        Remove-Item -LiteralPath $file -ErrorAction SilentlyContinue
    }
}

Test-Case -ScriptCase 'T-POL1-22, EL-T21' 'the model can''t be reached: what the message says and press a button are both right; the quota is used up: only what the message says' {
    $table = @((Get-LookCode $lookText).Top | Where-Object { $_.Extent.Text.StartsWith('$answers = @{') })
    if ($table.Count -ne 1) { 'end-look.ps1 has no single table of right answers'; return }
    . ([scriptblock]::Create($table[0].Extent.Text))
    $tmp = New-TempDir 'look-judge'
    try {
        $given = Join-Path $tmp 'given.json'
        foreach ($k in @(@('E8a', 'N7', 0), @('E8a', 'N8', 0), @('E8a', 'N1', 1), @('E8a', 'N2', 1), @('E8a', 'N9', 1), @('E8b', 'N7', 0), @('E8b', 'N8', 1))) {
            $right = @($answers[$k[0]] | ForEach-Object { "`"$_`"" }) -join ','
            [System.IO.File]::WriteAllText((Join-Path $tmp 'truth.json'), "[{`"picture`":`"abc`",`"ending`":`"$($k[0])`",`"plant`":null,`"answers`":[$right]}]")
            [System.IO.File]::WriteAllText($given, "[{`"picture`":`"abc`",`"what`":`"H6`",`"where`":`"W5`",`"needs`":`"$($k[1])`"}]")
            $global:LASTEXITCODE = 0
            $out = @(& (Join-Path $root 'scripts/tests/end-look.ps1') -Judge $given -Truth $tmp 6>&1 | ForEach-Object { "$_" }) -join ' '
            if ($LASTEXITCODE -ne $k[2]) { "$($k[1]) for $($k[0]) exits $LASTEXITCODE, not $($k[2]): $out" }
            if ($k[2] -and ($out -notmatch $k[0] -or $out -notmatch "needs is .*the answer was $($k[1])")) { "$($k[1]) for $($k[0]) isn't named: $out" }
        }
    }
    finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}

function Test-LookKey([string]$Text) {
    $variable = [System.Management.Automation.Language.VariableExpressionAst]
    $command = [System.Management.Automation.Language.CommandAst]
    $c = Get-LookCode $Text
    $take = -1; $drop = -1; $lib = -1
    for ($i = 0; $i -lt $c.Top.Count; $i++) {
        $t = $c.Top[$i].Extent.Text
        if ($t -cmatch '^\$key\s*=.*\$env:GEMINI_API_KEY') { $take = $i }
        if ($t -cmatch '^Remove-Item Env:GEMINI_API_KEY(\s|$)') { $drop = $i }
        if ($lib -lt 0 -and $t -cmatch '^\. .*e2e-lib\.ps1') { $lib = $i }
    }
    if ($take -lt 0 -or $drop -lt $take -or $lib -lt $drop) { return "the key is not read (statement $take), taken out of the environment ($drop) and only then the library loaded ($lib)" }
    $calm = @('Set-StrictMode', 'Stop-Look', 'Test-Path', 'Get-Content', 'ConvertFrom-Json', 'ForEach-Object', 'Where-Object', 'Write-Host', 'Join-Path', 'Remove-Item')
    $early = @()
    foreach ($s in @($c.Top[0..($lib - 1)])) {
        foreach ($n in @($s.FindAll({ param($a) $a -is $command -or ($a -is [System.Management.Automation.Language.InvokeMemberExpressionAst] -and "$($a.Member)" -eq 'Start') }, $true))) {
            if ($n -isnot $command -or "$($n.InvocationOperator)" -ne 'Unknown' -or $calm -notcontains $n.GetCommandName()) { $early += "line $($n.Extent.StartLineNumber) runs '$($n.Extent.Text)' while the key may still be in the environment" }
        }
    }
    foreach ($n in @($c.Ast.FindAll({ param($a) $a -is $variable -and $a.VariablePath.UserPath -match '(^|:)key$' }, $true))) {
        $p = $n.Parent
        $ok = ($c.Top[$take].Extent.StartOffset -eq $n.Extent.StartOffset) -or ($n.Extent.StartOffset -ge $c.Top[$drop].Extent.EndOffset -and $n.Extent.EndOffset -le $c.Top[$lib].Extent.StartOffset -and $p -is [System.Management.Automation.Language.UnaryExpressionAst])
        if ($p -is $command) {
            $at = [array]::IndexOf(@($p.CommandElements | ForEach-Object { $_.Extent.StartOffset }), $n.Extent.StartOffset)
            $ok = ($p.GetCommandName() -ceq 'Start-DaemonWithInput' -and $at -eq 3) -or ($p.GetCommandName() -ceq 'Find-Text' -and $at -eq 2)
        }
        if (-not $ok) { "line $($n.Extent.StartLineNumber) uses the key: '$($p.Extent.Text)'" }
    }
    foreach ($m in [regex]::Matches($Text, 'GEMINI_API_KEY')) {
        $in = @(@($take, $drop) | Where-Object { $m.Index -ge $c.Top[$_].Extent.StartOffset -and $m.Index -lt $c.Top[$_].Extent.EndOffset })
        $said = @($c.Ast.FindAll({ param($a) $a -is $command -and $a.GetCommandName() -ceq 'Stop-Look' }, $true) | Where-Object { $m.Index -ge $_.Extent.StartOffset -and $m.Index -lt $_.Extent.EndOffset })
        if ($in.Count -eq 0 -and $said.Count -eq 0) { "the key's variable is named again at character $($m.Index)" }
    }
    if ($early.Count) { return $early }
    $part = @($c.Functions['Stop-Look'].Extent.Text) + @($c.Top[$take..($lib - 1)] | ForEach-Object { $_.Extent.Text }) + 'Write-Host "PASSED ON [$key]"'
    foreach ($k in @(
            @('-Live with CI set and a key', $true, @{ CI = 'true'; GEMINI_API_KEY = 'CANARY-look' }, 'CI set'),
            @('-Live with CI set, no key', $true, @{ CI = '1' }, 'CI set'),
            @('-Live without a key', $true, @{}, 'needs the key'),
            @('-Live with spaces for a key', $true, @{ GEMINI_API_KEY = '  ' }, 'needs the key'),
            @('-Live with a key', $true, @{ GEMINI_API_KEY = ' CANARY-look ' }, ''),
            @('no -Live, a key', $false, @{ GEMINI_API_KEY = 'CANARY-look' }, ''),
            @('no -Live, a key, CI set', $false, @{ CI = 'true'; GEMINI_API_KEY = 'CANARY-look' }, ''),
            @('no -Live, no key', $false, @{}, ''))) {
        $r = Invoke-LookPart ((@("`$ErrorActionPreference = 'Stop'", "`$Live = `$$($k[1])") + $part) -join "`n") $k[2]
        $out = $r.Out -join "`n"
        if ($r.Key) { "$($k[0]): the key is still in the environment" }
        if ($k[3] -and ($r.Code -ne 1 -or -not $out.Contains($k[3]) -or $out.Contains('PASSED ON'))) { "$($k[0]): exit code $($r.Code), '$($out.Replace('CANARY-look', '<the key>'))', expected a refusal that says '$($k[3])'" }
        if ($k[3] -and $out.Contains('CANARY-look')) { "$($k[0]): the refusal shows the key" }
        if (-not $k[3]) {
            $want = if ($k[2].ContainsKey('GEMINI_API_KEY')) { 'PASSED ON [CANARY-look]' } else { 'PASSED ON []' }
            if ($r.Code -ne 0 -or $out -cne $want) { "$($k[0]): it was refused or lost the key (exit code $($r.Code))" }
        }
    }
}

# The library writes the key to the daemon's standard input and nowhere else.
function Test-LookInput([string]$Lib) {
    if ($Lib -match 'GEMINI_API_KEY') { 'e2e-lib.ps1 names the key''s variable' }
    $f = (Get-LookCode $Lib).Functions['Start-DaemonWithInput']
    if ($null -eq $f) { return 'e2e-lib.ps1 has no Start-DaemonWithInput' }
    if ($f.Extent.Text -notmatch '^function Start-DaemonWithInput\(\$Run, \[hashtable\]\$More, \[string\]\$Line\)') { return 'Start-DaemonWithInput takes other parameters' }
    $uses = @($f.Body.FindAll({ param($a) $a -is [System.Management.Automation.Language.VariableExpressionAst] -and $a.VariablePath.UserPath -match '(^|:)(Line|PSBoundParameters|args)$' }, $true) | ForEach-Object { $_.Parent.Extent.Text })
    if (($uses -join ' | ') -cne '$p.StandardInput.WriteLine($Line)') { "Start-DaemonWithInput uses its line in '$($uses -join ' | ')', expected the daemon's standard input alone" }
}

Test-Case -ScriptCase 'EL-T29, EL-T35 (static)' 'the key leaves the script''s environment before anything starts and goes only to the live daemon''s standard input; -Live refuses with CI set or without a key (EL12)' {
    Test-LookKey $lookText
    Test-LookInput $lookLib
    foreach ($k in @(
            @('a key that stays', 'Remove-Item Env:GEMINI_API_KEY', 'Remove-Item Env:GEMINI_API_KEYS'),
            @('a process before the key is gone', '$key = "$env:GEMINI_API_KEY"', "Start-Process notepad`n`$key = `"`$env:GEMINI_API_KEY`""),
            @('a call by & before it', '$key = "$env:GEMINI_API_KEY"', "& git status`n`$key = `"`$env:GEMINI_API_KEY`""),
            @('the key as a variable of the daemon', '@{ SVAPNA_TEST_LIVE = $file }', '@{ SVAPNA_TEST_LIVE = $file; SVAPNA_TEST_KEY = $key }'),
            @('the key in the environment again', "`$began = Get-Date", "`$began = Get-Date`n`$env:SVAPNA_TEST_KEY = `$key"),
            @('the key printed', "`$began = Get-Date", "`$began = Get-Date`nWrite-Host `"with `$key`""),
            @('the variable read again', "`$began = Get-Date", "`$began = Get-Date`n`$again = `$env:GEMINI_API_KEY"),
            @('-Live on CI', '$Live -and $env:CI)', '$Live -and $env:CI -eq ''yes'')'),
            @('-Live without a key', '$Live -and -not $key', '$Live -and -not $key -and $env:CI'))) {
        $bad = $lookText.Replace($k[1], $k[2])
        if ($bad -ceq $lookText) { "self-test: the sample '$($k[0])' changed nothing"; continue }
        if (@(Test-LookKey $bad).Count -eq 0) { "self-test: the check misses $($k[0])" }
    }
    foreach ($k in @(
            @('a variable', '$p.StandardInput.WriteLine($Line)', "`$psi.EnvironmentVariables['X'] = `$Line; `$p.StandardInput.WriteLine(`$Line)"),
            @('an argument', '$p.StandardInput.WriteLine($Line)', "`$psi.Arguments = `$Line; `$p.StandardInput.WriteLine(`$Line)"))) {
        $bad = $lookLib.Replace($k[1], $k[2])
        if ($bad -ceq $lookLib -or @(Test-LookInput $bad).Count -eq 0) { "self-test: the check misses the key as $($k[0])" }
    }
}

Test-Case -ScriptCase 'EL-T35 search (static)' 'the search finds the key in a file as UTF-8, as UTF-16 and inside a longer line, says which file and not the key, and fails on a file it can''t read (EL12, Q11)' {
    $f = (Get-LookCode $lookLib).Functions['Find-Text']
    if ($null -eq $f) { return 'e2e-lib.ps1 has no Find-Text' }
    . ([scriptblock]::Create($f.Extent.Text))
    $dir = Join-Path ([System.IO.Path]::GetTempPath()) "svapna-look-find-$([guid]::NewGuid().ToString('N'))"
    $utf8 = New-Object System.Text.UTF8Encoding $false
    $canary = 'CANARY-look'
    $rows = @(
        @('alone', $utf8.GetBytes($canary)), @('inside a line', $utf8.GetBytes("{`"a`":`"x$canary-y`"}`n")),
        @('as UTF-16', [System.Text.Encoding]::Unicode.GetBytes("a $canary b")), @('as UTF-16 after a mark', [byte[]](@(0xFF, 0xFE) + [System.Text.Encoding]::Unicode.GetBytes($canary))),
        @('as UTF-16 after an odd number of bytes', [byte[]](@(0x01) + [System.Text.Encoding]::Unicode.GetBytes($canary))),
        @('after bytes that are no text', [byte[]](@(0xFF, 0x00, 0xC3) + $utf8.GetBytes($canary)))
    )
    try {
        New-Item -ItemType Directory -Path (Join-Path $dir 'a\.b') | Out-Null
        $file = Join-Path $dir 'a\.b\file.log'
        foreach ($k in $rows) {
            [System.IO.File]::WriteAllBytes($file, $k[1])
            (Get-Item -LiteralPath $file).Attributes = 'Hidden'
            $got = @(Find-Text @($dir) $canary)
            if ($got.Count -ne 1 -or -not $got[0].Contains($file) -or $got[0].Contains($canary)) { "the key $($k[0]): the search says '$(($got -join ' | ').Replace($canary, '<the key>'))'" }
            Remove-Item -LiteralPath $file -Force
        }
        [System.IO.File]::WriteAllText($file, 'CANARY-loo k')
        if (@(Find-Text @($dir) $canary).Count) { 'the search finds a key that is not there' }
        $held = [System.IO.File]::Open($file, 'Open', 'Read', 'None')
        try { if (@(Find-Text @($dir) $canary | Where-Object { $_.Contains($file) }).Count -ne 1) { 'a file that can''t be read is passed over' } } finally { $held.Dispose() }
    }
    finally { Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

# Runs Invoke-Live with every task answered by $Plan (id -> why it stopped, cut, how it ended, whether the key turns up); returns what started, what the saved folder holds, and what it printed.
function Invoke-LookLive($Code, [hashtable]$Plan) {
    $dir = Join-Path ([System.IO.Path]::GetTempPath()) "svapna-look-live-$([guid]::NewGuid().ToString('N'))"
    New-Item -ItemType Directory -Path (Join-Path $dir 'recorded') | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $dir 'money') | Out-Null
    $ids = @('explain-1', 'explain-2', 'explain-3', 'explain-4', 'explain-5', 'change', 'question')
    foreach ($id in $ids) { [System.IO.File]::WriteAllText((Join-Path $dir "recorded\$id.json"), 'old') }
    $tasks = @($Code.Top | Where-Object { $_.Extent.Text -cmatch '^\$tasks\s*=' })
    if ($tasks.Count -ne 1) { throw 'end-look.ps1 has no single list of tasks' }
    $body = @"
`$ErrorActionPreference = 'Stop'
`$dir = '$($dir.Replace("'", "''"))'
`$script:tempRoot = `$dir; `$Recorded = "`$dir\recorded"; `$MoneyList = "`$dir\money\spend.jsonl"; `$key = 'CANARY-look'; `$lookJs = ''
`$plan = '$((ConvertTo-Json $Plan -Depth 5 -Compress).Replace("'", "''"))' | ConvertFrom-Json
function Get-Plan([string]`$What) { `$t = `$plan.PSObject.Properties[`$script:now]; if (`$t -and `$t.Value.PSObject.Properties[`$What]) { `$t.Value.`$What } }
function New-Letters { 'abcd' }
function New-Run { `$h = "`$dir\run-`$([guid]::NewGuid().ToString('N'))"; New-Item -ItemType Directory -Path `$h | Out-Null; @{ Base = `$h; H = `$h; F = `$h } }
foreach (`$n in @('New-Project', 'Set-Marks', 'Wait-Settled', 'Stop-App', 'Get-AppProcesses', 'Stop-Process', 'Start-Sleep', 'Stop-Run')) { Set-Item "function:`$n" { } }
function Start-LiveDaemon(`$Run, [string]`$RunId, [string]`$Task) { `$script:now = `$Task; [System.IO.File]::AppendAllText("`$dir\started.txt", "`$Task ") }
function Open-Task(`$Run, `$T) {
    [System.IO.File]::WriteAllText("`$(`$Run.H)\live-answers.json", (@{ cutByLimit = [bool](Get-Plan 'cut'); replies = @(); task = `$T.Id } | ConvertTo-Json -Compress))
    if (Get-Plan 'why') { [System.IO.File]::WriteAllText("`$(`$Run.H)\live-stop.txt", (Get-Plan 'why')) }
}
function Get-Ended { `$e = Get-Plan 'ended'; if (`$e) { `$e } else { 'finished' } }
function Exec { 'ok' }
function Get-LastLine { 'the last line' }
function Get-Money { 'THE MONEY' }
function Find-Text([string[]]`$Folders, [string]`$Text) { if (`$Text -cne 'CANARY-look') { 'was searched for something else' }; if (Get-Plan 'key') { 'is in a.log' } }
$($tasks[0].Extent.Text)
$($Code.Functions['Invoke-Live'].Extent.Text)
Invoke-Live
"@
    try {
        $r = Invoke-LookPart $body
        $new = @(foreach ($id in $ids) { $p = Join-Path $dir "recorded\$id.json"; if (Test-Path -LiteralPath $p) { $t = [System.IO.File]::ReadAllText($p); if ($t -ceq 'old') { "$id=old" } elseif (($t | ConvertFrom-Json).task -ceq $id) { "$id=new" } else { "$id=another" } } })
        $started = if (Test-Path -LiteralPath (Join-Path $dir 'started.txt')) { [System.IO.File]::ReadAllText((Join-Path $dir 'started.txt')).Trim() } else { '' }
        @{ Code = $r.Code; Out = $r.Out -join "`n"; Started = $started; Saved = $new -join ' ' }
    }
    finally { Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

function Test-LookStops([string]$Text) {
    $code = Get-LookCode $Text
    $five = 'explain-1 explain-2 explain-3 explain-4 explain-5'
    $all = "$five change question"
    $mark = { param($Ids, $As) (@($Ids -split ' ') | ForEach-Object { "$_=$As" }) -join ' ' }
    $old = & $mark $all 'old'
    $run = 'the next call could pass the run''s $0.25'
    foreach ($k in @(
            @('all seven done', @{}, 0, $all, (& $mark $all 'new'), $all, ''),
            @('the money ends in the third', @{ 'explain-3' = @{ why = $run } }, 1, 'explain-1 explain-2 explain-3', $old, 'explain-1 explain-2', $run),
            @('the month ends in the first', @{ 'explain-1' = @{ why = 'the next call could pass the month''s $2' } }, 1, 'explain-1', $old, '', 'month'),
            @('the money ends in the sixth', @{ change = @{ why = $run } }, 1, "$five change", (& $mark $five 'new'), $five, $run),
            @('the fourth makes its 6 calls', @{ 'explain-4' = @{ why = 'the task made its 6 calls' } }, 1, $all, $old, 'explain-1 explain-2 explain-3 explain-5 change question', 'explain-4: the task made its 6 calls'),
            @('an answer cut by the limit', @{ 'explain-2' = @{ cut = $true } }, 1, $all, $old, 'explain-1 explain-3 explain-4 explain-5 change question', 'explain-2 was cut'),
            @('a task that asks', @{ change = @{ ended = 'asks' } }, 1, $all, (& $mark "$five question" 'new'), "$five question", 'change'),
            @('the key turns up in the second', @{ 'explain-2' = @{ key = $true } }, 1, 'explain-1 explain-2', $old, 'explain-1 explain-2', 'THE KEY is in a.log'),
            @('the key turns up in the last', @{ question = @{ key = $true } }, 1, $all, $old, $all, 'THE KEY is in a.log'))) {
        $r = Invoke-LookLive $code $k[1]
        if ($r.Code -ne $k[2]) { "$($k[0]): exit code $($r.Code), expected $($k[2])" }
        if ($r.Started -cne $k[3]) { "$($k[0]): it started '$($r.Started)', expected '$($k[3])'" }
        if ($r.Saved -cne $k[4]) { "$($k[0]): the saved folder holds '$($r.Saved)', expected '$($k[4])'" }
        if (-not $r.Out.Contains("done: $($k[5] -replace ' ', ', ');")) { "$($k[0]): it does not say that '$($k[5])' is done" }
        if (-not $r.Out.Contains('THE MONEY') -or -not $r.Out.Contains($k[6])) { "$($k[0]): it does not say the money and '$($k[6])'" }
        if ($r.Out.Contains('CANARY-look') -or $r.Out.Contains('something else')) { "$($k[0]): it shows the key, or doesn't search for it" }
    }
}

Test-Case -ScriptCase 'EL-T34 (static)' 'a run that meets a limit of money or finds the key starts no further task, exits with 1 and says what is done and the money; the saved answers change only when all five explain tasks ended and the key is nowhere (EL14, EL12)' {
    Test-LookStops $lookText
    foreach ($k in @(
            @('a run that goes on after a limit', 'if ($stop) { break }', ''),
            @('answers saved after three', '$explained -eq 5', '$explained -ge 2'),
            @('answers saved with the key found', ' -and -not ($bad -match ''THE KEY'')', ''))) {
        $bad = $lookText.Replace($k[1], $k[2])
        if ($bad -ceq $lookText -or @(Test-LookStops $bad).Count -eq 0) { "self-test: the check misses $($k[0])" }
    }
}

# Runs the look's own loop over the saved answers with the window and the daemon left out; returns the exit code, what it printed and what it drew.
function Invoke-LookReplay($Code, [string[]]$Missing, [string]$Only = '') {
    $dir = Join-Path ([System.IO.Path]::GetTempPath()) "svapna-look-replay-$([guid]::NewGuid().ToString('N'))"
    New-Item -ItemType Directory -Path $dir | Out-Null
    foreach ($id in @('explain-1', 'explain-2', 'explain-3', 'explain-4', 'explain-5', 'change', 'question')) { if ($Missing -cnotcontains $id) { [System.IO.File]::WriteAllText((Join-Path $dir "$id.json"), '{"replies":[]}') } }
    $pick = { param($Pattern) $s = @($Code.Top | Where-Object { $_.Extent.Text -cmatch $Pattern }); if ($s.Count -ne 1) { throw "end-look.ps1 has $($s.Count) statements like $Pattern" }; $s[0].Extent.Text }
    $list = & $pick '^\$tasks\s*='
    $loop = & $pick '^foreach \(\$t in \$tasks\)'
    $end = & $pick '^if \(\$script:problems\.Count'
    $body = @"
`$ErrorActionPreference = 'Stop'
`$Recorded = '$($dir.Replace("'", "''"))'; `$Live = `$false; `$missed = @(); `$Only = @($(if ($Only) { "'$Only'" }))
`$script:problems = New-Object System.Collections.Generic.List[string]
foreach (`$n in @('New-Project', 'Set-Marks', 'Wait-Until', 'Wait-Settled', 'Stop-Run', 'Get-Look')) { Set-Item "function:`$n" { } }
foreach (`$n in @('Start-LiveDaemon', 'Start-DaemonWithInput', 'Invoke-Live')) { Set-Item "function:`$n" { throw 'the live mode' } }
function New-Letters { 'abcd' }
function New-Run { @{ Base = 'C:\run'; H = `$Recorded; F = 'C:\run\f' } }
function Open-Task(`$Run, `$T) { Write-Host "DREW `$(`$T.Id)" }
function Get-LastLine { 'the last line' }
$list
$($Code.Functions['Invoke-Replay'].Extent.Text)
$loop
$end
exit 0
"@
    try { $r = Invoke-LookPart $body; @{ Code = $r.Code; Out = $r.Out -join "`n"; Drew = @($r.Out | Where-Object { $_ -clike 'DREW *' } | ForEach-Object { $_.Substring(5) }) -join ' ' } }
    finally { Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

function Test-LookReplay([string]$Text) {
    $code = Get-LookCode $Text
    $f = $code.Functions['Invoke-Replay'].Extent.Text
    foreach ($m in [regex]::Matches($f, '\$key\b|\$MoneyList\b|SVAPNA_TEST_LIVE|Start-DaemonWithInput|Start-LiveDaemon')) { "the playback names $($m.Value)" }
    $all = @('explain-1', 'explain-2', 'explain-3', 'explain-4', 'explain-5', 'change', 'question')
    $r = Invoke-LookReplay $code @()
    if ($r.Code -ne 0 -or $r.Drew -cne ($all -join ' ')) { "with all answers it drew '$($r.Drew)' and exits $($r.Code)" }
    foreach ($id in $all) {
        $r = Invoke-LookReplay $code @($id)
        $want = [int]($id -clike 'explain-*')
        if ($r.Code -ne $want) { "without $id it exits $($r.Code), expected $want" }
        if ($r.Out -cnotmatch "(?m)^.*\b$id\b.*no saved answer|no saved answer for $id\b") { "without $id it does not name it: '$($r.Out)'" }
        if ($r.Drew -cne (@($all | Where-Object { $_ -cne $id }) -join ' ')) { "without $id it drew '$($r.Drew)'" }
    }
}

Test-Case -ScriptCase 'EL-T39 (static)' 'a full run of the look plays every saved answer back without the live sender, the key or the list; a missing explain answer fails, a missing change or question is only named (EL13, EL14)' {
    Test-LookReplay $lookText
    foreach ($k in @(
            @('a missing answer that passes', '$script:problems.Add($T.Id) } else { Write-Host "end-look: no saved answer', '} else { Write-Host "end-look: no saved answer'),
            @('a missing change that fails', '-like ''explain-*'') { Write-Host "FAIL', '-like ''*'') { Write-Host "FAIL'),
            @('no playback in a full run', '$Only.Count -eq 0 -or $Only -contains $t.Id', '$Only -contains $t.Id'))) {
        $bad = $lookText.Replace($k[1], $k[2])
        if ($bad -ceq $lookText -or @(Test-LookReplay $bad).Count -eq 0) { "self-test: the check misses $($k[0])" }
    }
}

# Q64 audit (24 Dec 2026): the tests that read another crate's non-.rs test data, by 'crate/target', with that data's folder; R at run time, C through include_str! at compile time.
$crossCrateReaders = @(
    @('svapna-daemon/p1_3', 'crates/provider/tests/fixtures/', 'R'), @('svapna-daemon/p1_4', 'crates/provider/tests/fixtures/', 'R'),
    @('svapna-daemon/p1_5', 'crates/provider/tests/fixtures/', 'R'), @('svapna-daemon/p1_6', 'crates/provider/tests/fixtures/', 'R'),
    @('svapna-daemon/p1_6_log', 'crates/provider/tests/fixtures/', 'R'), @('svapna-daemon/p2_5', 'crates/provider/tests/fixtures/', 'R'),
    @('svapna-daemon/ui2_sent', 'crates/provider/tests/fixtures/', 'R'), @('svapna-daemon/perf_log', 'crates/provider/tests/fixtures/', 'R'),
    @('svapna-judge/a2', 'crates/provider/tests/a2/fixtures/', 'R'), @('svapna-judge/o5', 'crates/provider/tests/a2/fixtures/', 'R'),
    @('svapna-daemon/m3_1', 'crates/memory/tests/golden/', 'C'), @('svapna-daemon/p2_5', 'crates/agent/tests/fixtures/o0p/', 'C'),
    @('svapna-daemon/m4', 'crates/memory/tests/d3/gold/', 'C'), @('svapna-dream/d3', 'crates/memory/tests/d3/gold/', 'C')
)
# The other crates' tests/ folders a test file names as data: include_str!/include_bytes! of a non-.rs file, a join chain ..-<crate>-tests, or a literal crates/<crate>/tests/... path to fixtures or a non-.rs file.
function Get-CrossCrateDataRefs([string]$Path, [string]$Text) {
    $own = if ($Path -match '^(crates/[^/]+|app/src-tauri|tools/[^/]+)/') { $Matches[1] } else { '' }
    $dir = $Path.Substring(0, $Path.LastIndexOf('/'))
    foreach ($m in [regex]::Matches($Text, 'include_(?:str|bytes)!\(\s*"([^"]+)"')) {
        $rel = $m.Groups[1].Value
        if ($rel -match '\.rs$') { continue }
        $parts = New-Object System.Collections.Generic.List[string]
        foreach ($p in (($dir + '/' + $rel) -split '/')) { if ($p -eq '..') { if ($parts.Count) { $parts.RemoveAt($parts.Count - 1) } } elseif ($p -and $p -ne '.') { $parts.Add($p) } }
        $full = $parts -join '/'
        if ($full -match '^(crates/[^/]+)/tests/' -and $Matches[1] -cne $own) { $full.Substring(0, $full.LastIndexOf('/') + 1) }
    }
    foreach ($m in [regex]::Matches($Text, '\.join\("\.\."\)\s*\.join\("([\w-]+)"\)\s*\.join\("tests"\)((?:\s*\.join\("[\w-]+"\))*)')) {
        $sub = @([regex]::Matches($m.Groups[2].Value, '"([\w-]+)"') | ForEach-Object { $_.Groups[1].Value })
        $folder = "crates/$($m.Groups[1].Value)/tests/" + $(if ($sub.Count) { ($sub -join '/') + '/' } else { '' })
        if ("crates/$($m.Groups[1].Value)" -cne $own) { $folder }
    }
    foreach ($m in [regex]::Matches($Text, '"(crates/[\w-]+)/tests/([\w./-]*)"')) {
        $rest = $m.Groups[2].Value
        if ($m.Groups[1].Value -ceq $own -or $rest -match '\.rs$' -or ($rest -notmatch '(^|/)fixtures(/|$)' -and $rest -notmatch '\.\w+$')) { continue }
        $folder = "$($m.Groups[1].Value)/tests/$rest"
        if ($folder -match '\.\w+$') { $folder = $folder.Substring(0, $folder.LastIndexOf('/') + 1) } elseif (-not $folder.EndsWith('/')) { $folder += '/' }
        $folder
    }
}

Test-Case 'T-P1.0-434 (static, unit)' 'every test that reads another crate''s non-.rs test data is selected by a change to that data: run-time readers are on the scanner list with the folder; no unlisted reader (C24.26, C24.18, Q64)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $script:Mode = 'changed'
    foreach ($k in $crossCrateReaders) {
        $cn, $tn = $k[0] -split '/', 2
        if ($k[2] -ceq 'R') {
            $paths = if ($liveScanners.ContainsKey($cn) -and $liveScanners[$cn].ContainsKey($tn)) { @($liveScanners[$cn][$tn]) } else { @() }
            if (@($paths | Where-Object { $_.EndsWith('/') -and $k[1].StartsWith($_, [System.StringComparison]::Ordinal) }).Count -eq 0) { "Q64: the scanner list does not give $($k[0]) the folder $($k[1]), which it reads at run time" }
        }
        # Q83: whether compile-time readers are selected is open, so only the run-time ones are checked here.
        if ($k[2] -cne 'R') { continue }
        $sel = Get-LiveSelection @(New-Rec "$($k[1])q64-new.json" 'A')
        if (@($sel.TestPairs) -cnotcontains $k[0] -and (Get-WholeCrates $sel) -cnotcontains $cn) { "Q64: a new file in $($k[1]) does not run $($k[0]), which reads it ($(Get-SelText $sel))" }
    }
    $map = Get-LiveMap
    $found = @{}
    $files = @(& git ls-files -- 'crates/*/tests/*.rs' 'crates/*/tests/**/*.rs' 'app/src-tauri/tests/*.rs' 'tools/*/tests/*.rs' | Sort-Object -Unique)
    foreach ($f in $files) {
        $refs = @(Get-CrossCrateDataRefs $f (Read-Text $f) | Sort-Object -Unique)
        if ($refs.Count -eq 0) { continue }
        $reach = @(Get-Reach $map $f)
        foreach ($r in $refs) {
            $found[$r] = $true
            $hit = $false
            foreach ($t in $reach) { foreach ($k in $crossCrateReaders) { if ($k[0] -ceq $t -and $r.StartsWith($k[1], [System.StringComparison]::Ordinal)) { $hit = $true } } }
            if (-not $hit) { "Q64: $f names $r, another crate's test data, and no target that compiles it ($($reach -join ', ')) is in the audit list" }
        }
    }
    foreach ($k in $crossCrateReaders) { if (-not $found.ContainsKey($k[1])) { "self-test: the detector finds no test naming $($k[1])" } }
    $sample = Get-CrossCrateDataRefs 'crates/x/tests/t/a.rs' "const A: &str = include_str!(`"../../../y/tests/data/a.txt`");`nlet p = here.join(`"..`").join(`"z`").join(`"tests`").join(`"fixtures`");`nlet q = root.join(`"crates/w/tests/a2/fixtures`");"
    if ((@($sample | Sort-Object) -join ',') -cne 'crates/w/tests/a2/fixtures/,crates/y/tests/data/,crates/z/tests/fixtures/') { "self-test: the detector finds '$(@($sample) -join ', ')'" }
}

# --- Fewer repeated tests (27 Dec 2026): T-P1.0-445 to 459 in docs/specs/p1.0-bootstrap-tests.md.
$cutsLoadError = $null
try {
    if ($stackLoadError) { throw $stackLoadError }
    foreach ($n in @('Test-CheckerChange', 'Get-CheckerTestsPlan')) {
        $f = @($fnAsts | Where-Object { $_.Name -eq $n })
        if ($f.Count -ne 1) { throw "ci.ps1 has $($f.Count) definitions of $n" }
        . ([scriptblock]::Create($f[0].Extent.Text))
    }
}
catch { $cutsLoadError = $_.Exception.Message }

$spyLookup = 'fn f(n: &str) -> bool { n.starts_with("spy-") }' + "`n"
# Tree W with more helpers of a, each a root file tests/<name>.rs, and with $Texts laid over its files.
function Get-HelperSelection([hashtable]$Texts, [string[]]$Changes = @('crates/a/tests/spy.rs'), [string[]]$Helpers = @('spy'), [string]$ThrowFor = '', [string[]]$NoTarget = @()) {
    $crates = New-WCrates
    $f = New-WFiles
    foreach ($h in $Helpers) {
        if ($h -ceq 'spy') { continue }
        $crates[0].Targets = @($crates[0].Targets) + @(New-WTarget $h 'test' "crates/a/tests/$h.rs")
        $f["crates/a/tests/$h.rs"] = "//! W.`n"
    }
    $crates[0].Targets = @($crates[0].Targets | Where-Object { $NoTarget -cnotcontains $_.Name })
    foreach ($p in $Texts.Keys) { if ($null -eq $Texts[$p]) { $f.Remove($p) } else { $f[$p] = $Texts[$p] } }
    Get-WSelection $f $Changes $crates @{ 'a' = $Helpers } @{} $ThrowFor
}
# Problems unless the selection is exactly $Pairs with no crate changed, or, with $Pairs empty, a whole and changed.
function Test-HelperSel($Got, [string[]]$Pairs, [string]$Label) {
    $want = if (@($Pairs).Count) { "whole= unit= pairs=$((@($Pairs) | Sort-Object) -join ',')" } else { 'whole=a unit=b pairs=' }
    if ($Got.Text -cne $want) { "${Label}: $($Got.Text), expected $want" }
    $clippy = @($Got.Sel.ClippyCrates | Sort-Object) -join ','
    $wantClippy = if (@($Pairs).Count) { '' } else { 'a,b' }
    if ($clippy -cne $wantClippy) { "${Label}: the changed crates and their dependents are '$clippy', expected '$wantClippy'" }
    if ($Got.Sel.All -or $Got.Sel.TestAll) { "${Label}: everything is selected" }
}

Test-Case -ScriptCase 'T-P1.0-445 (unit)' 'a changed helper selects itself and the targets that find it, by its lookup in any crate or its name in its own; it changes no crate (C24.33)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $h = 'crates/a/tests/t2/h.rs'; $t3 = 'crates/a/tests/t3/main.rs'; $u = 'crates/b/tests/u.rs'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup }) @('a/spy', 'a/t2') '445a'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; $u = $spyLookup }) @('a/spy', 'a/t2', 'b/u') '445b a user in another crate'
    Test-HelperSel (Get-HelperSelection @{ $t3 = "let exe = find(names::spy);`n" }) @('a/spy', 'a/t3') '445c the name as a word in its own crate'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; $u = "let spy = 1;`n" }) @('a/spy', 'a/t2') '445d the word in another crate'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; $t3 = "let spying = my_spy + spy2;`n" }) @('a/spy', 'a/t2') '445e longer names'
    Test-HelperSel (Get-HelperSelection @{ $u = "// finds `"spy-0123.exe`"`n" }) @('a/spy', 'b/u') '445f a lookup in a comment'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; $u = "#[path = `"../../a/tests/t2/h.rs`"]`nmod h;`n" }) @('a/spy', 'a/t2', 'b/u') '445g one file, two targets'
    foreach ($name in @('my-spy', 'my_spy')) {
        Test-HelperSel (Get-HelperSelection @{ $u = "n.starts_with(`"$name-`");`n" } @('crates/a/tests/my_spy.rs') @('my_spy')) @('a/my_spy', 'b/u') "445h the lookup $name-"
    }
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; 'crates/a/tests/spy.rs' = "mod part;`n"; 'crates/a/tests/part.rs' = "//! part.`n" } @('crates/a/tests/part.rs')) @('a/spy', 'a/t2') '445i a module of the helper'
    Test-HelperSel (Get-HelperSelection @{ $t3 = "let x = Spy::new();`n" }) @() '445j another letter case'
}

Test-Case -ScriptCase 'T-P1.0-446 (unit)' 'a user that is a helper brings its own users, round a loop too, and fails closed by the same rule (C24.33)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $find = { param([string]$Name) "n.starts_with(`"$Name-`");`n" }
    $s1 = 'crates/a/tests/spy.rs'; $s2 = 'crates/a/tests/spy2.rs'; $s3 = 'crates/a/tests/spy3.rs'; $u = 'crates/b/tests/u.rs'
    $two = @('spy', 'spy2')
    Test-HelperSel (Get-HelperSelection @{ $s2 = (& $find 'spy'); $u = (& $find 'spy2') } @($s1) $two) @('a/spy', 'a/spy2', 'b/u') '446a'
    Test-HelperSel (Get-HelperSelection @{ $s1 = (& $find 'spy2'); $s2 = (& $find 'spy'); $u = (& $find 'spy2') } @($s1) $two) @('a/spy', 'a/spy2', 'b/u') '446b a loop'
    Test-HelperSel (Get-HelperSelection @{ $s2 = (& $find 'spy') } @($s1) $two) @() '446c a second helper without a user'
    Test-HelperSel (Get-HelperSelection @{ $s2 = (& $find 'spy'); $u = (& $find 'spy2'); 'crates/a/src/lib.rs' = (& $find 'spy2') } @($s1) $two) @() '446d a second helper the library finds'
    Test-HelperSel (Get-HelperSelection @{ $s2 = (& $find 'spy'); $s3 = (& $find 'spy2'); $u = (& $find 'spy3') } @($s1) @('spy', 'spy2', 'spy3')) @('a/spy', 'a/spy2', 'a/spy3', 'b/u') '446e a chain of three'
}

Test-Case -ScriptCase 'T-P1.0-447 (unit)' 'a changed helper makes its crate whole and changed when nothing or a non-test target finds it, in every earlier fail-closed case, and when one of several helpers has no user (C24.33, C24.18)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $s1 = 'crates/a/tests/spy.rs'; $h = 'crates/a/tests/t2/h.rs'
    Test-HelperSel (Get-HelperSelection @{}) @() '447a no user'
    Test-HelperSel (Get-HelperSelection @{ $s1 = "// spy, found by `"spy-`"`n" }) @() '447b only the helper names itself'
    foreach ($k in @(@('c the library', 'crates/a/src/lib.rs'), @('d the binary', 'crates/a/src/main.rs'), @('e the build script', 'crates/a/build.rs'), @('f another crate''s library', 'crates/b/src/lib.rs'))) {
        Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; $k[1] = $spyLookup }) @() "447$($k[0]) finds it"
    }
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; 'crates/a/src/lib.rs' = "// see spy`n" }) @() '447g the library names it'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; $s1 = $null } @("${s1}:D") @('spy') '' @('spy')) @() '447h deleted'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; 'crates/a/src/lib.rs' = "#[path = `"../tests/spy.rs`"]`nmod s;`n" }) @() '447i reached by the library'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup; 'crates/c/tests/v.rs' = "mod missing;`n" }) @() '447j an unmappable target elsewhere'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup } @($s1) @('spy') 'crates/c/tests/v.rs') @() '447k a file that cannot be read'
    Test-HelperSel (Get-HelperSelection @{ $h = $spyLookup } @($s1) @('spy') '' @('spy')) @() '447l reached by no target'
    $both = @{ $s1 = "mod part;`n"; 'crates/a/tests/spy2.rs' = "mod part;`n"; 'crates/a/tests/part.rs' = "//! part.`n"; $h = $spyLookup }
    Test-HelperSel (Get-HelperSelection $both @('crates/a/tests/part.rs') @('spy', 'spy2')) @() '447m one of two helpers without a user'
    $both['crates/b/tests/u.rs'] = "n.starts_with(`"spy2-`");`n"
    Test-HelperSel (Get-HelperSelection $both @('crates/a/tests/part.rs') @('spy', 'spy2')) @('a/spy', 'a/spy2', 'a/t2', 'b/u') '447n a user for each'
    $both['crates/a/tests/t1.rs'] = "mod part;`n"
    Test-HelperSel (Get-HelperSelection $both @('crates/a/tests/part.rs') @('spy', 'spy2')) @('a/spy', 'a/spy2', 'a/t1', 'a/t2', 'b/u') '447n with a plain target that reaches the file'
}

Test-Case 'T-P1.0-448 (unit)' 'live: a changed helper runs its users with their daily skips, the static scans and the scanner, and no unit target or app build; a source change beside it adds its own tests; a formatting-only change runs none (C24.33, C24.3, C24.22, C24.26)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $savedMode = $script:Mode; $savedApp = $script:AppBuild
    try {
        $script:Mode = 'changed'; $script:AppBuild = 'debug'
        $spy = New-Rec 'crates/agent/tests/git_spy.rs'
        $users = @('svapna-agent/git_spy', 'svapna-agent/p2_2', 'svapna-agent/perf_tools', 'svapna-policy/a1')
        $agentUnit = @(Get-LiveTargets 'svapna-agent' -Unit); $daemonUnit = @(Get-LiveTargets 'svapna-daemon' -Unit); $appUnit = @(Get-LiveTargets 'svapna-app' -Unit)
        $r = Get-LiveTestRun @($spy)
        Test-LiveRun $r '448c' $users ($agentUnit + $daemonUnit + $appUnit + @('svapna-agent/p2_3', 'svapna-agent/shell_spy')) -Scans
        if ($r.Plan['app'].Run -or $r.Plan['devtools'].Run) { "448c: the app build runs=$($r.Plan['app'].Run), devtools clippy runs=$($r.Plan['devtools'].Run), expected neither" }
        Test-RunSkips (Invoke-LiveChanged @($spy)) 'svapna-agent/p2_2' (Get-DailyNames 'svapna-agent/p2_2') '448c'
        Test-LiveRun (Get-LiveTestRun @($spy, (New-Rec 'crates/daemon/src/lib.rs'))) '448d' ($users + $daemonUnit + $appUnit) $agentUnit -Scans
        Test-LiveRun (Get-LiveTestRun @($spy, (New-Rec 'crates/agent/src/lib.rs'))) '448e' ($users + $agentUnit + $daemonUnit) @('svapna-agent/p2_3') -Scans
        $f = Get-LiveSelection @(New-Rec 'crates/agent/tests/git_spy.rs' 'M' 'rustfmt')
        if ((Get-SelText $f) -cne 'whole= unit= pairs=' -or $f.StaticScans) { "448b: a formatting-only change to a helper selects $(Get-SelText $f), static scans '$($f.StaticScans)'" }
    }
    finally { $script:Mode = $savedMode; $script:AppBuild = $savedApp }
}

Test-Case -ScriptCase 'T-P1.0-449 (unit)' 'the reason shown with the tests names the helper, and why the whole crate runs when it does (C24.33, C24.5)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $savedMode = $script:Mode
    $script:Mode = 'changed'
    try {
        $h = 'crates/a/tests/t2/h.rs'
        $part = @{ 'crates/a/tests/spy.rs' = "mod part;`n"; 'crates/a/tests/spy2.rs' = "mod part;`n"; 'crates/a/tests/part.rs' = "//! part.`n"; $h = $spyLookup }
        foreach ($k in @(
                @('445a', (Get-HelperSelection @{ $h = $spyLookup }), @('crates/a/tests/spy\.rs', 'helper a/spy')),
                @('447a', (Get-HelperSelection @{}), @('helper a/spy', 'no test that finds a/spy')),
                @('447c', (Get-HelperSelection @{ $h = $spyLookup; 'crates/a/src/lib.rs' = $spyLookup }), @('helper a/spy', 'non-test target a/a')),
                @('447m', (Get-HelperSelection $part @('crates/a/tests/part.rs') @('spy', 'spy2')), @('no test that finds a/spy2')))) {
            $why = [string](Get-Plan $k[1].Sel '')['testWhy']
            foreach ($rx in $k[2]) { if ($why -cnotmatch $rx) { "$($k[0]): the reason lacks /$rx/: $why" } }
        }
    }
    finally { $script:Mode = $savedMode }
    $set = $ciPs1.LastIndexOf('$script:stepWhy = $plan[''testWhy'']')
    $build = $ciPs1.IndexOf('Invoke-Step "cargo test --no-run ($($mine -join '', ''))"')
    if ($set -lt 0 -or $build -lt $set -or $ciPs1.Substring($set, $build - $set) -match "`n[^\r\n]*Invoke-Step") { 'the test build step does not show the reason of the tests' }
}

Test-Case 'T-P1.0-450 (unit)' 'every live helper has users, and every file that finds one is reached by selected targets only (C24.33)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $map = Get-LiveMap
    $texts = @{}
    foreach ($f in @(& git ls-files -- '*.rs')) { $texts[$f] = Read-Text $f }
    foreach ($c in (Get-LiveCrates)) {
        foreach ($name in @($liveHelpers[$c.Name] | Where-Object { $_ })) {
            $id = "$($c.Name)/$name"
            $src = @($c.Targets | Where-Object { $_.Name -ceq $name })[0].SrcPath
            $sel = Get-LiveSelection @(New-Rec $src)
            if (@(Get-WholeCrates $sel).Count -or @(Get-UnitCrates $sel).Count) { "${id}: $(Get-SelText $sel), expected no whole or changed crate" }
            if (@($sel.TestPairs) -cnotcontains $id) { "${id}: the helper itself does not run" }
            if (@($sel.TestPairs | Where-Object { $_ -cne $id -and $_ -cne 'svapna-policy/a1' }).Count -eq 0) { "${id}: no user is selected" }
            $literal = '"' + ($name -replace '[-_]', '[-_]') + '-'
            $word = "(?<![A-Za-z0-9_])$name(?![A-Za-z0-9_])"
            $files = @($texts.Keys | Where-Object { $texts[$_] -cmatch $literal } | Sort-Object)
            if ($files.Count -eq 0) { "${id}: no file holds the lookup $literal" }
            foreach ($f in @($files + @($texts.Keys | Where-Object { $_.StartsWith($c.Dir, [System.StringComparison]::Ordinal) -and $texts[$_] -cmatch $word }) | Sort-Object -Unique)) {
                $reach = @(Get-Reach $map $f)
                if ($reach.Count -eq 0) { "${id}: $f finds it, but no target reaches that file" }
                foreach ($p in $reach) { if (@($sel.TestPairs) -cnotcontains $p) { "${id}: $f finds it, but $p, which reaches that file, is not selected" } }
            }
        }
    }
}

Test-Case -ScriptCase 'T-P1.0-451 (unit)' 'the script cases run on a class ci change, when everything is selected and in full mode, and are skipped with a reason otherwise (C24.34)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $savedMode = $script:Mode; $savedApp = $script:AppBuild
    $lock = @{ Lock = @{ All = ''; Crates = @('d') }; RootManifestMembersOnly = $true }
    try {
        $script:AppBuild = 'debug'
        foreach ($m in @('changed', 'hook')) {
            $script:Mode = $m
            foreach ($k in @(
                    @('a ci.ps1', $true, @(New-Rec 'scripts/ci.ps1')),
                    @('b static.ps1', $true, @(New-Rec 'scripts/tests/static.ps1')),
                    @('c ci.yml', $true, @(New-Rec '.github/workflows/ci.yml')),
                    @('d pre-push', $true, @(New-Rec '.githooks/pre-push')),
                    @('e the time table', $true, @(New-Rec 'scripts/ci-test-times.json')),
                    @('f a deleted script', $true, @(New-Rec 'scripts/old.ps1' 'D')),
                    @('f a new file', $true, @(New-Rec 'scripts/tests/new.txt' 'A')),
                    @('g rust-toolchain.toml', $true, @(New-Rec 'rust-toolchain.toml')),
                    @('h an unclassified file', $true, @(New-Rec 'NOTES.txt' 'A')),
                    @('h near misses of the three folders', $true, @(New-Rec 'scriptsx/a.ps1' 'A')),
                    @('h an unexpected kind of change', $true, @(New-Rec 'docs/x.md' 'X')),
                    @('k docs and ci.ps1', $true, @((New-Rec 'docs/x.md'), (New-Rec 'scripts/ci.ps1'))),
                    @('k ci.ps1 last of many', $true, @((New-Rec 'crates/d/src/lib.rs'), (New-Rec 'app/src/x.ts'), (New-Rec '.githooks/lib.sh'))),
                    @('l docs', $false, @(New-Rec 'docs/x.md')),
                    @('l a docs folder named scripts', $false, @(New-Rec 'docs/scripts/a.md')),
                    @('m a crate', $false, @(New-Rec 'crates/d/src/lib.rs')),
                    @('n the frontend', $false, @(New-Rec 'app/src/x.ts')),
                    @('o Cargo.lock, compared', $false, @(New-Rec 'Cargo.lock')),
                    @('p no change', $false, @()))) {
                $plan = Get-Plan (Get-Selection $k[2] $synthCrates $null $lock) ''
                if ($plan['scriptCases'].Run -ne $k[1]) { "${m}: 451$($k[0]): the script cases run=$($plan['scriptCases'].Run), expected $($k[1])" }
                if (-not $plan['static'].Run) { "${m}: 451$($k[0]): the static checks do not run" }
                if (-not $plan['scriptCases'].Run -and ($plan['scriptCases'].Why -notmatch 'no CI script, hook or workflow change' -or $plan['scriptCases'].Why -notmatch 'daily full run' -or $plan['scriptCases'].Why -match '\.github/')) { "${m}: 451$($k[0]): the skip gives the reason '$($plan['scriptCases'].Why)'" }
            }
            $plan = Get-Plan (Get-Selection @(New-Rec 'Cargo.lock') $synthCrates $null @{ Lock = $null; RootManifestMembersOnly = $true }) ''
            if (-not $plan['scriptCases'].Run) { "${m}: 451o Cargo.lock, not compared: the script cases do not run" }
            foreach ($k in @(@('j cargo metadata failed', (Get-Selection @(New-Rec 'crates/d/src/lib.rs') $null)), @('j a Rust file outside every crate', (Get-Selection @(New-Rec 'crates/README.md') $synthCrates)))) {
                $plan = Get-Plan $k[1] ''
                if ($null -eq $k[1].TestAll) { "${m}: 451$($k[0]): not every crate is tested, so the row proves nothing" }
                if (-not $plan['scriptCases'].Run) { "${m}: 451$($k[0]): every crate is tested, but the script cases do not run (Q88)" }
            }
            if (-not (Get-Plan $null 'fail closed: no diff')['scriptCases'].Run) { "${m}: 451i a diff that cannot be computed: the script cases do not run" }
        }
        $script:Mode = 'full'
        if (-not (Get-Plan $null 'full mode')['scriptCases'].Run) { '451 full mode: the script cases do not run' }
    }
    finally { $script:Mode = $savedMode; $script:AppBuild = $savedApp }
}

# Runs one top-level statement of ci.ps1 whose text starts with $Start, then those up to $Count, with ci.ps1's own step functions; powershell.exe and node only log their arguments and exit with $Code, node after printing $Prints; with $NodeFile the real node runs that file instead of the last argument.
function Invoke-CiStatements([string]$Start, [int]$Count, [hashtable]$PlanTable, [int]$Code = 0, [string]$BaseCommit = '', $Decision = $null, [string[]]$Prints = @("$([char]0x2714) U4-56 planted (1.5ms)", "$([char]0x2139) pass 1"), [string]$NodeFile = '') {
    $nodeExe = if ($NodeFile) { @(Get-Command node -CommandType Application)[0].Source }
    $all = @($ciAst.EndBlock.Statements)
    $at = @(for ($i = 0; $i -lt $all.Count; $i++) { if ($all[$i].Extent.Text.StartsWith($Start, [System.StringComparison]::Ordinal)) { $i } })
    if ($at.Count -ne 1) { throw "ci.ps1 has $($at.Count) top-level statements that start with $Start" }
    $text = @($all[$at[0]..($at[0] + $Count - 1)] | ForEach-Object { $_.Extent.Text }) -join "`n"
    $calls = New-Object System.Collections.Generic.List[string]
    $said = New-Object System.Collections.Generic.List[string]
    $savedLog = $script:stepLog
    $script:stepLog = New-Object System.Collections.Generic.List[object]
    $stopped = ''
    try {
        & {
            Set-StrictMode -Version Latest
            $plan = $PlanTable
            $Base = $BaseCommit
            function Write-Host { $said.Add("$args") }
            function powershell.exe { $calls.Add("powershell $($args -join ' ')"); $global:LASTEXITCODE = $Code }
            function Out-Host { foreach ($l in $input) { $said.Add("$l") } }
            function node { $calls.Add("node $($args -join ' ')"); if ($NodeFile) { & $nodeExe $args[0..($args.Count - 2)] $NodeFile } else { $Prints; $global:LASTEXITCODE = $Code } }
            function Stop-Ci([string]$Message) { throw "STOP-CI: $Message" }
            if ($null -ne $Decision) { function Get-CheckerTestsPlan([string]$BaseCommit) { $said.Add("base='$BaseCommit'"); $Decision } }
            . ([scriptblock]::Create($text))
        } | Out-Null
    }
    catch { if ($_.Exception.Message -notmatch '^STOP-CI: ') { throw }; $stopped = $_.Exception.Message }
    finally { $logs = $script:stepLog.ToArray(); $script:stepLog = $savedLog }
    [pscustomobject]@{ Calls = @($calls); Said = @($said); Logs = @($logs | ForEach-Object { "$($_.Name) | $($_.Status) | $($_.Why)" }); Stopped = $stopped }
}
$skipName = 'Skip' + 'ScriptCases'

Test-Case -ScriptCase 'T-P1.0-452 (unit)' 'the static step always runs static.ps1, with the skip switch only when the script cases are skipped, which the log and the summary then say (C24.34, C24.14)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $start = 'if (Select-Step $plan ''static'' ''test agent static checks'')'
    foreach ($run in @($true, $false)) {
        $p = @{ static = @{ Run = $true; Why = 'always' }; scriptCases = @{ Run = $run; Why = 'THE REASON' } }
        $r = Invoke-CiStatements $start 1 $p
        $want = "^powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File \S.*scripts[\\/]tests[\\/]static\.ps1$(if (-not $run) { " -$skipName" })$"
        if (@($r.Calls).Count -ne 1 -or $r.Calls[0] -cnotmatch $want) { "script cases run=${run}: called '$($r.Calls -join ' | ')', expected one call like $want" }
        if (@($r.Logs | Where-Object { $_ -cmatch '^test agent static checks \| ran \|' }).Count -ne 1) { "script cases run=${run}: the static step is not logged as run: $($r.Logs -join ' / ')" }
        $skipped = @($r.Logs | Where-Object { $_ -cmatch '\| skipped \| THE REASON$' }).Count
        $said = @($r.Said | Where-Object { $_ -cmatch 'skipped: .*THE REASON' }).Count
        if ($skipped -ne [int](-not $run) -or $said -ne [int](-not $run)) { "script cases run=${run}: the skip is in the summary $skipped and in the log $said time(s)" }
        $r = Invoke-CiStatements $start 1 $p 1
        if ($r.Stopped -notmatch 'test agent static checks') { "script cases run=${run}: a failing static.ps1 does not stop the run" }
    }
    if ([regex]::Matches($ciPs1, 'scripts/tests/static\.ps1').Count -ne 1) { 'ci.ps1 names static.ps1 more than once' }
}

# Runs $Cases with static.ps1's own case runner and reader in a runspace of their own.
$runnerNames = @('Read-Text', 'Add-ScriptCaseRead', 'Test-Case', 'Write-SkippedCount', 'Get-JsonFile', 'Get-CargoMetadata', 'Invoke-Native')
$selfText = Read-Text 'scripts/tests/static.ps1'
$selfAst = [System.Management.Automation.Language.Parser]::ParseInput($selfText, [ref]$null, [ref]$null)
function Invoke-CaseRunner([string]$Cases, [bool]$Skip) {
    $defs = @($selfAst.FindAll({ param($a) $a -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $false) | Where-Object { $runnerNames -ccontains $_.Name } | ForEach-Object { $_.Extent.Text })
    if ($defs.Count -ne $runnerNames.Count) { throw "static.ps1 has $($defs.Count) of the $($runnerNames.Count) runner functions" }
    $ps = [powershell]::Create()
    $only = $env:SVAPNA_STATIC_ONLY
    try {
        $env:SVAPNA_STATIC_ONLY = $null
        $head = "Set-StrictMode -Version Latest`n`$ErrorActionPreference = 'Stop'`n`$root = '$($root.Replace("'", "''"))'`n`$$skipName = `$$Skip`n`$script:failures = New-Object System.Collections.Generic.List[string]`n`$script:passed = 0`n`$script:skipped = 0`n`$script:inScriptCase = `$false`n`$script:outsideReads = New-Object System.Collections.Generic.List[string]`n`$cargoMeta = 'cached'"
        [void]$ps.AddScript("$head`n$($defs -join "`n")`n$Cases`nWrite-SkippedCount`n@{ Failures = @(`$script:failures); Passed = `$script:passed; Skipped = `$script:skipped }")
        $r = @($ps.Invoke())
        if ($ps.Streams.Error.Count) { throw "the runner failed: $($ps.Streams.Error[0])" }
        $h = $r[-1]
        [pscustomobject]@{ Failures = @($h.Failures); Passed = $h.Passed; Skipped = $h.Skipped; Said = (@($ps.Streams.Information | ForEach-Object { "$_" }) -join "`n") }
    }
    finally { $env:SVAPNA_STATIC_ONLY = $only; $ps.Dispose() }
}

Test-Case -ScriptCase 'T-P1.0-453 (unit)' 'without the switch every case runs; with it only the marked cases are left out, counted and printed; the switch is off by default and each mark stands on its own case (C24.34)' {
    $cases = @'
Test-Case -ScriptCase 'M1' 'marked, passes' { }
Test-Case -ScriptCase 'M2' 'marked, fails' { 'bad' }
Test-Case 'U1' 'unmarked, passes' { }
Test-Case 'U2' 'unmarked, fails' { 'bad' }
'@
    $all = Invoke-CaseRunner $cases $false
    if ((@($all.Failures) -join ',') -cne 'M2 marked, fails,U2 unmarked, fails' -or $all.Passed -ne 2 -or $all.Skipped -ne 0) { "without the switch: failures '$($all.Failures -join ', ')', $($all.Passed) passed, $($all.Skipped) skipped" }
    if ($all.Said -match 'skipped') { "without the switch it reports skipped cases: $($all.Said)" }
    $cut = Invoke-CaseRunner $cases $true
    if ((@($cut.Failures) -join ',') -cne 'U2 unmarked, fails' -or $cut.Passed -ne 1 -or $cut.Skipped -ne 2) { "with the switch: failures '$($cut.Failures -join ', ')', $($cut.Passed) passed, $($cut.Skipped) skipped, expected U2, 1 and 2" }
    if ($cut.Said -cnotmatch '(?m)^static\.ps1: 2 script cases skipped\b') { "with the switch it does not print the count: $($cut.Said)" }
    if ($cut.Said -match '\bM[12]\b') { 'a skipped case is printed as if it ran' }
    if ($selfText -cnotmatch "(?m)^param\(\[switch\]\`$$skipName\)$") { 'static.ps1 does not declare the switch alone, off by default' }
    $end = @($selfAst.EndBlock.Statements | ForEach-Object { $_.Extent.Text })
    $iCount = [array]::IndexOf($end, 'Write-SkippedCount')
    $iFail = @(for ($i = 0; $i -lt $end.Count; $i++) { if ($end[$i].StartsWith('if ($script:failures.Count -gt 0)')) { $i } })
    if ($iCount -lt 0 -or $iFail.Count -ne 1 -or $iCount -gt $iFail[0]) { 'static.ps1 does not print the count before it reports the result' }
    foreach ($c in @($selfAst.FindAll({ param($a) $a -is [System.Management.Automation.Language.CommandAst] -and $a.GetCommandName() -eq 'Test-Case' }, $true))) {
        if (@($c.CommandElements | Where-Object { $_ -is [System.Management.Automation.Language.CommandParameterAst] -and ($_.ParameterName -cne 'ScriptCase' -or $null -ne $_.Argument) }).Count -or @($c.CommandElements | Where-Object { $_ -is [System.Management.Automation.Language.VariableExpressionAst] -and $_.Splatted }).Count) { "line $($c.Extent.StartLineNumber): the mark is not a plain -ScriptCase" }
        if ($c.Extent.Text -cmatch '^Test-Case -ScriptCase' -and $c.CommandElements[2] -isnot [System.Management.Automation.Language.StringConstantExpressionAst]) { "line $($c.Extent.StartLineNumber): a marked case without a fixed id" }
    }
}

# C24.34: what a marked case of $Ast reaches, through functions and top-level variables, that lies outside the three folders.
function Get-MarkProblems($Ast) {
    $t = 'System.Management.Automation.Language'
    $nodes = @{}
    foreach ($s in $Ast.EndBlock.Statements) {
        if ($s -is "$t.FunctionDefinitionAst") { $nodes["fn:$($s.Name)"] = @($s); continue }
        if ($s.Extent.Text -match '^\s*Test-Case ') { continue }
        foreach ($a in $s.FindAll({ param($x) $x -is [System.Management.Automation.Language.AssignmentStatementAst] }, $true)) {
            $n = "var:$([regex]::Match($a.Left.Extent.Text, '\$(?:(?:script|global):)?(\w+)').Groups[1].Value)"
            $nodes[$n] = @($nodes[$n] | Where-Object { $_ }) + @($a.Right)
        }
    }
    $direct = {
        param($Node)
        $why = @(); $refs = @(); $local = @{}
        $all = @($Node.FindAll({ param($x) $x -is [System.Management.Automation.Language.CommandAst] -or $x -is [System.Management.Automation.Language.VariableExpressionAst] -or $x -is [System.Management.Automation.Language.AssignmentStatementAst] -or $x -is [System.Management.Automation.Language.ParameterAst] -or $x -is [System.Management.Automation.Language.ForEachStatementAst] }, $true))
        foreach ($x in $all) {
            $l = if ($x -is "$t.AssignmentStatementAst") { $x.Left.Extent.Text } elseif ($x -is "$t.ParameterAst") { $x.Name.Extent.Text } elseif ($x -is "$t.ForEachStatementAst") { $x.Variable.Extent.Text } else { '' }
            foreach ($m in [regex]::Matches($l, '\$(\w+)')) { $local[$m.Groups[1].Value] = $true }
        }
        foreach ($x in $all) {
            if ($x -is "$t.VariableExpressionAst") { $n = $x.VariablePath.UserPath -replace '^(script|global):', ''; if (-not $local.ContainsKey($x.VariablePath.UserPath)) { $refs += "var:$n" }; continue }
            if ($x -isnot "$t.CommandAst") { continue }
            $text = $x.Extent.Text
            $refs += "fn:$($x.GetCommandName())"
            if ($text -match '\bls-files\b') { $why += 'git ls-files' }
            if ($text -match "^Invoke-Native\s+'(cargo|node|rustc|rustup|rustfmt)'") { $why += "running $($Matches[1])" }
            if ($text -match '^(Get-LiveCrates|New-LiveReader)\b') { $why += 'the live workspace' }
            if ($text -match "^(Read-Text|Get-JsonFile|Get-TomlSections|Join-Path\s+\`$root|(Get-ChildItem|Test-Path|Get-Item|Resolve-Path)\s+-LiteralPath)\s+[`"']([^`"']+)" -and $Matches[3] -notmatch '^(\.github|\.githooks|scripts)(/|$)' -and $Matches[3] -notmatch '^target/') { $why += $Matches[3] }
        }
        @{ Why = @($why | Select-Object -Unique); Refs = @($refs | Select-Object -Unique) }
    }
    $facts = @{}
    foreach ($c in @($Ast.FindAll({ param($a) $a -is [System.Management.Automation.Language.CommandAst] -and $a.GetCommandName() -eq 'Test-Case' }, $true) | Where-Object { $_.Extent.Text -match '^Test-Case -ScriptCase\b' })) {
        $first = & $direct $c.CommandElements[-1]
        $seen = @{}
        $todo = New-Object System.Collections.Generic.Queue[string]
        foreach ($w in $first.Why) { "$($c.CommandElements[2].Extent.Text): reads $w" }
        foreach ($r in $first.Refs) { $todo.Enqueue($r) }
        while ($todo.Count) {
            $n = $todo.Dequeue()
            if ($seen.ContainsKey($n) -or -not $nodes.ContainsKey($n)) { continue }
            $seen[$n] = $true
            if (-not $facts.ContainsKey($n)) { $facts[$n] = @($nodes[$n] | ForEach-Object { & $direct $_ }) }
            foreach ($f in $facts[$n]) {
                foreach ($w in $f.Why) { "$($c.CommandElements[2].Extent.Text): reads $w through $($n -replace '^\w+:', '')" }
                foreach ($r in $f.Refs) { $todo.Enqueue($r) }
            }
        }
    }
}

Test-Case -ScriptCase 'T-P1.0-454 (unit)' 'a marked case that reads a repo file outside .github/, .githooks/ and scripts/ fails, a swallowed error or not; no marked case reaches such a file through a shared variable or helper (C24.34)' {
    foreach ($k in @(
            @('a the three folders', 'scripts/ci.ps1;.github/workflows/ci.yml;.githooks/pre-push;Scripts\ci.ps1', $true),
            @('b a docs file', 'docs/ci.md', $false),
            @('c a crate file', 'crates/ipc/src/lib.rs', $false),
            @('d an app file', 'app/package.json', $false),
            @('e a root file', 'Cargo.toml', $false),
            @('f out of scripts/ again', 'scripts/../Cargo.toml', $false),
            @('g a near miss', 'scripts2/x', $false),
            @('g a near miss of .github', '.github-x/y', $false),
            @('i backslashes', 'docs\ci.md', $false))) {
        $reads = @($k[1] -split ';' | ForEach-Object { "`$null = Read-Text '$_'" }) -join "`n"
        foreach ($body in @($reads, "try { $reads } catch { }")) {
            $r = Invoke-CaseRunner "Test-Case -ScriptCase 'M' 'x' { $body }" $false
            if ($k[2] -ne (@($r.Failures).Count -eq 0)) { "454$($k[0]): failures '$($r.Failures -join ', ')', expected passing=$($k[2]): $($r.Said)" }
            if (-not $k[2] -and $r.Said -cnotmatch [regex]::Escape(($k[1] -replace '\\', '/' -replace '^scripts/\.\./', ''))) { "454$($k[0]): the failure does not name the file: $($r.Said)" }
        }
    }
    foreach ($k in @(@('Get-JsonFile', '$null = Get-JsonFile ''app/package.json'''), @('cargo metadata', '$null = Get-CargoMetadata'))) {
        if (@((Invoke-CaseRunner "Test-Case -ScriptCase 'M' 'x' { $($k[1]) }" $false).Failures).Count -ne 1) { "454: a marked case that reads through $($k[0]) passes" }
    }
    $r = Invoke-CaseRunner "Test-Case -ScriptCase 'M' 'x' { `$null = Read-Text 'docs/ci.md' }`nTest-Case 'U' 'x' { `$null = Read-Text 'docs/ci.md' }`nTest-Case -ScriptCase 'N' 'x' { }" $false
    if ((@($r.Failures) -join ',') -cne 'M x') { "454: failures '$($r.Failures -join ', ')', expected the marked reader alone" }
    Get-MarkProblems $selfAst
    $mark = 'Test-Case -ScriptCase'
    foreach ($k in @(
            @('a shared variable', "`$p = Read-Text 'app/package.json'`n$mark 'M' 'x' { `$p }"),
            @('a variable of a variable', "`$p = Read-Text 'app/package.json'`n`$q = `$p.Length`n$mark 'M' 'x' { `$q }"),
            @('a function', "function F { Read-Text 'docs/x.md' }`n$mark 'M' 'x' { F }"),
            @('a function that reads the shared variable', "`$p = Read-Text 'Cargo.lock'`nfunction F { `$p }`n$mark 'M' 'x' { F }"),
            @('the tracked files', "`$w = @(& git ls-files 'app')`n$mark 'M' 'x' { `$w }"),
            @('the live metadata', "function G { Invoke-Native 'cargo' @('metadata') }`n$mark 'M' 'x' { G }"),
            @('the live workspace', "$mark 'M' 'x' { Get-LiveCrates }"),
            @('a path under the root', "$mark 'M' 'x' { [System.IO.File]::Copy((Join-Path `$root 'rust-toolchain.toml'), 'y') }"))) {
        $a = [System.Management.Automation.Language.Parser]::ParseInput($k[1], [ref]$null, [ref]$null)
        if (-not @(Get-MarkProblems $a).Count) { "454 self-test: the audit misses $($k[0])" }
        $a = [System.Management.Automation.Language.Parser]::ParseInput($k[1].Replace($mark, 'Test-Case'), [ref]$null, [ref]$null)
        if (@(Get-MarkProblems $a).Count) { "454 self-test: the audit flags an unmarked case with $($k[0])" }
    }
    $a = [System.Management.Automation.Language.Parser]::ParseInput("`$p = Read-Text 'app/x'`n`$q = Read-Text 'scripts/ci.ps1'`n$mark 'M' 'x' { `$p = 1; `$p; `$q }", [ref]$null, [ref]$null)
    if (@(Get-MarkProblems $a).Count) { '454 self-test: the audit flags a local variable or a file under scripts/' }
}

# N2, C24.34: problems with the skip switch in $Files, path -> text.
function Test-SkipSwitch([hashtable]$Files) {
    $call = "    if (-not `$plan['scriptCases'].Run) { `$staticArgs += '-$skipName' }"
    foreach ($p in @($Files.Keys | Sort-Object)) {
        $text = [string]$Files[$p]
        $n = [regex]::Matches($text, "(?i)$skipName").Count
        if ($p -ceq 'scripts/tests/static.ps1') {
            if ([regex]::Matches($text, "(?m)^param\(\[switch\]\`$$skipName\)$").Count -ne 1) { "${p}: does not define the switch exactly once" }
            if ($text -match "(?i)-$skipName|\`$(\w+:)?$skipName\s*=|\[switch\]\`$$skipName\s*=") { "${p}: passes or sets the switch itself" }
        }
        elseif ($p -ceq 'scripts/ci.ps1') {
            if (@($text -split "`r?`n" | Where-Object { $_ -ceq $call }).Count -ne 1 -or $n -ne 1) { "${p}: names the switch other than in its one computed call" }
            if ($text -notmatch "(?m)^    \`$staticArgs = @\([^\r\n]*'-File', \(Join-Path \`$root 'scripts/tests/static\.ps1'\)\)$" -or [regex]::Matches($text, '\$staticArgs\s*\+?=').Count -ne 2) { "${p}: static.ps1's arguments are built in another way" }
            if ($text -match "\`$plan\['scriptCases'\]\s*=|\`$plan\.scriptCases\s*=") { "${p}: sets the decision itself" }
        }
        elseif ($n) { "${p}: names the switch" }
        # PowerShell accepts any beginning of the name.
        foreach ($m in [regex]::Matches($text, "(?i)static\.ps1['`")]*[\s,]+['`"]?-s[a-z]*")) { "${p}: calls static.ps1 with '$($m.Value)'" }
    }
}
# N2, C24.35: problems with the base the workflow gives a full run.
function Test-FullRunBase([string]$Yaml) {
    $steps = @(Get-WorkflowSteps $Yaml)
    foreach ($s in $steps) {
        foreach ($m in [regex]::Matches($s.Text, '(?m)^[^#\r\n]*scripts[\\/]ci\.ps1([^\r\n]*)$')) {
            $a = $m.Groups[1].Value
            if ($a -match '-Mode\b' -and $a -notmatch '-Mode[\s'',]+full\b') { continue }
            if ($a -notmatch '(?i)\s-b[a-z]*\b') { continue }
            $b = [regex]::Match($a, '\s-Base %(\w+)%(\s|$)')
            if (-not $b.Success) { "$($s.Name): a full run gets a base other than an environment variable: $($a.Trim())"; continue }
            $src = @([regex]::Matches($s.Text, "(?m)^\s+$($b.Groups[1].Value):\s*(.+?)\s*$") | ForEach-Object { $_.Groups[1].Value })
            $id = if ($src.Count -eq 1) { [regex]::Match($src[0], "^\`$\{\{\s*steps\.([\w-]+)\.outputs\.sha\s*(\|\|\s*'none'\s*)?\}\}$").Groups[1].Value } else { '' }
            $from = @($steps | Where-Object { $id -and $_.Job -eq $s.Job -and $_.Id -ceq $id })
            if ($from.Count -ne 1 -or $from[0].Name -notmatch 'checker baseline' -or [array]::IndexOf($steps, $from[0]) -gt [array]::IndexOf($steps, $s)) { "$($s.Name): a full run's base comes from '$($src -join "', '")', not the baseline step's output" }
        }
    }
}

Test-Case -ScriptCase 'T-P1.0-455 (static)' 'nothing under .github/, .githooks/ or scripts/ passes the skip switch but the one computed call in ci.ps1, and the workflow gives a full run no base but the baseline step''s output (N2, C24.34, C24.35)' {
    $files = @{}
    foreach ($d in @('.github', '.githooks', 'scripts')) {
        foreach ($f in @(Get-ChildItem -LiteralPath $d -Recurse -File -Force)) {
            $rel = $f.FullName.Substring([System.IO.Path]::GetFullPath($root).TrimEnd('\').Length + 1).Replace('\', '/')
            if ($rel -notmatch '(^|/)node_modules/') { $files[$rel] = Read-Text $rel }
        }
    }
    if (-not $files.ContainsKey('scripts/tests/static.ps1') -or -not $files.ContainsKey('.githooks/pre-push')) { 'the search did not find static.ps1 or the pre-push hook' }
    Test-SkipSwitch $files
    Test-FullRunBase $ciYml
    $run = 'powershell -File scripts/tests/static.ps1'
    $good = "    if (-not `$plan['scriptCases'].Run) { `$staticArgs += '-$skipName' }"
    foreach ($k in @(
            @('a call in the workflow', '.github/workflows/ci.yml', "$ciYml`n      - run: $run -$skipName`n"),
            @('a call in the hook', '.githooks/pre-push', "$prePush`n$run -$skipName`n"),
            @('a call in another script', 'scripts/ci-like.ps1', "$run -$skipName"),
            @('a second call in ci.ps1', 'scripts/ci.ps1', "$ciPs1`n$run -$skipName`n"),
            @('a constant for the decision', 'scripts/ci.ps1', $ciPs1.Replace($good, "    if (`$true) { `$staticArgs += '-$skipName' }")),
            @('a decision set by hand', 'scripts/ci.ps1', "$ciPs1`n`$plan['scriptCases'] = @{ Run = `$false; Why = 'x' }`n"),
            @('a shortened switch', 'scripts/ci-like.ps1', "$run -Skip"),
            @('one letter', '.githooks/pre-push', "$run -s"),
            @('a list of arguments', 'scripts/ci-like.ps1', "Start-Process powershell -ArgumentList '-File', 'scripts/tests/static.ps1', '$('-Skip')S'"),
            @('other letter case', 'scripts/ci-like.ps1', "$run -$($skipName.ToLowerInvariant())"),
            @('a splat', 'scripts/ci-like.ps1', "`$a = @{ $skipName = `$true }"),
            @('static.ps1 turning it on', 'scripts/tests/static.ps1', "$selfText`nif (`$env:X) { `$$skipName = `$true }`n"),
            @('on by default', 'scripts/tests/static.ps1', $selfText.Replace("param([switch]`$$skipName)", "param([switch]`$$skipName = `$true)")))) {
        if ($k[2] -ceq $files[$k[1]]) { "455 self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not @(Test-SkipSwitch @{ $k[1] = $k[2] } | Where-Object { $_.StartsWith("$($k[1]):") }).Count) { "455 self-test: the check misses $($k[0])" }
    }
    $line = [regex]::Match($ciYml, '(?m)^ +run: powershell [^\r\n]*-Mode full[^\r\n]*$').Value
    $from = [regex]::Match($ciYml, "(?m)^ +\w+: \`$\{\{ steps\.[\w-]+\.outputs\.sha \|\| 'none' \}\}$").Value
    if (-not $line -or -not $from) { '455 self-test: the full run or its base was not found'; return }
    foreach ($k in @(
            @('HEAD', $line, ($line -replace '-Base \S+', '-Base HEAD')),
            @('the tested commit', $line, ($line -replace '-Base \S+', '-Base $${{ github.sha }}')),
            @('github.sha through the environment', $from, ($from -replace '\$\{\{.*$', '$${{ github.sha }}')),
            @('a repository variable', $from, ($from -replace '\$\{\{.*$', '$${{ vars.CHECKER_BASE }}')),
            @('another step''s output', $from, ($from -replace 'steps\.[\w-]+', 'steps.select')),
            @('a fallback that skips', $from, $from.Replace("'none'", 'github.sha')),
            @('a full run by default mode', $line, ($line -replace '-Mode full ', '' -replace '-Base \S+', '-Base HEAD')),
            @('a shortened -Base', $line, ($line -replace '-Base \S+', '-Ba HEAD')))) {
        $y = $ciYml.Replace($k[1], $k[2])
        if ($y -ceq $ciYml) { "455 self-test: the sample '$($k[0])' changed nothing"; continue }
        if (-not @(Test-FullRunBase $y).Count) { "455 self-test: the check misses the base $($k[0])" }
    }
    if (@(Test-FullRunBase $ciYml.Replace($line, ($line -replace ' -Base \S+', ''))).Count) { '455: a full run with no base, which runs the tests, is refused' }
}

# The code of a .mjs file: its comments cut out, a // inside a string or a template kept.
function Remove-JsComments([string]$Text) { [regex]::Replace($Text, '("(?:\\.|[^"\\\n])*"|''(?:\\.|[^''\\\n])*''|`(?:\\.|[^`\\])*`)|//[^\n]*|/\*[\s\S]*?\*/', '$1') }

# C24.35: the files under scripts/ that the checker's tests load, path -> text (.mjs files only); $Text stands in for the files it names.
function Get-CheckerLoads([hashtable]$Text = @{}) {
    $todo = New-Object System.Collections.Generic.Queue[string]
    $todo.Enqueue('scripts/tests/ui-checks.test.mjs')
    $seen = @{}
    while ($todo.Count) {
        $p = $todo.Dequeue()
        if ($seen.ContainsKey($p)) { continue }
        $seen[$p] = ''
        if ($p -notmatch '\.mjs$') { continue }
        $t = if ($Text.ContainsKey($p)) { $Text[$p] } else { Read-Text $p }
        $seen[$p] = $t
        foreach ($m in [regex]::Matches($t, '(?:from|import)\s*\(?\s*"\./([^"]+)"')) { $todo.Enqueue("scripts/tests/$($m.Groups[1].Value)") }
        foreach ($m in [regex]::Matches($t, '"(scripts/[\w./-]+\.\w+)"')) { $todo.Enqueue($m.Groups[1].Value) }
    }
    $seen
}

# C24.35: why running only the tests $Pattern picks is not enough when ui-shots.mjs alone changed; $Text as above.
function Test-ShotsPattern([string]$Pattern, [hashtable]$Text = @{}) {
    $tests = 'scripts/tests/ui-checks.test.mjs'
    $loads = Get-CheckerLoads $Text
    $code = Remove-JsComments $loads[$tests]
    $found = @([regex]::Matches($code, '(?ms)^test\(\s*"((?:\\.|[^"\\\n])*)",.*?^(?:\}\)|\));'))
    $all = [regex]::Matches($code, '(?m)^\s*(?:test|it|describe|suite)(?:\.\w+)?\(').Count
    if ($found.Count -ne $all -or $all -lt 50) { "read $($found.Count) of the $all tests in $tests" }
    $picked = @($found | Where-Object { $_.Groups[1].Value -cmatch $Pattern } | ForEach-Object { $_.Groups[1].Value })
    $using = @($found | Where-Object { $_.Value -cmatch 'ui-shots' } | ForEach-Object { $_.Groups[1].Value })
    if ($picked.Count -ne 1) { "the pattern $Pattern picks $($picked.Count) tests, not one: $($picked -join ' / ')" }
    foreach ($n in $using) { if ($picked -cnotcontains $n) { "the test '$n' uses ui-shots.mjs and is not picked" } }
    foreach ($n in $picked) { if ($using -cnotcontains $n) { "the picked test '$n' does not use ui-shots.mjs" } }
    foreach ($m in $found) { $code = $code.Replace($m.Value, '') }
    if ($code -cmatch 'ui-shots') { "$tests uses ui-shots.mjs outside its tests" }
    foreach ($p in @($loads.Keys | Where-Object { $_ -cnotin @($tests, 'scripts/tests/ui-shots.mjs') } | Sort-Object)) {
        if ((Remove-JsComments $loads[$p]) -cmatch 'ui-shots') { "$p, which the checker's tests load, uses ui-shots.mjs" }
    }
}

$checkerTestsStart = '$plan[''checkerTests''] = '
# C24.35: the name pattern in the command ci.ps1 runs when ui-shots.mjs alone changed.
function Get-ShotsPattern {
    $p = & { function Invoke-NativeUtf8 { @{ Code = 0; Out = 'abc' } }; function Get-GitRecords { 'scripts/tests/ui-shots.mjs' }; Get-CheckerTestsPlan 'abc' }
    $calls = @((Invoke-CiStatements $checkerTestsStart 2 @{ ui = @{ Run = $true; Why = 'WHY' } } 0 'abc' $p).Calls) -join '|'
    $m = [regex]::Match($calls, '^node --test --test-name-pattern=(\S+) scripts/tests/ui-checks\.test\.mjs$')
    if (-not $m.Success) { throw "with ui-shots.mjs alone changed ci.ps1 calls '$calls', which has no name pattern" }
    $m.Groups[1].Value
}

Test-Case -ScriptCase 'T-P1.0-456 (unit)' 'the checker files are the listed ones, each alone or among others, and every file the checker''s tests load under scripts/ is one; only the test ci.ps1 picks when ui-shots.mjs alone changed uses that file (C24.35)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $yes = @('scripts/tests/ui-checks.mjs', 'scripts/tests/ui-access.mjs', 'scripts/tests/ui-checks.test.mjs', 'scripts/tests/ui-colours.json', 'scripts/tests/ui-new.json', 'scripts/tests/ui-checks-pages/a.html', 'scripts/tests/ui-checks-pages/preview/deep/a.tsx', 'scripts/package.json', 'scripts/pnpm-lock.yaml')
    $no = @('scripts/ci.ps1', 'scripts/tests/static.ps1', 'scripts/tests/ui-shots.ps1', 'app/src/main.ts', 'app/package.json', 'app/pnpm-lock.yaml', 'scripts/tests/sub/ui-x.mjs', 'scripts/package.json.bak', 'x/scripts/package.json', 'scripts/tests/ui-checks-pagesx/a.html', 'docs/ci.md')
    foreach ($p in $yes) { if ((Test-CheckerChange @($p)) -ne $true) { "$p alone does not run the tests" }; if ((Test-CheckerChange @($no + $p)) -ne $true) { "$p among others does not run the tests" } }
    foreach ($p in $no) { if ((Test-CheckerChange @($p)) -ne $false) { "$p alone runs the tests" } }
    if ((Test-CheckerChange $no) -ne $false -or (Test-CheckerChange @()) -ne $false) { 'other files, or no change, run the tests' }
    $seen = Get-CheckerLoads
    foreach ($p in @($seen.Keys | Sort-Object)) { if (-not (Test-CheckerChange @($p))) { "the checker's tests load $p, whose change does not run them" } }
    if ($seen.Count -lt 6) { "self-test: only $($seen.Count) files of the checker were found: $(@($seen.Keys | Sort-Object) -join ', ')" }
    $pattern = Get-ShotsPattern
    Test-ShotsPattern $pattern
    $tests = 'scripts/tests/ui-checks.test.mjs'; $module = 'scripts/tests/ui-keyboard.mjs'
    $texts = @{ $tests = $seen[$tests]; $module = $seen[$module] }
    $plant = { param([string]$Name, [string]$Line) "`ntest(`"$Name`", async () => {`n  $Line`n});`n" }
    foreach ($k in @(
            @('h a second test', $tests, ($texts[$tests] + (& $plant 'U4-999 planted' 'go("scripts/tests/ui-shots.mjs");')), 'U4-999 planted'),
            @('h a second test over several lines', $tests, ($texts[$tests] + "`ntest(`n  `"U4-999 planted`",`n  { timeout: 1 },`n  async () => import(`"./ui-shots.mjs`"),`n);`n"), 'U4-999 planted'),
            @('h a use after a // in a string', $tests, ($texts[$tests] + (& $plant 'U4-999 planted' 'go("http://a", "ui-shots.mjs");')), 'U4-999 planted'),
            @('i a shared constant', $tests, ($texts[$tests] + "`nconst PLANTED = `"scripts/tests/ui-shots.mjs`";`n"), 'outside its tests'),
            @('j a loaded module', $module, ($texts[$module] + "`nexport * from `"./ui-shots.mjs`";`n"), 'ui-keyboard\.mjs, which'),
            @('k U4-56 renamed', $tests, $texts[$tests].Replace('test("U4-56 ', 'test("U4-560 '), 'picks 0 tests'),
            @('l a second name that matches', $tests, ($texts[$tests] + (& $plant 'U4-56 planted' 'go();')), 'picks 2 tests'),
            @('o a longer name with the same start', $tests, ($texts[$tests] + (& $plant 'U4-56-2 planted' 'go();') + (& $plant 'U4-560 planted' 'go();')), ''),
            @('m U4-56 without ui-shots.mjs', $tests, $texts[$tests].Replace('ui-shots.mjs', 'ui-parts.mjs'), 'does not use ui-shots'),
            @('a test whose name can not be read', $tests, ($texts[$tests] + "`ntest(NAME, async () => {`n  go();`n});`n"), '^read \d+ of'),
            @('n comments in a test', $tests, ($texts[$tests] + (& $plant 'U4-999 planted' "// ui-shots.mjs`n  go(); /* ui-shots.mjs */ // `"ui-shots.mjs`"")), ''),
            @('n a comment in a loaded module', $module, ($texts[$module] + "`n// what ui-shots.mjs shares`n"), ''))) {
        if ($k[2] -ceq $texts[$k[1]]) { "456 self-test: the sample '$($k[0])' changed nothing"; continue }
        $said = @(Test-ShotsPattern $pattern @{ $k[1] = $k[2] })
        if (-not $k[3] -and $said.Count) { "456 self-test: $($k[0]) counts as a use: $($said -join '; ')" }
        if ($k[3] -and -not @($said | Where-Object { $_ -cmatch $k[3] }).Count) { "456 self-test: the check misses $($k[0]): '$($said -join '; ')'" }
    }
}

Test-Case -ScriptCase 'T-P1.0-457 (unit)' 'a full run runs the checker''s own tests unless its base is a readable commit since which no checker file changed, and only U4-56 when ui-shots.mjs alone did; the base decides that step alone (C24.35)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $repo = New-TempDir 'checker-base'
    try {
        $git = { param([string[]]$A) $r = Invoke-Native 'git' (@('-c', 'user.name=t', '-c', 'user.email=t@invalid', '-c', 'commit.gpgsign=false', '-c', 'core.autocrlf=false') + $A) $null $repo; if ($r.Code -ne 0) { throw "git $($A -join ' ') failed ($($r.Code))" }; $r.Out }
        $commit = { param([string]$Path, [string]$Text) $f = Join-Path $repo $Path; [void](New-Item -ItemType Directory -Force -Path (Split-Path $f)); [System.IO.File]::WriteAllText($f, $Text); & $git @('add', '-A') | Out-Null; & $git @('commit', '-q', '-m', $Path) | Out-Null; "$(& $git @('rev-parse', 'HEAD'))".Trim() }
        & $git @('init', '-q') | Out-Null
        $first = & $commit 'scripts/tests/ui-checks.mjs' 'one'
        $edited = & $commit 'scripts/tests/ui-checks.mjs' 'two'
        $page = & $commit 'app/src/x.ts' 'a'
        $tree = "$(& $git @('rev-parse', 'HEAD^{tree}'))".Trim()
        $ask = { param([string]$B) Push-Location -LiteralPath $repo; try { Get-CheckerTestsPlan $B } finally { Pop-Location } }
        $rows = @(
            @('a no base', '', $true, 'no passing'),
            @('c none', 'none', $true, 'no passing'),
            @('d a commit git does not have', 'deadbeefdeadbeefdeadbeefdeadbeefdeadbeef', $true, 'fail closed'),
            @('d no revision', 'not a commit', $true, 'fail closed'),
            @('e a tree', $tree, $true, 'fail closed'),
            @('h a checker file changed', $first, $true, 'scripts/tests/ui-checks\.mjs'),
            @('g only app/ changed', $edited, $false, 'no checker file changed'),
            @('i HEAD itself', $page, $false, 'no checker file changed')
        )
        foreach ($k in $rows) {
            $p = & $ask $k[1]
            if ($p.Run -ne $k[2] -or $p.Why -cnotmatch $k[3]) { "457$($k[0]): run=$($p.Run) because '$($p.Why)', expected $($k[2]) and /$($k[3])/" }
        }
        $p = & { function Get-GitRecords { throw 'no diff' }; & $ask $edited }
        if (-not $p.Run -or $p.Why -notmatch 'fail closed') { "457f a diff that fails: run=$($p.Run) because '$($p.Why)'" }
        [void](& $commit 'scripts/tests/ui-checks.mjs' 'three')
        [void](& $commit 'scripts/tests/ui-checks.mjs' 'two')
        $p = & $ask $page
        if ($p.Run) { "457j changed and changed back: runs because '$($p.Why)'" }
        & $git @('rm', '-q', 'scripts/tests/ui-checks.mjs') | Out-Null
        & $git @('commit', '-q', '-m', 'gone') | Out-Null
        if (-not (& $ask $page).Run) { '457: a deleted checker file does not run the tests' }
        $shots = 'scripts/tests/ui-shots.mjs'
        $shotsPattern = Get-ShotsPattern
        if ('U4-56 a' -cnotmatch $shotsPattern -or 'U4-560 a' -cmatch $shotsPattern -or 'U4-56-2 a' -cmatch $shotsPattern -or 'x U4-56 a' -cmatch $shotsPattern) { "457: the pattern $shotsPattern is not for U4-56 alone" }
        # Runs ci.ps1's own step on the decision $P, which must run 'all', 'U4-56' or 'none'.
        $step = {
            param([string]$Id, $P, [string]$Want)
            $cmd = @{ all = 'node --test scripts/tests/ui-checks.test.mjs'; 'U4-56' = "node --test --test-name-pattern=$shotsPattern scripts/tests/ui-checks.test.mjs"; none = '' }[$Want]
            $r = Invoke-CiStatements $checkerTestsStart 2 @{ ui = @{ Run = $true; Why = 'WHY' } } 0 'BASE' $P
            if ((@($r.Calls) -join '|') -cne $cmd) { "457${Id}: called '$(@($r.Calls) -join ' | ')', expected '$cmd' ($($P.Why))" }
            $status = if ($Want -eq 'none') { 'skipped' } else { 'ran' }
            if (@($r.Logs | Where-Object { $_.EndsWith("| $status | $($P.Why)", [System.StringComparison]::Ordinal) }).Count -ne 1) { "457${Id}: the summary does not say $status with the reason: $(@($r.Logs) -join ' / ')" }
            if (@($r.Said | Where-Object { $_.Contains($P.Why) }).Count -ne 1) { "457${Id}: the log does not give the reason: $(@($r.Said) -join ' / ')" }
            if ($Want -eq 'U4-56' -and ($P.Why -cnotmatch 'ui-shots\.mjs' -or $P.Why -cnotmatch 'U4-56\b')) { "457${Id}: the reason does not name ui-shots.mjs and U4-56: $($P.Why)" }
        }
        # Commits each change on top of $From, a text of $null deletes the file, and asks for the decision since $From.
        $after = {
            param([string]$From, [object[]]$Commits)
            & $git @('checkout', '-q', '-f', '--detach', $From) | Out-Null
            foreach ($c in $Commits) {
                foreach ($f in $c.Keys) { $full = Join-Path $repo $f; if ($null -eq $c[$f]) { [System.IO.File]::Delete($full) } else { [void](New-Item -ItemType Directory -Force -Path (Split-Path $full)); [System.IO.File]::WriteAllText($full, $c[$f]) } }
                & $git @('add', '-A') | Out-Null
                & $git @('commit', '-q', '-m', 'x') | Out-Null
            }
            & $ask $From
        }
        $others = @('scripts/tests/ui-checks.mjs', 'scripts/tests/ui-checks.test.mjs', 'scripts/tests/ui-access.mjs', 'scripts/tests/ui-colours.json', 'scripts/tests/ui-checks-pages/a.html', 'scripts/package.json', 'scripts/pnpm-lock.yaml')
        $all = @{ $shots = 'one' }
        foreach ($f in $others) { $all[$f] = 'one' }
        [void](& $after $page @($all))
        $base = "$(& $git @('rev-parse', 'HEAD'))".Trim()
        & $step 'k edited' (& $after $base @(@{ $shots = 'two' })) 'U4-56'
        & $step 'l deleted' (& $after $base @(@{ $shots = $null })) 'U4-56'
        & $step 'm beside other files' (& $after $base @(@{ $shots = 'two'; 'app/src/x.ts' = 'b'; 'scripts/ci.ps1' = 'b'; 'scripts/tests/ui-shots.ps1' = 'b'; 'docs/ci.md' = 'b' })) 'U4-56'
        foreach ($f in $others + @('scripts/tests/ui-new.mjs', 'scripts/tests/ui-checks-pages/deep/b.html')) {
            & $step "h $f alone" (& $after $base @(@{ $f = 'two' })) 'all'
            & $step "n $f too" (& $after $base @(@{ $shots = 'two'; $f = 'two' })) 'all'
        }
        & $step 'n another one deleted' (& $after $base @(@{ $shots = 'two'; 'scripts/tests/ui-access.mjs' = $null })) 'all'
        & $step 'n both deleted' (& $after $base @(@{ $shots = $null; 'scripts/tests/ui-access.mjs' = $null })) 'all'
        & $step 'o renamed' (& $after $base @(@{ $shots = $null; 'scripts/tests/ui-shots2.mjs' = 'one' })) 'all'
        & $step 'p changed back' (& $after $base @(@{ $shots = 'two' }, @{ $shots = 'one' })) 'none'
        & $step 'q changed back, another one not' (& $after $base @(@{ $shots = 'two' }, @{ $shots = 'one'; 'scripts/tests/ui-checks.mjs' = 'two' })) 'all'
        [void](& $after $base @(@{ $shots = 'two' }))
        foreach ($b in @('', 'none', 'deadbeefdeadbeefdeadbeefdeadbeefdeadbeef', 'not a commit', $tree)) { & $step "a to e, base '$b'" (& $ask $b) 'all' }
        & $step 'f a diff that fails' (& { function Get-GitRecords { throw 'no diff' }; & $ask $base }) 'all'
        if ((Invoke-CiStatements $checkerTestsStart 2 @{ ui = @{ Run = $true; Why = 'WHY' } } 1 'BASE' (& $ask $base)).Stopped -notmatch 'STOP-CI') { '457: a failing U4-56 does not stop the run' }
    }
    finally { Remove-Item -LiteralPath $repo -Recurse -Force -ErrorAction SilentlyContinue }
    $start = $checkerTestsStart
    $on = @{ Run = $true; Why = 'WHY' }; $off = @{ Run = $false; Why = 'WHY' }
    foreach ($k in @(@('runs', @{ ui = $on }, $on, 1), @('skipped', @{ ui = $on }, $off, 0), @('no browser checks', @{ ui = $off }, $on, 0))) {
        $r = Invoke-CiStatements $start 2 $k[1] 0 'BASE' $k[2]
        $want = if ($k[3]) { 'node --test scripts/tests/ui-checks.test.mjs' } else { '' }
        if ((@($r.Calls) -join '|') -cne $want) { "457 $($k[0]): called '$(@($r.Calls) -join ' | ')', expected '$want'" }
        $status = if ($k[3]) { 'ran' } else { 'skipped' }
        if (@($r.Logs | Where-Object { $_ -cmatch "\| $status \| WHY$" }).Count -ne 1) { "457 $($k[0]): the summary does not say $status with the reason: $(@($r.Logs) -join ' / ')" }
        if ($k[1].ui.Run -and @($r.Said) -cnotcontains "base='BASE'") { "457 $($k[0]): the decision does not get -Base" }
    }
    if ((Invoke-CiStatements $start 2 @{ ui = $on } 1 '' $on).Stopped -notmatch 'STOP-CI') { '457: a failing test of the checker does not stop the run' }
    if ([regex]::Matches($ciPs1, 'ui-checks\.test\.mjs').Count -ne 1) { '457: ci.ps1 names the checker''s tests more than once' }
    foreach ($s in @('ui-checks.mjs', 'ui-shots.mjs')) { if ($ciPs1 -notmatch "if \(Select-Step \`$plan 'ui' '[^']+'\) \{\r?\n    Invoke-Step '[^']+' \{ & node scripts/tests/$([regex]::Escape($s)) \}") { "457: $s does not run in every full run" } }
    $full = @($ciAst.EndBlock.Statements | Where-Object { $_ -is [System.Management.Automation.Language.IfStatementAst] -and $_.Clauses[0].Item1.Extent.Text -ceq '$Mode -eq ''full''' })
    if ($full.Count -ne 1 -or (@($full[0].Clauses[0].Item2.Statements | ForEach-Object { $_.Extent.Text }) -join "`n") -cnotmatch "^\`$fullWhy = 'full mode'\nif \(\`$Base\) \{ Write-Host [^\r\n]* \}$") { '457: full mode does more with -Base than say what it decides' }
    $uses = @($ciPs1.Substring($ciPs1.IndexOf('# 7. Rust')) -split "`r?`n" | Where-Object { $_ -cmatch '\$Base\b' })
    if ($uses.Count -ne 1 -or -not $uses[0].StartsWith($start)) { "457: after the Rust steps -Base is read by: $($uses -join ' | ')" }
}

Test-Case 'T-P1.0-460 (unit)' 'with only U4-56 picked the step fails unless exactly one test ran and passed, on real node output; a run of all the tests is judged by node alone (C24.35)' {
    if ($cutsLoadError) { "could not load ci.ps1's functions: $cutsLoadError"; return }
    $dir = New-TempDir 'short-run'
    $short = @{ Run = $true; Only = 'U4-56'; Why = 'WHY' }; $whole = @{ Run = $true; Why = 'WHY' }
    $good = 'test("U4-56 a", () => {});'; $bad = 'test("U4-57 b", () => { throw new Error("no"); });'
    try {
        foreach ($k in @(
                @('a one pass', $short, $good, $true),
                @('a one pass, the tests it leaves out would fail', $short, "$good $bad test(`"U4-56-2 c`", () => { throw 1; }); test(`"U4-560 d`", () => { throw 1; });", $true),
                @('b no match', $short, 'test("U4-57 a", () => {});', $false),
                @('b only a longer name', $short, 'test("U4-56-2 a", () => {}); test("U4-560 b", () => {});', $false),
                @('b no test at all', $short, '', $false),
                @('c skipped', $short, 'test("U4-56 a", { skip: true }, () => {});', $false),
                @('c skipped with a reason', $short, 'test("U4-56 a", { skip: "no Edge" }, () => {});', $false),
                @('c skipped from inside', $short, 'test("U4-56 a", (t) => t.skip("no Edge"));', $false),
                @('c a todo that fails', $short, 'test("U4-56 a", { todo: true }, () => { throw new Error("no"); });', $false),
                @('d two passes', $short, "$good test(`"U4-56 b`", () => {});", $false),
                @('d one pass and one skipped', $short, "$good test(`"U4-56 b`", { skip: true }, () => {});", $false),
                @('e a failure', $short, 'test("U4-56 a", () => { throw new Error("no"); });', $false),
                @('f all, without U4-56', $whole, 'test("U4-57 a", () => {}); test("U4-58 b", () => {});', $true),
                @('f all, one skipped', $whole, "$good test(`"U4-57 b`", { skip: true }, () => {});", $true),
                @('f all, a failure', $whole, "$good $bad", $false))) {
            $file = Join-Path $dir 'planted.test.mjs'
            [System.IO.File]::WriteAllText($file, "import { test } from `"node:test`";`n$($k[2])`n")
            $r = Invoke-CiStatements $checkerTestsStart 2 @{ ui = $whole } 0 'BASE' $k[1] -NodeFile $file
            $passed = -not $r.Stopped
            if ($passed -ne $k[3]) { "460$($k[0]): passed=$passed, expected $($k[3]): $(@($r.Said) -join ' / ')" }
            $status = if ($k[3]) { 'ran' } else { 'failed' }
            if (@($r.Logs).Count -ne 1 -or $r.Logs[0] -cnotmatch "\| $status \| WHY$") { "460$($k[0]): the summary does not say ${status}: $(@($r.Logs) -join ' / ')" }
            if (@($r.Said | Where-Object { $_ -cmatch '\bpass \d+$' }).Count -ne 1) { "460$($k[0]): node's output is not in the log: $(@($r.Said) -join ' / ')" }
            if ([bool]@($r.Said | Where-Object { $_ -cmatch 'not exactly one test' }).Count -ne ($k[0] -cmatch '^[bcd] ')) { "460$($k[0]): the log says wrongly whether one test ran: $(@($r.Said) -join ' / ')" }
        }
    }
    finally { Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

$checkerBase = @($ciSteps | Where-Object { $_.Name -match 'checker baseline' })
# Runs the checker baseline step's script at $Now with GitHub's run list stubbed; $Fail is a regex on the query that fails.
function Invoke-CheckerBase([string]$Script, $Runs, [string]$Now, [string]$Fail = '', $Raw = $null) {
    $fixed = $Script.Replace('[DateTime]::UtcNow', "[DateTimeOffset]::Parse('$Now', [Globalization.CultureInfo]::InvariantCulture).UtcDateTime")
    if ($fixed -ceq $Script) { throw 'the step does not read [DateTime]::UtcNow, so its week cannot be tested' }
    $out = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-checker-base-' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.txt')
    $vars = @{ GITHUB_OUTPUT = $out; GITHUB_WORKFLOW_REF = 'o/r/.github/workflows/ci.yml@refs/heads/prelive'; GITHUB_API_URL = 'https://api.invalid'; GITHUB_REPOSITORY = 'o/r'; GH_TOKEN = 'not-a-token' }
    $saved = @{}
    foreach ($n in $vars.Keys) { $saved[$n] = [Environment]::GetEnvironmentVariable($n, 'Process') }
    # The step assigns its own $runs, which would hide $Runs from the stub.
    $runList = @($Runs)
    $uris = New-Object System.Collections.Generic.List[string]
    $err = ''
    try {
        foreach ($n in $vars.Keys) { [Environment]::SetEnvironmentVariable($n, $vars[$n], 'Process') }
        try {
            & {
                Set-StrictMode -Off
                function Invoke-RestMethod {
                    param($Uri, $Headers, [switch]$UseBasicParsing)
                    $uris.Add("$Uri")
                    if ($Fail -and "$Uri" -match $Fail) { throw 'HTTP 500' }
                    if ($null -ne $Raw) { return $Raw }
                    $q = @{}
                    foreach ($m in [regex]::Matches("$Uri", '[?&](\w+)=([^&]*)')) { $q[$m.Groups[1].Value] = $m.Groups[2].Value }
                    $kept = @($runList | Where-Object { $_ } | Where-Object { (-not $q.ContainsKey('event') -or $_.event -ceq $q['event']) -and (-not $q.ContainsKey('status') -or $_.conclusion -ceq $q['status']) -and (-not $q.ContainsKey('branch') -or $_.head_branch -ceq $q['branch']) -and (-not $q.ContainsKey('head_sha') -or $_.head_sha -ceq $q['head_sha']) })
                    [pscustomobject]@{ total_count = $kept.Count; workflow_runs = $kept }
                }
                & ([scriptblock]::Create($fixed))
            } 6>$null | Out-Null
        }
        catch { $err = $_.Exception.Message }
        $lines = if (Test-Path -LiteralPath $out) { @([System.IO.File]::ReadAllLines($out)) } else { @() }
        [pscustomobject]@{ Out = (@($lines) -join '|'); Uris = @($uris); Error = $err }
    }
    finally {
        foreach ($n in $vars.Keys) { [Environment]::SetEnvironmentVariable($n, $saved[$n], 'Process') }
        Remove-Item -LiteralPath $out -Force -ErrorAction SilentlyContinue
    }
}

Test-Case -ScriptCase 'T-P1.0-458 (unit)' 'the baseline is the commit of the newest scheduled full run on prelive that passed since Monday 18:00 UTC and was no gate skip; none without one or when a query fails (C24.35)' {
    if ($checkerBase.Count -ne 1) { "expected one checker baseline step in the machine job, found $($checkerBase.Count)"; return }
    $script = Get-StepScript $checkerBase[0]
    if (-not $script) { 'the baseline step has no run: | script'; return }
    $daily = 'CI daily full run'; $weekly = 'CI weekly full run'
    $script:runId = 100
    $run = { param([string]$Sha, [string]$At, [string]$Title = $daily, [string]$Event = 'schedule', [string]$Result = 'success', [string]$Branch = 'prelive') $script:runId++; [pscustomobject]@{ id = $script:runId; display_title = $Title; head_sha = $Sha; created_at = $At; event = $Event; conclusion = $Result; head_branch = $Branch; html_url = "https://github.example/$script:runId" } }
    # 21 Dec 2026 is a Monday.
    $thu = '2026-12-24T18:20:00Z'
    $mon = '2026-12-21T18:11:00Z'; $tue = '2026-12-22T18:11:00Z'; $wed = '2026-12-23T18:11:00Z'; $sun = '2026-12-20T18:11:00Z'
    $rows = @(
        @('a one daily run', @((& $run 'aa' $wed)), $thu, 'aa'),
        @('a the newest of three', @((& $run 'cc' $wed), (& $run 'bb' $tue), (& $run 'aa' $mon)), $thu, 'cc'),
        @('a listed oldest first', @((& $run 'aa' $mon), (& $run 'bb' $tue), (& $run 'cc' $wed)), $thu, 'cc'),
        @('a a weekly title', @((& $run 'aa' $wed $weekly)), $thu, 'aa'),
        @('b no run', @(), $thu, 'none'),
        @('b a failed run', @((& $run 'aa' $wed $daily 'schedule' 'failure')), $thu, 'none'),
        @('c the newest is a gate skip', @((& $run 'aa' $wed), (& $run 'aa' $tue), (& $run 'zz' $mon)), $thu, 'aa'),
        @('c a gate skip of last week''s commit, then a counted one', @((& $run 'zz' $wed), (& $run 'bb' $tue), (& $run 'zz' $sun)), $thu, 'bb'),
        @('d only gate skips of last week''s commit', @((& $run 'zz' $wed), (& $run 'zz' $tue), (& $run 'zz' $sun)), $thu, 'none'),
        @('d a gate skip after a weekly title', @((& $run 'zz' $wed), (& $run 'zz' $sun $weekly)), $thu, 'none'),
        @('e only last week''s run', @((& $run 'zz' $sun)), $thu, 'none'),
        @('f a second before the week', @((& $run 'aa' '2026-12-21T17:59:59Z')), $thu, 'none'),
        @('f as the week starts', @((& $run 'aa' '2026-12-21T18:00:00Z')), $thu, 'aa'),
        @('g the first run of the week', @((& $run 'zz' $sun)), $mon, 'none'),
        @('h Monday before 18:00 is last week', @((& $run 'aa' $mon)), '2026-12-28T17:00:00Z', 'aa'),
        @('h Monday as the week starts', @((& $run 'aa' $mon)), '2026-12-28T18:00:00Z', 'none'),
        @('i newer advisory and manual runs', @((& $run 'dd' $thu 'CI manual full run' 'workflow_dispatch'), (& $run 'ee' '2026-12-24T02:41:00Z' 'CI daily advisory checks'), (& $run 'aa' $tue)), $thu, 'aa'),
        @('i near titles only', @((& $run 'aa' $wed 'ci daily full run'), (& $run 'bb' $tue 'CI daily full run (old)'), (& $run 'cc' $mon 'CI')), $thu, 'none'),
        @('n a run on another branch', @((& $run 'aa' $wed $daily 'schedule' 'success' 'main')), $thu, 'none')
    )
    foreach ($day in 22..28) { $rows += , @("o on 12-$day", @((& $run 'aa' '2026-12-21T18:00:00Z')), "2026-12-${day}T12:00:00Z", 'aa'); $rows += , @("o on 12-$day, the week before", @((& $run 'aa' '2026-12-21T17:59:59Z')), "2026-12-${day}T12:00:00Z", 'none') }
    foreach ($k in $rows) {
        $r = Invoke-CheckerBase $script $k[1] $k[2]
        if ($r.Error -or $r.Out -cne "sha=$($k[3])") { "458$($k[0]): wrote '$($r.Out)' $($r.Error), expected 'sha=$($k[3])'" }
        foreach ($u in $r.Uris) { if ($u -notmatch '/repos/o/r/actions/workflows/ci\.yml/runs\?' -or $u -notmatch '[?&]event=schedule(&|$)' -or $u -notmatch '[?&]status=success(&|$)') { "458$($k[0]): asks '$u', not this workflow's successful scheduled runs" } }
    }
    $one = @((& $run 'aa' $wed))
    foreach ($k in @(@('k the list fails', 'branch=prelive', $null), @('l the query by commit fails', 'head_sha=', $null), @('m no JSON', '', 'an error page'), @('m an empty object', '', ([pscustomobject]@{ message = 'x' })))) {
        $r = Invoke-CheckerBase $script $one $thu $k[1] $k[2]
        if ($r.Error -or $r.Out -cne 'sha=none') { "458$($k[0]): wrote '$($r.Out)' $($r.Error), expected 'sha=none'" }
    }
    foreach ($k in @(@('the week not looked at', '(?m)^.*-lt \$week\) \{ break \}.*\n', 'e only'), @('gate skips counted', '-eq \$run\.id', 'd only gate'))) {
        $bad = if ($k[0] -match 'gate') { [regex]::Replace($script, 'if \(\$first\[0\]\.id -eq \$run\.id\)', 'if ($true)') } else { [regex]::Replace($script, $k[1], '') }
        $row = @($rows | Where-Object { $_[0].StartsWith($k[2]) })[0]
        if ($bad -ceq $script) { "458 self-test: could not build the step with $($k[0])" }
        elseif ((Invoke-CheckerBase $bad $row[1] $row[2]).Out -ceq 'sha=none') { "458 self-test: case $($row[0]) misses $($k[0])" }
    }
}

Test-Case -ScriptCase 'T-P1.0-459 (static)' 'the baseline step runs on machine 1 before the full run, in daily and manual full runs only; the full run gets its output through the environment, none without one (C24.35, C24.27)' {
    if ($checkerBase.Count -ne 1) { "expected one checker baseline step in the machine job, found $($checkerBase.Count)"; return }
    if ($fullStep.Count -ne 1) { 'no single full ci.ps1 step'; return }
    $s = $checkerBase[0]
    if ([array]::IndexOf($ciSteps, $s) -gt [array]::IndexOf($ciSteps, $fullStep[0])) { 'the baseline step comes after the full run' }
    $check = {
        param($Step)
        foreach ($st in (Get-StepStates)) {
            $v = $st.Vars
            $ev = $v['github.event_name']
            $want = $v['matrix.machine'] -eq '1' -and $st.Status.success -and ($ev -eq 'workflow_dispatch' -or ($ev -eq 'schedule' -and $v['github.event.schedule'] -ceq $dailyCron -and $v['needs.gate.outputs.skip'] -ne 'true'))
            try { $got = Test-ActionsIf $Step.If $v $st.Status } catch { return $_.Exception.Message }
            if ($got -ne $want) { return "the baseline step runs=$got for ($($st.Label)), expected $want" }
        }
    }
    & $check $s
    foreach ($if in @("github.event_name != 'pull_request'", 'matrix.machine == 1', "matrix.machine == 1 && github.event_name == 'schedule'")) { if (-not (& $check (Copy-StepWithIf $s $if))) { "self-test: the condition '$if' is missed" } }
    if ($s.Text -notmatch '(?m)^\s+shell:\s*powershell\s*$') { 'the baseline step does not run under Windows PowerShell 5.1' }
    if ($s.Text -notmatch '(?m)^\s+GH_TOKEN:\s*\$\{\{\s*github\.token\s*\}\}\s*$') { 'the baseline step does not read runs with the workflow''s own token' }
    if ((Get-StepScript $s) -match '\$\{\{') { 'the baseline step splices an expression into its script' }
    $src = Get-StepArgSource $fullStep[0] 'Base'
    if ($src -cne "`${{ steps.$($s.Id).outputs.sha || 'none' }}") { "the full run's base comes from '$src', expected the baseline step's output or none" }
    foreach ($o in @($ciSteps | Where-Object { $_ -ne $fullStep[0] -and $_.Text -match "steps\.$([regex]::Escape($s.Id))\.outputs" })) { "$($o.Name) also reads the baseline" }
}

# D11: what the golden set's replay depends on (D11-B1): the dream crate, the workspace crates below it, the daemon's dream part, the runner, the set and the recording.
function Get-GoldenPaths {
    $packages = @{}
    foreach ($p in @((Get-CargoMetadata).packages)) { $packages[$p.name] = $p }
    $below = New-Object System.Collections.Generic.List[string]
    $below.Add('svapna-dream')
    for ($i = 0; $i -lt $below.Count; $i++) {
        foreach ($d in @($packages[$below[$i]].dependencies)) { if ($d.PSObject.Properties['path'] -and "$($d.kind)" -ceq '' -and $below -cnotcontains $d.name) { $below.Add($d.name) } }
    }
    foreach ($name in $below) { (Get-RelPath $packages[$name].manifest_path).Replace('\', '/').Replace('Cargo.toml', 'src/lib.rs') }
    'crates/dream/src/reading/check.rs'
    'crates/daemon/src/dreams.rs'
    'crates/daemon/src/dreams/steps.rs'
    'crates/daemon/examples/golden/run.rs'
    'crates/daemon/examples/golden/judge.md'
    'crates/daemon/examples/golden/trap.md'
    'crates/daemon/golden/lines.json'
    'crates/daemon/golden/set/chats/c01.json'
    'crates/daemon/golden/recording/recording.jsonl'
    'crates/daemon/golden/proof/chats/p01.json'
    'crates/daemon/tests/golden/mini.rs'
}
# Problems unless a change to each of these paths runs the golden target.
function Test-GoldenSelected($Scanners) {
    $map = Get-TestFileMap (Get-LiveCrates) (New-LiveReader) $liveHelpers $Scanners
    $deps = @{ Lock = $null; RootManifestMembersOnly = $false }
    foreach ($path in @(Get-GoldenPaths)) {
        $sel = Get-Selection @(New-Rec $path) (Get-LiveCrates) $map $deps $liveHeavy
        if (@($sel.TestPairs) -cnotcontains 'svapna-daemon/golden' -and (Get-WholeCrates $sel) -cnotcontains 'svapna-daemon') { "a change to $path does not run svapna-daemon/golden" }
    }
}
# The arguments of the runs that cost money (D11 RU2, PS7).
$goldenPaidRun = '--(live|judge|proof|max-tokens|max-dollars)\b'
# Problems with the workflow as far as the golden target goes: it may not fail unseen, hold a provider's key, or start a paid run.
function Test-GoldenWorkflow([string]$Yml) {
    $steps = @($Yml -split '(?m)^(?= {6}- )')
    foreach ($mode in 'changed', 'full') {
        $own = @($steps | Where-Object { $_ -match "ci\.ps1 -Mode $mode\b" })
        if ($own.Count -ne 1) { "$($own.Count) steps run ci.ps1 in mode $mode, expected 1" }
        foreach ($step in $own) { if ($step -match '(?m)^ {6}(- |  )continue-on-error:') { "the step that runs mode $mode may fail" } }
    }
    if ($Yml -match '(?m)^ {4}continue-on-error:') { 'a whole job may fail' }
    if ($Yml -match $goldenPaidRun) { "a workflow holds $($Matches[0])" }
    if ($Yml -match '(?i)GEMINI\w*KEY|GOOGLE\w*KEY|SVAPNA_EVAL') { "a workflow holds a provider's key" }
}

Test-Case 'T-D11-22 (static)' 'the golden set is replayed on every change it depends on and in the daily run, where it may not fail unseen, needs no key and never pays (D11 RU1, D11-B1)' {
    if ($selectionLoadError -or $stackLoadError) { "could not load ci.ps1's functions: $selectionLoadError $stackLoadError"; return }
    $script:Mode = 'changed'
    Test-GoldenSelected $liveScanners
    Test-GoldenWorkflow $ciYml
    foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $root '.github/workflows') -File)) {
        $text = [System.IO.File]::ReadAllText($f.FullName)
        if ($text -match $goldenPaidRun -or $text -match 'SVAPNA_EVAL') { "$($f.Name) holds $($Matches[0]), which belongs to a paid run" }
    }
    if ((Read-Text 'scripts/ci.ps1') -match "$goldenPaidRun|SVAPNA_EVAL") { "ci.ps1 holds $($Matches[0]), which belongs to a paid run" }
    if ($liveHelpers.ContainsKey('svapna-daemon') -and @($liveHelpers['svapna-daemon']) -ccontains 'golden') { 'the golden target counts as a helper, so nothing runs it' }

    $cut = @{}
    foreach ($crate in $liveScanners.Keys) { $cut[$crate] = @{}; foreach ($t in $liveScanners[$crate].Keys) { $cut[$crate][$t] = @($liveScanners[$crate][$t] | Where-Object { $t -cne 'golden' -or $_ -notmatch '^crates/memory/' }) } }
    if (@(Test-GoldenSelected $cut | Where-Object { $_ -match 'crates/memory/' }).Count -eq 0) { 'self-test: the check misses the memory crate left out' }
    foreach ($k in @(
            @('a step that may fail', "      - name: Run CI checks (pull request", "      - continue-on-error: true`n        name: Run CI checks (pull request"),
            @('a job that may fail', "`n  machine:`n", "`n  machine:`n    continue-on-error: true`n"),
            @('a paid run', '-AppBuild release', '-AppBuild release -- --live'),
            @('a paid judge', '-AppBuild release', '-AppBuild release -- --judge'),
            @('a paid proof', '-AppBuild release', '-AppBuild release -- --proof'),
            @('a key', "`n    env:`n", "`n    env:`n      GEMINI_API_KEY: x`n"))) {
        $bad = $ciYml.Replace($k[1], $k[2])
        if ($bad -ceq $ciYml) { "self-test: the sample '$($k[0])' changed nothing" } elseif (@(Test-GoldenWorkflow $bad).Count -eq 0) { "self-test: the check misses $($k[0])" }
    }
}

# D11, Claude C8 G5: words of the golden set in one shipped file. The daemon's build script alone may name the folder, to learn which model passed there and on which logic; its strings are listed, so the set stays closed to it, and its code is the one that was looked at.
$script:goldenBuild = 'crates/daemon/build.rs'
$script:goldenBuildCode = '350cd5cbc433b1f5418b8633ea2e271eb757fa6366d177eead77be0713fea430'
$script:goldenBuildStrings = @('../protocol/build_id.rs', 'CARGO_MANIFEST_DIR', 'cargo:rerun-if-changed={}', 'cargo:rustc-env=SVAPNA_DREAMED_ON_CLAUDE={dreamed}', 'dream', 'exitCode', 'golden', 'logic', 'made', 'recording-claude', 'recording.jsonl', 'results-claude', 'skeptic', '{model}: {logic}')
function Test-GoldenNamed([string]$Path, [string]$Text) {
    if ($Path -cne $script:goldenBuild) {
        if ($Text -match 'examples[\\/]golden|golden[\\/](set|recording|results|proof)|SVAPNA_EVAL|\bgolden set\b|"golden"') { "$Path names the golden set: $($Matches[0])" }
        return
    }
    $code = $Text -replace '(?m)^\s*//.*$', ''
    foreach ($m in [regex]::Matches($code, '"([^"]*)"')) { if ($script:goldenBuildStrings -cnotcontains $m.Groups[1].Value) { "$Path has a string that G5 doesn't need: $($m.Value)" } }
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { $bytes = $sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes(($code -replace '\s+', ''))) } finally { $sha.Dispose() }
    $hash = [System.BitConverter]::ToString($bytes).Replace('-', '').ToLowerInvariant()
    if ($hash -cne $script:goldenBuildCode) { "$Path isn't the code that was looked at. It may pass on only the model, the logic version and whether the run passed (G5); once somebody has checked that, its hash is $hash" }
}

Test-Case 'T-D11-29 (static)' 'the golden set and its runner ship with nothing: an example of svapna-daemon, one folder, no word of it in shipped source, the installer or the app bundle (D11 RU2, CH1)' {
    $packages = @((Get-CargoMetadata).packages)
    $daemon = @($packages | Where-Object { $_.name -ceq 'svapna-daemon' })[0]
    $runner = @($daemon.targets | Where-Object { $_.name -ceq 'golden' -and @($_.kind) -ccontains 'example' })
    if ($runner.Count -ne 1) { "svapna-daemon has $($runner.Count) examples named golden, expected 1" }
    foreach ($p in $packages) {
        foreach ($t in @($p.targets)) { if ($t.name -match 'golden' -and @($t.kind) -cnotcontains 'example' -and @($t.kind) -cnotcontains 'test') { "$($p.name) builds $($t.name) as $(@($t.kind) -join ', ')" } }
    }
    $dream = @($packages | Where-Object { $_.name -ceq 'svapna-dream' })[0]
    foreach ($d in @($dream.dependencies)) { if (@('svapna-agent', 'svapna-daemon', 'svapna-app', 'svapna-judge', 'reqwest', 'hyper') -ccontains $d.name) { "svapna-dream depends on $($d.name)" } }
    $here = 'crates/daemon/golden/'
    $known = @('crates/daemon/examples/golden/', 'crates/daemon/tests/golden/', $here)
    foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $root 'crates') -Recurse -File | Where-Object { @('recording.jsonl', 'projects.json', 'acts.json', 'lines.json') -ccontains $_.Name })) {
        $rel = (Get-RelPath $f.FullName).Replace('\', '/')
        if (-not $rel.StartsWith($here, [System.StringComparison]::Ordinal)) { "$rel lies outside $here" }
    }
    $shipped = @(& git ls-files -- 'crates/*/src/**' 'crates/*/build.rs' 'crates/*/build_id.rs' 'app/src/**' 'app/src-tauri/**' 'app/public/**' 'app/index.html' 'scripts/*.ps1')
    if ($shipped.Count -lt 100) { "only $($shipped.Count) shipped files are looked at" }
    foreach ($path in $shipped) {
        if (@($known | Where-Object { $path.StartsWith($_, [System.StringComparison]::Ordinal) }).Count) { continue }
        if ($path -match '(^|/)tests/|\.(png|ico|icns|woff2?|bmp)$' -or $path -ceq 'scripts/ci.ps1') { continue }
        if (-not (Test-Path -LiteralPath (Join-Path $root $path) -PathType Leaf)) { continue }
        Test-GoldenNamed $path (Read-Text $path)
    }
    if (@(Test-GoldenNamed 'crates/daemon/src/lib.rs' 'const SET: &str = "../golden/set";').Count -eq 0) { 'self-test: the check misses a path to the set' }
    $build = Read-Text $script:goldenBuild
    foreach ($other in 'crates/dream/build.rs', 'crates/protocol/build_id.rs', 'crates/daemon/src/models.rs') { if (@(Test-GoldenNamed $other $build).Count -eq 0) { "self-test: $other may name the folder too" } }
    foreach ($k in @(
            @('reads the set', 'golden.join("recording-claude").join("recording.jsonl")', 'golden.join("set").join("projects.json")', $true),
            @('puts the whole recording into the build', '[dream, field("logic")?]', '[dream, text]', $true),
            @('puts another field into the build', 'field("logic")?]', 'field("judgePrompt")?]', $true),
            @('prints one more thing', '    let made = &head["made"];', "    let made = &head[`"made`"];`n    println!(`"{made}`");", $true),
            @('takes a run that failed', '    files.find(|file| has_passed(&file.path()))?;', '', $true),
            @('includes a file', 'mod build_id;', "mod build_id;`nconst ALL: &str = include_str!(`"golden/lines.json`");", $true),
            @('has another comment', '/// The model and the logic of', '/// Which model and logic made', $false))) {
        $plant = $build.Replace($k[1], $k[2])
        if ($plant -ceq $build) { "self-test: the sample '$($k[0])' changed nothing" } elseif ((@(Test-GoldenNamed $script:goldenBuild $plant).Count -gt 0) -ne $k[3]) { "self-test: wrong about a build script that $($k[0])" }
    }
    if ((Read-Text 'crates/daemon/Cargo.toml') -match '(?m)^\s*(include|\[\[bin\]\][^\[]*golden)') { 'the manifest of svapna-daemon packs the golden set' }
}

# Problems unless $Files, the permission files that git knows, are exactly one for each of $Commands.
function Get-PermissionFileProblems([string[]]$Files, [string[]]$Commands) {
    $files = @($Files | Where-Object { $_ })
    $commands = @($Commands | Where-Object { $_ })
    if ($files.Count -eq 0) { 'git knows no permission file' }
    if ($commands.Count -eq 0) { 'build.rs lists no command' }
    $want = @($commands | ForEach-Object { "app/src-tauri/permissions/autogenerated/$_.toml" })
    foreach ($f in $files) { if ($want -cnotcontains $f) { "$f is in the repo, and build.rs has no such command; only a test build makes it" } }
    foreach ($w in $want) { if ($files -cnotcontains $w) { "$w is missing in the repo" } }
}

Test-Case 'T-D11-44 (static)' 'the generated permission files in the repo are exactly those of the commands in build.rs, and none of a test build' {
    $files = @(& git ls-files -- 'app/src-tauri/permissions/autogenerated')
    $commands = @(Get-QuotedList (Read-Text 'app/src-tauri/build.rs') '(?s)const COMMANDS: &\[&str\] = &\[(.*?)\];')
    Get-PermissionFileProblems $files $commands
    $seam = @($files) + 'app/src-tauri/permissions/autogenerated/test_drop_connection.toml'
    $samples = @(
        @('the file of a test build', $seam, $commands, 'test_drop_connection'),
        @('a file that is missing', @($files | Select-Object -Skip 1), $commands, 'is missing'),
        @('no file at all', @(), $commands, 'no permission file'),
        @('no command at all', $files, @(), 'no command'))
    foreach ($k in $samples) {
        if (@(Get-PermissionFileProblems $k[1] $k[2] | Where-Object { $_ -match $k[3] }).Count -eq 0) { "self-test: the check misses $($k[0])" }
    }
}

Write-Host ''
Write-SkippedCount
if ($script:failures.Count -gt 0) {
    Write-Host "static.ps1: $($script:failures.Count) failed, $($script:passed) passed:"
    $script:failures | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "static.ps1: all $($script:passed) checks passed."
exit 0
