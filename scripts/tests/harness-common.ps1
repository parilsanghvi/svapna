# Shared helpers for the on-demand P1.0 harnesses; they work on scratch clones and never push beyond a local bare repo.

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:repoRoot = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()
$script:results = New-Object System.Collections.Generic.List[object]
$script:shimLog = $null
$script:shimDir = $null
$script:shimSteps = 0

# Returns @{ Code; Text } with stdout and stderr merged; $Env applies to this call only ($null removes).
function Invoke-Cmd {
    param(
        [Parameter(Mandatory)][string]$Exe,
        [string[]]$ArgList = @(),
        [string]$WorkDir = (Get-Location).Path,
        [hashtable]$Env = @{}
    )
    $saved = @{}
    foreach ($k in $Env.Keys) {
        $saved[$k] = [Environment]::GetEnvironmentVariable($k, 'Process')
        [Environment]::SetEnvironmentVariable($k, $Env[$k], 'Process')
    }
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    Push-Location -LiteralPath $WorkDir
    try {
        $global:LASTEXITCODE = 0
        $out = & $Exe @ArgList 2>&1 | ForEach-Object {
            if ($_ -is [System.Management.Automation.ErrorRecord]) { $_.Exception.Message } else { "$_" }
        }
        $code = $LASTEXITCODE
    }
    finally {
        Pop-Location
        $ErrorActionPreference = $old
        foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k], 'Process') }
    }
    return [pscustomobject]@{ Code = $code; Text = (@($out) -join "`n") }
}

function Write-Utf8([string]$Path, [string]$Text) {
    $dir = Split-Path $Path -Parent
    if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    [System.IO.File]::WriteAllText($Path, $Text, (New-Object System.Text.UTF8Encoding $false))
}

function Add-Utf8([string]$Path, [string]$Text) {
    [System.IO.File]::AppendAllText($Path, $Text, (New-Object System.Text.UTF8Encoding $false))
}

# Records one case. $Body returns problem strings; none means pass.
# -NoShimNeeded: a case that may run no cargo clippy or cargo test at all, so an empty shim log is no problem.
function Test-Case([string]$Id, [string]$Title, [scriptblock]$Body, [switch]$NoShimNeeded) {
    $start = Get-Date
    $problems = @()
    if ($script:shimLog) {
        $Title = "$Title (shimmed)"
        $script:shimSteps = 0
        Remove-Item -LiteralPath $script:shimLog -Force -ErrorAction SilentlyContinue
        Set-ShimFailures
    }
    try {
        $problems = @(& $Body | Where-Object { $null -ne $_ -and "$_" -ne '' })
        if ($script:shimLog) { $problems += @(Test-ShimLog -AllowEmpty:$NoShimNeeded) }
    }
    catch { $problems += @("exception: $($_.Exception.Message) at $($_.InvocationInfo.ScriptLineNumber)") }
    $secs = [int]((Get-Date) - $start).TotalSeconds
    if ($problems.Count -eq 0) { Write-Host "PASS $Id $Title (${secs}s)" }
    else {
        Write-Host "FAIL $Id $Title (${secs}s)"
        foreach ($p in $problems) { Write-Host "     - $p" }
    }
    $script:results.Add([pscustomobject]@{ Id = $Id; Title = $Title; Pass = ($problems.Count -eq 0); Problems = $problems })
}

