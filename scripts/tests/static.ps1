# The test agent's fast static checks for P1.0 to P1.6 and P2.1 (C14, C17), run by ci.ps1 after pnpm install; exits 1 if any check fails.
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$OutputEncoding = New-Object System.Text.UTF8Encoding $false

$root = (& git -C $PSScriptRoot rev-parse --show-toplevel)
if ($LASTEXITCODE -ne 0) { Write-Host 'static.ps1: not inside a git work tree.'; exit 1 }
$root = "$root".Trim()
Set-Location -LiteralPath $root

$script:failures = New-Object System.Collections.Generic.List[string]
$script:passed = 0

function Read-Text([string]$Path) {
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
function Test-Case([string]$Id, [string]$Title, [scriptblock]$Body) {
    $problems = @()
    try { $problems = @(& $Body | Where-Object { $null -ne $_ -and "$_" -ne '' }) }
    catch { $problems = @("exception: $($_.Exception.Message)") }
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
    $expected = @('crates/protocol', 'crates/ipc', 'crates/provider', 'crates/store', 'crates/policy', 'crates/agent', 'crates/winsys', 'crates/daemon', 'app/src-tauri')
    $dirs = @($meta.packages | ForEach-Object { (Split-Path (Get-RelPath $_.manifest_path) -Parent).Replace('\', '/') })
    $missing = @($expected | Where-Object { $dirs -notcontains $_ })
    $extra = @($dirs | Where-Object { $expected -notcontains $_ })
    if ($missing.Count) { "missing members: $($missing -join ', ')" }
    if ($extra.Count) { "unexpected members: $($extra -join ', ')" }
    if (@($meta.workspace_members).Count -ne 9) { "expected 9 workspace members, got $(@($meta.workspace_members).Count)" }
    foreach ($p in $meta.packages) {
        $dir = (Split-Path (Get-RelPath $p.manifest_path) -Parent).Replace('\', '/')
        if ($p.name -notlike 'svapna-*') { "$($p.name): name lacks the svapna- prefix" }
        if ($null -eq $p.publish -or @($p.publish).Count -ne 0) { "$($p.name): publish is not false" }
        $kinds = @($p.targets | ForEach-Object { $_.kind } | ForEach-Object { $_ })
        if ($dir -eq 'crates/daemon') { if ($kinds -notcontains 'bin') { 'svapna-daemon has no bin target' } }
        elseif ($dir -like 'crates/*') { if ($kinds -notcontains 'lib') { "$($p.name) has no lib target" } }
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

# Evaluates a GitHub Actions if: expression for one state; $Vars maps context names (github.event_name, steps.x.outputs.y, needs.x.result) to values, $Status holds success, failure and cancelled. Throws on anything else.
function Test-ActionsIf([string]$Expr, [hashtable]$Vars, [hashtable]$Status) {
    $e = Get-IfExpr $Expr
    if ($e -notmatch '\b(success|failure|cancelled|always)\(\)') { $e = "success() && ($e)" }
    $e = $e -replace '\balways\(\)', '$true' -replace '\bsuccess\(\)', '$s.success' -replace '\bfailure\(\)', '$s.failure' -replace '\bcancelled\(\)', '$s.cancelled'
    $e = [regex]::Replace($e, '\b(github\.[\w.]+|steps\.[\w-]+\.outputs\.[\w-]+|needs\.[\w-]+\.result)\b', {
            param($m)
            if (-not $Vars.ContainsKey($m.Value)) { throw "unknown context '$($m.Value)'" }
            "'" + $Vars[$m.Value] + "'"
        })
    $e = $e.Replace('&&', ' -and ').Replace('||', ' -or ').Replace('!=', ' -ne ').Replace('==', ' -eq ').Replace('!', ' -not ')
    $rest = [regex]::Replace($e, "\`$s\.(success|failure|cancelled)|\`$true|-and|-or|-eq|-ne|-not|'[\w./-]*'|[()\s]", '')
    if ($rest) { throw "unsupported expression part '$rest' in '$Expr'" }
    $s = $Status
    [bool](& ([scriptblock]::Create($e)))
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
        if ($y -match '(?m)^\s+matrix:') { "${wf}: uses a matrix" }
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
        # Only the event name, the daily gate's output, the full run's build report and the run status; nothing a PR could set.
        foreach ($m in [regex]::Matches($y, '(?m)^\s+if:\s*(.+?)\s*$')) {
            $cond = Get-IfExpr $m.Groups[1].Value
            $allowedIf = @(
                "github.event_name == 'pull_request'",
                "github.event_name == 'schedule'",
                "steps.daily.outputs.skip != 'true'",
                "github.event_name != 'pull_request' && steps.daily.outputs.skip != 'true'",
                "github.event_name != 'pull_request' && steps.daily.outputs.skip == 'true'",
                "!cancelled() && github.event_name != 'pull_request' && steps.full.outputs.build_ok == 'true'",
                "!cancelled() && (github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main')) && needs.ci.result != 'success'",
                "github.event.action != 'edited' || github.event.changes.base != null"
            )
            if ($allowedIf -cnotcontains $cond) { "${wf}: if: condition outside the allowed mode/gate tests: '$cond' (N2, C24.1b)" }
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
$ciSteps = @(Get-WorkflowSteps $ciYml | Where-Object { $_.Job -eq 'ci' })
$ciJobs = Get-WorkflowJobs $ciYml

# A small evaluator for ci.yml's GitHub Actions expressions: literals, contexts, ==, !=, &&, ||, !, parentheses and format().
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

# Each event the ci job can meet, with the contexts ci.yml reads.
function Get-WorkflowEvents {
    $pr = { param($Action, $Changes) @{ 'github.event_name' = 'pull_request'; 'github.event.action' = $Action; 'github.event.changes.base' = $Changes; 'github.event.pull_request.number' = 42; 'github.workflow' = 'CI'; 'github.run_id' = '9001' } }
    $baseChange = @{ ref = @{ from = 'stack-1' } }
    @(
        @{ Label = 'opened'; Kind = 'run'; Ctx = (& $pr 'opened' $null) },
        @{ Label = 'synchronize'; Kind = 'run'; Ctx = (& $pr 'synchronize' $null) },
        @{ Label = 'reopened'; Kind = 'run'; Ctx = (& $pr 'reopened' $null) },
        @{ Label = 'edited, base changed'; Kind = 'run'; Ctx = (& $pr 'edited' $baseChange) },
        @{ Label = 'edited, title only'; Kind = 'edit'; Ctx = (& $pr 'edited' $null) },
        @{ Label = 'edited, body only'; Kind = 'edit'; Ctx = (& $pr 'edited' $null) },
        @{ Label = 'edited, title and body'; Kind = 'edit'; Ctx = (& $pr 'edited' $null) },
        @{ Label = 'schedule'; Kind = 'daily'; Ctx = @{ 'github.event_name' = 'schedule'; 'github.event.action' = $null; 'github.event.changes.base' = $null; 'github.event.pull_request.number' = $null; 'github.workflow' = 'CI'; 'github.run_id' = '9002' } },
        @{ Label = 'workflow_dispatch'; Kind = 'daily'; Ctx = @{ 'github.event_name' = 'workflow_dispatch'; 'github.event.action' = $null; 'github.event.changes.base' = $null; 'github.event.pull_request.number' = $null; 'github.workflow' = 'CI'; 'github.run_id' = '9003' } }
    )
}
function Get-WorkflowRouting {
    $c = [regex]::Match($ciYml, '(?ms)^concurrency:\s*\r?\n(.*?)(?=^\S)')
    $head = if ($ciJobs.Contains('ci')) { $ciJobs['ci'].Head } else { '' }
    @{
        Group  = [regex]::Match($c.Groups[1].Value, '(?m)^\s+group:\s*(.+?)\s*$').Groups[1].Value
        Cancel = [regex]::Match($c.Groups[1].Value, '(?m)^\s+cancel-in-progress:\s*(.+?)\s*$').Groups[1].Value
        Name   = [regex]::Match($head, '(?m)^ {4}name:\s*(.+?)\s*$').Groups[1].Value
        If     = [regex]::Match($head, '(?m)^ {4}if:\s*(.+?)\s*$').Groups[1].Value
    }
}

$fullStep = @($ciSteps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' -and $_.Text -match '-Mode full\b' })
$fullId = if ($fullStep.Count -eq 1) { $fullStep[0].Id } else { '' }
$runRefs = @{ pull_request = @('refs/pull/7/merge'); schedule = @('refs/heads/main'); workflow_dispatch = @('refs/heads/main', 'refs/heads/feature', 'refs/heads/main-x', 'refs/heads/x/main', 'refs/tags/main') }
# Every state a ci-job step can meet: event, ref, gate output (only a scheduled run has one), full run's report, and how the steps before it ended.
function Get-StepStates {
    foreach ($ev in @('pull_request', 'schedule', 'workflow_dispatch')) {
        foreach ($ref in $runRefs[$ev]) {
            foreach ($skip in $(if ($ev -eq 'workflow_dispatch') { @('') } else { @('', 'false', 'true') })) {
                foreach ($ok in @('', 'true')) {
                    if ($skip -eq 'true' -and $ok) { continue }
                    foreach ($st in @('success', 'failure', 'cancelled')) {
                        @{ Vars = @{ 'github.event_name' = $ev; 'github.ref' = $ref; 'github.ref_name' = ($ref -replace '^refs/(heads|tags|pull)/', ''); 'steps.daily.outputs.skip' = $skip; "steps.$fullId.outputs.build_ok" = $ok }; Status = @{ success = ($st -eq 'success'); failure = ($st -eq 'failure'); cancelled = ($st -eq 'cancelled') }; Label = "$ev on $ref, skip='$skip', build_ok='$ok', $st" }
                    }
                }
            }
        }
    }
}
# C24.4b, C24.1b: a save or prune runs exactly when the full run of a scheduled or manual run reported and the run was not cancelled.
function Test-SaveCondition($Step) {
    if (-not $fullId) { return 'no single daily full ci.ps1 step with an id' }
    foreach ($s in (Get-StepStates)) {
        $want = $s.Vars['github.event_name'] -ne 'pull_request' -and $s.Vars["steps.$fullId.outputs.build_ok"] -eq 'true' -and -not $s.Status.cancelled
        try { $got = Test-ActionsIf $Step.If $s.Vars $s.Status } catch { return "$($Step.Name): $($_.Exception.Message)" }
        if ($got -ne $want) { return "$($Step.Name): runs=$got for ($($s.Label)), expected $want (C24.4b)" }
    }
}

Test-Case 'T-P1.0-80/250' 'workflow triggers: pull_request, a daily schedule and a manual run with no inputs (C24.1, C24.1b, C24.4)' {
    if (-not $ciYml) { 'no .github/workflows/ci.yml'; return }
    $on = [regex]::Match($ciYml, '(?ms)^on:\s*\r?\n(.*?)(?=^\S)')
    if (-not $on.Success) { 'no on: block'; return }
    $events = @([regex]::Matches($on.Groups[1].Value, '(?m)^\s{2}([a-z_]+):') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
    if (($events -join ',') -ne 'pull_request,schedule,workflow_dispatch') { "triggers are '$($events -join ', ')', expected exactly pull_request, schedule and workflow_dispatch (C24.1b)" }
    $wd = [regex]::Match($on.Groups[1].Value, '(?m)^ {2}workflow_dispatch:([^\r\n]*)\r?\n((?:[ \t]*(?:#[^\r\n]*)?\r?\n)*)( *)\S')
    if ($wd.Success -and ($wd.Groups[1].Value -notmatch '^\s*(\{\s*\}|null|~)?\s*(#.*)?$' -or $wd.Groups[3].Value.Length -gt 2)) { 'workflow_dispatch has inputs or other settings (C24.1b, Q15: none)' }
    if ($ciYml -match '\binputs\.|github\.event\.inputs') { 'the workflow reads dispatch inputs (C24.1b, Q15: none)' }
    $crons = @([regex]::Matches($on.Groups[1].Value, "(?m)-\s*cron:\s*['""]?([^'""]+?)['""]?\s*$") | ForEach-Object { $_.Groups[1].Value })
    if ($crons.Count -ne 1) { "expected one cron entry, found $($crons.Count)" }
    elseif ($crons[0] -notmatch '^\d{1,2} \d{1,2} \* \* \*$') { "cron '$($crons[0])' is not once a day" }
    foreach ($wf in $workflowFiles) {
        $y = Read-Text $wf
        foreach ($bad in @('pull_request_target', 'workflow_run', 'repository_dispatch', 'workflow_call')) {
            if ($y -match "(?m)^[^#]*\b$bad\b") { "${wf}: uses $bad (C24.1, C24.4)" }
        }
        if ($y -match '(?m)^\s{2}push:') { "${wf}: has a push trigger; CI does not run on pushes to main (C24.1)" }
    }
}

Test-Case 'T-P1.0-81' 'a newer push to the same PR cancels the older run; the daily run is never cancelled (C24.1)' {
    $w = Get-WorkflowRouting
    if (-not $w.Group -or -not $w.Cancel) { 'no top-level concurrency group or cancel-in-progress'; return }
    $ctx = { param($Ev, $Pr, $Run) @{ 'github.event_name' = $Ev; 'github.event.action' = $(if ($Ev -eq 'pull_request') { 'synchronize' } else { $null }); 'github.event.changes.base' = $null; 'github.event.pull_request.number' = $Pr; 'github.workflow' = 'CI'; 'github.run_id' = $Run } }
    try {
        $group = { param($c) [string](Invoke-GhExpr $w.Group $c) }
        $p1 = & $group (& $ctx 'pull_request' 7 '1')
        $s1 = & $group (& $ctx 'schedule' $null '4')
        if ($p1 -cne (& $group (& $ctx 'pull_request' 7 '2'))) { 'two pushes to one pull request get different concurrency groups' }
        if ($p1 -ceq (& $group (& $ctx 'pull_request' 8 '3'))) { 'two pull requests share a concurrency group' }
        if ($s1 -ceq (& $group (& $ctx 'schedule' $null '5')) -or $s1 -ceq $p1) { 'a scheduled run shares a concurrency group' }
        if (-not (Test-GhTruthy (Invoke-GhExpr $w.Cancel (& $ctx 'pull_request' 7 '2')))) { 'a newer push does not cancel the older run' }
        if (Test-GhTruthy (Invoke-GhExpr $w.Cancel (& $ctx 'schedule' $null '4'))) { 'a scheduled run can be cancelled' }
        $d1 = & $group (& $ctx 'workflow_dispatch' $null '6')
        if ($d1 -ceq (& $group (& $ctx 'workflow_dispatch' $null '7')) -or $d1 -ceq $p1 -or $d1 -ceq $s1) { 'a manual run shares a concurrency group (T-P1.0-258, Q16)' }
        if (Test-GhTruthy (Invoke-GhExpr $w.Cancel (& $ctx 'workflow_dispatch' $null '6'))) { 'a manual run can be cancelled (T-P1.0-258, Q16)' }
    }
    catch { "the concurrency expressions: $($_.Exception.Message)" }
}

Test-Case 'T-P1.0-82' 'mode per event: PR changed against its base with a debug build; daily full release, or advisories when the gate skips (C24.1, C24.6, C24.7)' {
    $run = @($ciSteps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' })
    $pr = @($run | Where-Object { $_.If -eq "github.event_name == 'pull_request'" })
    $full = @($run | Where-Object { $_.Text -match '-Mode full\b' })
    $adv = @($run | Where-Object { $_.Text -match '-Mode advisories\b' })
    if ($run.Count -ne 3) { "expected 3 ci.ps1 steps, found $($run.Count)" }
    if ($pr.Count -ne 1) { 'no single pull_request ci.ps1 step' }
    else {
        $t = $pr[0].Text
        if ($t -notmatch '-Mode changed') { 'the PR step does not use -Mode changed' }
        if ($t -notmatch '-AppBuild debug') { 'the PR step does not build the app in debug' }
        $baseVar = [regex]::Match($t, '-Base\s+(%(\w+)%|\$env:(\w+)|\$\{\{[^}]+\}\})')
        if (-not $baseVar.Success) { 'the PR step passes no -Base' }
        else {
            $var = if ($baseVar.Groups[2].Success) { $baseVar.Groups[2].Value } elseif ($baseVar.Groups[3].Success) { $baseVar.Groups[3].Value } else { '' }
            $src = if ($var) { [regex]::Match($t, "(?m)^\s+${var}:\s*(.+?)\s*$").Groups[1].Value } else { $baseVar.Value }
            if ($src -notmatch 'github\.event\.pull_request\.base\.sha') { "-Base comes from '$src', not github.event.pull_request.base.sha" }
        }
    }
    if ($full.Count -ne 1) { 'no single daily full ci.ps1 step' }
    elseif ($full[0].Text -notmatch '-Mode full' -or $full[0].Text -notmatch '-AppBuild release' -or $full[0].Text -match '-Base') { 'the daily full step is not -Mode full -AppBuild release' }
    if ($adv.Count -ne 1) { 'no single advisories ci.ps1 step for a skipped day (C24.7)' }
    elseif ($adv[0].Text -notmatch '-Mode advisories') { 'the skipped-day step does not use -Mode advisories' }
    $gate = @($ciSteps | Where-Object { $_.Text -match '(?m)^\s+id:\s*daily\s*$' })
    if ($gate.Count -ne 1) { 'no daily gate step with id: daily' }
    elseif ($gate[0].If -ne "github.event_name == 'schedule'") { "the daily gate runs on '$($gate[0].If)'" }
    $co = @($ciSteps | Where-Object { $_.Uses -like 'actions/checkout@*' })
    if ($co.Count -ne 1 -or $co[0].Text -notmatch 'fetch-depth:\s*0') { 'checkout does not fetch full history, so the PR base may be missing (C24.2)' }
    if ($co.Count -eq 1 -and $co[0].Text -notmatch 'persist-credentials:\s*false') { 'checkout keeps credentials' }
}

# C24.1, C24.1b, C24.7: in each state exactly the ci.ps1 steps of its mode run; a manual run runs the one full step whatever the gate.
function Test-CiStepRouting($Steps) {
    foreach ($s in (Get-StepStates)) {
        if (-not $s.Status.success) { continue }
        $ev = $s.Vars['github.event_name']
        $skip = $s.Vars['steps.daily.outputs.skip']
        $want = [ordered]@{ changed = ($ev -eq 'pull_request'); full = ($ev -eq 'workflow_dispatch' -or ($ev -eq 'schedule' -and $skip -ne 'true')); advisories = ($ev -eq 'schedule' -and $skip -eq 'true') }
        try { $ran = @($Steps | Where-Object { Test-ActionsIf $_.If $s.Vars $s.Status }) } catch { return "the ci.ps1 steps' if: $($_.Exception.Message)" }
        foreach ($mode in $want.Keys) {
            $n = @($ran | Where-Object { $_.Text -match "-Mode $mode\b" }).Count
            if ($n -ne [int]$want[$mode]) { return "($($s.Label)): $n $mode step(s) ran, expected $([int]$want[$mode])" }
        }
    }
}
function Test-GateRouting([string]$If) {
    foreach ($ev in $runRefs.Keys) {
        $got = Test-ActionsIf $If @{ 'github.event_name' = $ev; 'github.ref' = $runRefs[$ev][0] } @{ success = $true; failure = $false; cancelled = $false }
        if ($got -ne ($ev -eq 'schedule')) { return "the gate runs=$got on $ev, expected only on schedule" }
    }
}
function Copy-StepWithIf($Step, [string]$If) { [pscustomobject]@{ Name = $Step.Name; Text = $Step.Text; If = $If; IfExpr = Get-IfExpr $If } }

Test-Case 'T-P1.0-251/252/259' 'a manual run runs the one full step whatever the gate, the gate runs only on schedule, advisories only on a skipped scheduled day, never on a PR (C24.1b, C24.1, C24.7)' {
    $run = @($ciSteps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' })
    if ($run.Count -eq 0) { 'no ci.ps1 steps'; return }
    $e = Test-CiStepRouting $run
    if ($e) { "251/259: $e" }
    $gate = @($ciSteps | Where-Object { $_.Id -eq 'daily' })
    if ($gate.Count -ne 1) { 'no daily gate step with id: daily'; return }
    try { $e = Test-GateRouting $gate[0].If } catch { $e = $_.Exception.Message }
    if ($e) { "252: $e" }
    $full = @($run | Where-Object { $_.Text -match '-Mode full\b' })
    $adv = @($run | Where-Object { $_.Text -match '-Mode advisories\b' })
    if ($full.Count -ne 1 -or $adv.Count -ne 1) { return }
    $samples = @(
        @('the full step on schedule only', (@((Copy-StepWithIf $full[0] "github.event_name == 'schedule' && steps.daily.outputs.skip != 'true'")) + @($run | Where-Object { $_ -ne $full[0] }))),
        @('the full step only when the gate says run', (@((Copy-StepWithIf $full[0] "github.event_name != 'pull_request' && steps.daily.outputs.skip == 'false'")) + @($run | Where-Object { $_ -ne $full[0] }))),
        @('the full step on every event', (@((Copy-StepWithIf $full[0] "steps.daily.outputs.skip != 'true'")) + @($run | Where-Object { $_ -ne $full[0] }))),
        @('advisories on a manual run', (@((Copy-StepWithIf $adv[0] "github.event_name != 'pull_request' && steps.daily.outputs.skip != 'false'")) + @($run | Where-Object { $_ -ne $adv[0] }))),
        @('a second, dispatch-only full step', ($run + @((Copy-StepWithIf $full[0] "github.event_name == 'workflow_dispatch'"))))
    )
    foreach ($k in $samples) { if (-not (Test-CiStepRouting $k[1])) { "self-test: the routing check misses $($k[0])" } }
    if (-not (Test-GateRouting "github.event_name != 'pull_request'")) { 'self-test: the gate check misses a gate on workflow_dispatch' }
}

Test-Case 'T-P1.0-254' 'a manual run restores no cache: every restore is pull-request-only in every state, and no setup action caches (C24.1b, C24.4)' {
    $rest = @($ciSteps | Where-Object { $_.Uses -like 'actions/cache/restore@*' })
    if ($rest.Count -eq 0) { 'no restore steps'; return }
    $check = { param($Step) foreach ($s in (Get-StepStates)) { try { $got = Test-ActionsIf $Step.If $s.Vars $s.Status } catch { return "$($Step.Name): $($_.Exception.Message)" }; if ($got -ne ($s.Vars['github.event_name'] -eq 'pull_request' -and $s.Status.success)) { return "$($Step.Name): restores=$got for ($($s.Label))" } } }
    foreach ($r in $rest) { & $check $r }
    if (-not (& $check (Copy-StepWithIf $rest[0] "github.event_name != 'schedule'"))) { "self-test: the check misses a restore on workflow_dispatch" }
    foreach ($s in $ciSteps) {
        if ($s.Uses -match '^(actions/cache@|Swatinem/rust-cache@|mozilla-actions/sccache)') { "$($s.Name) $($s.Uses): caches outside cache/restore and cache/save" }
        if ($s.Uses -like 'actions/setup-node@*' -and ($s.Text -match '(?m)^\s+cache:' -or $s.Text -notmatch '(?m)^\s+package-manager-cache:\s*false\s*$')) { 'setup-node may restore a package cache' }
        if ($s.Uses -like 'pnpm/action-setup@*' -and $s.Text -match '(?m)^\s+(cache|run_install):') { 'pnpm/action-setup caches or installs' }
    }
}

Test-Case 'T-P1.0-83' 'caches: restore-only on PRs, save only after the daily builds passed, safe paths, full keys (C24.4, C24.4b)' {
    $cache = @($ciSteps | Where-Object { $_.Uses -like 'actions/cache*' })
    if ($cache.Count -eq 0) { 'no actions/cache steps'; return }
    if ($fullStep.Count -ne 1) { 'no single daily full ci.ps1 step'; return }
    $runIdx = [array]::IndexOf($ciSteps, $fullStep[0])
    $image = [regex]::Match($ciYml, '(?m)^\s+runs-on:\s*(\S+)').Groups[1].Value
    $paths = @{}
    for ($i = 0; $i -lt $ciSteps.Count; $i++) {
        $s = $ciSteps[$i]
        if ($s.Uses -notlike 'actions/cache*') { continue }
        $kind = if ($s.Uses -like 'actions/cache/restore@*') { 'restore' } elseif ($s.Uses -like 'actions/cache/save@*') { 'save' } else { 'both' }
        if ($kind -eq 'both') { "$($s.Name): plain actions/cache restores and saves; use cache/restore and cache/save (C24.4)"; continue }
        if ($kind -eq 'restore' -and $s.IfExpr -ne "github.event_name == 'pull_request'") { "$($s.Name): restores on '$($s.If)'; only pull requests restore (C24.4)" }
        if ($kind -eq 'save') {
            Test-SaveCondition $s
            if ($i -lt $runIdx) { "$($s.Name): saves before the daily full run" }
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
        if (-not $paths.ContainsKey($saveKey)) { "restored cache '$($k.Substring(8))' is never saved by the daily run" }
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

Test-Case 'T-P1.0-85 (static)' 'daily gate: skips only after a successful scheduled run of the same commit; fails closed (C24.1, C24.7)' {
    $gate = @($ciSteps | Where-Object { $_.Text -match '(?m)^\s+id:\s*daily\s*$' })
    if ($gate.Count -ne 1) { 'no daily gate step'; return }
    $t = $gate[0].Text
    foreach ($need in @('event=schedule', 'status=success', 'head_sha=$env:GITHUB_SHA', 'GITHUB_STEP_SUMMARY', 'GITHUB_OUTPUT')) {
        if ($t.IndexOf($need) -lt 0) { "the gate does not use $need" }
    }
    if ($t -notmatch "(?s)\`$skip = 'false'.*try\s*\{.*\`$skip = 'true'.*\}\s*catch") { 'the gate does not default to the full run when the API cannot be read' }
}

Test-Case 'T-P1.0-87' 'permissions read-only; no secrets beyond the job token (C24.4)' {
    $perm = [regex]::Match($ciYml, '(?ms)^permissions:\s*\r?\n(.*?)(?=^\S)')
    if (-not $perm.Success) { 'no top-level permissions block' }
    else {
        $p = @([regex]::Matches($perm.Groups[1].Value, '(?m)^\s+([\w-]+):\s*(\w+)') | ForEach-Object { "$($_.Groups[1].Value)=$($_.Groups[2].Value)" } | Sort-Object)
        if (($p -join ',') -ne 'actions=read,contents=read') { "permissions are '$($p -join ', ')', expected contents: read and actions: read" }
    }
    # C24.9: only the notify job has its own permissions, issues: write plus the reads that list the merged pull requests; the CI job keeps the read-only token.
    foreach ($j in $ciJobs.Values) {
        if ($null -eq $j.Permissions) { continue }
        if ($j.Name -ne 'notify') { "job $($j.Name) sets its own permissions" }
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

Test-Case 'T-P1.0-44' 'docs/versions.md lists every pin with source and 2026 date (A7, C8, C23)' {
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
    # Every table row in the pin sections has a 2026 date.
    $section = ''
    foreach ($line in ($md -split "`r?`n")) {
        if ($line -match '^##\s+(.+)$') { $section = $Matches[1]; continue }
        if ($section -match 'Tracked') { continue }
        if ($line -match '^\|' -and $line -notmatch '^\|\s*-' -and $line -notmatch '^\|\s*(What|Crate|Package|Action|Item)\s*\|') {
            if ($line -notmatch '\|\s*2026-\d{2}-\d{2}\s*\|') { "row without a 2026-MM-DD date: $line" }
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
            # A Stop-Ci message that names a cargo step runs nothing.
            $cmd = $line -replace 'Stop-Ci\s+"[^"]*"', ''
            if ($cmd -cmatch '\bcargo\s+(clippy|test|build|deny)\b' -and $cmd -match "[&{]|^\s*run\s" -and $cmd -notmatch '--locked' -and $cmd -notmatch '--version') { "$($pair[0]): cargo call without --locked: $($line.Trim())" }
            if ($line -cmatch 'pnpm\s[^\r\n]*\binstall\b' -and $line -notmatch '--frozen-lockfile' -and $line -notmatch '^\s*#|Write-Host|fail ') { "$($pair[0]): pnpm install without --frozen-lockfile: $($line.Trim())" }
        }
    }
    if ($ciPs1 -notmatch 'install --frozen-lockfile') { 'ci.ps1 does not run pnpm install --frozen-lockfile' }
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
Test-Case 'T-P1.0-52' 'no Tauri plugins (M13, C7; capabilities per P1.6 A4 in T-P1.6-96)' {
    foreach ($d in (Get-RustDeps)) { if ($d.Name -like 'tauri-plugin-*') { "Rust plugin dependency: $($d.Name)" } }
    if ((Read-Text 'Cargo.lock') -match 'name = "(tauri-plugin-[^"]+)"') { "Cargo.lock has a plugin: $($Matches[1])" }
    foreach ($kind in @('dependencies', 'devDependencies')) { foreach ($d in (Get-NpmDeps $kind)) { if ($d.Name -like '@tauri-apps/plugin-*') { "npm plugin dependency: $($d.Name)" } } }
}

Test-Case 'T-P1.0-62' 'no skip switches in hooks, ci.ps1, workflow (N2, C24.6)' {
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
    # C24.6: only -Mode, -Base and -AppBuild, each a validated string, never a [switch]; default full.
    $param = [regex]::Match($ciPs1, '(?ms)^param\((.*?)^\)')
    if (-not $param.Success) { 'ci.ps1 has no param() block' }
    else {
        $pt = $param.Groups[1].Value
        $names = @([regex]::Matches($pt, '\$(\w+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
        if (($names -join ',') -ne 'AppBuild,Base,Mode') { "ci.ps1 parameters are '$($names -join ', ')', expected Mode, Base and AppBuild (C24.6)" }
        if ($pt -match '\[switch\]') { 'ci.ps1 has a [switch] parameter' }
        if ($pt -notmatch "\[ValidateSet\('full',\s*'changed',\s*'advisories',\s*'hook'\)\]\[string\]\`$Mode\s*=\s*'full'") { 'ci.ps1 -Mode is not ValidateSet(full, changed, advisories, hook) with default full' }
        if ($pt -notmatch "\[ValidateSet\('debug',\s*'release'\)\]\[string\]\`$AppBuild\s*=\s*'release'") { 'ci.ps1 -AppBuild is not ValidateSet(debug, release) with default release' }
    }
    # The summary path changes where the summary goes, never which checks run.
    # C24.6a, C24.6b, C24.12: each of these reads is pinned to its one line; since C24.11 (7 Dec) ci.ps1 reads neither GITHUB_ACTIONS nor TEMP nor TMP.
    $cargoHomeLine = '$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ''.cargo'' }'
    $envLines = @{
        SVAPNA_TESTS_FULL = @('if ($env:SVAPNA_TESTS_FULL -eq ''1'') { return @() }')
        CARGO_HOME       = @($cargoHomeLine)
        USERPROFILE      = @($cargoHomeLine)
        SVAPNA_HOOK_FULL = @('$useRecord = $env:SVAPNA_HOOK_FULL -ne ''1''')
    }
    foreach ($l in @($ciPs1 -split "`r?`n")) {
        foreach ($v in [regex]::Matches($l, '\$env:([A-Za-z_]+)(\s*=(?!=))?')) {
            $n = $v.Groups[1].Value
            if ($v.Groups[2].Success -or @('GITHUB_STEP_SUMMARY', 'GITHUB_OUTPUT') -ccontains $n) { continue }
            if (-not $envLines.ContainsKey($n) -or $envLines[$n] -cnotcontains $l.Trim()) { "ci.ps1 reads environment variable ${n}: $($l.Trim())" }
        }
    }
    $envDrive = @($ciPs1 -split "`r?`n" | Where-Object { $_ -match '\bEnv:' -and $_ -notmatch '\$env:' })
    if ($envDrive.Count -ne 1 -or $envDrive[0].Trim() -cne 'foreach ($v in @(Get-ChildItem Env: | Sort-Object Name)) {') { 'ci.ps1 reads the Env: drive outside the input key (C24.6b)' }
    # C24.4b: GITHUB_OUTPUT only carries the build report out; it never chooses a check.
    foreach ($l in @($ciPs1 -split "`r?`n" | Where-Object { $_ -match 'GITHUB_OUTPUT' })) {
        if ($l.Trim() -cne 'if ($Mode -eq ''full'' -and $env:GITHUB_OUTPUT) { [System.IO.File]::AppendAllText($env:GITHUB_OUTPUT, "build_ok=true`n") }') { "ci.ps1 uses GITHUB_OUTPUT for more than the build report: $($l.Trim())" }
    }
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

Test-Case 'T-P1.0-64' 'every dependency is recorded for the crate that uses it; no Tauri plugins (N3, C7)' {
    $rows = Get-VersionsRustRows
    $alias = @{}
    foreach ($p in (Get-CargoMetadata).packages) {
        $dir = (Split-Path (Get-RelPath $p.manifest_path) -Parent).Replace('\', '/')
        $alias[$p.name] = @($p.name, $dir)
    }
    $users = @{}
    foreach ($d in (Get-RustDeps)) {
        if ($d.Path) { continue }
        if ($d.Name -like 'tauri-plugin-*') { "Tauri plugin $($d.Name) in $($d.Crate)"; continue }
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
    $prodAllowed = @('react', 'react-dom', '@tauri-apps/api', 'react-markdown', 'remark-gfm', '@tanstack/react-virtual')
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

Test-Case 'T-P1.0-73/74 (static)' 'ci.ps1 order and clean-tree step; hooks frontend first; C13 export dir (M9a, M9b, C13)' {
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

Test-Case 'T-P1.0-75/76 (static)' 'ci.ps1 runs pnpm audit (high) and the production licence check (C22)' {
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
$selectionNames = @('Get-PathClass', 'Test-FixturePath', 'Test-PrettierPath', 'Find-Crate', 'Get-WithDependents', 'Get-Selection', 'Get-Plan', 'Get-AdvisoriesPlan', 'Get-WorkspaceCrates')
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
    $t = if (@($Plan['testCrates']).Count) { ' test=' + ((@($Plan['testCrates']) | Sort-Object) -join '+') } else { '' }
    (($keys | Sort-Object) -join ',') + $t
}
$synthCrates = @(
    @{ Name = 'a'; Dir = 'crates/a/'; Edition = '2024'; Deps = @(); NormalDeps = @() },
    @{ Name = 'b'; Dir = 'crates/b/'; Edition = '2024'; Deps = @('a'); NormalDeps = @('a') },
    @{ Name = 'c'; Dir = 'crates/c/'; Edition = '2024'; Deps = @('b'); NormalDeps = @('b') },
    @{ Name = 'd'; Dir = 'crates/d/'; Edition = '2024'; Deps = @(); NormalDeps = @() },
    @{ Name = 'svapna-protocol'; Dir = 'crates/protocol/'; Edition = '2024'; Deps = @(); NormalDeps = @() },
    @{ Name = 'svapna-app'; Dir = 'app/src-tauri/'; Edition = '2024'; Deps = @(); NormalDeps = @() }
)

Test-Case 'T-P1.0-89/90/91/92 (unit)' 'every file class, Markdown outside docs/ is code, unknown paths fail closed (C24.2)' {
    if ($selectionLoadError) { "could not load ci.ps1's selection functions: $selectionLoadError"; return }
    $table = @(
        @('docs/x.md', 'docs'), @('docs/specs/p1.0-bootstrap.md', 'docs'), @('docs/img/a.png', 'docs'), @('README.md', 'docs'), @('CHANGELOG.md', 'docs'),
        @('crates/store/README.md', 'Rust'), @('crates/protocol/src/lib.rs', 'Rust'), @('app/src-tauri/tauri.conf.json', 'Rust'), @('app/src-tauri/build.rs', 'Rust'),
        @('app/NOTES.md', 'frontend'), @('app/src/main.tsx', 'frontend'), @('app/package.json', 'frontend'), @('app/pnpm-lock.yaml', 'frontend'), @('app/src/generated/X.ts', 'frontend'),
        @('Cargo.toml', 'workspace-wide'), @('Cargo.lock', 'workspace-wide'), @('deny.toml', 'workspace-wide'), @('rust-toolchain.toml', 'workspace-wide'),
        @('rustfmt.toml', 'workspace-wide'), @('.rustfmt.toml', 'workspace-wide'), @('clippy.toml', 'workspace-wide'), @('.clippy.toml', 'workspace-wide'),
        @('.cargo/config.toml', 'workspace-wide'), @('.github/workflows/ci.yml', 'workspace-wide'), @('.githooks/pre-push', 'workspace-wide'),
        @('scripts/ci.ps1', 'workspace-wide'), @('scripts/tests/static.ps1', 'workspace-wide'), @('.gitattributes', 'workspace-wide'),
        @('.gitignore', 'unclassified'), @('LICENSE', 'unclassified'), @('NOTES.txt', 'unclassified'), @('Docs/x.md', 'unclassified'),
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

Test-Case 'T-P1.0-89..105 (unit)' 'the plan per change set (C24.2, C24.3, C24.7)' {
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
        @('workspace-wide', @(New-Rec '.github/workflows/ci.yml'), 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite'),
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
    if (@($plan['testCrates']).Count -ne 0 -or -not $plan['rust'].Run) { 'without cargo metadata a Rust change does not test the whole workspace' }
    if (-not $plan['devtools'].Run -or -not $plan['app'].Run) { 'without cargo metadata the devtools clippy or the debug app build does not run (C24.2a, T-P1.0-145)' }
    # Release builds always build the app; debug only for Rust changes.
    $script:AppBuild = 'release'
    $plan = Get-Plan (Get-Selection @(New-Rec 'docs/x.md') $synthCrates) ''
    if (-not $plan['app'].Run) { '-AppBuild release does not always build the app' }
    $script:AppBuild = 'debug'
    $adv = Get-AdvisoriesPlan
    $runs = @($adv.Keys | Where-Object { $adv[$_] -is [hashtable] -and $adv[$_].Run } | Sort-Object)
    if (($runs -join ',') -ne 'audit,deny') { "advisories plan runs '$($runs -join ', ')', expected audit and deny only (C24.7)" }
    # Hook mode (Paril, 6 Dec 2026): changed-mode picks without npm install, audit, cargo deny or the app build, even when failing closed.
    $script:Mode = 'hook'
    $script:AppBuild = 'release'
    $hookCases = @(
        @('hook: docs only', (Get-Plan (Get-Selection @(New-Rec 'docs/x.md') $synthCrates) ''), ''),
        @('hook: frontend', (Get-Plan (Get-Selection @(New-Rec 'app/src/main.tsx') $synthCrates) ''), 'frontend,prettier,vite'),
        @('hook: middle crate', (Get-Plan (Get-Selection @(New-Rec 'crates/b/src/lib.rs') $synthCrates) ''), 'fmt,lint,rust,vite test=b+c'),
        @('hook: crate manifest', (Get-Plan (Get-Selection @(New-Rec 'crates/d/Cargo.toml') $synthCrates) ''), 'fmt,lint,rust,vite test=d'),
        @('hook: protocol', (Get-Plan (Get-Selection @(New-Rec 'crates/protocol/src/lib.rs') $synthCrates) ''), 'fmt,frontend,lint,prettier,rust,types,vite test=svapna-protocol'),
        @('hook: fail closed', (Get-Plan $null 'fail closed'), 'devtools,fmt,frontend,lint,npm,prettier,rust,types,vite')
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

Test-Case 'T-P1.0-117' 'target cache key: image, toolchain, cargo config, Cargo.lock, then the run id (C24.4a)' {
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

Test-Case 'T-P1.0-118' 'a PR restores the newest target with the same lockfile, else the same image, toolchain and cargo config; nothing broader (C24.4a)' {
    $save = @(Get-CacheStep 'save' $targetPath)
    $rest = @(Get-CacheStep 'restore' $targetPath)
    if ($save.Count -ne 1 -or $rest.Count -ne 1) { "expected one target save and one target restore step, found $($save.Count) and $($rest.Count)"; return }
    if ($rest[0].IfExpr -cne "github.event_name == 'pull_request'") { "the target restore runs on '$($rest[0].If)'" }
    $key = Get-StepValue $save[0] 'key'
    $p1 = $key -replace '\$\{\{\s*github\.run_id\s*\}\}$', ''
    $p2 = $p1 -replace "\$\{\{\s*hashFiles\('Cargo\.lock'\)\s*\}\}-$", ''
    if ($p1 -eq $key -or $p2 -eq $p1) { "cannot derive the prefixes from the save key: $key"; return }
    $m = [regex]::Match($rest[0].Text, '(?ms)^\s+restore-keys:\s*\|\s*\r?\n((?:[ ]{12,}\S.*(?:\r?\n|$))+)')
    if (-not $m.Success) { 'the target restore has no restore-keys block'; return }
    $rk = @($m.Groups[1].Value -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    if (($rk -join '|') -cne (@($p1, $p2) -join '|')) { "restore-keys are '$($rk -join ' | ')', expected '$p1 | $p2'" }
}

Test-Case 'T-P1.0-120' 'ci.ps1 reports build_ok after the app build, in full mode only, before the dependency checks (C24.4b)' {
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

Test-Case 'T-P1.0-127' 'the daily saves run after the full run, only when it reported and the run was not cancelled (C24.4b)' {
    $saves = @($ciSteps | Where-Object { $_.Uses -like 'actions/cache/save@*' })
    if ($saves.Count -ne 3) { "expected three save steps (pnpm store, registry, target), found $($saves.Count)" }
    if ($fullStep.Count -ne 1 -or $fullStep[0].Text -notmatch '-Mode full') { 'no single daily -Mode full step'; return }
    $fi = [array]::IndexOf($ciSteps, $fullStep[0])
    foreach ($s in $saves) {
        Test-SaveCondition $s
        if ([array]::IndexOf($ciSteps, $s) -lt $fi) { "$($s.Name) comes before the daily full run" }
        if ($s.IfExpr -match '\balways\(\)') { "$($s.Name) uses always(), which runs on a cancelled run" }
    }
    if ($saves.Count -eq 0) { return }
    foreach ($k in @(
            @('a save on schedule only', "`${{ !cancelled() && github.event_name == 'schedule' && steps.$fullId.outputs.build_ok == 'true' }}"),
            @('a save that needs the gate to say run', "`${{ !cancelled() && github.event_name != 'pull_request' && steps.daily.outputs.skip == 'false' && steps.$fullId.outputs.build_ok == 'true' }}"),
            @('a save with always()', "`${{ always() && github.event_name != 'pull_request' && steps.$fullId.outputs.build_ok == 'true' }}"),
            @('a save on a pull request', "`${{ !cancelled() && steps.$fullId.outputs.build_ok == 'true' }}"))) {
        if (-not (Test-SaveCondition (Copy-StepWithIf $saves[0] $k[1]))) { "255 self-test: the check misses $($k[0])" }
    }
}

$pruneStep = @($ciSteps | Where-Object { $_.Name -match '^Prune the target folder$' })

Test-Case 'T-P1.0-130/224' 'the prune runs on the daily path between the full run and the target save, on exactly four folders, logging sizes (C24.4c)' {
    if ($pruneStep.Count -ne 1) { "expected one prune step, found $($pruneStep.Count)"; return }
    $p = $pruneStep[0]
    Test-SaveCondition $p
    $pi = [array]::IndexOf($ciSteps, $p)
    $save = @(Get-CacheStep 'save' $targetPath)
    if ($fullStep.Count -eq 1 -and $pi -lt [array]::IndexOf($ciSteps, $fullStep[0])) { 'the prune comes before the daily full run' }
    if ($save.Count -eq 1 -and $pi -gt [array]::IndexOf($ciSteps, $save[0])) { 'the prune comes after the target save' }
    $script = Get-RunScript $p
    $dirs = @([regex]::Matches($script, "'(target[^']*)'") | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
    if (($dirs -join ',') -cne 'target/debug/incremental,target/release,target/tmp,target/ts-rs-scratch') { "224: the prune names '$($dirs -join ', ')'" }
    if ($script -match 'Remove-Item') { 'the prune uses Remove-Item, which can follow a junction or stop on a long path; it uses rd' }
    $rd = @([regex]::Matches($script, '(?im)^.*\brd\b.*$') | ForEach-Object { $_.Value.Trim() } | Where-Object { $_ -notmatch '^#' })
    if ($rd.Count -ne 1 -or $rd[0] -cne 'cmd.exe /d /c rd /s /q "$full"') { "the prune does not run one rd /s /q on each listed folder's full path: '$($rd -join ' | ')'" }
    $fullLine = @($script -split "`r?`n" | Where-Object { $_ -match '^\s*\$full\s*=' } | ForEach-Object { $_.Trim() })
    if ($fullLine.Count -ne 1 -or $fullLine[0] -cne '$full = [System.IO.Path]::GetFullPath((Join-Path (Get-Location).ProviderPath $dir))') { "the full path is not resolved against the PowerShell location: '$($fullLine -join ' | ')'" }
    if ($script -notmatch [regex]::Escape("foreach (`$dir in @('target/release', 'target/debug/incremental', 'target/ts-rs-scratch', 'target/tmp'))")) { '224: the prune does not loop over the four folders, listed literally' }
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

Test-Case 'T-P1.0-131..133/225/226 (unit)' 'the prune step on fixture folders: removes four, with read-only, long-path and junction content in target/tmp; keeps the rest and the junction''s target; tolerates missing ones; reports a failure (C24.4c)' {
    if ($pruneStep.Count -ne 1) { 'no prune step'; return }
    $script = Get-RunScript $pruneStep[0]
    $keep = @('target/debug/deps/keep', 'target/debug/build/keep', 'target/debug/.fingerprint/keep', 'target/CACHEDIR.TAG', 'target/tmpx/keep')
    $gone = @('target/release/x', 'target/debug/incremental/y', 'target/ts-rs-scratch/z', 'target/tmp/other.txt', 'target/tmp/svapna-lab/lab1/.git/objects/ab/cd')
    $four = @('target/release', 'target/debug/incremental', 'target/ts-rs-scratch', 'target/tmp')
    foreach ($case in @('full', 'missing', 'missing-tmp', 'locked', 'locked-tmp', 'moved')) {
        $d = New-TempDir 'prune'
        $outside = New-TempDir 'prune-outside'
        $decoy = $null
        $junction = $false
        $files = switch ($case) {
            'missing' { $keep + @('target/debug/incremental/y', 'target/tmp/other.txt') }
            'missing-tmp' { $keep + @('target/release/x', 'target/debug/incremental/y', 'target/ts-rs-scratch/z') }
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
                # The process folder is a decoy holding the same four folders; only the PowerShell location is the fixture.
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
                foreach ($f in @('target/debug/incremental', 'target/ts-rs-scratch', 'target/tmp')) { if (Test-Path -LiteralPath (Join-Path $d $f)) { "133: $f is still there after target/release failed" } }
                if (@([regex]::Matches($r.Text, '\d[\d.,]*\s*[KMG]i?B')).Count -lt 2) { "133: no size before and after in the log: $($r.Text)" }
            }
            'locked-tmp' {
                if ($r.Code -eq 0) { '226b: the prune hid a failed delete in target/tmp' }
                elseif ($r.Text -notmatch 'could not prune: target/tmp') { "226b: the failure does not name target/tmp: $($r.Text)" }
                foreach ($f in @('target/release', 'target/debug/incremental', 'target/ts-rs-scratch')) { if (Test-Path -LiteralPath (Join-Path $d $f)) { "226b: $f is still there after target/tmp failed" } }
            }
            default {
                if ($r.Code -ne 0) { "${case}: the prune failed (exit $($r.Code)): $($r.Text)" }
                foreach ($f in $four) { if (Test-Path -LiteralPath (Join-Path $d $f)) { "${case}: $f is still there" } }
                if (@([regex]::Matches($r.Text, '\d[\d.,]*\s*[KMG]i?B')).Count -lt 2) { "${case}: no size before and after in the log: $($r.Text)" }
            }
        }
        $null = & cmd.exe /c rmdir /s /q "$d" 2>&1
        Remove-Item -LiteralPath $outside -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# Graph G of the tests doc, as cargo metadata reports it, read through ci.ps1's own parser.
function New-FakeMetadata {
    $dep = { param($n, $k, $t) [ordered]@{ name = $n; kind = $k; target = $t; path = "C:\ws\crates\$n"; req = '*' } }
    $pkg = { param($n, $dir, $deps) [ordered]@{ name = $n; edition = '2024'; manifest_path = "C:\ws\$dir\Cargo.toml"; dependencies = @($deps); targets = @([ordered]@{ name = $n.Replace('-', '_'); kind = @('lib'); doctest = $true }) } }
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
    [ordered]@{ packages = $pkgs; workspace_root = 'C:\ws'; target_directory = 'C:\ws\target' } | ConvertTo-Json -Depth 8
}
$fakeMetadata = New-FakeMetadata
function Get-ScopedPlan($Records, $Crates, [string]$FailWhy = '') {
    $plan = if ($FailWhy) { Get-Plan $null $FailWhy } else { Get-Plan (Get-Selection $Records $Crates) '' }
    $t = (@($plan['testCrates']) | Sort-Object) -join '+'
    "devtools=$($plan['devtools'].Run) app=$($plan['app'].Run) test=$(if ($t) { $t } else { '*' })"
}

Test-Case 'T-P1.0-135..149 (unit)' 'devtools clippy and the debug app build follow cargo metadata: provider over all kinds, app over normal and build edges (C24.2a)' {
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
    foreach ($p in @('.github/workflows/ci.yml', 'Cargo.lock', 'NOTES.txt')) {
        $got = Get-ScopedPlan @(New-Rec $p) $g
        if (-not $got.StartsWith('devtools=True app=True')) { "T-P1.0-146 ${p}: '$got'" }
    }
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

Test-Case 'T-P1.0-153/155/248' 'the notify job: needs ci, Windows, issues: write with actions and contents read, the job token, no checks or caches; the ci job keeps its name (C24.9, C24.5, N4)' {
    if ($null -eq $notify) { 'no notify job'; return }
    if ((@($ciJobs.Keys) -join ',') -cne 'ci,notify') { "jobs are '$(@($ciJobs.Keys) -join ', ')', expected ci and notify" }
    $w = Get-WorkflowRouting
    foreach ($ev in (Get-WorkflowEvents)) {
        try {
            $runs = if ($w.If) { Test-GhTruthy (Invoke-GhExpr $w.If $ev.Ctx) } else { $true }
            $name = if ($w.Name) { [string](Invoke-GhExpr $w.Name $ev.Ctx) } else { 'ci' }
        }
        catch { "the ci job's name or if: $($_.Exception.Message)"; continue }
        if ($runs -and $name -cne 'ci') { "on $($ev.Label) the ci job runs as '$name', which changes the required check (C24.1a)" }
    }
    if ($notify.Needs -notmatch '^\[?\s*ci\s*\]?$') { "the notify job needs '$($notify.Needs)', expected ci" }
    if ($notify.RunsOn -cne $ciJobs['ci'].RunsOn) { "the notify job runs on '$($notify.RunsOn)', not the ci job's image" }
    if ((@($notify.Permissions | Sort-Object) -join ',') -cne 'actions=read,contents=read,issues=write') { "248: the notify job's permissions are '$(@($notify.Permissions) -join ', ')', expected issues: write, actions: read, contents: read" }
    if ($null -ne $ciJobs['ci'].Permissions) { 'the ci job sets its own permissions' }
    if ($notify.Text -match 'ci\.ps1|actions/cache|actions/checkout') { 'the notify job runs checks, caches or checks out code' }
    if ($notify.Text -notmatch 'GH_TOKEN:\s*\$\{\{\s*github\.token\s*\}\}') { 'the notify job does not use the job token' }
}

# C24.9, C24.1b: the notify job runs after a failed scheduled run, or a failed manual run on refs/heads/main exactly.
function Test-NotifyIf([string]$If) {
    foreach ($ev in @('pull_request', 'schedule', 'workflow_dispatch')) {
        foreach ($ref in $runRefs[$ev]) {
            foreach ($res in @('success', 'failure', 'cancelled')) {
                $want = $res -eq 'failure' -and ($ev -eq 'schedule' -or ($ev -eq 'workflow_dispatch' -and $ref -ceq 'refs/heads/main'))
                try { $got = Test-ActionsIf $If @{ 'github.event_name' = $ev; 'github.ref' = $ref; 'github.ref_name' = ($ref -replace '^refs/(heads|tags|pull)/', ''); 'needs.ci.result' = $res } @{ success = ($res -eq 'success'); failure = ($res -eq 'failure'); cancelled = ($res -eq 'cancelled') } }
                catch { return "the notify if: $($_.Exception.Message)" }
                if ($got -ne $want) { return "the notify job runs=$got on $ev $ref with ci $res, expected $want" }
            }
        }
    }
}

Test-Case 'T-P1.0-154/256' 'the notify job runs only after a failed scheduled run or a failed manual run on main, never on a pull request, another branch, success or cancel (C24.9, C24.1b)' {
    if ($null -eq $notify) { 'no notify job'; return }
    Test-NotifyIf $notify.IfExpr
    foreach ($k in @(
            @('schedule only', "!cancelled() && github.event_name == 'schedule' && needs.ci.result != 'success'"),
            @('a manual run on any branch', "!cancelled() && github.event_name != 'pull_request' && needs.ci.result != 'success'"),
            @('github.ref_name, which a tag named main matches', "!cancelled() && (github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref_name == 'main')) && needs.ci.result != 'success'"),
            @('always()', "always() && (github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main')) && needs.ci.result != 'success'"))) {
        if (-not (Test-NotifyIf $k[1])) { "256 self-test: the check misses $($k[0])" }
    }
}

Test-Case 'T-P1.0-157/158' 'the notify job links this run and never closes or reopens an issue (C24.9)' {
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

# --- Stacked pull requests and faster local runs addendum (6 Dec 2026): T-P1.0-163 to 213 in docs/specs/p1.0-bootstrap-tests.md.

Test-Case 'T-P1.0-163' 'a base change runs ci in changed mode in the PR''s group; a title or body edit reports no ci check and cancels nothing (C24.1a, C24.1, C24.5)' {
    if (-not $ciYml) { 'no .github/workflows/ci.yml'; return }
    $w = Get-WorkflowRouting
    if (-not $w.Group -or -not $w.Cancel) { 'no top-level concurrency group or cancel-in-progress'; return }
    $types = [regex]::Match($ciYml, '(?m)^on:\s*\r?\n\s+pull_request:\s*\r?\n(?:\s+#.*\r?\n)*\s+types:\s*\[([^\]]*)\]').Groups[1].Value
    $have = @($types -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ } | Sort-Object)
    if (($have -join ',') -cne 'edited,opened,reopened,synchronize') { "pull_request types are '$($have -join ', ')', expected opened, synchronize, reopened and edited" }
    foreach ($ev in (Get-WorkflowEvents)) {
        try {
            $runs = if ($w.If) { Test-GhTruthy (Invoke-GhExpr $w.If $ev.Ctx) } else { $true }
            $name = if ($w.Name) { [string](Invoke-GhExpr $w.Name $ev.Ctx) } else { 'ci' }
            $group = [string](Invoke-GhExpr $w.Group $ev.Ctx)
            $cancel = Test-GhTruthy (Invoke-GhExpr $w.Cancel $ev.Ctx)
        }
        catch { "$($ev.Label): $($_.Exception.Message)"; continue }
        switch ($ev.Kind) {
            'run' {
                if (-not $runs) { "$($ev.Label): the ci job does not run" }
                if ($name -cne 'ci') { "$($ev.Label): the job reports as '$name', not the required 'ci'" }
                if ($group -cne 'CI-pr-42') { "$($ev.Label): concurrency group '$group' is not the pull request's own group" }
                if (-not $cancel) { "$($ev.Label): a run in progress is not cancelled (C24.1, Q1)" }
            }
            'edit' {
                if ($runs) { "$($ev.Label): the ci job runs" }
                if ($name -ieq 'ci') { "$($ev.Label): the skipped job reports as the required 'ci' check, so it would change its result" }
                if ($group -ceq 'CI-pr-42') { "$($ev.Label): runs in the pull request's group, so it can cancel a running check" }
                if ($cancel) { "$($ev.Label): cancel-in-progress is on" }
            }
            'daily' {
                if (-not $runs -or $name -cne 'ci') { "$($ev.Label): the daily ci job does not run as 'ci'" }
                if ($group -notmatch $ev.Ctx['github.run_id'] -or $cancel) { "$($ev.Label): the run shares a group or can be cancelled" }
            }
        }
    }
    $pr = @($ciSteps | Where-Object { $_.Text -match 'scripts[\\/]ci\.ps1' -and $_.IfExpr -ceq "github.event_name == 'pull_request'" })
    if ($pr.Count -ne 1 -or $pr[0].Text -notmatch 'CI_BASE:\s*\$\{\{\s*github\.event\.pull_request\.base\.sha\s*\}\}' -or $pr[0].Text -notmatch '-Mode changed -Base %CI_BASE%') { 'the pull request step does not run changed mode against the payload''s base commit' }
}

$script:stepLog = New-Object System.Collections.Generic.List[object]
$script:stepWhy = ''
$script:cargoTargetDir = $null
$stackNames = @('Invoke-NativeBytes', 'Remove-RustComments', 'Test-RustFormatOnly', 'Add-StepLog', 'Invoke-Step', 'Get-CargoTargetDir', 'Test-DailyTierNames', 'Get-TierOut', 'Get-TierRuns', 'Test-KeyExtraInput', 'Get-Sha256Hex', 'Get-WithDependencies', 'Get-DependencyOrder', 'Get-KeyInputs', 'Get-CrateInputKey', 'Get-PassRecordPath', 'Get-PassRecordLine', 'Test-PassRecorded', 'Add-PassRecord', 'Invoke-HookTests')
$stackLoadError = $null
try {
    if ($selectionLoadError) { throw $selectionLoadError }
    foreach ($n in $stackNames) {
        $f = @($fnAsts | Where-Object { $_.Name -eq $n })
        if ($f.Count -ne 1) { throw "ci.ps1 has $($f.Count) definitions of $n" }
        . ([scriptblock]::Create($f[0].Extent.Text))
    }
    foreach ($v in @('rustCommentsCs', 'keyExtraInputs', 'dailyTier')) {
        $a = @($ciAst.FindAll({ param($x) $x -is [System.Management.Automation.Language.AssignmentStatementAst] -and $x.Left.Extent.Text -eq "`$$v" }, $false))
        if ($a.Count -ne 1) { throw "ci.ps1 has $($a.Count) top-level assignments of `$$v" }
        . ([scriptblock]::Create($a[0].Extent.Text))
    }
    if (-not ('SvapnaRustComments' -as [type])) { Add-Type -TypeDefinition $rustCommentsCs -Language CSharp }
}
catch { $stackLoadError = $_.Exception.Message }
$liveKeyExtraInputs = $keyExtraInputs
$liveDailyTier = if (Test-Path variable:dailyTier) { $dailyTier } else { @{} }
# The key cases run on a scratch repo with this table in place of ci.ps1's, so they test the mechanism; T-P1.0-203 checks the live table.
$fixtureKeyExtraInputs = @{
    '*' = @('app/src-tauri/icons/icon.ico')
    'a' = @('docs/a.txt')
    'svapna-daemon' = @('README.md', 'app/src/generated/')
    'svapna-app' = @('app/src/')
}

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

Test-Case 'T-P1.0-167/168 (unit)' 'plain comment edits strip to the same text; a code change next to a comment does not (C24.3a)' {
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

Test-Case 'T-P1.0-167 (unit, whole-line comments)' 'a plain comment alone on its lines goes with its line break; any other becomes a space; doc comments stay (C24.3a)' {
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

Test-Case 'T-P1.0-169..172 (unit)' 'comment markers inside strings, raw, byte and C strings, chars and lifetimes never hide code; a plain comment change there qualifies (C24.3a, Q2)' {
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

Test-Case 'T-P1.0-173 (unit)' 'nested block comments qualify; markers inside comments never hide code (C24.3a, Q2)' {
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

Test-Case 'T-P1.0-174/175 (unit)' 'every doc-comment form stays code, /**/ and /***/ included; removing a comment never joins tokens (C24.3a, Q3)' {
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

Test-Case 'T-P1.0-176 (unit)' 'CRLF files: a comment edit qualifies, the line after a comment is still code (C24.3a)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    Test-StripRows @(
        @('176a', "fn f() {`r`n    let n = 1; // a`r`n}`r`n", "fn f() {`r`n    let n = 1; // b`r`n}`r`n", 'S'),
        @('176b', "/* a`r`n b */`r`nlet n = 1;`r`n", "/* x`r`n y */`r`nlet n = 1;`r`n", 'S'),
        @('176c', "let x = 1; // a`r`nlet n = 1;`r`n", "let x = 1; // a`r`nlet n = 2;`r`n", 'D'),
        @('176d', "let n = 1;`r`n// a", "let n = 1;`r`n// b", 'S')
    )
}

Test-Case 'T-P1.0-177 (unit, doubt)' 'stripping is in doubt only when it cannot lex: unterminated string or block comment, or a char escape that does not close within 12 characters (C24.3a, Q2)' {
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

Test-Case 'T-P1.0-178 (static)' 'only status-M, non-fixture .rs files are compared, and the diff has no renames (C24.3a, Q5)' {
    if ($ciPs1 -notmatch "\`$r\.Status -ceq 'M' -and \`$r\.Class -eq 'Rust' -and \`$r\.Path -cmatch '\\\.rs\`$' -and -not \(Test-FixturePath \`$r\.Path\)") { 'the comment-only check is not limited to status-M, non-fixture .rs files' }
    if ($ciPs1 -notmatch "Get-GitRecords @\('diff', '--name-status', '-z', '--no-renames'") { 'the diff is not taken with --no-renames, so a rename could be compared' }
    if ($ciPs1 -notmatch "elseif \(Test-RustFormatOnly [^\r\n]*-StripComments\) \{ \`$r\.FormatOnly = 'comments' \}") { 'a file is not marked comments only through Test-RustFormatOnly -StripComments' }
}

Test-Case 'T-P1.0-179..181 (unit)' 'a comment-only file runs fmt, the lint policy and the static checks only; mixed changes and full mode run as before (C24.3a, C24.2a, Q4)' {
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
        $all = if ($m -eq 'hook') { 'devtools,fmt,frontend,lint,npm,prettier,rust,types,vite' } else { 'app,deny,devtools,fmt,frontend,lint,npm,prettier,rust,types,vite' }
        $plan = Get-Plan (Get-Selection @((New-Rec 'crates/d/src/lib.rs' 'M' 'comments'), (New-Rec '.github/workflows/ci.yml')) $synthCrates) ''
        if ((Get-PlanRuns $plan) -cne $all) { "${m}: 180b comments plus .github/: plan runs '$(Get-PlanRuns $plan)', expected '$all'" }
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

# Repo-relative form of $Rel resolved against the repo-relative folder $Dir, or $null when it leaves the repo.
function Resolve-RepoPath([string]$Dir, [string]$Rel) {
    $full = [System.IO.Path]::GetFullPath((Join-Path (Join-Path $root $Dir) $Rel)).TrimEnd('\')
    $top = [System.IO.Path]::GetFullPath($root).TrimEnd('\') + '\'
    if ($full -eq $top.TrimEnd('\')) { return '' }
    if (-not $full.StartsWith($top, [System.StringComparison]::OrdinalIgnoreCase)) { return $null }
    $full.Substring($top.Length).Replace('\', '/')
}

# Repo paths a test file builds from env!("CARGO_MANIFEST_DIR"): folders it joins ".." onto, then every string literal and .join chain in the file resolved against them.
function Get-ManifestDirBases([string]$Text, [string]$CrateDir) {
    $bases = @($CrateDir.TrimEnd('/'))
    foreach ($m in [regex]::Matches($Text, 'env!\("CARGO_MANIFEST_DIR"\)\s*\)?((?:\s*\.(?:join\(\s*"\.\."\s*\)|parent\(\)(?:\s*\.(?:unwrap|expect)\([^)]*\))?))*)')) {
        $ups = [regex]::Matches($m.Groups[1].Value, '"\.\."|parent\(\)').Count
        if ($ups -eq 0) { continue }
        $p = Resolve-RepoPath $CrateDir.TrimEnd('/') ((@('..') * $ups) -join '/')
        if ($null -ne $p -and $bases -cnotcontains $p) { $bases += $p }
    }
    , $bases
}
function Get-PathLiterals([string]$Text) {
    $out = New-Object System.Collections.Generic.HashSet[string]
    $chain = '(?:\s*\.join\(\s*"[A-Za-z0-9_.\-/]*"\s*\))+'
    foreach ($m in [regex]::Matches($Text, $chain)) {
        [void]$out.Add((@([regex]::Matches($m.Value, '"([^"]*)"') | ForEach-Object { $_.Groups[1].Value }) -join '/'))
    }
    foreach ($m in [regex]::Matches(($Text -replace $chain, ''), '"([A-Za-z0-9_.\-/]+)"')) { [void]$out.Add($m.Groups[1].Value) }
    @($out | Where-Object { $_ -and $_ -notmatch '^[./]*$' })
}
# True when the key of crate $Name holds $Path: its own or a dependency's folder, a select-everything file, or ci.ps1's extra inputs for it.
function Test-InCrateKey([string]$Path, $Crate, $Live, [string[]]$AllowedDirs) {
    foreach ($d in $AllowedDirs) { if ($Path.StartsWith($d, [System.StringComparison]::Ordinal)) { return $true } }
    $class = Get-PathClass $Path
    if ($class -eq 'workspace-wide' -or $class -eq 'unclassified' -or ($class -eq 'Rust' -and $null -eq (Find-Crate $Path $Live))) { return $true }
    Test-KeyExtraInput $Path $Crate.Name
}

Test-Case 'T-P1.0-203 (static)' 'every repo file a crate''s build script, tests or library reads from outside its own and its dependencies'' folders is in ci.ps1''s extra inputs for that crate (C24.6b, Q13)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    foreach ($f in @('app/src-tauri/icons/icon.ico', 'crates/protocol/build_id.rs')) { if (@($liveKeyExtraInputs['*']) -cnotcontains $f) { "ci.ps1's extra inputs for every crate lack $f" } }
    $live = Get-WorkspaceCrates
    $script:cargoTargetDir = $null
    if ($null -eq $live) { 'cargo metadata failed, so the crate folders are unknown'; return }
    foreach ($k in @($liveKeyExtraInputs.Keys)) { if ($k -cne '*' -and @($live | Where-Object { $_.Name -ceq $k }).Count -eq 0) { "ci.ps1's extra inputs name $k, which is not a workspace crate" } }
    $tracked = @(& git ls-files)
    $keyExtraInputs = $liveKeyExtraInputs
    $notes = @()
    foreach ($f in @($tracked | Where-Object { $_ -cmatch '\.rs$' })) {
        $c = Find-Crate $f $live
        if ($null -eq $c) { continue }
        $text = Read-Text $f
        $dir = Split-Path $f -Parent
        $refs = @()
        foreach ($m in [regex]::Matches($text, '#\[path\s*=\s*"([^"]+)"\]|\binclude(?:_str|_bytes)?!\s*\(\s*"([^"]+)"')) {
            $rel = if ($m.Groups[1].Success) { $m.Groups[1].Value } else { $m.Groups[2].Value }
            $refs += , @($dir, $rel)
        }
        foreach ($m in [regex]::Matches($text, 'concat!\(\s*env!\("CARGO_MANIFEST_DIR"\)\s*,\s*"/?([^"]+)"')) { $refs += , @($c.Dir.TrimEnd('/'), $m.Groups[1].Value) }
        if ($text -match 'env!\("CARGO_MANIFEST_DIR"\)') {
            $bases = Get-ManifestDirBases $text $c.Dir
            foreach ($lit in (Get-PathLiterals $text)) { foreach ($b in $bases) { $refs += , @($b, $lit) } }
            if ($text -match 'Command::new\("git"\)') { $notes += "${f} runs git on the repo" }
        }
        $allowed = @(Get-WithDependencies $c.Name $live | ForEach-Object { $n = $_; @($live | Where-Object { $_.Name -ceq $n })[0].Dir })
        $seen = @{}
        foreach ($r in $refs) {
            $p = Resolve-RepoPath $r[0] $r[1]
            if ($null -eq $p -or $p -eq '' -or $seen.ContainsKey($p)) { continue }
            $seen[$p] = $true
            $files = @($tracked | Where-Object { $_ -ceq $p -or $_.StartsWith("$p/", [System.StringComparison]::Ordinal) })
            foreach ($t in $files) {
                if (-not (Test-InCrateKey $t $c $live $allowed)) { "${f}: $($c.Name) reads $p, and its key lacks $t"; break }
            }
        }
    }
    if ($notes.Count) { Write-Host "     note (T-P1.0-203), for a person to check: $($notes -join '; ')" }
}

Test-Case 'T-P1.0-187 (unit)' 'dependency order over every edge kind; ties and cycles in name order (C24.6a, Q7)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    function Invoke-NativeUtf8 { @{ Code = 0; Out = $fakeMetadata } }
    $g = Get-WorkspaceCrates
    if ($null -eq $g) { 'Get-WorkspaceCrates rejected the synthetic metadata'; return }
    $names = @($g | ForEach-Object { $_.Name })
    $order = @(Get-DependencyOrder $names $g)
    if ((@($order | Sort-Object) -join ',') -cne (@($names | Sort-Object) -join ',')) { "the order drops or repeats crates: $($order -join ', ')" }
    foreach ($c in $g) {
        foreach ($d in @($c.Deps)) { if ([array]::IndexOf($order, $d) -gt [array]::IndexOf($order, $c.Name)) { "$($c.Name) runs before its dependency $d" } }
    }
    foreach ($p in @(@('svapna-app', 'svapna-ipc'), @('svapna-app', 'mid'), @('svapna-app', 'bld'), @('svapna-app', 'devonly'), @('svapna-provider', 'tfix'), @('mid', 'leaf'))) {
        if ([array]::IndexOf($order, $p[0]) -lt [array]::IndexOf($order, $p[1])) { "$($p[0]) runs before $($p[1])" }
    }
    $cyc = @(
        @{ Name = 'z'; Dir = 'crates/z/'; Deps = @('y'); NormalDeps = @('y') },
        @{ Name = 'y'; Dir = 'crates/y/'; Deps = @('x'); NormalDeps = @('x') },
        @{ Name = 'x'; Dir = 'crates/x/'; Deps = @('y'); NormalDeps = @() },
        @{ Name = 'w'; Dir = 'crates/w/'; Deps = @(); NormalDeps = @() }
    )
    $o = (@(Get-DependencyOrder @('z', 'y', 'x', 'w') $cyc) -join ',')
    if ($o -cne 'w,x,y,z') { "a dev-dependency cycle orders as '$o', expected w,x,y,z (free crates by name, then the first remaining by name)" }
    $sub = (@(Get-DependencyOrder @('svapna-agent', 'svapna-provider') $g) -join ',')
    if ($sub -cne 'svapna-provider,svapna-agent') { "a selected subset orders as '$sub'" }
}

# A scratch repo for the input key and the pass record: crates a <- b <- c (normal), t <- d (dev) <- e, bl <- f (build), plus svapna-daemon, svapna-app and u.
$keyCrates = @(
    @{ Name = 'a'; Dir = 'crates/a/'; Deps = @(); NormalDeps = @() },
    @{ Name = 'b'; Dir = 'crates/b/'; Deps = @('a'); NormalDeps = @('a') },
    @{ Name = 'c'; Dir = 'crates/c/'; Deps = @('b'); NormalDeps = @('b') },
    @{ Name = 't'; Dir = 'crates/t/'; Deps = @(); NormalDeps = @() },
    @{ Name = 'd'; Dir = 'crates/d/'; Deps = @('t'); NormalDeps = @() },
    @{ Name = 'e'; Dir = 'crates/e/'; Deps = @('d'); NormalDeps = @('d') },
    @{ Name = 'bl'; Dir = 'crates/bl/'; Deps = @(); NormalDeps = @() },
    @{ Name = 'f'; Dir = 'crates/f/'; Deps = @('bl'); NormalDeps = @('bl') },
    @{ Name = 'svapna-daemon'; Dir = 'crates/daemon/'; Deps = @(); NormalDeps = @() },
    @{ Name = 'svapna-app'; Dir = 'app/src-tauri/'; Deps = @(); NormalDeps = @() },
    @{ Name = 'u'; Dir = 'crates/u/'; Deps = @(); NormalDeps = @() }
)
foreach ($c in $keyCrates) { $c['Targets'] = @(@{ Name = $c.Name.Replace('-', '_'); Kinds = @('lib'); Doctest = $true }) }
$keyCrates[1]['Targets'] += @(foreach ($n in @('p1_4', 'p2_2', 'p2_8', 'p2_22')) { @{ Name = $n; Kinds = @('test'); Doctest = $false } })
# Crate b is tiered in the hook cases: p2_2 and p2_8 leave its run unless crates/b/src/workspace/ or crates/b/tests/p2_2/ changed.
$fixtureDailyTier = @{ 'b' = @{ Targets = @('p2_2', 'p2_8'); Covered = @('crates/b/src/workspace/', 'crates/b/tests/p2_2/') } }
$keyAll = @($keyCrates | ForEach-Object { $_.Name } | Sort-Object)
$keyWorkspaceFiles = @('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'clippy.toml', 'deny.toml', 'rustfmt.toml', 'scripts/ci.ps1', 'scripts/common.ps1', 'scripts/tests/static.ps1', '.github/workflows/ci.yml', '.githooks/pre-push')
function Write-RepoFile([string]$Repo, [string]$Rel, [string]$Text) {
    $p = Join-Path $Repo $Rel
    [void](New-Item -ItemType Directory -Force -Path (Split-Path $p -Parent))
    [System.IO.File]::WriteAllText($p, $Text, (New-Object System.Text.UTF8Encoding $false))
}
function Invoke-RepoGit([string]$Repo, [string[]]$GitArgs) {
    $r = Invoke-Native 'git' (@('-c', 'user.name=t', '-c', 'user.email=t@invalid', '-c', 'commit.gpgsign=false') + $GitArgs) -WorkDir $Repo
    if ($r.Code -ne 0) { throw "git $($GitArgs -join ' ') failed in $Repo" }
    $r.Out
}
function New-KeyRepo {
    $repo = New-TempDir 'c24-6b'
    foreach ($c in $keyCrates) {
        Write-RepoFile $repo "$($c.Dir)Cargo.toml" "[package]`nname = `"$($c.Name)`"`n"
        Write-RepoFile $repo "$($c.Dir)src/lib.rs" "//! $($c.Name).`n"
    }
    foreach ($f in $keyWorkspaceFiles) { Write-RepoFile $repo $f "# $f`n" }
    Write-RepoFile $repo '.gitattributes' "* text=auto eol=lf`n*.ico binary`n"
    Write-RepoFile $repo '.gitignore' "/target/`n/app/src-tauri/gen/`n"
    Write-RepoFile $repo 'docs/x.md' "# x`n"
    Write-RepoFile $repo 'README.md' "# svapna`n"
    Write-RepoFile $repo 'app/src/main.tsx' "export {};`n"
    Write-RepoFile $repo 'crates/b/src/extra.rs' "//! extra.`n"
    Write-RepoFile $repo 'crates/b/p.txt' 'xy'
    Write-RepoFile $repo 'crates/b/q.txt' ''
    [void](New-Item -ItemType Directory -Force -Path (Join-Path $repo 'app/src-tauri/icons'))
    [System.IO.File]::WriteAllBytes((Join-Path $repo 'app/src-tauri/icons/icon.ico'), [byte[]](0, 0, 1, 0, 1, 0))
    $null = Invoke-RepoGit $repo @('init', '-q')
    $null = Invoke-RepoGit $repo @('add', '-A')
    $null = Invoke-RepoGit $repo @('commit', '-q', '-m', 'base')
    $repo
}
# A rustc stub (and, with -Git, a git wrapper) first on PATH and an empty CARGO_HOME, so keys never touch the real toolchain or the developer's cargo config.
function New-KeyTools([switch]$Git) {
    $d = New-TempDir 'c24-6b-tools'
    [System.IO.File]::WriteAllText((Join-Path $d 'rustc.cmd'), "@echo off`r`nif defined HARNESS_RUSTC_FAIL exit /b 1`r`necho rustc 1.0.0-harness%HARNESS_RUSTC_V%`r`necho host: x86_64-pc-windows-msvc`r`nexit /b 0`r`n")
    if ($Git) {
        $real = @(Get-Command git -CommandType Application | Where-Object { $_.Extension -in @('.exe', '.cmd') })[0].Source
        [System.IO.File]::WriteAllText((Join-Path $d 'git.cmd'), "@echo off`r`nif `"%~1`"==`"--version`" (`r`n  echo git version harness%HARNESS_GIT_V%`r`n  exit /b 0`r`n)`r`nif defined HARNESS_GIT_FAIL_LS echo %* | findstr /C:`"ls-files`" >nul && exit /b 1`r`n`"$real`" %*`r`nexit /b %ERRORLEVEL%`r`n")
    }
    [void](New-Item -ItemType Directory -Force -Path (Join-Path $d 'cargo-home'))
    $d
}
# The console input encoding is pinned to UTF-8 without a byte-order mark, which child stdin inherits; -BomStdin pins it to UTF-8 with one, as a console on code page 65001 has.
function Use-KeyEnv([string]$Tools, [hashtable]$Vars, [scriptblock]$Body, [switch]$BomStdin) {
    $set = @{ PATH = "$Tools;$env:PATH"; CARGO_HOME = (Join-Path $Tools 'cargo-home'); SVAPNA_HOOK_FULL = $null; SVAPNA_TESTS_FULL = $null }
    foreach ($k in $Vars.Keys) { $set[$k] = $Vars[$k] }
    $saved = @{}
    foreach ($k in $set.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k, 'Process'); [Environment]::SetEnvironmentVariable($k, $set[$k], 'Process') }
    $savedInput = [Console]::InputEncoding
    [Console]::InputEncoding = New-Object System.Text.UTF8Encoding ([bool]$BomStdin)
    try { & $Body }
    finally {
        [Console]::InputEncoding = $savedInput
        foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k], 'Process') }
    }
}
# Every crate's key in $Repo, or $null when the inputs can't be read.
function Get-KeySet([string]$Repo, [string]$Tools, [hashtable]$Vars = @{}, [string]$CargoArgs = '') {
    Use-KeyEnv $Tools $Vars {
        $root = $Repo
        $keyExtraInputs = $fixtureKeyExtraInputs
        Push-Location -LiteralPath $Repo
        try {
            $in = Get-KeyInputs $keyCrates
            if ($null -eq $in) { return $null }
            $h = @{}
            foreach ($c in $keyCrates) { $h[$c.Name] = Get-CrateInputKey $c.Name $keyCrates $in "test -p $($c.Name) --locked$CargoArgs" }
            return $h
        }
        finally { Pop-Location }
    }
}
function Get-ChangedKeys($Before, $After) {
    if ($null -eq $Before -or $null -eq $After) { return 'keys could not be computed' }
    (@($keyAll | Where-Object { $Before[$_] -cne $After[$_] }) -join ',')
}
# Applies one change to a fresh repo and returns the crates whose key changed, as a comma list.
function Test-KeyChange([scriptblock]$Change) {
    $repo = New-KeyRepo
    $tools = New-KeyTools
    try {
        $before = Get-KeySet $repo $tools
        $null = & $Change $repo $tools
        $after = Get-KeySet $repo $tools
        Get-ChangedKeys $before $after
    }
    finally { Remove-Item -LiteralPath $repo, $tools -Recurse -Force -ErrorAction SilentlyContinue }
}
function Assert-KeyChange([string]$Label, [string]$Got, [string[]]$Want) {
    $w = (@($Want | Sort-Object) -join ',')
    if ($Got -cne $w) { "${Label}: keys changed for '$Got', expected '$w'" }
}

Test-Case 'T-P1.0-198..201 (unit)' 'the key holds the crate''s and its dependencies'' working-tree files, by path, and every select-everything file; not ignored files, docs or the frontend (C24.6b, Q10, Q11, Q12)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $bc = @('b', 'c')
    Assert-KeyChange '198a code' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/b/src/lib.rs' "//! b.`npub fn g() {}`n" }) $bc
    Assert-KeyChange '198b plain comment' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/b/src/lib.rs' "//! b.`n// note`n" }) $bc
    Assert-KeyChange '198c Cargo.toml' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/b/Cargo.toml' "[package]`nname = `"b`"`nversion = `"0.2.0`"`n" }) $bc
    Assert-KeyChange '198d new test file' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/b/tests/t.rs' "//! t.`n" }) $bc
    Assert-KeyChange '198e non-Rust file' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/b/README.md' "# b`n" }) $bc
    Assert-KeyChange '198f LF to CRLF' (Test-KeyChange { param($r) [System.IO.File]::WriteAllText((Join-Path $r 'crates/b/src/lib.rs'), "//! b.`r`n") }) $bc
    Assert-KeyChange '199a direct and two-hop normal dependency' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/a/src/lib.rs' "//! a2.`n" }) @('a', 'b', 'c')
    Assert-KeyChange '199d dev-dependency, and 199e the dev-dependency of a dependency' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/t/src/lib.rs' "//! t2.`n" }) @('t', 'd', 'e')
    Assert-KeyChange '199c build dependency' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/bl/src/lib.rs' "//! bl2.`n" }) @('bl', 'f')
    Assert-KeyChange '199f unrelated crate' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/u/src/lib.rs' "//! u2.`n" }) @('u')
    Assert-KeyChange '200a untracked file' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/b/new.txt' "x`n" }) $bc
    Assert-KeyChange '200b file in an untracked folder' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/b/harness/deep/x.txt' "x`n" }) $bc
    Assert-KeyChange '200c ignored through .git/info/exclude' (Test-KeyChange { param($r) Add-Content -LiteralPath (Join-Path $r '.git/info/exclude') 'crates/b/ign/'; Write-RepoFile $r 'crates/b/ign/x.txt' "x`n" }) @()
    Assert-KeyChange '200d ignored by .gitignore (app/src-tauri/gen)' (Test-KeyChange { param($r) Write-RepoFile $r 'app/src-tauri/gen/x.json' "{}`n" }) @()
    Assert-KeyChange '200e tracked file deleted' (Test-KeyChange { param($r) Remove-Item -LiteralPath (Join-Path $r 'crates/b/src/extra.rs') }) $bc
    Assert-KeyChange '200f modified times only' (Test-KeyChange { param($r) Get-ChildItem -LiteralPath $r -Recurse -File -Force | Where-Object { $_.FullName -notmatch '\\\.git\\' } | ForEach-Object { $_.LastWriteTime = (Get-Date).AddDays(-3) } }) @()
    Assert-KeyChange '200g bytes moved between two files' (Test-KeyChange { param($r) Write-RepoFile $r 'crates/b/p.txt' 'x'; Write-RepoFile $r 'crates/b/q.txt' 'y' }) $bc
    Assert-KeyChange '200h rename with the same content' (Test-KeyChange { param($r) Rename-Item -LiteralPath (Join-Path $r 'crates/b/p.txt') -NewName 'p2.txt' }) $bc
    foreach ($f in $keyWorkspaceFiles + @('.gitattributes')) {
        Assert-KeyChange "201 $f" (Test-KeyChange { param($r) Add-Content -LiteralPath (Join-Path $r $f) '# harness' }.GetNewClosure()) $keyAll
    }
    Assert-KeyChange '201 new .cargo/config.toml' (Test-KeyChange { param($r) Write-RepoFile $r '.cargo/config.toml' "[build]`n" }) $keyAll
    Assert-KeyChange '201 new untracked scripts file (Q12)' (Test-KeyChange { param($r) Write-RepoFile $r 'scripts/harness-new.ps1' "# new`n" }) $keyAll
    foreach ($f in @('docs/x.md', 'README.md', 'app/src/main.tsx')) {
        $want = @{ 'docs/x.md' = @(); 'README.md' = @('svapna-daemon'); 'app/src/main.tsx' = @('svapna-app') }[$f]
        Assert-KeyChange "201 negative $f (only the crates whose extra inputs name it)" (Test-KeyChange { param($r) Add-Content -LiteralPath (Join-Path $r $f) 'harness' }.GetNewClosure()) $want
    }
}

Test-Case 'T-P1.0-202/204..208 (unit)' 'the key holds the daemon''s icon, the user cargo config, the listed environment variables, the tool versions, the cargo test arguments and SVAPNA_ variables except SVAPNA_HOOK_FULL (C24.6b)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    Assert-KeyChange '202a icon, an extra input of every crate' (Test-KeyChange { param($r) [System.IO.File]::WriteAllBytes((Join-Path $r 'app/src-tauri/icons/icon.ico'), [byte[]](0, 0, 1, 0, 2, 0)) }) $keyAll
    if (@($liveKeyExtraInputs['*']) -cnotcontains 'app/src-tauri/icons/icon.ico') { '202/203: app/src-tauri/icons/icon.ico is not one of ci.ps1''s extra inputs for every crate' }
    Assert-KeyChange '202b a file in an extra-input folder' (Test-KeyChange { param($r) Write-RepoFile $r 'app/src/generated/X.ts' "export {};`n" }) @('svapna-daemon', 'svapna-app')
    Assert-KeyChange '202c a folder entry matches whole names only' (Test-KeyChange { param($r) Write-RepoFile $r 'app/src/generatedx/X.ts' "export {};`n" }) @('svapna-app')
    Assert-KeyChange '202d an extra input goes into its own crate''s key, not its dependents''' (Test-KeyChange { param($r) Write-RepoFile $r 'docs/a.txt' "x`n" }) @('a')
    Assert-KeyChange '202e a file entry matches by exact name' (Test-KeyChange { param($r) Write-RepoFile $r 'docs/a.txt.bak' "x`n" }) @()
    foreach ($k in @(@('app/src/generated/x.ts', 'svapna-daemon', $true), @('app/src/generated', 'svapna-daemon', $false), @('README.md', 'svapna-daemon', $true), @('readme.md', 'svapna-daemon', $false),
            @('README.md', 'u', $false), @('app/src-tauri/icons/icon.ico', 'u', $true), @('app/src/x.ts', 'svapna-daemon', $false))) {
        $got = & { $keyExtraInputs = $fixtureKeyExtraInputs; Test-KeyExtraInput $k[0] $k[1] }
        if ($got -ne $k[2]) { "202f: Test-KeyExtraInput '$($k[0])' '$($k[1])' gave $got, expected $($k[2])" }
    }
    Assert-KeyChange '204b config.toml added' (Test-KeyChange { param($r, $t) Write-RepoFile $t 'cargo-home/config.toml' "[net]`n" }) $keyAll
    Assert-KeyChange '204d legacy config added' (Test-KeyChange { param($r, $t) Write-RepoFile $t 'cargo-home/config' "[net]`n" }) $keyAll
    $repo = New-KeyRepo
    $tools = New-KeyTools -Git
    try {
        $base = Get-KeySet $repo $tools
        if ($null -eq $base) { '204a: no user cargo config made the key impossible to compute'; return }
        Write-RepoFile $tools 'cargo-home/config.toml' "[net]`n"
        $one = Get-KeySet $repo $tools
        Write-RepoFile $tools 'cargo-home/config.toml' "[net]`nretry = 3`n"
        Assert-KeyChange '204c config.toml changed' (Get-ChangedKeys $one (Get-KeySet $repo $tools)) $keyAll
        Remove-Item -LiteralPath (Join-Path $tools 'cargo-home/config.toml')
        $vars = @(@('RUSTFLAGS', '-Cdebuginfo=0'), @('RUSTDOCFLAGS', '--cfg harness'), @('CARGO_ENCODED_RUSTFLAGS', '-Cdebuginfo=0'), @('CARGO_BUILD_JOBS', '1'), @('CARGO_PROFILE_DEV_DEBUG', '0'), @('CARGO_PROFILE_TEST_OPT_LEVEL', '1'),
            @('SVAPNA_HARNESS', '1'), @('Svapna_Harness2', '1'))
        foreach ($v in $vars) {
            Assert-KeyChange "205/208 $($v[0])" (Get-ChangedKeys $base (Get-KeySet $repo $tools @{ $v[0] = $v[1] })) $keyAll
        }
        Assert-KeyChange '205 a second RUSTFLAGS value' (Get-ChangedKeys (Get-KeySet $repo $tools @{ RUSTFLAGS = 'a' }) (Get-KeySet $repo $tools @{ RUSTFLAGS = 'b' })) $keyAll
        Assert-KeyChange '208b SVAPNA_ value' (Get-ChangedKeys (Get-KeySet $repo $tools @{ SVAPNA_HARNESS = '1' }) (Get-KeySet $repo $tools @{ SVAPNA_HARNESS = '2' })) $keyAll
        Assert-KeyChange '208c SVAPNA_ name' (Get-ChangedKeys (Get-KeySet $repo $tools @{ SVAPNA_HARNESS = '2' }) (Get-KeySet $repo $tools @{ SVAPNA_HARNESS2 = '2' })) $keyAll
        Assert-KeyChange '205/208d unset again' (Get-ChangedKeys $base (Get-KeySet $repo $tools)) @()
        Assert-KeyChange '208e the name''s case does not matter' (Get-ChangedKeys (Get-KeySet $repo $tools @{ SVAPNA_HARNESS = '1' }) (Get-KeySet $repo $tools @{ Svapna_Harness = '1' })) @()
        foreach ($v in @(@('CARGO_TERM_COLOR', 'always'), @('HARNESS_UNRELATED', '1'), @('SVAPNA_HOOK_FULL', '1'), @('svapna_hook_full', '1'), @('XSVAPNA_HARNESS', '1'), @('SVAPNA', '1'), @('RUST_TEST_THREADS', '1'), @('LOCALAPPDATA', $tools))) {
            Assert-KeyChange "205/208 negative $($v[0])" (Get-ChangedKeys $base (Get-KeySet $repo $tools @{ $v[0] = $v[1] })) @()
        }
        Assert-KeyChange '206a rustc -vV' (Get-ChangedKeys $base (Get-KeySet $repo $tools @{ HARNESS_RUSTC_V = '-other' })) $keyAll
        Assert-KeyChange '206b git --version' (Get-ChangedKeys $base (Get-KeySet $repo $tools @{ HARNESS_GIT_V = '-other' })) $keyAll
        Assert-KeyChange '207 cargo test arguments' (Get-ChangedKeys $base (Get-KeySet $repo $tools @{} ' -- --test-threads=1')) $keyAll
        $noCargoHome = @{ CARGO_HOME = $null; USERPROFILE = (Join-Path $tools 'profile') }
        $before = Get-KeySet $repo $tools $noCargoHome
        if ($null -eq $before) { '204e: with CARGO_HOME unset the key cannot be computed' }
        Write-RepoFile $tools 'profile/.cargo/config.toml' "[net]`n"
        Assert-KeyChange '204e CARGO_HOME unset reads %USERPROFILE%\.cargo' (Get-ChangedKeys $before (Get-KeySet $repo $tools $noCargoHome)) $keyAll
    }
    finally { Remove-Item -LiteralPath $repo, $tools -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case 'T-P1.0-209/210 (unit)' 'a key that cannot be computed is $null; the key is stable across runs, clones and modified times (C24.6b)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $repo = New-KeyRepo
    $tools = New-KeyTools -Git
    $copy = $null
    try {
        $base = Get-KeySet $repo $tools
        if ($null -eq $base) { '210: the keys could not be computed on a clean scratch repo'; return }
        $bom = Use-KeyEnv $tools @{} { $root = $repo; Push-Location -LiteralPath $repo; try { $null -ne (Get-KeyInputs $keyCrates) } finally { Pop-Location } } -BomStdin
        if (-not $bom) { '210c: with the console on code page 65001 the keys cannot be computed, so every crate always runs (Invoke-NativeBytes sends a UTF-8 byte-order mark ahead of the paths on git hash-object''s stdin)' }
        $lock = [System.IO.File]::Open((Join-Path $repo 'crates/b/src/lib.rs'), 'Open', 'ReadWrite', 'None')
        try {
            $k = Get-KeySet $repo $tools
            if ($null -ne $k -and ($k['b'] -or $k['c'])) { '209a: a locked file in crates/b still gave keys for b and c' }
        }
        finally { $lock.Dispose() }
        if ($null -ne (Get-KeySet $repo $tools @{ HARNESS_RUSTC_FAIL = '1' })) { '209b: rustc -vV failing still gave keys' }
        if ($null -ne (Get-KeySet $repo $tools @{ HARNESS_GIT_FAIL_LS = '1' })) { '209c: git ls-files failing still gave keys' }
        Write-RepoFile $tools 'cargo-home/config.toml' "[net]`n"
        $lock = [System.IO.File]::Open((Join-Path $tools 'cargo-home/config.toml'), 'Open', 'ReadWrite', 'None')
        try { if ($null -ne (Get-KeySet $repo $tools)) { '209e: an unreadable user cargo config still gave keys' } }
        finally { $lock.Dispose(); Remove-Item -LiteralPath (Join-Path $tools 'cargo-home/config.toml') }
        Assert-KeyChange '210a run again' (Get-ChangedKeys $base (Get-KeySet $repo $tools)) @()
        $copy = New-TempDir 'c24-6b-copy'
        Copy-Item -LiteralPath $repo -Destination (Join-Path $copy 'w') -Recurse -Force
        Assert-KeyChange '210b the same tree at another path' (Get-ChangedKeys $base (Get-KeySet (Join-Path $copy 'w') $tools)) @()
    }
    finally { Remove-Item -LiteralPath $repo, $tools -Recurse -Force -ErrorAction SilentlyContinue; if ($copy) { Remove-Item -LiteralPath $copy -Recurse -Force -ErrorAction SilentlyContinue } }
}

# Runs ci.ps1's Invoke-HookTests in-process on a key repo in hook mode with the fixture daily tier: cargo is a function that logs and fails the crates in $Fail; Stop-Ci throws.
function Invoke-HookRun([string]$Repo, [string]$Tools, [string]$Target, [string[]]$Names = @(), [string[]]$Fail = @(), [hashtable]$Vars = @{}, [string]$Throw = '', $Paths = $null) {
    $calls = New-Object System.Collections.Generic.List[object]
    $lines = New-Object System.Collections.Generic.List[string]
    $state = @{ Stopped = $null }
    Use-KeyEnv $Tools $Vars {
        $root = $Repo
        $crates = $keyCrates
        $keyExtraInputs = $fixtureKeyExtraInputs
        $dailyTier = $fixtureDailyTier
        $Mode = 'hook'
        function cargo {
            $n = if ($args.Count -ge 3) { [string]$args[2] } else { '' }
            $calls.Add([pscustomobject]@{ Crate = $n; Args = ($args -join ' '); Temp = $env:TEMP; Tmp = $env:TMP })
            if ($Throw -and $n -ceq $Throw) { throw 'harness: cargo test was killed' }
            $global:LASTEXITCODE = if ($Fail -ccontains $n) { 101 } else { 0 }
        }
        function Stop-Ci([string]$Message) { throw "STOP-CI: $Message" }
        $script:cargoTargetDir = $Target
        Push-Location -LiteralPath $Repo
        try { & { Invoke-HookTests $Names 'harness' $Paths } 6>&1 | ForEach-Object { $lines.Add("$_") } }
        catch { $state.Stopped = $_.Exception.Message }
        finally { Pop-Location; $script:cargoTargetDir = $null }
    }
    $ran = [string[]]@($calls | ForEach-Object { $_.Crate })
    $all = [object[]]$calls.ToArray()
    $text = $lines -join "`n"
    New-Object psobject -Property @{ Ran = $ran; Calls = $all; Text = $text; Stopped = $state.Stopped }
}
function Get-Skipped($Run) { @([regex]::Matches($Run.Text, '(?m)^--- skipped: cargo test \(([^)]+)\) \(passed before') | ForEach-Object { $_.Groups[1].Value } | Sort-Object) }

Test-Case 'T-P1.0-186..196 (unit)' 'hook tests: one cargo test -p per crate in dependency order, every crate after a failure, only passes recorded, matching keys skipped and named, SVAPNA_HOOK_FULL=1, 20 keys per crate, branches, dirty trees, the record in the target folder (C24.6a, Q7, Q8, Q9)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $repo = New-KeyRepo
    $tools = New-KeyTools
    $target = New-TempDir 'c24-6a-target'
    try {
        $order = @(Get-DependencyOrder $keyAll $keyCrates)
        $statusBefore = (Invoke-RepoGit $repo @('status', '--porcelain')) -join "`n"
        $r = Invoke-HookRun $repo $tools $target -Fail @($order[0])
        if (($r.Ran -join ',') -cne ($order -join ',')) { "186: ran '$($r.Ran -join ', ')', expected every crate in dependency order '$($order -join ', ')'" }
        foreach ($c in $r.Calls) { if ($c.Args -cne "test -p $($c.Crate) --locked") { "186: cargo $($c.Args)" } }
        if ($r.Stopped -notmatch "STOP-CI: .*cargo test \($([regex]::Escape($order[0]))\)") { "188: the hook did not fail naming $($order[0]): '$($r.Stopped)'" }
        $r = Invoke-HookRun $repo $tools $target
        if (($r.Ran -join ',') -cne $order[0]) { "189a: ran '$($r.Ran -join ', ')' after one failure, expected only $($order[0])" }
        if ($r.Stopped) { "189b: the fixed crate still failed: $($r.Stopped)" }
        $r = Invoke-HookRun $repo $tools $target
        if ($r.Ran.Count) { "189c/190: ran '$($r.Ran -join ', ')' with every key recorded" }
        if (((Get-Skipped $r) -join ',') -cne ($keyAll -join ',')) { "190: the output names '$((Get-Skipped $r) -join ', ')' as skipped" }
        if ((((Invoke-RepoGit $repo @('status', '--porcelain')) -join "`n")) -cne $statusBefore) { '196: the hook changed the working tree' }
        foreach ($n in $keyAll) { if (-not (Test-Path -LiteralPath (Join-Path $target "svapna-hook-passes/$n.txt"))) { "196: no record for $n under the target folder" } }
        $r = Invoke-HookRun $repo $tools $target -Fail @($order[0], $order[-1]) -Vars @{ SVAPNA_HOOK_FULL = '1' }
        if ($r.Ran.Count -ne $keyAll.Count) { "192a: SVAPNA_HOOK_FULL=1 ran $($r.Ran.Count) of $($keyAll.Count) crates" }
        if ($r.Text -notmatch 'SVAPNA_HOOK_FULL=1') { '192a: the output does not say the record is ignored' }
        if ($r.Stopped -notmatch [regex]::Escape($order[0]) -or $r.Stopped -notmatch [regex]::Escape($order[-1])) { "188b: two failures are not both named: '$($r.Stopped)'" }
        Write-RepoFile $repo 'crates/a/src/lib.rs' "//! a, under SVAPNA_HOOK_FULL.`n"
        $r = Invoke-HookRun $repo $tools $target -Fail @('b') -Vars @{ SVAPNA_HOOK_FULL = '1' }
        if ($r.Ran.Count -ne $keyAll.Count) { "192b: SVAPNA_HOOK_FULL=1 ran $($r.Ran.Count) of $($keyAll.Count) crates" }
        $r = Invoke-HookRun $repo $tools $target
        if (($r.Ran -join ',') -cne 'b') { "192b/Q8: after a SVAPNA_HOOK_FULL=1 run with new keys for a, b and c ran '$($r.Ran -join ', ')', expected only b, which failed (the passes of a and c recorded)" }
        foreach ($v in @('true', 'yes', '0', ' 1')) {
            $r = Invoke-HookRun $repo $tools $target -Vars @{ SVAPNA_HOOK_FULL = $v }
            if ($r.Ran.Count) { "192c/Q8: SVAPNA_HOOK_FULL='$v' ignored the record" }
        }
        foreach ($e in @(@{ SKIP = '1' }, @{ CI = 'true' }, @{ SVAPNA_SKIP_HOOKS = '1' })) {
            $fresh = New-TempDir 'c24-6a-fresh'
            $r = Invoke-HookRun $repo $tools $fresh -Vars $e
            if ($r.Ran.Count -ne $keyAll.Count) { "191c: with $(@($e.Keys)[0]) set, a fresh target skipped crates" }
            Remove-Item -LiteralPath $fresh -Recurse -Force -ErrorAction SilentlyContinue
        }
        Write-RepoFile $repo 'crates/c/src/lib.rs' "//! c, killed.`n"
        $r = Invoke-HookRun $repo $tools $target -Names @('c') -Throw 'c'
        $r = Invoke-HookRun $repo $tools $target -Names @('c')
        if (($r.Ran -join ',') -cne 'c') { '191b: a killed run was recorded' }
        Write-RepoFile $repo 'crates/b/src/lib.rs' "//! b, dirty.`n"
        $r = Invoke-HookRun $repo $tools $target
        if (($r.Ran -join ',') -cne 'b,c') { "195a: a dirty change to b ran '$($r.Ran -join ', ')'" }
        if ((Invoke-HookRun $repo $tools $target).Ran.Count) { '195b: the dirty pass was not recorded' }
        $null = Invoke-RepoGit $repo @('add', '-A'); $null = Invoke-RepoGit $repo @('commit', '-q', '-m', 'dirty content')
        if ((Invoke-HookRun $repo $tools $target).Ran.Count) { '195c: committing the recorded content ran tests' }
        Write-RepoFile $repo 'crates/b/src/lib.rs' "//! b, failing.`n"
        $null = Invoke-HookRun $repo $tools $target -Fail @('b')
        $r = Invoke-HookRun $repo $tools $target -Fail @('b')
        if ($r.Ran -notcontains 'b') { '195e: a failing dirty state was recorded' }
        $null = Invoke-RepoGit $repo @('reset', '-q', '--hard')
        $null = Invoke-RepoGit $repo @('checkout', '-q', '-b', 'branch-a')
        Write-RepoFile $repo 'crates/a/src/lib.rs' "//! a on A.`n"; $null = Invoke-RepoGit $repo @('commit', '-q', '-am', 'A')
        $null = Invoke-HookRun $repo $tools $target
        $null = Invoke-RepoGit $repo @('checkout', '-q', '-b', 'branch-b', 'HEAD~1')
        Write-RepoFile $repo 'crates/a/src/lib.rs' "//! a on B.`n"; $null = Invoke-RepoGit $repo @('commit', '-q', '-am', 'B')
        $null = Invoke-HookRun $repo $tools $target
        foreach ($b in @('branch-a', 'branch-b')) {
            $null = Invoke-RepoGit $repo @('checkout', '-q', $b)
            $r = Invoke-HookRun $repo $tools $target
            if ($r.Ran.Count) { "194: back on $b ran '$($r.Ran -join ', ')'" }
        }
        $null = Invoke-RepoGit $repo @('checkout', '-q', 'branch-a')
        for ($i = 1; $i -le 2; $i++) { Write-RepoFile $repo 'crates/daemon/harness.txt' "y$i"; $null = Invoke-HookRun $repo $tools $target -Names @('svapna-daemon') }
        for ($i = 1; $i -le 21; $i++) {
            Write-RepoFile $repo 'crates/u/harness.txt' "$i"
            $r = Invoke-HookRun $repo $tools $target -Names @('u')
            if (($r.Ran -join ',') -cne 'u') { "193: run $i ran '$($r.Ran -join ', ')'" }
        }
        $lines = @([System.IO.File]::ReadAllLines((Join-Path $target 'svapna-hook-passes/u.txt')) | Where-Object { $_ })
        if ($lines.Count -ne 20) { "193: the record for u holds $($lines.Count) keys" }
        Write-RepoFile $repo 'crates/u/harness.txt' '2'
        if ((Invoke-HookRun $repo $tools $target -Names @('u')).Ran.Count) { '193a: the second-oldest key was dropped' }
        Write-RepoFile $repo 'crates/u/harness.txt' '1'
        if ((Invoke-HookRun $repo $tools $target -Names @('u')).Ran.Count -ne 1) { '193b: the oldest of 21 keys still skipped' }
        Write-RepoFile $repo 'crates/daemon/harness.txt' 'y1'
        if ((Invoke-HookRun $repo $tools $target -Names @('svapna-daemon')).Ran.Count) { '193c: another crate''s keys pushed svapna-daemon''s out' }
        [System.IO.File]::WriteAllBytes((Join-Path $target 'svapna-hook-passes/svapna-daemon.txt'), [byte[]](0xFF, 0xFE, 0, 1, 2))
        if ((Invoke-HookRun $repo $tools $target -Names @('svapna-daemon')).Ran.Count -ne 1) { 'Q9: a corrupt record still skipped the crate' }
        Remove-Item -LiteralPath (Join-Path $target 'svapna-hook-passes/svapna-daemon.txt') -Force
        [void](New-Item -ItemType Directory -Force -Path (Join-Path $target 'svapna-hook-passes/svapna-daemon.txt'))
        $r = Invoke-HookRun $repo $tools $target -Names @('svapna-daemon')
        if ($r.Stopped) { "Q9: a record that can't be written failed the hook: $($r.Stopped)" }
        if ($r.Text -notmatch 'could not record the pass for svapna-daemon') { 'Q9: no message when the record cannot be written' }
        Write-RepoFile $repo 'crates/f/src/lib.rs' "//! f, no key.`n"
        $snap = @(Get-ChildItem -LiteralPath (Join-Path $target 'svapna-hook-passes') -File | ForEach-Object { "$($_.Name)=$($_.Length)" }) -join ';'
        $r = Invoke-HookRun $repo $tools $target -Vars @{ HARNESS_RUSTC_FAIL = '1' }
        if ($r.Ran.Count -ne $keyAll.Count) { "209: with no key, ran $($r.Ran.Count) of $($keyAll.Count) crates" }
        if ($r.Text -notmatch 'could not be computed') { '209: the output does not say the keys could not be computed' }
        if ((@(Get-ChildItem -LiteralPath (Join-Path $target 'svapna-hook-passes') -File | ForEach-Object { "$($_.Name)=$($_.Length)" }) -join ';') -cne $snap) { '209: a pass was recorded without a key' }
    }
    finally { Remove-Item -LiteralPath $repo, $tools, $target -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case 'T-P1.0-197 (static)' 'only hook mode reads or writes the pass record, and the workflow never runs hook mode (C24.6a)' {
    $body = { param($Name) $f = @($fnAsts | Where-Object { $_.Name -eq $Name }); if ($f.Count -eq 1) { $f[0].Extent.Text } else { '' } }
    $outside = $ciPs1
    foreach ($n in @('Invoke-HookTests', 'Test-PassRecorded', 'Add-PassRecord', 'Get-PassRecordPath')) { $outside = $outside.Replace((& $body $n), '') }
    foreach ($n in @('Test-PassRecorded', 'Add-PassRecord', 'Get-PassRecordPath', 'svapna-hook-passes')) { if ($outside -match [regex]::Escape($n)) { "ci.ps1 uses $n outside the hook test runner" } }
    if ($ciPs1 -notmatch "if \(\`$Mode -eq 'hook'\) \{ Invoke-HookTests ") { 'Invoke-HookTests is not called only in hook mode' }
    if (([regex]::Matches($ciPs1, '(?<!function )Invoke-HookTests\b')).Count -ne 1) { 'Invoke-HookTests is called from more than one place' }
    foreach ($wf in $workflowFiles) { if ((Read-Text $wf) -match '-Mode\s+hook|SVAPNA_HOOK_FULL') { "${wf}: runs hook mode or sets SVAPNA_HOOK_FULL" } }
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

Test-Case 'T-P1.0-216 (unit)' 'every cargo test sees the TEMP and TMP ci.ps1 started with, on GitHub Actions or not; the 6 Dec test-tmp code is gone (C24.11, supersedes 211..214)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    foreach ($n in @('Get-TestTempDir', 'Invoke-WithTestTemp')) { if (@($fnAsts | Where-Object { $_.Name -eq $n }).Count) { "ci.ps1 still defines $n" } }
    if ($ciPs1 -match '\$script:testTemp') { 'ci.ps1 still keeps $script:testTemp' }
    $repo = New-KeyRepo
    $tools = New-KeyTools
    $target = New-TempDir 'c24-11-target'
    $outer = New-TempDir 'c24-11-outer'
    $outerTmp = New-TempDir 'c24-11-outer-tmp'
    try {
        foreach ($gha in @($null, 'true')) {
            $r = Invoke-HookRun $repo $tools $target -Vars @{ GITHUB_ACTIONS = $gha; TEMP = $outer; TMP = $outerTmp; SVAPNA_HOOK_FULL = '1' }
            if ($r.Calls.Count -ne $keyAll.Count) { "GITHUB_ACTIONS='$gha': the hook ran $($r.Calls.Count) of $($keyAll.Count) crates: $($r.Stopped)" }
            foreach ($c in $r.Calls) { if ($c.Temp -cne $outer -or $c.Tmp -cne $outerTmp) { "GITHUB_ACTIONS='$gha': cargo $($c.Args) saw TEMP='$($c.Temp)' TMP='$($c.Tmp)', expected the start values" } }
        }
        if (Test-Path -LiteralPath (Join-Path $target 'test-tmp')) { 'a test-tmp folder was made in the target folder' }
    }
    finally { Remove-Item -LiteralPath $repo, $tools, $target, $outer, $outerTmp -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case 'T-P1.0-222 (static)' 'only the two shared lab roots use CARGO_TARGET_TMPDIR and svapna-lab; no Rust code sets or removes TEMP or TMP (C24.11)' {
    $allowed = @('crates/agent/tests/p1_4/fixture.rs', 'crates/agent/tests/p1_4/lab.rs', 'crates/agent/tests/p2_3/h.rs')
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

Test-Case 'T-P1.0-228 (static)' 'the daily tier lists svapna-agent''s p2_2 and p2_8 and svapna-daemon''s p2_5 with their covered paths, each a real test target and a tracked path; ci.ps1 checks the names before any test (C24.12)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $want = [ordered]@{
        'svapna-agent'  = @{ Targets = @('p2_2', 'p2_8'); Covered = @('crates/agent/src/workspace/', 'crates/agent/tests/p2_2/', 'crates/agent/tests/p2_8/', 'crates/agent/tests/p1_4/fixture.rs') }
        'svapna-daemon' = @{ Targets = @('p2_5'); Covered = @('crates/daemon/', 'crates/agent/tests/p1_4/fixture.rs') }
    }
    $keys = @($liveDailyTier.Keys | Sort-Object)
    if (($keys -join ',') -cne (@($want.Keys) -join ',')) { "the daily tier lists crates '$($keys -join ', ')', expected '$(@($want.Keys) -join ', ')'"; return }
    $meta = Get-CargoMetadata
    foreach ($n in $want.Keys) {
        $a = $liveDailyTier[$n]
        if ((@($a.Targets | Sort-Object) -join ',') -cne (@($want[$n].Targets | Sort-Object) -join ',')) { "${n}'s daily tier is '$(@($a.Targets) -join ', ')'" }
        if ((@($a.Covered | Sort-Object) -join ',') -cne (@($want[$n].Covered | Sort-Object) -join ',')) { "${n}'s covered paths are '$(@($a.Covered) -join ', ')'" }
        foreach ($p in @($a.Covered)) { if (-not @(& git ls-files -- $p).Count) { "${n}: the covered path $p matches no tracked file" } }
        $pkg = @($meta.packages | Where-Object { $_.name -ceq $n })
        if ($pkg.Count -ne 1) { "$n is not a workspace member"; continue }
        $tests = @($pkg[0].targets | Where-Object { @($_.kind) -ccontains 'test' } | ForEach-Object { $_.name })
        foreach ($t in @($a.Targets)) { if ($tests -cnotcontains $t) { "$n has no test target $t" } }
    }
    $call = $ciPs1.IndexOf('if ($null -ne $allCrates) { Test-DailyTierNames $allCrates }')
    $hook = $ciPs1.IndexOf("if (`$Mode -eq 'hook') { Invoke-HookTests ")
    if ($call -lt 0 -or $hook -lt 0 -or $call -gt $hook) { 'ci.ps1 does not check the daily-tier names before the test runs (T-P1.0-236)' }
}

# Metadata M of the tests doc, through ci.ps1's own parser.
function New-TierMetadata {
    $t = { param($n, $k, $doc = $false) [ordered]@{ name = $n; kind = @($k); doctest = $doc } }
    $pk = { param($n, $dir, $targets) [ordered]@{ name = $n; edition = '2024'; manifest_path = "C:\ws\$dir\Cargo.toml"; dependencies = @(); targets = @($targets) } }
    $pkgs = @(
        (& $pk 'svapna-agent' 'crates\agent' @((& $t 'svapna_agent' 'lib' $true), (& $t 'agentbin' 'bin'), (& $t 'ex' 'example'), (& $t 'build-script-build' 'custom-build'), (& $t 'p1_4' 'test'), (& $t 'p2_2' 'test'), (& $t 'p2_3' 'test'), (& $t 'p2_8' 'test'), (& $t 'p2_22' 'test'), (& $t 'harness_new' 'test'))),
        (& $pk 'svapna-daemon' 'crates\daemon' @((& $t 'svapna_daemon' 'lib' $true), (& $t 'svapna-daemon' 'bin'), (& $t 'p2_2' 'test'), (& $t 'p2_5' 'test'))),
        (& $pk 'svapna-provider' 'crates\provider' @((& $t 'svapna_provider' 'lib' $false), (& $t 'p1_3' 'test')))
    )
    [ordered]@{ packages = $pkgs; workspace_root = 'C:\ws'; target_directory = 'C:\ws\target' } | ConvertTo-Json -Depth 8
}

Test-Case 'T-P1.0-229/236 (unit)' 'a tiered run covers lib, bins, examples, doc tests and every other test target; an unknown daily-tier name stops the run (C24.12)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $json = New-TierMetadata
    function Invoke-NativeUtf8 { @{ Code = 0; Out = $json } }
    function Stop-Ci([string]$Message) { throw "STOP-CI: $Message" }
    try { $m = Get-WorkspaceCrates } finally { $script:cargoTargetDir = $null }
    if ($null -eq $m) { 'Get-WorkspaceCrates rejected metadata M'; return }
    $agent = @($m | Where-Object { $_.Name -ceq 'svapna-agent' })[0]
    $runs = @(Get-TierRuns $agent @('p2_2', 'p2_8') | ForEach-Object { $_ -join ' ' })
    $names = @('p1_4', 'p2_3', 'p2_22', 'harness_new') | Sort-Object
    $want = @("test -p svapna-agent --locked --lib --bins --examples $(@($names | ForEach-Object { "--test $_" }) -join ' ')", 'test -p svapna-agent --locked --doc')
    if (($runs -join ' | ') -cne ($want -join ' | ')) { "229: agent's tiered runs are '$($runs -join ' | ')', expected '$($want -join ' | ')'" }
    foreach ($r in $runs) { if ($r -match '--test p2_(2|8)(\s|$)') { "229: a tiered run still names its daily tier: $r" } }
    $daemon = @($m | Where-Object { $_.Name -ceq 'svapna-daemon' })[0]
    $dr = @(Get-TierRuns $daemon @('p2_5') | ForEach-Object { $_ -join ' ' })
    if (($dr -join ' | ') -cne 'test -p svapna-daemon --locked --lib --bins --test p2_2 | test -p svapna-daemon --locked --doc') { "229: daemon's tiered runs are '$($dr -join ' | ')'" }
    $provider = @($m | Where-Object { $_.Name -ceq 'svapna-provider' })[0]
    $pr = @(Get-TierRuns $provider @() | ForEach-Object { $_ -join ' ' })
    if (($pr -join ' | ') -cne 'test -p svapna-provider --locked --lib --test p1_3') { "229: a crate without doc tests runs '$($pr -join ' | ')'" }
    $dailyTier = $liveDailyTier
    try { Test-DailyTierNames $m } catch { "236: the live list fails on metadata M: $($_.Exception.Message)" }
    $bad = @(
        @('a missing name', @{ 'svapna-agent' = @{ Targets = @('p2_2', 'p2_9'); Covered = @() } }, 'p2_9'),
        @('a bin', @{ 'svapna-agent' = @{ Targets = @('agentbin'); Covered = @() } }, 'agentbin'),
        @('an example', @{ 'svapna-agent' = @{ Targets = @('ex'); Covered = @() } }, 'ex'),
        @('another case', @{ 'svapna-agent' = @{ Targets = @('P2_2'); Covered = @() } }, 'P2_2'),
        @('an unknown crate', @{ 'svapna-nope' = @{ Targets = @('p2_2'); Covered = @() } }, 'svapna-nope'),
        @('daemon''s p2_2 named under agent', @{ 'svapna-agent' = @{ Targets = @('p2_5'); Covered = @() } }, 'p2_5')
    )
    foreach ($k in $bad) {
        $dailyTier = $k[1]
        $msg = ''
        try { Test-DailyTierNames $m } catch { $msg = $_.Exception.Message }
        if ($msg -notmatch '^STOP-CI: ' -or $msg -notmatch [regex]::Escape($k[2])) { "236 $($k[0]): '$msg', expected a stop naming $($k[2])" }
    }
}

Test-Case 'T-P1.0-232..234/238 (unit)' 'the live daily tier (agent p2_2 and p2_8, daemon p2_5): covered paths bring it back, any other change leaves it out, only SVAPNA_TESTS_FULL=1 runs it, full mode and unknown changes run it (C24.12)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $dailyTier = $liveDailyTier
    $savedFull = $env:SVAPNA_TESTS_FULL
    $savedMode = $script:Mode
    $both = 'p2_2,p2_8'
    try {
        $env:SVAPNA_TESTS_FULL = $null
        foreach ($m in @('changed', 'hook')) {
            $script:Mode = $m
            $cases = @(
                @('a code change outside workspace/', @('crates/agent/src/lib.rs'), $both),
                @('232a workspace/mod.rs', @('crates/agent/src/workspace/mod.rs'), ''),
                @('232b a new deep file there, with another change', @('crates/agent/src/lib.rs', 'crates/agent/src/workspace/a/b.rs'), ''),
                @('232f a non-Rust file there', @('crates/agent/src/workspace/notes.txt'), ''),
                @('232i another case (covered paths ignore case)', @('crates/agent/src/Workspace/a.rs'), ''),
                @('232j p2_2''s own folder', @('crates/agent/tests/p2_2/main.rs'), ''),
                @('232j p2_8''s own folder', @('crates/agent/tests/p2_8/a_when.rs'), ''),
                @('the shared lab fixture', @('crates/agent/tests/p1_4/fixture.rs'), ''),
                @('232g workspace.rs', @('crates/agent/src/workspace.rs'), $both),
                @('232h workspacex/', @('crates/agent/src/workspacex/a.rs'), $both),
                @('p2_22/ is not p2_2/', @('crates/agent/tests/p2_22/main.rs'), $both),
                @('another p1_4 file', @('crates/agent/tests/p1_4/main.rs'), $both),
                @('232k provider only, agent as a dependent', @('crates/provider/src/lib.rs'), $both),
                @('233a Cargo.lock', @('Cargo.lock'), $both),
                @('233b scripts/', @('scripts/harness.ps1'), $both),
                @('no changed path', @(), $both),
                @('233c/d changed paths unknown (fail closed)', $null, '')
            )
            foreach ($k in $cases) {
                $got = (@(Get-TierOut 'svapna-agent' $k[1]) -join ',')
                if ($got -cne $k[2]) { "${m}: $($k[0]): leaves out '$got', expected '$($k[2])'" }
            }
            foreach ($k in @(@('an agent change', @('crates/agent/src/lib.rs'), 'p2_5'), @('a daemon change', @('crates/daemon/src/main.rs'), ''), @('a daemon test change', @('crates/daemon/tests/p2_5/main.rs'), ''), @('another case', @('Crates/Daemon/src/lib.rs'), ''), @('crates/daemonx/', @('crates/daemonx/a.rs'), 'p2_5'), @('the shared lab fixture', @('crates/agent/tests/p1_4/fixture.rs'), ''), @('agent''s workspace/', @('crates/agent/src/workspace/mod.rs'), 'p2_5'), @('unknown paths', $null, ''))) {
                $got = (@(Get-TierOut 'svapna-daemon' $k[1]) -join ',')
                if ($got -cne $k[2]) { "${m}: daemon, $($k[0]): leaves out '$got', expected '$($k[2])'" }
            }
            foreach ($v in @('0', 'true', 'yes', ' 1', '1 ')) {
                $env:SVAPNA_TESTS_FULL = $v
                if ((@(Get-TierOut 'svapna-agent' @('crates/agent/src/lib.rs')) -join ',') -cne $both) { "${m}: 234b SVAPNA_TESTS_FULL='$v' brought the tier back (only 1 does)" }
            }
            foreach ($n in @('SVAPNA_TESTS_FULL', 'svapna_tests_full')) {
                $env:SVAPNA_TESTS_FULL = $null
                [Environment]::SetEnvironmentVariable($n, '1', 'Process')
                if (@(Get-TierOut 'svapna-agent' @('crates/agent/src/lib.rs')).Count) { "${m}: 234a/c $n=1 still leaves the tier out" }
                [Environment]::SetEnvironmentVariable($n, $null, 'Process')
            }
        }
        foreach ($m in @('full', 'advisories')) {
            $script:Mode = $m
            if (@(Get-TierOut 'svapna-agent' @('crates/agent/src/lib.rs')).Count) { "238: $m mode leaves the daily tier out" }
        }
    }
    finally { $env:SVAPNA_TESTS_FULL = $savedFull; $script:Mode = $savedMode }
    $tp = @($ciPs1 -split "`r?`n" | Where-Object { $_ -match '^\s*\$testPaths\s*=' })
    if ($tp.Count -ne 1 -or $tp[0] -notmatch [regex]::Escape('if ($fullWhy) { $null }') -or $tp[0] -notmatch [regex]::Escape('Where-Object { -not $_.FormatOnly }')) { "232l/233: the changed paths for the daily tier do not leave out formatting- and comment-only files, or are not unknown when failing closed: '$($tp -join ' | ')'" }
    if ($fullStep.Count -ne 1 -or $fullStep[0].Text -notmatch '-Mode full' -or $fullStep[0].Text -match 'SVAPNA_|--test\b|--lib\b|--doc\b') { '238b: the daily step does not run plain -Mode full' }
}

Test-Case 'T-P1.0-235 (static)' 'CI never sets SVAPNA_TESTS_FULL; ci.ps1 only reads it (C24.12)' {
    $setsIt = { param([string]$Text) [bool]([regex]::IsMatch($Text, 'SVAPNA_TESTS_FULL')) }
    foreach ($wf in $workflowFiles) { if (& $setsIt (Read-Text $wf)) { "${wf}: names SVAPNA_TESTS_FULL" } }
    foreach ($pair in @(@('.githooks/pre-push', $prePush), @('.githooks/lib.sh', $hookLib), @('.githooks/pre-commit', $preCommit))) { if (& $setsIt $pair[1]) { "$($pair[0]): names SVAPNA_TESTS_FULL" } }
    if ($ciPs1 -match '(?i)\$env:SVAPNA_TESTS_FULL\s*=(?!=)|SetEnvironmentVariable\(\s*[''"]SVAPNA_TESTS_FULL') { 'ci.ps1 sets SVAPNA_TESTS_FULL' }
    if (-not (& $setsIt "jobs:`n  ci:`n    env:`n      SVAPNA_TESTS_FULL: 1`n")) { 'self-test: the check misses SVAPNA_TESTS_FULL under env:' }
}

# Runs the notify step with gh replaced by a logging function: GH_STUB_LAST is the last successful scheduled run's sha, GH_STUB_ANY the last successful run of any event, GH_STUB_MSGS the commit messages since, GH_STUB_LIST the open issues.
function Invoke-NotifyStub([string]$Script, [string]$Dir, [hashtable]$Vars) {
    $stub = @'
function gh {
    $a = @($args | ForEach-Object { "$_" })
    [System.IO.File]::AppendAllText($env:GH_STUB_LOG, ((ConvertTo-Json -InputObject $a -Compress) + "`n"))
    $code = 0
    if ($a[0] -eq 'run' -and $a[1] -eq 'list') {
        $code = [int]$env:GH_STUB_RUN_CODE
        $i = [array]::IndexOf($a, '--event')
        $sha = if ($i -ge 0 -and $a[$i + 1] -ceq 'schedule') { $env:GH_STUB_LAST } else { $env:GH_STUB_ANY }
        if ($code -eq 0 -and $sha) { $sha }
    }
    elseif ($a[0] -eq 'api') {
        $code = [int]$env:GH_STUB_API_CODE
        if ($a[1] -match '/compare/null\.\.\.') { $code = 1 }
        if ($code -eq 0 -and (Test-Path -LiteralPath $env:GH_STUB_MSGS)) { [System.IO.File]::ReadAllLines($env:GH_STUB_MSGS) }
    }
    elseif ($a[0] -eq 'issue' -and $a[1] -eq 'list') { $code = [int]$env:GH_STUB_CODE; if ($code -eq 0) { [System.IO.File]::ReadAllText($env:GH_STUB_LIST) } }
    else { $code = [int]$env:GH_STUB_CODE }
    $global:LASTEXITCODE = $code
}
'@
    $log = Join-Path $Dir 'log.txt'
    if (Test-Path -LiteralPath $log) { Remove-Item -LiteralPath $log -Force }
    $e = @{ GH_STUB_LOG = $log; GH_STUB_CODE = '0'; GH_STUB_RUN_CODE = '0'; GH_STUB_API_CODE = '0'; GH_STUB_LAST = 'aaaa111'; GH_STUB_ANY = 'bbbb222'; GH_STUB_MSGS = (Join-Path $Dir 'msgs.txt'); GH_STUB_LIST = (Join-Path $Dir 'list.json')
        GH_TOKEN = 'not-a-token'; GH_REPO = 'owner/repo'; RUN_URL = 'https://github.example/owner/repo/actions/runs/42'; RESULT = 'failure'; HEAD_SHA = 'dddd444'; WORKFLOW = 'CI' }
    foreach ($k in $Vars.Keys) { $e[$k] = $Vars[$k] }
    $r = Invoke-StepScript ($stub + "`n" + $Script) $Dir $e
    $calls = @()
    if (Test-Path -LiteralPath $log) { $calls = @([System.IO.File]::ReadAllLines($log) | Where-Object { $_ } | ForEach-Object { , [string[]]($_ | ConvertFrom-Json) }) }
    [pscustomobject]@{ Code = $r.Code; Text = $r.Text; Calls = $calls }
}
function Get-NotifyPost($Run) {
    foreach ($c in $Run.Calls) { if ($c[0] -eq 'issue' -and ($c[1] -eq 'comment' -or $c[1] -eq 'create')) { , $c } }
}
function Get-NotifyBody($Call) { $i = [array]::IndexOf($Call, '--body'); if ($i -ge 0 -and $i + 1 -lt $Call.Count) { $Call[$i + 1] } else { '' } }

Test-Case 'T-P1.0-156/246/247/257 (unit)' 'the notify step comments on the first open Actions issue with the exact title, or opens one, listing by number the pull requests merged since the last successful daily run, or saying the list is unknown; a failed manual run on main gets the same post (C24.9, C24.1b, Q4)' {
    if ($notifySteps.Count -ne 1) { "expected one notify step, found $($notifySteps.Count)"; return }
    $script = Get-RunScript $notifySteps[0]
    $d = New-TempDir 'ghstub'
    try {
        $issue = { param($n, $title) [ordered]@{ number = $n; title = $title } }
        $setList = { param($items) [System.IO.File]::WriteAllText((Join-Path $d 'list.json'), (ConvertTo-Json -InputObject @($items) -Depth 4 -Compress)) }
        $setMsgs = { param([string[]]$messages) [System.IO.File]::WriteAllLines((Join-Path $d 'msgs.txt'), [string[]]@($messages | ForEach-Object { ConvertTo-Json -InputObject ([string]$_) -Compress })) }
        $merged = 'Pull requests merged since the last successful daily run: '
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
            if ($body -notmatch 'actions/runs/42') { "$($k[0]): the body lacks the run link: $body" }
            if ($body -notmatch [regex]::Escape("$merged#11, #12, #13") + '\s*$') { "246 $($k[0]): the body does not list #11, #12, #13 (once each, oldest first, as one argument): $body" }
        }
        & $setList @((& $issue 7 'Daily CI run failed'))
        $r = Invoke-NotifyStub $script $d @{}
        $rl = @($r.Calls | Where-Object { $_[0] -eq 'run' -and $_[1] -eq 'list' })
        if ($rl.Count -ne 1) { "246e: gh run list called $($rl.Count) times" }
        else {
            $j = $rl[0] -join ' '
            foreach ($need in @('--event schedule', '--status success', '--branch main', '--limit 1', '--workflow CI')) { if ($j -notmatch [regex]::Escape($need)) { "246e: the last successful run is not found with $need`: $j" } }
        }
        $api = @($r.Calls | Where-Object { $_[0] -eq 'api' })
        if ($api.Count -eq 1 -and ($api[0] -join ' ') -notmatch [regex]::Escape('--jq .commits[].commit.message | @json')) { "246: the compare does not print each message as one JSON line: $($api[0] -join ' ')" }
        if ($api.Count -ne 1 -or $api[0][1] -cne 'repos/owner/repo/compare/aaaa111...dddd444' -or ($api[0] -join ' ') -notmatch '--paginate') { "246f/h: the commits are not read from the last successful run to this run's commit, every page: $(@($api | ForEach-Object { $_ -join ' ' }) -join ' | ')" }
        $schedBody = Get-NotifyBody @(Get-NotifyPost $r)[0]
        foreach ($k in @(@('257a open issue', @((& $issue 7 'Daily CI run failed'))), @('257b no open issue', @()))) {
            & $setList $k[1]
            $rs = Invoke-NotifyStub $script $d @{ GITHUB_EVENT_NAME = 'schedule'; GITHUB_REF = 'refs/heads/main' }
            $rm = Invoke-NotifyStub $script $d @{ GITHUB_EVENT_NAME = 'workflow_dispatch'; GITHUB_REF = 'refs/heads/main'; GH_STUB_ANY = 'cccc333' }
            if ($rm.Code -ne 0) { "$($k[0]): the step failed for a manual run: $($rm.Text)"; continue }
            $ps = @(Get-NotifyPost $rs) | ForEach-Object { $_ -join ' ' }
            $pm = @(Get-NotifyPost $rm) | ForEach-Object { $_ -join ' ' }
            if (@($pm).Count -ne 1 -or ($pm -join '|') -cne ($ps -join '|')) { "$($k[0]): a manual run on main posts '$($pm -join ' | ')', a scheduled run '$($ps -join ' | ')'" }
            $am = @($rm.Calls | Where-Object { $_[0] -eq 'api' } | ForEach-Object { $_[1] })
            if (($am -join '|') -cne 'repos/owner/repo/compare/aaaa111...dddd444') { "257c/d: a successful manual run bounds the list: $($am -join ' | ')" }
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
        $b = Get-NotifyBody @(Get-NotifyPost $r)[0]
        if ($b -notmatch [regex]::Escape("$merged#21, #22, #23, #24") + '\s*$') { "247: titles with code, quotes and mentions did not list as numbers only: $b" }
        if ($b -match '#9[789]') { "246: a number from a message body, not its first line, was listed: $b" }
        if ($b -match 'pwned|@|\*\*|\$\{\{|rm -rf' -or $r.Text -match 'pwned') { "247: title text reached the comment or ran: $b" }
        $r = Invoke-NotifyStub $script $d @{ GH_STUB_LAST = '' }
        $b = Get-NotifyBody @(Get-NotifyPost $r)[0]
        if ($b -notmatch ([regex]::Escape($merged) + 'unknown: no successful daily run found')) { "246i: with no successful daily run the list does not say so: $b" }
        $rl = @($r.Calls | Where-Object { $_[0] -eq 'run' -and $_[1] -eq 'list' })
        if ($rl.Count -eq 1 -and ($rl[0] -join ' ') -notmatch [regex]::Escape("--jq .[0].headSha // `"`"")) { "246i: gh run list does not print an empty string for no run: $($rl[0] -join ' ')" }
        foreach ($k in @(@('246i no successful run', @{ GH_STUB_LAST = '' }), @('246i gh prints null', @{ GH_STUB_LAST = 'null' }), @('246j the compare fails', @{ GH_STUB_API_CODE = '1' }), @('246j the run list fails', @{ GH_STUB_RUN_CODE = '1' }))) {
            $r = Invoke-NotifyStub $script $d $k[1]
            if ($r.Code -ne 0) { "$($k[0]): the step failed: $($r.Text)"; continue }
            $posts = @(Get-NotifyPost $r)
            if ($posts.Count -ne 1 -or (Get-NotifyBody $posts[0]) -notmatch ([regex]::Escape($merged) + 'unknown') -or (Get-NotifyBody $posts[0]) -notmatch 'actions/runs/42') { "$($k[0]): the comment does not post with the run link and an unknown list: $(@($posts | ForEach-Object { $_ -join ' ' }) -join ' | ')" }
        }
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

Test-Case 'T-P1.0-229/237/239..244 (unit)' 'hook mode: a tiered crate runs all but its daily tier, doc tests apart, and the output and summary name what was left out; a pass records it; a full pass covers a tiered run, never the reverse; the key ignores the target selection (C24.12, C24.6a, C24.6b)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $repo = New-KeyRepo
    $tools = New-KeyTools
    $newTarget = { $t = New-TempDir 'c24-12-target'; $script:tierTargets += $t; $t }
    $script:tierTargets = @()
    $code = @('crates/b/src/lib.rs')
    $tiered = @('test -p b --locked --lib --test p1_4 --test p2_22', 'test -p b --locked --doc')
    $bRuns = { param($r) (@($r.Calls | Where-Object { $_.Crate -ceq 'b' } | ForEach-Object { $_.Args }) -join ' | ') }
    try {
        $rec = { param($t, $n) $p = Join-Path $t "svapna-hook-passes/$n.txt"; if (Test-Path -LiteralPath $p) { @([System.IO.File]::ReadAllLines($p) | Where-Object { $_ }) } else { @() } }
        $t1 = & $newTarget
        $script:stepLog.Clear()
        $r = Invoke-HookRun $repo $tools $t1 -Names @('b', 'c') -Paths $code
        if ((& $bRuns $r) -cne ($tiered -join ' | ')) { "229: b ran '$(& $bRuns $r)', expected '$($tiered -join ' | ')'" }
        $cRuns = @($r.Calls | Where-Object { $_.Crate -ceq 'c' } | ForEach-Object { $_.Args })
        if (($cRuns -join ' | ') -cne 'test -p c --locked') { "229: c, with no daily tier, ran '$($cRuns -join ' | ')'" }
        if ($r.Text -notmatch '(?m)^--- skipped: cargo test \(b: p2_2, p2_8\) \(daily tier, C24\.12\)') { "237a: the output does not name b's daily tier: $($r.Text)" }
        if (@($script:stepLog | Where-Object { $_.Name -ceq 'cargo test (b: p2_2, p2_8)' -and $_.Status -ceq 'skipped' -and $_.Why -match 'daily tier' }).Count -ne 1) { '237a: the summary has no daily-tier row for b' }
        if (@($script:stepLog | Where-Object { $_.Name -match '^cargo test \(c:' }).Count) { '237a: a daily-tier row for c, which has none' }
        $bl = @(& $rec $t1 'b')
        $cl = @(& $rec $t1 'c')
        if ($bl.Count -ne 1 -or $bl[0] -notmatch '^\S+ -p2_2,p2_8$') { "239a: b's record is '$($bl -join ' | ')', expected '<key> -p2_2,p2_8'" }
        if ($cl.Count -ne 1 -or $cl[0] -match ' ') { "239a: c's record is '$($cl -join ' | ')', expected '<key>'" }
        $key = if ($bl.Count) { ($bl[0] -split ' ')[0] } else { '' }
        $script:stepLog.Clear()
        $r = Invoke-HookRun $repo $tools $t1 -Names @('b', 'c') -Paths $code
        if ($r.Calls.Count) { "241c: a tiered run after a tiered pass ran '$(@($r.Calls | ForEach-Object { $_.Args }) -join ' | ')'" }
        if ($r.Text -match 'daily tier' -or @($script:stepLog | Where-Object { $_.Why -match 'daily tier' }).Count) { '237e/Q8: a crate the record skipped still logged its daily tier' }
        $r = Invoke-HookRun $repo $tools $t1 -Names @('b', 'c') -Paths $code -Vars @{ SVAPNA_TESTS_FULL = '1' }
        if ((& $bRuns $r) -cne 'test -p b --locked') { "241b: with SVAPNA_TESTS_FULL=1 b ran '$(& $bRuns $r)', expected 'test -p b --locked'" }
        if (@($r.Calls | Where-Object { $_.Crate -ceq 'c' }).Count) { '241b: c reran although its targets are the same' }
        if ($r.Text -match 'daily tier') { '237c: SVAPNA_TESTS_FULL=1 still names a daily tier' }
        $bl = @(& $rec $t1 'b')
        if (($bl -join ' | ') -cne "$key -p2_2,p2_8 | $key") { "239b/244: b's record is '$($bl -join ' | ')', expected the tiered and the full pass under one key" }
        if ((Invoke-HookRun $repo $tools $t1 -Names @('b') -Paths $code).Calls.Count) { '241c: a full pass does not cover a tiered run' }
        if ((Invoke-HookRun $repo $tools $t1 -Names @('b') -Paths $code -Vars @{ SVAPNA_TESTS_FULL = '1' }).Calls.Count) { '241: a full pass does not cover a full run' }
        $t2 = & $newTarget
        $null = Invoke-HookRun $repo $tools $t2 -Names @('b') -Paths $code -Vars @{ SVAPNA_TESTS_FULL = '1' }
        if ((Invoke-HookRun $repo $tools $t2 -Names @('b') -Paths $code).Calls.Count) { '241e: a full pass recorded first does not cover a tiered run' }
        $r = Invoke-HookRun $repo $tools $t2 -Names @('b') -Paths $code -Vars @{ SVAPNA_HOOK_FULL = '1' }
        if ((& $bRuns $r) -cne ($tiered -join ' | ')) { "242a: SVAPNA_HOOK_FULL=1 did not run b tiered: '$(& $bRuns $r)'" }
        if ((Invoke-HookRun $repo $tools $t2 -Names @('b') -Paths $code -Vars @{ SVAPNA_TESTS_FULL = '1' }).Calls.Count) { '242b/Q7: a later tiered pass undid the full pass' }
        $t3 = & $newTarget
        $null = Invoke-HookRun $repo $tools $t3 -Names @('b') -Paths $code
        $r = Invoke-HookRun $repo $tools $t3 -Names @('b') -Paths $code -Vars @{ SVAPNA_TESTS_FULL = '1' } -Fail @('b')
        if ((& $bRuns $r) -cne 'test -p b --locked' -or -not $r.Stopped) { "243b: the full run after a tiered pass did not run and fail: '$(& $bRuns $r)', '$($r.Stopped)'" }
        if (@(& $rec $t3 'b').Count -ne 1) { '243b: a failed full run was recorded' }
        if ((Invoke-HookRun $repo $tools $t3 -Names @('b') -Paths $code).Calls.Count) { '243c: the failed full run undid the tiered pass' }
        if (-not (Invoke-HookRun $repo $tools $t3 -Names @('b') -Paths $code -Vars @{ SVAPNA_TESTS_FULL = '1' }).Calls.Count) { '243d: the full run was skipped after it failed' }
        $t4 = & $newTarget
        foreach ($p in @('crates/b/src/workspace/x.rs', 'crates/b/tests/p2_2/main.rs')) {
            $r = Invoke-HookRun $repo $tools $t4 -Names @('b') -Paths @($p) -Vars @{ SVAPNA_HOOK_FULL = '1' }
            if ((& $bRuns $r) -cne 'test -p b --locked') { "232: a change to $p ran b as '$(& $bRuns $r)', expected every target" }
            if ($r.Text -match 'daily tier') { "232: a change to $p still names the daily tier" }
        }
        $t5 = & $newTarget
        [void](New-Item -ItemType Directory -Force -Path (Join-Path $t5 'svapna-hook-passes'))
        [System.IO.File]::WriteAllLines((Join-Path $t5 'svapna-hook-passes/b.txt'), [string[]]@($key))
        if ((Invoke-HookRun $repo $tools $t5 -Names @('b') -Paths $code -Vars @{ SVAPNA_TESTS_FULL = '1' }).Calls.Count) { '243a: a 6 Dec line (a key alone, from a run that left nothing out) does not count as a full pass' }
    }
    finally { Remove-Item -LiteralPath (@($repo, $tools) + $script:tierTargets) -Recurse -Force -ErrorAction SilentlyContinue }
    $fn = @($fnAsts | Where-Object { $_.Name -eq 'Invoke-HookTests' })
    if ($fn.Count -eq 1) {
        $t = $fn[0].Extent.Text
        if ($t -notmatch [regex]::Escape("`$cargoArgs = @('test', '-p', `$name, '--locked')") -or $t -notmatch [regex]::Escape("Get-CrateInputKey `$name `$all `$inputs (`$cargoArgs -join ' ')")) { '244: the key is not computed from the plain cargo test arguments' }
    }
}

Test-Case 'T-P1.0-240 (unit)' 'a pass record line covers a run that leaves out at least what it left out, one line at a time; lines are deduplicated only when equal; the latest 20 stay (C24.6a)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $t = New-TempDir 'c24-6a-lines'
    $p = Join-Path $t 'svapna-hook-passes/x.txt'
    try {
        $script:cargoTargetDir = $t
        [void](New-Item -ItemType Directory -Force -Path (Split-Path $p))
        $both = @('p2_2', 'p2_8')
        $cases = @(
            @('a the same left-out set', @('K -p2_2,p2_8'), $both, $true),
            @('b a full pass', @('K'), $both, $true),
            @('b a pass that left out less', @('K -p2_2'), $both, $true),
            @('c a tiered pass, a full run', @('K -p2_2,p2_8'), @(), $false),
            @('c a pass that left out more', @('K -p2_2,p2_8'), @('p2_2'), $false),
            @('d another left-out set', @('K -x'), @('p2_2'), $false),
            @('e another key', @('K2', 'K2 -p2_2,p2_8', 'KK'), $both, $false),
            @('f two lines that only add up (Q7: one line at a time)', @('K -p2_2', 'K -p2_8'), @(), $false),
            @('malformed lines', @('K junk', 'K -p2_2 extra', ''), $both, $false)
        )
        foreach ($k in $cases) {
            [System.IO.File]::WriteAllLines($p, [string[]]$k[1])
            $got = Test-PassRecorded 'x' 'K' $k[2]
            if ($got -ne $k[3]) { "240$($k[0]): covered=$got, expected $($k[3])" }
        }
        Remove-Item -LiteralPath $p -Force
        if (Test-PassRecorded 'x' 'K' @()) { '240g: no record still skipped' }
        if ((Get-PassRecordLine 'K' @()) -cne 'K') { "239: a run that left nothing out records '$(Get-PassRecordLine 'K' @())'" }
        if ((Get-PassRecordLine 'K' @('p2_8', 'p2_2', 'p2_2', '')) -cne 'K -p2_2,p2_8') { "239: a tiered run records '$(Get-PassRecordLine 'K' @('p2_8', 'p2_2', 'p2_2', ''))'" }
        Add-PassRecord 'y' 'K' @()
        Add-PassRecord 'y' 'K' $both
        Add-PassRecord 'y' 'K' @()
        $lines = @([System.IO.File]::ReadAllLines((Join-Path $t 'svapna-hook-passes/y.txt')) | Where-Object { $_ })
        if (($lines -join ' | ') -cne 'K -p2_2,p2_8 | K') { "240: after full, tiered, full the record is '$($lines -join ' | ')'" }
        for ($i = 1; $i -le 25; $i++) { Add-PassRecord 'y' "K$i" @() }
        $lines = @([System.IO.File]::ReadAllLines((Join-Path $t 'svapna-hook-passes/y.txt')) | Where-Object { $_ })
        if ($lines.Count -ne 20 -or $lines[-1] -cne 'K25' -or $lines[0] -cne 'K6') { "193/240: the record keeps $($lines.Count) lines, '$($lines[0])' to '$($lines[-1])'" }
    }
    finally { $script:cargoTargetDir = $null; Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
}

Test-Case 'T-P1.0-245 (unit)' 'SVAPNA_TESTS_FULL is not in the key, like SVAPNA_HOOK_FULL; other SVAPNA_ names still are (C24.6b)' {
    if ($stackLoadError) { "could not load ci.ps1's functions: $stackLoadError"; return }
    $repo = New-KeyRepo
    $tools = New-KeyTools
    try {
        $base = Get-KeySet $repo $tools
        if ($null -eq $base) { 'the keys could not be computed'; return }
        foreach ($v in @(@('SVAPNA_TESTS_FULL', '1'), @('SVAPNA_TESTS_FULL', '0'), @('SVAPNA_TESTS_FULL', 'true'), @('svapna_tests_full', '1'))) {
            Assert-KeyChange "245 $($v[0])=$($v[1])" (Get-ChangedKeys $base (Get-KeySet $repo $tools @{ $v[0] = $v[1] })) @()
        }
        foreach ($v in @(@('SVAPNA_TESTS_FULLX', '1'), @('SVAPNA_TESTS', '1'))) {
            Assert-KeyChange "245 negative $($v[0])" (Get-ChangedKeys $base (Get-KeySet $repo $tools @{ $v[0] = $v[1] })) $keyAll
        }
    }
    finally { Remove-Item -LiteralPath $repo, $tools -Recurse -Force -ErrorAction SilentlyContinue }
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

Test-Case 'T-P1.6-173' 'the window invokes only the relay commands; no Tauri plugin APIs; both allow-lists hold P2.6 L1 (N2, A2, A7; P2.6 L1)' {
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
    # P1.6 A2's list plus P2.6 L1 (the card slice's two, then the rest of the package's six), then P2.8 A2; a later package adds its methods here.
    $l1 = @(
        'chat.cancel', 'chat.create', 'chat.list', 'chat.queue', 'chat.resume', 'chat.send', 'chat.subscribe', 'chat.toolResult', 'chat.unqueue', 'chat.unsubscribe', 'project.answer', 'project.resolve', 'provider.hasKey'
        'permission.answer', 'rules.remove'
        'chat.delete', 'chat.setMode', 'rules.acknowledge', 'task.markDone', 'task.close', 'task.discard'
        'task.bringBack'
    )
    $want = @($l1 | Sort-Object)
    $types = Read-Text 'app/src/relay/types.ts'
    $allowed = @([regex]::Matches([regex]::Match($types, '(?s)ALLOWED_METHODS = \[(.*?)\]').Groups[1].Value, '"([a-zA-Z.]+)"') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
    if (($allowed -join ',') -ne ($want -join ',')) { "types.ts ALLOWED_METHODS is '$($allowed -join ', ')', not '$($want -join ', ')'" }
    $rust = Read-Text 'app/src-tauri/src/relay.rs'
    $rustList = [regex]::Match($rust, '(?s)pub const ALLOWED_METHODS: \[&str; (\d+)\] = \[(.*?)\];')
    if (-not $rustList.Success) { 'relay.rs has no ALLOWED_METHODS list' }
    else {
        $consts = @([regex]::Matches($rustList.Groups[2].Value, 'method::([A-Z_]+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
        $wantConsts = @($want | ForEach-Object { ($_ -creplace '([a-z])([A-Z])', '$1_$2' -replace '\.', '_').ToUpperInvariant() } | Sort-Object)
        if ($rustList.Groups[1].Value -ne [string]$want.Count) { "relay.rs ALLOWED_METHODS has $($rustList.Groups[1].Value) entries, not $($want.Count)" }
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

Test-Case 'T-P1.6-188' 'the dev script starts the workspace daemon itself, detached, before pnpm tauri dev, only when none serves (F2, A9, C29)' {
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

Test-Case 'T-P1.6-203' 'the e2e script writes only under the folders it creates; nothing names E:\svapna-test (F4, A20)' {
    $e2e = Read-Text 'scripts/tests/p1.6-e2e.ps1'
    if ($e2e -match '(?i)svapna-test') { 'p1.6-e2e.ps1 names svapna-test' }
    $reads = @('C:\\Windows\\win.ini')
    foreach ($m in [regex]::Matches($e2e, '(?i)(?<![A-Za-z])[A-Z]:\\[^''"\s)]*')) {
        if ($reads -notcontains $m.Value) { "absolute path literal: $($m.Value)" }
    }
    if ($e2e -match '[''"]\\\\[A-Za-z]') { 'a UNC path literal' }
    if ($e2e -notmatch '\$base\s*=\s*Join-Path\s+\$script:tempRoot\b') { 'the run base is not under the temp root' }
    if ($e2e -notmatch '\$script:tempRoot\s*=\s*\[System\.IO\.Path\]::GetTempPath\(\)') { 'the temp root is not GetTempPath()' }
    if ($e2e -notmatch 'F\s*=\s*Join-Path\s+\$base\b') { 'the chat folder is not under the run base' }
    foreach ($line in ($e2e -split "`n")) {
        if ($line -match 'WriteAllText\(|New-Item\b|Copy-Item\b|Set-Content\b|Add-Content\b|Out-File\b|Move-Item\b' -and $line -notmatch '\$run\.') { "writes outside the run: $($line.Trim())" }
        if ($line -match 'Remove-Item\b' -and $line -notmatch '\$Run\.Base\b') { "removes something other than the run base: $($line.Trim())" }
    }
}

# --- Launcher (#64): the static cases of docs/specs/launcher-tests.md.
function Get-JsonFile([string]$Path) { [System.IO.File]::ReadAllText((Join-Path $root $Path)) | ConvertFrom-Json }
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
    Test-OnlyKeys $n 'nsis' @('installMode', 'compression', 'installerHooks', 'customLanguageFiles')
    $wantN = [ordered]@{ installMode = '"currentUser"'; compression = '"zlib"'; installerHooks = '"installer-hooks.nsh"'; customLanguageFiles = '{"English":"installer-english.nsh"}' }
    foreach ($k in $wantN.Keys) { if ((ConvertTo-JsonText (Get-Prop $n $k)) -cne $wantN[$k]) { "nsis.$k is $(ConvertTo-JsonText (Get-Prop $n $k)), expected $($wantN[$k])" } }
    foreach ($f in @('app/src-tauri/installer-hooks.nsh', 'app/src-tauri/installer-english.nsh')) { if (-not (Test-Path -LiteralPath (Join-Path $root $f))) { "$f is missing" } }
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

Test-Case 'T-L-30' 'update-app.ps1''s shape: HKCU install folder, full-path running checks before fetch, detached worktree, /S /UPDATE (L8, LC5, LC7, LC20)' {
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

Test-Case 'T-L-33' 'dev-app.ps1 sets its own home and WebView2 folder only when unset or empty, before the daemon and pnpm (L9, LC14, LC15)' {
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
        foreach ($m in [regex]::Matches($t, '(?i)cmdkey|CredRead|CredWrite|CredDelete|CredEnum|vaultcmd|keyring|Credential')) { "${f} mentions $($m.Value)" }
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
        if ($l -match '(?i)^(WriteReg|DeleteReg)') { "the hooks write the registry: $l" }
    }
}

# L10, LC16: every script that launches the app sets both variables; daemon-only scripts set SVAPNA_HOME; new launchers must be classified here.
$launcherKinds = [ordered]@{
    'dev-app.ps1' = 'app'; 'tests/window-test.ps1' = 'app'; 'tests/p1.6-e2e.ps1' = 'app'; 'tests/launcher-on-demand.ps1' = 'app'; 'tests/launcher-la2.ps1' = 'app'
    'tests/p1.1-on-demand.ps1' = 'daemon'; 'tests/p1.6-dev-app.ps1' = 'daemon'
    'update-app.ps1' = 'none'; 'ci.ps1' = 'none'; 'common.ps1' = 'none'; 'tests/static.ps1' = 'none'; 'tests/ui-shots.ps1' = 'none'; 'tests/ci-modes-harness.ps1' = 'none'
}
Test-Case 'T-L-36' 'every script that launches the app or a daemon gives it an isolated home (L10, LC16, LC17)' {
    $scripts = Join-Path $root 'scripts'
    foreach ($f in @(Get-ChildItem -LiteralPath $scripts -Filter '*.ps1' -Recurse -File)) {
        $rel = $f.FullName.Substring($scripts.Length + 1).Replace('\', '/')
        $t = [System.IO.File]::ReadAllText($f.FullName)
        if ($t -notmatch 'Start-Process|tauri dev|ProcessStartInfo') { continue }
        if (-not $launcherKinds.Contains($rel)) { "scripts/$rel starts processes but is not classified in T-L-36 (app, daemon or none)"; continue }
        $kind = $launcherKinds[$rel]
        if ($kind -ne 'none' -and $t -notmatch 'SVAPNA_HOME\s*=') { "scripts/$rel launches the $kind without setting SVAPNA_HOME" }
        if ($kind -eq 'app' -and $t -notmatch 'WEBVIEW2_USER_DATA_FOLDER\s*=') { "scripts/$rel launches the app without setting WEBVIEW2_USER_DATA_FOLDER" }
    }
    foreach ($rel in $launcherKinds.Keys) { if (-not (Test-Path -LiteralPath (Join-Path $scripts $rel))) { "scripts/$rel is classified but missing" } }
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
    if ($postUn -notmatch '(?s)\$\{If\} \$UpdateMode <> 1\s+MessageBox [^\r\n]*/SD IDOK') { 'POSTUNINSTALL''s message is not skipped under /UPDATE or lacks /SD IDOK' }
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

Test-Case 'T-L-19 (wiring pending)' 'the C6 addendum, no NSIS cache, no PR installer build; launcher-la2.ps1 refuses off CI (L13, LC2, LC3, LC4)' {
    $p10 = Read-Text 'docs/specs/p1.0-bootstrap.md'
    if ($p10 -notmatch '(?m)^- \*\*C6 \(launcher L13, LC3\):\*\*.*only when launcher files changed') { 'P1.0 lacks the C6 addendum for the conditional bundling step' }
    $yml = Read-Text '.github/workflows/ci.yml'
    if ($yml -match '(?i)\\tauri\\|NSIS-|LOCALAPPDATA') { 'the workflow caches the NSIS download (LC2 says no NSIS cache)' }
    if ($yml -match 'build-installer\.ps1|launcher-la2\.ps1') {
        if ($yml -notmatch "(?ms)if: github\.event_name == 'schedule'[^\r\n]*\r?\n[^\r\n]*run:[^\r\n]*launcher-la2\.ps1") { 'launcher-la2.ps1 runs outside a schedule-only step' }
    }
    else { Write-Host '     note: the daily LA2 step is not wired into the workflow yet (deferred to a follow-up PR)' }
    $la2 = Read-Text 'scripts/tests/launcher-la2.ps1'
    if ($la2 -notmatch '\$env:GITHUB_ACTIONS\s+-ne\s+''true''' -or $la2 -notmatch '\$env:RUNNER_ENVIRONMENT\s+-ne\s+''github-hosted''') { 'launcher-la2.ps1 lacks its GitHub-hosted runner guard' }
    $top = @(($la2 -split "`r?`n") | Where-Object { $_ -match '^\S' -and $_ -notmatch '^(#|function |\}|\)|\[CmdletBinding\(\)\]|param\(|Set-StrictMode |\$ErrorActionPreference |\$OutputEncoding )' })
    if ($top.Count -eq 0 -or $top[0] -ne 'Assert-GitHubHostedRunner') { "launcher-la2.ps1's first top-level statement is not its guard: $(if ($top.Count) { $top[0] })" }
}

Write-Host ''
if ($script:failures.Count -gt 0) {
    Write-Host "static.ps1: $($script:failures.Count) failed, $($script:passed) passed:"
    $script:failures | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "static.ps1: all $($script:passed) checks passed."
exit 0
