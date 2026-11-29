<#
.SYNOPSIS
    svapna's single CI entry point (P1.0 M9, M9a, M9b, C14, C17). GitHub
    Actions runs this script and nothing else; run it locally to reproduce CI.

.DESCRIPTION
    Runs under Windows PowerShell 5.1. Every native tool's exit code is
    checked, and the script stops at the first failure. In order:
       1. tool check (C12)
       2. lint policy: unsafe and group escapes, lint config (M2, C1, C18),
          and the Windows API dependency rule (P1.1 K28); then the fixture
          check: no key, project path or project number in any fixture
          (P1.3 F3)
       3. pnpm install --frozen-lockfile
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
          dependencies are checked too
      12. tauri build --no-bundle (C6)
      13. clean tree: git status --porcelain must be empty (M9a)
    There are no skip switches (N2).

    Run locally with:
      powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$readmeHint = 'See "Building svapna" in README.md for the setup steps.'

# Invoke-NativeUtf8 and Get-GitRecords: UTF-8 tool output and unquoted,
# NUL-separated git path lists, so non-ASCII file names arrive whole.
. (Join-Path $PSScriptRoot 'common.ps1')

function Stop-Ci([string]$Message) {
    Write-Host ''
    Write-Host "ci.ps1: $Message"
    Write-Host $readmeHint
    exit 1
}

# Windows PowerShell 5.1 drops a bare -- before it reaches a native tool, so
# the steps below pass it quoted as '--'.

# Runs one step. Native tools report failure through $LASTEXITCODE, which is
# checked after the step; their stderr is never treated as a failure itself.
function Invoke-Step([string]$Name, [scriptblock]$Command) {
    Write-Host ''
    Write-Host "==> $Name"
    $global:LASTEXITCODE = 0
    $ErrorActionPreference = 'Continue'
    & $Command
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { Stop-Ci "step failed (exit code $code): $Name" }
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

# C15: the frontend files Prettier checks, relative to app/. Keep this filter
# in step with is_frontend_file in .githooks/lib.sh.
function Get-FrontendFiles {
    try { $all = Get-GitRecords @('ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', 'app') }
    catch { Stop-Ci $_.Exception.Message }
    @($all |
        Where-Object { $_ -match '^app/.+\.(ts|tsx|js|css|json|html)$' } |
        Where-Object { $_ -notmatch '(^|/)node_modules/|^app/dist/|^app/src/generated/|^app/src-tauri/gen/|^app/src-tauri/target/' } |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
        ForEach-Object { $_.Substring(4) })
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

# 2. Lint policy.
Invoke-Step 'lint policy check' {
    & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/check-lint-policy.ps1')
}
Invoke-Step 'fixture check (F3)' {
    & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/check-fixtures.ps1')
}

# 3-5. npm dependencies.
Invoke-Step 'pnpm install --frozen-lockfile' { & pnpm --dir app install --frozen-lockfile }
Invoke-Step 'test agent static checks' { & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/tests/static.ps1') }
Invoke-Step 'pnpm audit (high and critical)' { & pnpm --dir app audit --audit-level high }
Invoke-Step 'npm licences (production)' { Test-NpmLicenses }

# 6-8. Frontend, built before any cargo step so the Tauri crate finds dist/.
$frontend = @(Get-FrontendFiles)
$eslintFiles = @($frontend | Where-Object { $_ -match '\.(ts|tsx|js)$' })
if ($frontend.Count -gt 0) {
    Invoke-Step "prettier --check ($($frontend.Count) files)" {
        & pnpm --dir app exec prettier --check '--' @frontend
    }
}
if ($eslintFiles.Count -gt 0) {
    Invoke-Step "eslint ($($eslintFiles.Count) files)" {
        & pnpm --dir app exec eslint --max-warnings 0 '--' @eslintFiles
    }
}
Invoke-Step 'tsc --noEmit' { & pnpm --dir app exec tsc --noEmit }
# C19: --passWithNoTests until the first frontend test exists.
Invoke-Step 'vitest run' { & pnpm --dir app exec vitest run --passWithNoTests }
Invoke-Step 'vite build' { & pnpm --dir app exec vite build }

# 9. Rust.
Invoke-Step 'cargo fmt --check' { & cargo fmt --all --check }
Invoke-Step 'cargo clippy' { & cargo clippy --workspace --all-targets --locked -- -D warnings }
# The dev-only tools are bins of svapna-provider behind its devtools feature.
Invoke-Step 'cargo clippy (svapna-provider, devtools)' { & cargo clippy -p svapna-provider --features devtools --all-targets --locked -- -D warnings }
Invoke-Step 'cargo test' { & cargo test --workspace --locked }

# 10. Generated types.
Test-TypesFresh

# 11. Licences and advisories.
Invoke-Step 'cargo deny' { & cargo deny --locked --features svapna-provider/devtools check }

# 12. App build without an installer.
Invoke-Step 'tauri build --no-bundle' {
    & pnpm --dir app exec tauri build --no-bundle '--' --locked
}

# 13. Clean tree (M9a).
Write-Host ''
Write-Host '==> clean tree'
$status = @(Get-NativeOutput 'git status' { & git status --porcelain })
if ($status.Count -gt 0) {
    $status | ForEach-Object { Write-Host "  $_" }
    Stop-Ci 'the working tree is not clean after the checks (M9a). Commit or remove the changes above.'
}

Write-Host ''
Write-Host 'ci.ps1: all checks passed.'
exit 0
