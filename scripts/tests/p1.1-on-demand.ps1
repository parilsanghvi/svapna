<#
.SYNOPSIS
    On-demand P1.1 cases that do not fit in scripts/ci.ps1
    (docs/specs/p1.1-protocol-tests.md, P1.0 C17):

      T-P1.1-21  the client starts the daemon with breakaway from its Job
                 Object, and falls back with a log line when refused (K21)
      T-P1.1-96  buildId is `unknown` when the build has no git (K32)

      powershell -NoProfile -ExecutionPolicy Bypass -File scripts/tests/p1.1-on-demand.ps1 -WorkRoot <folder outside the repo>

.DESCRIPTION
    Uses temp svapna homes only; never the real ~/.svapna. T-P1.1-96 builds
    the daemon twice into fresh target folders under -WorkRoot (a few
    minutes). The P1.1 seeded CI cases (T-P1.1-52, T-P1.1-82e) live in
    ci-harness.ps1: run it with -Only T-P1.1-52,T-P1.1-82e.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$WorkRoot,
    [string[]]$Only = @()
)

. (Join-Path $PSScriptRoot 'harness-common.ps1')

if (-not (Test-Path -LiteralPath $WorkRoot)) { New-Item -ItemType Directory -Force -Path $WorkRoot | Out-Null }
$WorkRoot = (Resolve-Path -LiteralPath $WorkRoot).Path
if ($WorkRoot.StartsWith($repoRoot, [System.StringComparison]::OrdinalIgnoreCase)) { throw 'WorkRoot must be outside the repo.' }
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
function Select-Case([string]$Id) { $Only.Count -eq 0 -or $Only -contains $Id }

function New-WorkDir([string]$Name) {
    $d = Join-Path $WorkRoot ("$Name-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Force -Path $d | Out-Null
    return $d
}

function Get-DaemonLog([string]$HomeDir) {
    $p = Join-Path $HomeDir 'logs\daemon.log'
    if (-not (Test-Path -LiteralPath $p)) { return @() }
    @(Get-Content -LiteralPath $p -Encoding UTF8 | Where-Object { $_.Trim() } | ForEach-Object { $_ | ConvertFrom-Json })
}

function Stop-DaemonsIn([string]$Dir) {
    Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($Dir, [System.StringComparison]::OrdinalIgnoreCase) } |
        Stop-Process -Force -ErrorAction SilentlyContinue
}

# --- T-P1.1-21: breakaway from the client's Job Object -----------------------
if (Select-Case 'T-P1.1-21') {
    Write-Host '==> building the daemon and the stand-in client'
    $r = Invoke-Cmd cargo @('test', '-p', 'svapna-daemon', '--no-run', '--locked') -WorkDir $repoRoot
    if ($r.Code -ne 0) { throw "cargo test --no-run failed: $(Get-Tail $r.Text 10)" }
    $daemonExe = Join-Path $repoRoot 'target\debug\svapna-daemon.exe'
    $standIn = Get-ChildItem -LiteralPath (Join-Path $repoRoot 'target\debug') -Recurse -Filter 'stand_in-*.exe' |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $standIn) { throw 'stand_in test binary not found under target\debug' }

    $jobCs = @'
