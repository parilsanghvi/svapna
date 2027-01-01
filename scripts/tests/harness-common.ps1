# Shared helpers for the on-demand P1.0 harnesses; they work on scratch clones and never push beyond a local bare repo.

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:repoRoot = [System.IO.Path]::GetFullPath("$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim())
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

# -ShimBuilds: cargo.cmd and pnpm.cmd first on PATH turn cargo clippy, cargo check, cargo run, cargo test (but not gen-types' export_bindings) and tauri build into logged no-ops; every other call goes to the real tool.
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
    $cargoCmd = @('@echo off', "if /i `"%~1`"==`"metadata`" if exist `"$dir\fail-metadata`" exit /b 1", 'if /i "%~1"=="clippy" goto shim', 'if /i "%~1"=="check" goto shim', 'if /i "%~1"=="run" goto shim', 'if /i not "%~1"=="test" goto real', 'echo %* | findstr /C:"export_bindings" >nul && goto real', 'echo %* | findstr /C:"--no-run" >nul && goto t3', ':shim', ">>`"$log`" echo cargo %* [TEMP=%TEMP%] [TMP=%TMP%]", 'echo harness build shim: skipped cargo %*', "if /i `"%~1`"==`"test`" for %%a in (%*) do if exist `"$dir\fail-%%~a`" exit /b 101", 'exit /b 0', ':t3', ">>`"$log`" echo cargo %* [TEMP=%TEMP%] [TMP=%TMP%]", "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$dir\t3.ps1`" `"$cargo`"", 'exit /b %ERRORLEVEL%', ':real', "`"$cargo`" %*", 'exit /b %ERRORLEVEL%')
    $pnpmCmd = @('@echo off', 'echo %* | findstr /C:"exec tauri build" >nul && goto shim', "if exist `"$dir\skip-vitest`" echo %* | findstr /C:`"exec vitest run`" >nul && goto shim", "call `"$pnpm`" %*", 'exit /b %ERRORLEVEL%', ':shim', ">>`"$log`" echo pnpm %*", 'echo harness build shim: skipped pnpm %*', 'exit /b 0')
    [System.IO.File]::WriteAllText((Join-Path $dir 'cargo.cmd'), (($cargoCmd -join "`r`n") + "`r`n"))
    [System.IO.File]::WriteAllText((Join-Path $dir 't3.ps1'), $script:t3Script)
    [System.IO.File]::WriteAllText((Join-Path $dir 'pnpm.cmd'), (($pnpmCmd -join "`r`n") + "`r`n"))
    $env:PATH = "$dir;$env:PATH"
    $script:shimDir = $dir
    $script:shimLog = $log
    Write-Host "==> build shims on: cargo clippy, check, run and test and tauri build are skipped and logged to $log"
}
# Cargo shim T3 (C24.20): cargo test --no-run prints a compiler-artifact line, with a logging stub as its executable, for each target cargo test runs, from the real cargo metadata; Set-ShimBuild sets its controls.
$script:t3Script = @'
param([string]$Cargo)
$dir = $PSScriptRoot
$log = Join-Path $dir 'shim.log'
$exeDir = Join-Path $dir 'exes'
if (-not (Test-Path -LiteralPath $exeDir)) { New-Item -ItemType Directory -Force -Path $exeDir | Out-Null }
$json = & $Cargo metadata --format-version 1 --no-deps --locked
if ($LASTEXITCODE -ne 0) { exit 101 }
$meta = ($json -join "`n") | ConvertFrom-Json
$daily = @{}
$scans = @{}
$ciPath = Join-Path ([string]$meta.workspace_root) 'scripts/ci.ps1'
if (Test-Path -LiteralPath $ciPath) {
    $ciText = [System.IO.File]::ReadAllText($ciPath)
    $cur = $null
    $block = [regex]::Match($ciText, '(?ms)^\$dailyTests = @\{\r?\n(.*?)^\}')
    foreach ($l in @($block.Groups[1].Value -split "\r?\n")) {
        if ($l -match "^\s*'([^']+)' = @\(") { $cur = $Matches[1]; $daily[$cur] = @() }
        elseif ($cur -and $l -match "Name = '([^']+)'") { $daily[$cur] += $Matches[1] }
    }
    # Cargo shim T5 (C24.26): each static-scan module of the clone's list gets one listed test, <module>::harness_scan_stub.
    $scanBlock = [regex]::Match($ciText, '(?ms)^\$staticScans = @\{\r?\n(.*?)^\}')
    foreach ($l in @($scanBlock.Groups[1].Value -split "\r?\n")) {
        if ($l -match "^\s*'([^']+)' = @\((.*)\)") { $scans[$Matches[1]] = @([regex]::Matches($Matches[2], "'([^']+)'") | ForEach-Object { "$($_.Groups[1].Value)::harness_scan_stub" }) }
    }
}
$items = New-Object System.Collections.Generic.List[object]
foreach ($p in @($meta.packages)) {
    foreach ($t in @($p.targets)) {
        $kinds = @($t.kind | ForEach-Object { [string]$_ })
        $kindOk = @($kinds | Where-Object { @('lib', 'rlib', 'dylib', 'cdylib', 'staticlib', 'proc-macro', 'bin', 'test') -contains $_ }).Count -gt 0
        $tested = -not ($t.PSObject.Properties['test'] -and $t.test -eq $false)
        $features = @()
        if ($t.PSObject.Properties['required-features']) { $features = @($t.'required-features' | Where-Object { $_ }) }
        if ($kindOk -and $tested -and $features.Count -eq 0) { $items.Add([pscustomobject]@{ Crate = [string]$p.name; Target = [string]$t.name; Kinds = $kinds; Manifest = [string]$p.manifest_path }) }
    }
}
$orderFile = Join-Path $dir 'order'
if (Test-Path -LiteralPath $orderFile) {
    $first = @([System.IO.File]::ReadAllLines($orderFile) | Where-Object { $_ })
    $head = @(foreach ($o in $first) { $items | Where-Object { "$($_.Crate)/$($_.Target)" -ceq $o } })
    $items = @($head) + @($items | Where-Object { $first -cnotcontains "$($_.Crate)/$($_.Target)" })
}
foreach ($i in $items) {
    $key = "$($i.Crate)__$($i.Target)"
    if (Test-Path -LiteralPath (Join-Path $dir "omit-$key")) { continue }
    $exe = Join-Path $exeDir "$key.cmd"
    if (Test-Path -LiteralPath (Join-Path $dir "badexe-$key")) { $exe = Join-Path $exeDir "$key-missing.exe" }
    else {
        $unlistFile = Join-Path $dir "unlist-$key"
        $unlisted = @(if (Test-Path -LiteralPath $unlistFile) { [System.IO.File]::ReadAllLines($unlistFile) | Where-Object { $_ } })
        $names = @(@($daily["$($i.Crate)/$($i.Target)"]) + @($scans["$($i.Crate)/$($i.Target)"]) + @('harness_stub_test') | Where-Object { $_ -and $unlisted -cnotcontains $_ })
        $extraFile = Join-Path $dir "list-$key"
        if (Test-Path -LiteralPath $extraFile) { $names += @([System.IO.File]::ReadAllLines($extraFile) | Where-Object { $_ }) }
        $listFail = if (Test-Path -LiteralPath (Join-Path $dir "listfail-$key")) { @('exit /b 101') } else { @() }
        $list = @('if not "%~1"=="--list" goto run', ">>`"$log`" echo list $($i.Crate)/$($i.Target) [cwd=%CD%] %*") + $listFail + @($names | ForEach-Object { "echo $($_): test" }) + @('exit /b 0', ':run', ">>`"$log`" echo args $($i.Crate)/$($i.Target) :: %*")
        $stub = @('@echo off') + $list + @(">>`"$log`" echo run $($i.Crate)/$($i.Target) [cwd=%CD%] [manifest=%CARGO_MANIFEST_DIR%] [pkg=%CARGO_PKG_NAME%] [TEMP=%TEMP%] [TMP=%TMP%]", ">>`"$log`" echo env $($i.Crate)/$($i.Target) [FULL=%SVAPNA_TESTS_FULL%]", "echo harness stub: $($i.Crate)/$($i.Target)", "if exist `"$dir\fail-$($i.Crate)`" exit /b 101", "if exist `"$dir\fail-run-$key`" exit /b 101", 'exit /b 0')
        [System.IO.File]::WriteAllText($exe, (($stub -join "`r`n") + "`r`n"))
    }
    $o = [ordered]@{ reason = 'compiler-artifact'; package_id = "path+file:///$($i.Crate)#$($i.Crate)@0.1.0"; manifest_path = $i.Manifest; target = [ordered]@{ name = $i.Target; kind = @($i.Kinds) }; profile = [ordered]@{ test = $true }; executable = $exe; fresh = $false }
    [Console]::Out.WriteLine((ConvertTo-Json -InputObject $o -Compress -Depth 5))
}
[Console]::Out.WriteLine('{"reason":"build-finished","success":true}')
if (Test-Path -LiteralPath (Join-Path $dir 'fail-build')) { exit 101 }
exit 0
'@
# order: these crate/target pairs first; omit: no artifact; badexe: an executable that does not exist; fail-run: that stub exits 101 (fail-<crate> fails all of a crate's); fail-build: the build exits 101 after its lines; unlist: names the stub's --list leaves out (C24.22); list: names it adds; listfail: its --list exits 101 with no output (C24.26).
function Set-ShimBuild([string[]]$Order = @(), [string[]]$Omit = @(), [string[]]$BadExe = @(), [string[]]$FailRun = @(), [switch]$FailBuild, [hashtable]$Unlist = @{}, [hashtable]$List = @{}, [string[]]$ListFail = @()) {
    Set-ShimFailures
    if ($Order.Count) { Write-Utf8 (Join-Path $script:shimDir 'order') (($Order -join "`n") + "`n") }
    foreach ($p in $Omit) { Write-Utf8 (Join-Path $script:shimDir "omit-$($p.Replace('/', '__'))") 'omit' }
    foreach ($p in $BadExe) { Write-Utf8 (Join-Path $script:shimDir "badexe-$($p.Replace('/', '__'))") 'bad' }
    foreach ($p in $FailRun) { Write-Utf8 (Join-Path $script:shimDir "fail-run-$($p.Replace('/', '__'))") 'fail' }
    if ($FailBuild) { Write-Utf8 (Join-Path $script:shimDir 'fail-build') 'fail' }
    foreach ($p in $Unlist.Keys) { Write-Utf8 (Join-Path $script:shimDir "unlist-$($p.Replace('/', '__'))") ((@($Unlist[$p]) -join "`n") + "`n") }
    foreach ($p in $List.Keys) { Write-Utf8 (Join-Path $script:shimDir "list-$($p.Replace('/', '__'))") ((@($List[$p]) -join "`n") + "`n") }
    foreach ($p in $ListFail) { Write-Utf8 (Join-Path $script:shimDir "listfail-$($p.Replace('/', '__'))") 'fail' }
}
# Counts the ci.ps1 steps a shim should have caught; harmless when the shims are off.
function Register-CiRun([string]$Text) {
    $script:shimSteps += @([regex]::Matches($Text, '(?m)^==> (cargo clippy|cargo test)')).Count
}
# Which crates' cargo test fails (any cargo test naming the crate), and whether cargo metadata fails, under the shim.
function Set-ShimFailures([string[]]$Crates = @(), [switch]$Metadata) {
    Get-ChildItem -LiteralPath $script:shimDir -File | Where-Object { $_.Name -match '^(fail-|omit-|badexe-|unlist-|list-|listfail-|order$|skip-)' } | Remove-Item -Force
    foreach ($n in $Crates) { Write-Utf8 (Join-Path $script:shimDir "fail-$n") 'fail' }
    if ($Metadata) { Write-Utf8 (Join-Path $script:shimDir 'fail-metadata') 'fail' }
}
# Under the shims, this case's vitest runs become logged no-ops; for a case about which steps run, where the app's 4 minutes of tests prove nothing.
function Skip-ShimVitest { if ($script:shimDir) { Write-Utf8 (Join-Path $script:shimDir 'skip-vitest') 'skip' } }
# The shim log lines after the first $Skip, as @{ Line; Crate; Temp; Tmp } for each cargo test -p.
function Get-ShimTests([int]$Skip = 0) {
    $lines = if (Test-Path -LiteralPath $script:shimLog) { @([System.IO.File]::ReadAllLines($script:shimLog)) } else { @() }
    foreach ($l in @($lines | Select-Object -Skip $Skip)) {
        $m = [regex]::Match($l, '^cargo test(?: -p (\S+))?(.*?) \[TEMP=(.*?)\] \[TMP=(.*?)\]$')
        if ($m.Success) { [pscustomobject]@{ Line = $l; Crate = $m.Groups[1].Value; Rest = $m.Groups[2].Value; Temp = $m.Groups[3].Value; Tmp = $m.Groups[4].Value } }
    }
}
# Cargo shim T3's stub runs after the first $Skip log lines, in order, as @{ Line; Pair; Crate; Target; Cwd; Manifest; Pkg; Temp; Tmp }.
function Get-ShimRuns([int]$Skip = 0) {
    $lines = if (Test-Path -LiteralPath $script:shimLog) { @([System.IO.File]::ReadAllLines($script:shimLog)) } else { @() }
    foreach ($l in @($lines | Select-Object -Skip $Skip)) {
        $m = [regex]::Match($l, '^run ((\S+)/(\S+)) \[cwd=(.*?)\] \[manifest=(.*?)\] \[pkg=(.*?)\] \[TEMP=(.*?)\] \[TMP=(.*?)\]$')
        if ($m.Success) { [pscustomobject]@{ Line = $l; Pair = $m.Groups[1].Value; Crate = $m.Groups[2].Value; Target = $m.Groups[3].Value; Cwd = $m.Groups[4].Value.Trim(); Manifest = $m.Groups[5].Value; Pkg = $m.Groups[6].Value; Temp = $m.Groups[7].Value; Tmp = $m.Groups[8].Value } }
    }
}
# C24.22: cargo shim T3's --list calls after the first $Skip log lines, as @{ Pair; Cwd; Args }.
function Get-ShimLists([int]$Skip = 0) {
    $lines = if (Test-Path -LiteralPath $script:shimLog) { @([System.IO.File]::ReadAllLines($script:shimLog)) } else { @() }
    foreach ($l in @($lines | Select-Object -Skip $Skip)) {
        $m = [regex]::Match($l, '^list (\S+) \[cwd=(.*?)\] (.*?)\s*$')
        if ($m.Success) { [pscustomobject]@{ Pair = $m.Groups[1].Value; Cwd = $m.Groups[2].Value.Trim(); Args = $m.Groups[3].Value } }
    }
}
# C24.22: the arguments each cargo shim T3 stub ran with after the first $Skip log lines: pair -> argument string.
function Get-ShimRunArgs([int]$Skip = 0) {
    $h = @{}
    $lines = if (Test-Path -LiteralPath $script:shimLog) { @([System.IO.File]::ReadAllLines($script:shimLog)) } else { @() }
    foreach ($l in @($lines | Select-Object -Skip $Skip)) {
        $m = [regex]::Match($l, '^args (\S+) :: ?(.*?)\s*$')
        if ($m.Success) { $h[$m.Groups[1].Value] = $m.Groups[2].Value }
    }
    $h
}
# C24.22: the daily test names in a clone's scripts/ci.ps1: pair -> names.
function Get-CloneDailyTests([string]$Dir) {
    $daily = @{}
    $cur = $null
    $block = [regex]::Match([System.IO.File]::ReadAllText((Join-Path $Dir 'scripts/ci.ps1')), '(?ms)^\$dailyTests = @\{\r?\n(.*?)^\}')
    foreach ($l in @($block.Groups[1].Value -split "\r?\n")) {
        if ($l -match "^\s*'([^']+)' = @\(") { $cur = $Matches[1]; $daily[$cur] = @() }
        elseif ($cur -and $l -match "Name = '([^']+)'") { $daily[$cur] += $Matches[1] }
    }
    $daily
}
# C24.23, C24.27: the SVAPNA_TESTS_FULL each cargo shim T5 stub saw after the first $Skip log lines: pair -> value ('' when unset).
function Get-ShimEnv([int]$Skip = 0) {
    $h = @{}
    $lines = if (Test-Path -LiteralPath $script:shimLog) { @([System.IO.File]::ReadAllLines($script:shimLog)) } else { @() }
    foreach ($l in @($lines | Select-Object -Skip $Skip)) {
        $m = [regex]::Match($l, '^env (\S+) \[FULL=(.*?)\]\s*$')
        if ($m.Success) { $h[$m.Groups[1].Value] = $(if ($m.Groups[2].Value -eq '%SVAPNA_TESTS_FULL%') { '' } else { $m.Groups[2].Value }) }
    }
    $h
}
# C24.26: a 'crate/target' -> names list block of a clone's scripts/ci.ps1, such as $staticScans or $helperTargets.
function Get-CloneList([string]$Dir, [string]$Name) {
    $h = @{}
    $block = [regex]::Match([System.IO.File]::ReadAllText((Join-Path $Dir 'scripts/ci.ps1')), '(?ms)^\$' + $Name + ' = @\{\r?\n(.*?)^\}')
    foreach ($l in @($block.Groups[1].Value -split "\r?\n")) {
        if ($l -match "^\s*'([^']+)' = @\((.*)\)\s*$") { $h[$Matches[1]] = @([regex]::Matches($Matches[2], "'([^']+)'") | ForEach-Object { $_.Groups[1].Value }) }
    }
    $h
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
# Refreshes Cargo.lock after a manifest seed (network unless offline works).
function Update-Lock([string]$Dir) {
    $r = Invoke-Cmd cargo @('metadata', '--format-version', '1') -WorkDir $Dir
    if ($r.Code -ne 0) { throw "cargo metadata (lock update) failed: $(Get-Tail $r.Text 8)" }
}
function Add-RustDep([string]$Dir, [string]$Line) {
    $p = Join-Path $Dir 'crates/store/Cargo.toml'
    $t = [System.IO.File]::ReadAllText($p)
    if ($t -notmatch '(?m)^\[dependencies\]') { $t = $t.TrimEnd("`n") + "`n`n[dependencies]`n" }
    $t = $t -replace '(?m)^\[dependencies\]\r?\n', "[dependencies]`n$Line`n"
    Write-Utf8 $p $t
}
# static.ps1 (T-P1.0-44, T-P1.0-64) fails on unknown dependencies before ci.ps1's own dependency steps, so those seeds stub it (clone only).
function Disable-StaticChecks([string]$Dir) {
    Write-Utf8 (Join-Path $Dir 'scripts/tests/static.ps1') "Write-Host 'static.ps1 stubbed by the harness for a dependency seed'`nexit 0`n"
}
# The browser scripts of a full run take about an hour; a case about which steps run stubs them (clone only).
function Disable-BrowserChecks([string]$Dir) {
    foreach ($f in @('ui-checks.mjs', 'ui-shots.mjs', 'ui-checks.test.mjs')) { Write-Utf8 (Join-Path $Dir "scripts/tests/$f") "console.log('$f stubbed by the harness');`n" }
}
function Write-Summary([string]$Name) {
    $fail = @($script:results | Where-Object { -not $_.Pass })
    Write-Host ''
    Write-Host "${Name}: $($script:results.Count - $fail.Count) passed, $($fail.Count) failed."
    foreach ($f in $fail) { Write-Host "  FAIL $($f.Id) $($f.Title)" }
    if ($fail.Count -gt 0) { exit 1 }
    exit 0
}
