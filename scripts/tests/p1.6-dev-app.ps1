# On-demand T-P1.6-189 (P1.6 F2, A18): under scripts/dev-app.ps1 the workspace daemon outlives a dev session whose job kills everything it holds; a stub pnpm stands in for `tauri dev`.
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (& git -C $PSScriptRoot rev-parse --show-toplevel).Trim()
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$daemon = [System.IO.Path]::GetFullPath((Join-Path $target 'debug\svapna-daemon.exe'))

function Get-WorkspaceDaemons { @(Get-Process -Name 'svapna-daemon' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and ([System.IO.Path]::GetFullPath($_.Path) -ieq $daemon) }) }

if (@(Get-WorkspaceDaemons).Count -gt 0) {
    Write-Host "SKIP T-P1.6-189: a daemon from $daemon is running (maybe Paril's); the dev script's rebuild would stop it."
    exit 0
}

$base = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-devapp-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
$svapnaHome = Join-Path $base 'home'
$stubDir = Join-Path $base 'stub'
$record = Join-Path $base 'pnpm-call.txt'
New-Item -ItemType Directory -Force -Path $svapnaHome, $stubDir | Out-Null

$jobCs = @'
using System;
using System.Runtime.InteropServices;
public static class SvapnaDevJob {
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
    // A kill-on-close job with no breakaway, as `tauri dev` holds the app.
    public static IntPtr Enter() {
        IntPtr job = CreateJobObjectW(IntPtr.Zero, null);
        if (job == IntPtr.Zero) throw new Exception("CreateJobObject " + Marshal.GetLastWin32Error());
        EXTENDED info = new EXTENDED();
        info.Basic.LimitFlags = 0x2000;
        if (!SetInformationJobObject(job, 9, ref info, Marshal.SizeOf(typeof(EXTENDED)))) throw new Exception("SetInformationJobObject " + Marshal.GetLastWin32Error());
        if (!AssignProcessToJobObject(job, GetCurrentProcess())) throw new Exception("AssignProcessToJobObject " + Marshal.GetLastWin32Error());
        return job;
    }
}
'@
[System.IO.File]::WriteAllText((Join-Path $stubDir 'job.cs'), $jobCs)
$stub = @'
param([string]$Record, [string]$CsFile)
$pipes = @([System.IO.Directory]::GetFiles('\\.\pipe\') | ForEach-Object { [System.IO.Path]::GetFileName($_) })
$daemons = @(Get-Process -Name 'svapna-daemon' -ErrorAction SilentlyContinue | ForEach-Object { $_.Path })
[System.IO.File]::WriteAllLines($Record, @("args=$($args -join ' ')", "cwd=$((Get-Location).Path)", "pipes=$($pipes -join ',')", "daemons=$($daemons -join ',')"))
Add-Type -TypeDefinition ([System.IO.File]::ReadAllText($CsFile))
[void][SvapnaDevJob]::Enter()
Start-Process -FilePath 'cmd.exe' -ArgumentList '/c', 'ping -n 3 127.0.0.1 >nul' -WindowStyle Hidden | Out-Null
Start-Sleep -Milliseconds 300
exit 0
'@
[System.IO.File]::WriteAllText((Join-Path $stubDir 'pnpm-stub.ps1'), $stub)
[System.IO.File]::WriteAllText((Join-Path $stubDir 'pnpm.cmd'), "@powershell -NoProfile -ExecutionPolicy Bypass -File `"%~dp0pnpm-stub.ps1`" -Record `"$record`" -CsFile `"%~dp0job.cs`" %*`r`n")

$problems = @()
$oldPath = $env:PATH
$oldHome = $env:SVAPNA_HOME
try {
    $env:PATH = "$stubDir;$oldPath"
    $env:SVAPNA_HOME = $svapnaHome
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $root 'scripts\dev-app.ps1')
    $code = $LASTEXITCODE
    $env:PATH = $oldPath
    if ($null -eq $oldHome) { Remove-Item Env:SVAPNA_HOME } else { $env:SVAPNA_HOME = $oldHome }
    if ($code -ne 0) { $problems += "dev-app.ps1 exited $code" }
    if (-not (Test-Path -LiteralPath $record)) { $problems += 'the stub pnpm never ran' }
    else {
        $rec = [System.IO.File]::ReadAllLines($record)
        if ($rec[0] -ne 'args=tauri dev') { $problems += "pnpm ran with: $($rec[0])" }
        if ($rec[1] -ne "cwd=$(Join-Path $root 'app')" -and $rec[1] -ne "cwd=$((Join-Path $root 'app').Replace('/', '\'))") { $problems += "pnpm ran in: $($rec[1])" }
        if ($rec[3] -notmatch [regex]::Escape($daemon)) { $problems += "no workspace daemon was running when pnpm started: $($rec[3])" }
        if ($rec[2] -notmatch 'svapna-S-') { $problems += 'no svapna pipe existed when pnpm started' }
    }
    Start-Sleep -Seconds 5
    $alive = @(Get-WorkspaceDaemons)
    if ($alive.Count -ne 1) { $problems += "$($alive.Count) workspace daemons alive after the dev session ended, expected 1" }
    $logs = Join-Path $svapnaHome 'daemon\token'
    if (-not (Test-Path -LiteralPath $logs)) { $problems += 'the daemon is not serving the temp home (no token file)' }
}
finally {
    $env:PATH = $oldPath
    Get-WorkspaceDaemons | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500
    Remove-Item -LiteralPath $base -Recurse -Force -ErrorAction SilentlyContinue
}

if ($problems.Count -eq 0) { Write-Host 'PASS T-P1.6-189 the workspace daemon outlives the dev session'; exit 0 }
Write-Host 'FAIL T-P1.6-189 the workspace daemon outlives the dev session'
$problems | ForEach-Object { Write-Host "     - $_" }
exit 1