using System;
using System.Runtime.InteropServices;
public static class SvapnaTestJob {
    [StructLayout(LayoutKind.Sequential)]
    struct BASIC { public long PerProcessUserTimeLimit; public long PerJobUserTimeLimit; public uint LimitFlags; public UIntPtr MinimumWorkingSetSize; public UIntPtr MaximumWorkingSetSize; public uint ActiveProcessLimit; public UIntPtr Affinity; public uint PriorityClass; public uint SchedulingClass; }
    [StructLayout(LayoutKind.Sequential)]
    struct IO { public ulong a, b, c, d, e, f; }
    [StructLayout(LayoutKind.Sequential)]
    struct EXTENDED { public BASIC Basic; public IO Io; public UIntPtr ProcessMemoryLimit; public UIntPtr JobMemoryLimit; public UIntPtr PeakProcessMemoryUsed; public UIntPtr PeakJobMemoryUsed; }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateJobObjectW(IntPtr attrs, string name);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr job, int cls, ref EXTENDED info, int len);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
    // Puts this process in a new kill-on-close job, optionally allowing breakaway.
    public static IntPtr Enter(bool breakawayOk) {
        IntPtr job = CreateJobObjectW(IntPtr.Zero, null);
        if (job == IntPtr.Zero) throw new Exception("CreateJobObject " + Marshal.GetLastWin32Error());
        EXTENDED info = new EXTENDED();
        info.Basic.LimitFlags = 0x2000 | (breakawayOk ? 0x800u : 0u);
        if (!SetInformationJobObject(job, 9, ref info, Marshal.SizeOf(typeof(EXTENDED)))) throw new Exception("SetInformationJobObject " + Marshal.GetLastWin32Error());
        if (!AssignProcessToJobObject(job, GetCurrentProcess())) throw new Exception("AssignProcessToJobObject " + Marshal.GetLastWin32Error());
        return job;
    }
}
'@
    $runner = Join-Path $WorkRoot 'job-runner.ps1'
    Write-Utf8 $runner (@'
param([string]$Client, [string]$Breakaway, [string]$CsFile)
Add-Type -TypeDefinition ([System.IO.File]::ReadAllText($CsFile))
$job = [SvapnaTestJob]::Enter($Breakaway -eq '1')
# The call operator, not Start-Process -Wait: in Windows PowerShell 5.1 that
# waits for every descendant too, and the daemon outlives the client.
& $Client
exit $LASTEXITCODE
'@)
    $csFile = Join-Path $WorkRoot 'job.cs'
    Write-Utf8 $csFile $jobCs

    foreach ($case in @(@('a', '1'), @('b', '0'))) {
        $label = $case[0]; $breakaway = $case[1]
        Test-Case 'T-P1.1-21' "($label) client in a kill-on-close job, BREAKAWAY_OK=$breakaway" {
            $dir = New-WorkDir "t21$label-client"
            $homeDir = New-WorkDir "t21$label-home"
            Copy-Item -LiteralPath $standIn.FullName -Destination (Join-Path $dir 'client.exe')
            Copy-Item -LiteralPath $daemonExe -Destination (Join-Path $dir 'svapna-daemon.exe')
            $trace = Join-Path $dir 'trace.log'
            $result = Join-Path $dir 'result.json'
            try {
                $r = Invoke-Cmd powershell.exe @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $runner, '-Client', (Join-Path $dir 'client.exe'), '-Breakaway', $breakaway, '-CsFile', $csFile) -Env @{ SVAPNA_HOME = $homeDir; SVAPNA_TEST_RESULT = $result; SVAPNA_TEST_TRACE_FILE = $trace }
                if (-not (Test-Path -LiteralPath $result)) { "client wrote no result (runner exit $($r.Code)): $(Get-Tail $r.Text 8)"; return }
                $res = [System.IO.File]::ReadAllText($result) | ConvertFrom-Json
                if (-not $res.PSObject.Properties['ok']) { "connect_or_start failed: $([System.IO.File]::ReadAllText($result))"; return }
                Start-Sleep -Seconds 2
                $alive = @(Get-Process | Where-Object { $_.Path -and $_.Path -ieq (Join-Path $dir 'svapna-daemon.exe') })
                $traceText = if (Test-Path -LiteralPath $trace) { [System.IO.File]::ReadAllText($trace) } else { '' }
                $refused = $traceText -match 'breakaway from the job object was refused'
                if ($breakaway -eq '1') {
                    if ($alive.Count -ne 1) { "daemon did not survive the job closing (alive: $($alive.Count)); breakaway refused logged: $refused" }
                    if ($refused) { 'breakaway was refused although the job allows it (is this shell itself in a job that forbids breakaway?)' }
                }
                else {
                    if (-not $refused) { "no 'breakaway refused' log line in the client trace: $traceText" }
                }
            }
            finally { Stop-DaemonsIn $dir }
        }
    }
}

# --- T-P1.1-96: buildId is `unknown` without git ------------------------------
if (Select-Case 'T-P1.1-96') {
    $gitDirs = @(($env:PATH -split ';') | Where-Object { $_ -and (Test-Path -LiteralPath (Join-Path $_ 'git.exe')) })
    $noGitPath = (($env:PATH -split ';') | Where-Object { $_ -and ($gitDirs -notcontains $_) }) -join ';'
    $variants = @(
        @('no git on PATH', @{ PATH = $noGitPath }),
        @('no repository (GIT_DIR points nowhere)', @{ GIT_DIR = (Join-Path $WorkRoot 'no-such-git-dir') })
    )
    foreach ($v in $variants) {
        Test-Case 'T-P1.1-96' "buildId is unknown: $($v[0])" {
            $target = New-WorkDir 't96-target'
            $homeDir = New-WorkDir 't96-home'
            $buildEnv = $v[1].Clone()
            $buildEnv['CARGO_TARGET_DIR'] = $target
            $r = Invoke-Cmd cargo @('build', '-p', 'svapna-daemon', '--locked', '--offline') -WorkDir $repoRoot -Env $buildEnv
            if ($r.Code -ne 0) { "build failed (it must not, K32): $(Get-Tail $r.Text 10)"; return }
            $exe = Join-Path $target 'debug\svapna-daemon.exe'
            # Windows PowerShell 5.1's Start-Process has no -Environment, so the
            # child inherits SVAPNA_HOME from this process for the call.
            $old = $env:SVAPNA_HOME
            $env:SVAPNA_HOME = $homeDir
            try { $p = Start-Process -FilePath $exe -PassThru } finally { $env:SVAPNA_HOME = $old }
            try {
                $deadline = (Get-Date).AddSeconds(10)
                $started = $null
                while (-not $started -and (Get-Date) -lt $deadline) {
                    Start-Sleep -Milliseconds 200
                    $started = Get-DaemonLog $homeDir | Where-Object { $_.message -eq 'daemon started' } | Select-Object -First 1
                }
                if (-not $started) { 'the daemon did not start'; return }
                if ($started.build_id -ne 'unknown') { "buildId is '$($started.build_id)', expected 'unknown'" }
            }
            finally { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -Force } }
        }
    }
}

Write-Summary 'p1.1-on-demand'
