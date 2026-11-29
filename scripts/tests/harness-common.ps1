<#
.SYNOPSIS
    Shared helpers for the on-demand P1.0 harnesses (hook-harness.ps1,
    ci-harness.ps1). Dot-source it; it is not run on its own.

.DESCRIPTION
    The harnesses work on scratch clones of the committed branch, in a work
    folder outside the repo. They never push anywhere except a local bare
    repo created next to the clone, and never touch GitHub.
#>

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:repoRoot = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()
$script:results = New-Object System.Collections.Generic.List[object]

# Runs a native command and returns @{ Code; Text } with stdout and stderr
# merged. $Env sets environment variables for this call only ($null removes).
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
function Test-Case([string]$Id, [string]$Title, [scriptblock]$Body) {
    $start = Get-Date
    $problems = @()
    try { $problems = @(& $Body | Where-Object { $null -ne $_ -and "$_" -ne '' }) }
    catch { $problems = @("exception: $($_.Exception.Message) at $($_.InvocationInfo.ScriptLineNumber)") }
    $secs = [int]((Get-Date) - $start).TotalSeconds
    if ($problems.Count -eq 0) { Write-Host "PASS $Id $Title (${secs}s)" }
    else {
        Write-Host "FAIL $Id $Title (${secs}s)"
        foreach ($p in $problems) { Write-Host "     - $p" }
    }
    $script:results.Add([pscustomobject]@{ Id = $Id; Title = $Title; Pass = ($problems.Count -eq 0); Problems = $problems })
}

function Get-Tail([string]$Text, [int]$Lines = 25) {
    $all = $Text -split "`n"
    ($all | Select-Object -Last $Lines) -join "`n      | "
}

# Creates a scratch clone with hooks on, a test identity, frontend deps, and a
# local bare remote named testremote. Returns the clone path.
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

# Puts the clone back on the base commit with no tracked or untracked changes.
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

# C19: the first frontend test removes --passWithNoTests (static.ps1's
# T-P1.0-77 fails otherwise), as a real first-test change would.
function Remove-PassWithNoTests([string]$Dir) {
    foreach ($f in @('scripts/ci.ps1', '.githooks/pre-push', 'app/package.json')) {
        $p = Join-Path $Dir $f
        $t = [System.IO.File]::ReadAllText($p)
        Write-Utf8 $p ($t.Replace(' --passWithNoTests', ''))
    }
}
# static.ps1 (T-P1.0-44, T-P1.0-64) fails on any dependency that docs/versions.md
# and the scaffold allowlist do not know, before ci.ps1 reaches its own
# dependency steps. Seeds that test those steps stub it out (in the clone only).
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