# -ShimBuilds: cargo.cmd and pnpm.cmd first on PATH turn cargo clippy, cargo test (but not gen-types' export_bindings) and tauri build into logged no-ops; every other call goes to the real tool.
# cargo shim T (C24.6a, C24.11): each cargo line logs TEMP and TMP; a file fail-<crate> in the shim folder fails that crate's cargo test -p, and fail-metadata fails cargo metadata.
function Install-BuildShims([string]$WorkRoot) {
    $dir = Join-Path $WorkRoot 'build-shims'
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $log = Join-Path $dir 'shim.log'
    $real = {
        param($Name)
        $hit = @(Get-Command $Name -CommandType Application -All -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in @('.exe', '.cmd', '.bat') -and -not $_.Source.StartsWith($dir, [System.StringComparison]::OrdinalIgnoreCase) })
        if ($hit.Count -eq 0) { throw "build shims: no real $Name on PATH" }
        $hit[0].Source
    }
    $cargo = & $real 'cargo'
    $pnpm = & $real 'pnpm'
    $cargoCmd = @('@echo off', "if /i `"%~1`"==`"metadata`" if exist `"$dir\fail-metadata`" exit /b 1", 'if /i "%~1"=="clippy" goto shim', 'if /i not "%~1"=="test" goto real', 'echo %* | findstr /C:"export_bindings" >nul && goto real', ':shim', ">>`"$log`" echo cargo %* [TEMP=%TEMP%] [TMP=%TMP%]", 'echo harness build shim: skipped cargo %*', "if /i `"%~1`"==`"test`" for %%a in (%*) do if exist `"$dir\fail-%%~a`" exit /b 101", 'exit /b 0', ':real', "`"$cargo`" %*", 'exit /b %ERRORLEVEL%')
    $pnpmCmd = @('@echo off', 'echo %* | findstr /C:"exec tauri build" >nul && goto shim', "call `"$pnpm`" %*", 'exit /b %ERRORLEVEL%', ':shim', ">>`"$log`" echo pnpm %*", 'echo harness build shim: skipped pnpm %*', 'exit /b 0')
    [System.IO.File]::WriteAllText((Join-Path $dir 'cargo.cmd'), (($cargoCmd -join "`r`n") + "`r`n"))
    [System.IO.File]::WriteAllText((Join-Path $dir 'pnpm.cmd'), (($pnpmCmd -join "`r`n") + "`r`n"))
    $env:PATH = "$dir;$env:PATH"
    $script:shimDir = $dir
    $script:shimLog = $log
    Write-Host "==> build shims on: cargo clippy, cargo test and tauri build are skipped and logged to $log"
}
# Counts the ci.ps1 steps a shim should have caught; harmless when the shims are off.
function Register-CiRun([string]$Text) {
    $script:shimSteps += @([regex]::Matches($Text, '(?m)^==> (cargo clippy|cargo test)')).Count
}
# Which crates' cargo test fails (any cargo test naming the crate), and whether cargo metadata fails, under the shim.
function Set-ShimFailures([string[]]$Crates = @(), [switch]$Metadata) {
    Get-ChildItem -LiteralPath $script:shimDir -Filter 'fail-*' -File | Remove-Item -Force
    foreach ($n in $Crates) { Write-Utf8 (Join-Path $script:shimDir "fail-$n") 'fail' }
    if ($Metadata) { Write-Utf8 (Join-Path $script:shimDir 'fail-metadata') 'fail' }
}
# The shim log lines after the first $Skip, as @{ Line; Crate; Temp; Tmp } for each cargo test -p.
function Get-ShimTests([int]$Skip = 0) {
    $lines = if (Test-Path -LiteralPath $script:shimLog) { @([System.IO.File]::ReadAllLines($script:shimLog)) } else { @() }
    foreach ($l in @($lines | Select-Object -Skip $Skip)) {
        $m = [regex]::Match($l, '^cargo test(?: -p (\S+))?(.*?) \[TEMP=(.*?)\] \[TMP=(.*?)\]$')
        if ($m.Success) { [pscustomobject]@{ Line = $l; Crate = $m.Groups[1].Value; Rest = $m.Groups[2].Value; Temp = $m.Groups[3].Value; Tmp = $m.Groups[4].Value } }
    }
}
function Get-ShimLineCount { if (Test-Path -LiteralPath $script:shimLog) { @([System.IO.File]::ReadAllLines($script:shimLog)).Count } else { 0 } }
function Test-ShimLog([switch]$AllowEmpty) {
    $lines = @(if (Test-Path -LiteralPath $script:shimLog) { [System.IO.File]::ReadAllLines($script:shimLog) })
    if ($lines.Count -eq 0) { if (-not $AllowEmpty) { 'shim log is empty: nothing was shimmed, so run this case without -ShimBuilds' } }
    elseif (@($lines | Where-Object { $_ -match '^cargo (clippy|test)' }).Count -lt $script:shimSteps) { "ci.ps1 started $($script:shimSteps) cargo clippy/test steps but the shim logged fewer: a real build ran" }
}

# The output without static.ps1's own lines, whose case titles name retired and current mechanisms.
function Get-CiOwnText([string]$Text) {
    (@($Text -split "\r?\n" | Where-Object { $_ -notmatch '^(PASS|FAIL) |^ {5}\S|^  T-|^static\.ps1: ' }) -join "`n")
}
function Get-Tail([string]$Text, [int]$Lines = 25) {
    $all = $Text -split "`n"
    ($all | Select-Object -Last $Lines) -join "`n      | "
}

# Hooks on, a test identity, frontend deps, and a local bare remote named testremote.
function New-ScratchClone([string]$WorkRoot, [string]$Name, [switch]$AutoCrlf, [switch]$NoInstall) {
    $dir = Join-Path $WorkRoot $Name
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    $remote = "$dir.remote.git"
    if (Test-Path -LiteralPath $remote) { Remove-Item -LiteralPath $remote -Recurse -Force }
    $cloneArgs = @('clone', '--quiet')
    if ($AutoCrlf) { $cloneArgs += @('-c', 'core.autocrlf=true') }
    $cloneArgs += @($script:repoRoot, $dir)
    $r = Invoke-Cmd git $cloneArgs -WorkDir $WorkRoot
    if ($r.Code -ne 0) { throw "git clone failed: $($r.Text)" }
    foreach ($a in @(@('config', 'user.name', 'svapna test harness'), @('config', 'user.email', 'harness@invalid'), @('config', 'core.hooksPath', '.githooks'), @('config', 'commit.gpgsign', 'false'))) {
        $r = Invoke-Cmd git $a -WorkDir $dir
        if ($r.Code -ne 0) { throw "git $($a -join ' ') failed: $($r.Text)" }
    }
    $r = Invoke-Cmd git @('init', '--quiet', '--bare', $remote) -WorkDir $WorkRoot
    if ($r.Code -ne 0) { throw "git init --bare failed: $($r.Text)" }
    $r = Invoke-Cmd git @('remote', 'add', 'testremote', $remote.Replace('\', '/')) -WorkDir $dir
    if ($r.Code -ne 0) { throw "git remote add failed: $($r.Text)" }
    if (-not $NoInstall) {
        $r = Invoke-Cmd pnpm @('--dir', 'app', 'install', '--frozen-lockfile') -WorkDir $dir
        if ($r.Code -ne 0) { throw "pnpm install failed: $(Get-Tail $r.Text)" }
    }
    return $dir
}

# Ignored build output (node_modules, dist, target) is kept for speed.
function Reset-Clone([string]$Dir, [string]$Base) {
    foreach ($a in @(@('reset', '--quiet', '--hard', $Base), @('clean', '-fdq'))) {
        $r = Invoke-Cmd git $a -WorkDir $Dir
        if ($r.Code -ne 0) { throw "git $($a -join ' ') failed: $($r.Text)" }
    }
}

function Invoke-Git([string]$Dir, [string[]]$GitArgs, [hashtable]$Env = @{}) {
    Invoke-Cmd git $GitArgs -WorkDir $Dir -Env $Env
}

function Get-Head([string]$Dir) { (Invoke-Git $Dir @('rev-parse', 'HEAD')).Text.Trim() }

# C19: as a real first-test change would (static.ps1's T-P1.0-77 fails otherwise).
function Remove-PassWithNoTests([string]$Dir) {
    foreach ($f in @('scripts/ci.ps1', '.githooks/pre-push', 'app/package.json')) {
        $p = Join-Path $Dir $f
        $t = [System.IO.File]::ReadAllText($p)
        Write-Utf8 $p ($t.Replace(' --passWithNoTests', ''))
    }
}
# static.ps1 (T-P1.0-44, T-P1.0-64) fails on unknown dependencies before ci.ps1's own dependency steps, so those seeds stub it (clone only).
function Disable-StaticChecks([string]$Dir) {
    Write-Utf8 (Join-Path $Dir 'scripts/tests/static.ps1') "Write-Host 'static.ps1 stubbed by the harness for a dependency seed'`nexit 0`n"
}
function Write-Summary([string]$Name) {
    $fail = @($script:results | Where-Object { -not $_.Pass })
    Write-Host ''
    Write-Host "${Name}: $($script:results.Count - $fail.Count) passed, $($fail.Count) failed."
    foreach ($f in $fail) { Write-Host "  FAIL $($f.Id) $($f.Title)" }
    if ($fail.Count -gt 0) { exit 1 }
    exit 0
}
