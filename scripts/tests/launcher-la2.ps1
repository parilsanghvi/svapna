# Daily-CI launcher checks (launcher LA2-LA5, docs/specs/launcher-tests.md T-L-08 to T-L-32 and T-L-57): installs, updates and uninstalls svapna for real, so it runs only on a GitHub-hosted runner with no svapna.
[CmdletBinding()]
param(
    [string]$BuildTarget = '',
    [string[]]$Only = @()
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$OutputEncoding = New-Object System.Text.UTF8Encoding $false

# The suite's own safety rule: never on a developer's PC, never over an existing install or data folder.
function Assert-GitHubHostedRunner {
    if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
        Write-Host 'launcher-la2: refused. It installs and uninstalls svapna for real, so it runs only on a GitHub-hosted runner (GITHUB_ACTIONS=true, RUNNER_ENVIRONMENT=github-hosted).'
        exit 2
    }
    if (Test-Path -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\svapna') { Write-Host 'launcher-la2: refused. svapna is already installed for this user.'; exit 2 }
    if (Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'svapna')) { Write-Host 'launcher-la2: refused. %LOCALAPPDATA%\svapna already exists.'; exit 2 }
    foreach ($d in @('.svapna', '.svapna-dev')) {
        if (Test-Path -LiteralPath (Join-Path ([Environment]::GetFolderPath('UserProfile')) $d)) { Write-Host "launcher-la2: refused. A $d data folder already exists."; exit 2 }
    }
}

function Select-Case([string]$Id) { $Only.Count -eq 0 -or $Only -contains $Id }

function Test-Case([string]$Id, [string]$Title, [scriptblock]$Body) {
    if (-not (Select-Case $Id)) { return }
    $problems = @()
    try { $problems = @(& $Body | Where-Object { $null -ne $_ -and "$_" -ne '' }) }
    catch { $problems = @("exception: $($_.Exception.Message)") }
    if ($problems.Count -eq 0) { Write-Host "PASS $Id $Title"; $script:passed++ }
    else {
        Write-Host "FAIL $Id $Title"
        foreach ($p in $problems) { Write-Host "     - $p" }
        $script:failures.Add("$Id $Title")
    }
}

function Get-Sha([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash }

# Reads a log another process may still hold, as a user's editor would: shared, retrying a sharing violation for up to 10 s.
function Read-SharedText([string]$Path) {
    $deadline = (Get-Date).AddSeconds(10)
    while ($true) {
        try {
            $fs = New-Object System.IO.FileStream($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
            try { $r = New-Object System.IO.StreamReader($fs, (New-Object System.Text.UTF8Encoding $false), $true); return $r.ReadToEnd() }
            finally { $fs.Dispose() }
        }
        catch [System.IO.IOException] {
            if ((Get-Date) -ge $deadline) { throw }
            Start-Sleep -Milliseconds 250
        }
    }
}

# Windows PowerShell 5.1 loses the exit code of a Start-Process -PassThru process unless its Handle was read at the start.
function Get-ExitCode($Proc) {
    $code = $Proc.ExitCode
    if ($null -eq $code) { throw "the exit code of process $($Proc.Id) could not be read" }
    $code
}

# The installed svapna.exe is the build output with tauri-bundler's NSIS marker over the first bundle-type placeholder (T-L-08).
function Compare-BuiltApp([string]$Installed, [string]$Built) {
    $name = Split-Path -Leaf $Installed
    $want = [System.IO.File]::ReadAllBytes($Built)
    $got = [System.IO.File]::ReadAllBytes($Installed)
    if ($got.Length -ne $want.Length) { return "$name is $($got.Length) bytes, the build output $($want.Length)" }
    $latin1 = [System.Text.Encoding]::GetEncoding(28591)
    $at = $latin1.GetString($want).IndexOf($script:bundlePlaceholder, [StringComparison]::Ordinal)
    if ($at -lt 0) { return "the build output of $name has no $($script:bundlePlaceholder)" }
    $token = $latin1.GetString($got, $at, $script:bundlePlaceholder.Length)
    if ($token -cne $script:bundleNsis) { "$name holds '$token' where the build output has the bundle-type placeholder, not the NSIS marker" }
    [Array]::Copy($want, $at, $got, $at, $script:bundlePlaceholder.Length)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { $same = [BitConverter]::ToString($sha.ComputeHash($got)) -eq [BitConverter]::ToString($sha.ComputeHash($want)) } finally { $sha.Dispose() }
    if (-not $same) { "$name differs from the build output outside the bundle-type token" }
}

# Relative path, size, hash and last-write time of every file under a folder.
function Get-Snap([string]$Dir) {
    $snap = @{}
    if (-not (Test-Path -LiteralPath $Dir)) { return $snap }
    foreach ($f in @(Get-ChildItem -LiteralPath $Dir -Recurse -Force -File)) {
        $snap[$f.FullName.Substring($Dir.Length)] = "$($f.Length)|$(Get-Sha $f.FullName)|$($f.LastWriteTimeUtc.Ticks)"
    }
    $snap
}

function Compare-Snap($Before, $After, [string]$What) {
    foreach ($k in $Before.Keys) {
        if (-not $After.ContainsKey($k)) { "$What lost $k" }
        elseif ($After[$k] -ne $Before[$k]) { "$What changed $k" }
    }
    foreach ($k in $After.Keys) { if (-not $Before.ContainsKey($k)) { "$What gained $k" } }
}

function Get-KeyText([string]$Key) {
    if (-not (Test-Path -LiteralPath $Key)) { return '<absent>' }
    $p = Get-ItemProperty -LiteralPath $Key
    (@($p.PSObject.Properties | Where-Object { $_.Name -notlike 'PS*' } | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ';')
}

# The HKLM places LC21 names, as subkey lists.
function Get-HklmSnap {
    $out = @()
    foreach ($k in @('HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\App Paths')) {
        $out += "$k=" + (@(Get-ChildItem -LiteralPath $k -ErrorAction SilentlyContinue | ForEach-Object { $_.PSChildName } | Sort-Object) -join ',')
    }
    foreach ($k in @('HKLM:\Software\svapna', 'HKLM:\Software\WOW6432Node\svapna')) { $out += "$k=$(Test-Path -LiteralPath $k)" }
    $out -join "`n"
}

function Get-LnkTarget([string]$Lnk) {
    if (-not (Test-Path -LiteralPath $Lnk)) { return $null }
    (New-Object -ComObject WScript.Shell).CreateShortcut($Lnk).TargetPath
}

function New-Lnk([string]$Lnk, [string]$Target) {
    $s = (New-Object -ComObject WScript.Shell).CreateShortcut($Lnk)
    $s.TargetPath = $Target
    $s.Save()
}

function Get-DesktopLinks { @(@([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('CommonDesktopDirectory')) | ForEach-Object { Join-Path $_ 'svapna.lnk' } | Where-Object { Test-Path -LiteralPath $_ }) }

# P1.1 S1's pipe name for a home, as dev-app.ps1 computes it.
function Get-PipeName([string]$SvapnaHome) {
    $canonical = [System.IO.Path]::GetFullPath($SvapnaHome).TrimEnd('\', '/').ToLowerInvariant()
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { $digest = $sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes($canonical)) } finally { $sha.Dispose() }
    $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    "svapna-$sid-" + (-join ($digest[0..5] | ForEach-Object { $_.ToString('x2') }))
}

function Test-PipeServing([string]$Pipe) { @([System.IO.Directory]::GetFiles('\\.\pipe\') | Where-Object { [System.IO.Path]::GetFileName($_) -ieq $Pipe }).Count -gt 0 }

function Get-ProcsAt([string]$Exe) {
    $full = [System.IO.Path]::GetFullPath($Exe)
    @(Get-Process -ErrorAction SilentlyContinue | Where-Object { try { $_.Path -and ([System.IO.Path]::GetFullPath($_.Path) -ieq $full) } catch { $false } })
}

function Stop-At([string]$Exe) {
    foreach ($p in (Get-ProcsAt $Exe)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $p.WaitForExit(10000) | Out-Null }
}

function New-TempDir([string]$Name) {
    $d = Join-Path $script:base ($Name + '-' + [guid]::NewGuid().ToString('N').Substring(0, 6))
    [void](New-Item -ItemType Directory -Force -Path $d)
    $d
}

# A user starts svapna from Explorer, outside the runner's job object; WMI's Win32_Process.Create starts it outside that job too.
function Start-OutsideJob([string]$Exe, [hashtable]$Overrides) {
    $vars = @{}
    foreach ($e in @([Environment]::GetEnvironmentVariables().GetEnumerator())) { if (-not "$($e.Key)".StartsWith('=')) { $vars["$($e.Key)"] = "$($e.Value)" } }
    foreach ($k in $Overrides.Keys) { $vars[$k] = $Overrides[$k] }
    # A startup environment replaces the whole block, so it carries the test's own variables as well.
    $block = [string[]]@($vars.Keys | Sort-Object | ForEach-Object { "$_=$($vars[$_])" })
    $startup = New-CimInstance -CimClass (Get-CimClass -ClassName Win32_ProcessStartup) -ClientOnly -Property @{ EnvironmentVariables = $block; ShowWindow = [uint16]1 }
    $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "`"$Exe`""; CurrentDirectory = (Split-Path -Parent $Exe); ProcessStartupInformation = $startup }
    if ($r.ReturnValue -ne 0) { throw "Win32_Process.Create returned $($r.ReturnValue) for $Exe" }
    $p = Get-Process -Id $r.ProcessId
    $null = $p.Handle
    $p
}

# Starts an exe with its own temp home (and WebView2 folder for the app); Windows PowerShell 5.1's Start-Process has no -Environment.
function Start-Isolated([string]$Exe, [switch]$OutsideJob) {
    $h = New-TempDir 'home'
    $w = New-TempDir 'webview2'
    if ($OutsideJob) { return @{ Process = (Start-OutsideJob $Exe @{ SVAPNA_HOME = $h; WEBVIEW2_USER_DATA_FOLDER = $w }); Home = $h; WebView = $w } }
    $oldH = $env:SVAPNA_HOME
    $oldW = $env:WEBVIEW2_USER_DATA_FOLDER
    $env:SVAPNA_HOME = $h
    $env:WEBVIEW2_USER_DATA_FOLDER = $w
    try { $p = Start-Process -FilePath $Exe -PassThru -WindowStyle Normal; $null = $p.Handle }
    finally { $env:SVAPNA_HOME = $oldH; $env:WEBVIEW2_USER_DATA_FOLDER = $oldW }
    @{ Process = $p; Home = $h; WebView = $w }
}

function Wait-Until([scriptblock]$Condition, [int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) { if (& $Condition) { return $true }; Start-Sleep -Milliseconds 250 }
    [bool](& $Condition)
}

# The app's window. Process.MainWindowHandle can't tell: it takes the topmost visible window, and the window library keeps a visible helper without a title.
function Wait-Window($Proc, [int]$Seconds) {
    $since = [Diagnostics.Stopwatch]::StartNew()
    $seen = ''
    while ($true) {
        $all = @([SvapnaLa2Env]::WindowsOf($Proc.Id))
        $now = $all -join '; '
        if ($now -ne $seen) { Write-Host "     windows after $($since.ElapsedMilliseconds) ms, topmost first: $(if ($now) { $now } else { 'none' })"; $seen = $now }
        $own = $all | Where-Object { $_.Visible -and -not $_.Owned -and $_.Title } | Select-Object -First 1
        if ($own -or $Proc.HasExited -or $since.Elapsed.TotalSeconds -ge $Seconds) { return $own }
        Start-Sleep -Milliseconds 100
    }
}

# Runs the installer or uninstaller; returns @{ Code; Out }.
function Invoke-Setup([string]$Exe, [string[]]$Arguments) {
    $o = Join-Path $script:base ('out-' + [guid]::NewGuid().ToString('N').Substring(0, 6) + '.txt')
    $e = "$o.err"
    $p = Start-Process -FilePath $Exe -ArgumentList $Arguments -Wait -PassThru -RedirectStandardOutput $o -RedirectStandardError $e
    $text = ''
    foreach ($f in @($o, $e)) { if (Test-Path -LiteralPath $f) { $text += [System.IO.File]::ReadAllText($f) } }
    @{ Code = (Get-ExitCode $p); Out = $text }
}

# The uninstaller relaunches a temp copy of itself, so it is judged by outcome.
function Invoke-Uninstall([string]$Dir, [string[]]$Arguments, [int]$Seconds) {
    $r = Invoke-Setup (Join-Path $Dir 'uninstall.exe') $Arguments
    $gone = Wait-Until { -not (Test-Path -LiteralPath (Join-Path $Dir 'uninstall.exe')) -and -not (Test-Path -LiteralPath $script:uninstKey) } $Seconds
    Start-Sleep -Seconds 2
    @{ Code = $r.Code; Out = $r.Out; Gone = $gone }
}

function Get-InstallState([string]$Dir) {
    @{ Files = (Get-Snap $Dir); Key = (Get-KeyText $script:uninstKey); Link = $(if (Test-Path -LiteralPath $script:startLnk) { Get-Sha $script:startLnk } else { '<absent>' }) }
}

function Compare-InstallState($Before, $After) {
    Compare-Snap $Before.Files $After.Files 'the install folder'
    if ($Before.Key -ne $After.Key) { 'the uninstall key changed' }
    if ($Before.Link -ne $After.Link) { 'the Start menu entry changed' }
}

function Install-Fresh([string[]]$Arguments) {
    $r = Invoke-Setup $script:setup $Arguments
    if ($r.Code -ne 0) { throw "the installer exited $($r.Code): $($r.Out)" }
}

function Uninstall-IfInstalled {
    if (Test-Path -LiteralPath $script:uninstKey) {
        $dir = "$((Get-ItemProperty -LiteralPath $script:uninstKey).InstallLocation)".Trim().Trim('"')
        foreach ($exe in @('svapna.exe', 'svapna-daemon.exe')) { Stop-At (Join-Path $dir $exe) }
        $u = Invoke-Uninstall $dir @('/S') 90
        if (-not $u.Gone) { throw "could not uninstall from $dir" }
    }
    foreach ($l in (Get-DesktopLinks)) { Remove-Item -LiteralPath $l -Force }
}

# T-L-18: the seeded data folder and key stay byte-identical through every step.
function Test-HomeIntact([string]$After) {
    $now = Get-Snap $script:dataHome
    $p = @(Compare-Snap $script:homeSnap $now "after $After, .svapna")
    $cred = @(& cmdkey "/list:$($script:credTarget)" 2>$null) -join "`n"
    if ($cred -notmatch [regex]::Escape($script:credTarget)) { $p += "after $After, the seeded credential is gone" }
    foreach ($x in $p) { $script:homeProblems.Add($x) }
}

# Runs update-app.ps1 in a child process; returns @{ Code; Out; Proc } or the live process with -NoWait.
function Start-Update([switch]$NoWait) {
    $o = Join-Path $script:base ('update-' + [guid]::NewGuid().ToString('N').Substring(0, 6) + '.txt')
    $args2 = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $script:root 'scripts\update-app.ps1'), '-WorktreePath', $script:worktree, '-TargetDir', $script:updateTarget)
    $p = Start-Process -FilePath 'powershell.exe' -ArgumentList $args2 -PassThru -RedirectStandardOutput $o -RedirectStandardError "$o.err"
    $null = $p.Handle
    if ($NoWait) { return @{ Proc = $p; OutFile = $o } }
    $p.WaitForExit()
    @{ Code = (Get-ExitCode $p); Out = ([System.IO.File]::ReadAllText($o) + [System.IO.File]::ReadAllText("$o.err")) }
}

function Get-RefState {
    @{
        Heads = (@(& git -C $script:root for-each-ref --format='%(refname) %(objectname)' refs/heads refs/remotes) -join "`n")
        Worktrees = (@(& git -C $script:root worktree list --porcelain) -join "`n")
        Head = "$(& git -C $script:root rev-parse HEAD)"
        Status = (@(& git -C $script:root status --porcelain) -join "`n")
    }
}

Assert-GitHubHostedRunner

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
public sealed class SvapnaLa2Window {
    public IntPtr Handle; public string Class; public string Title; public bool Visible; public bool Owned;
    public override string ToString() { return "'" + Title + "' (" + Class + (Visible ? "" : ", hidden") + (Owned ? ", owned" : "") + ")"; }
}
public static class SvapnaLa2Env {
    delegate bool EnumWindowsProc(IntPtr window, IntPtr context);
    [DllImport("user32.dll", SetLastError = true)] static extern bool EnumWindows(EnumWindowsProc callback, IntPtr context);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out int pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr window, uint relation);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr window, StringBuilder text, int length);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder text, int length);
    [DllImport("user32.dll", SetLastError = true)] static extern bool PostMessageW(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
    public static SvapnaLa2Window[] WindowsOf(int pid) {
        var found = new List<SvapnaLa2Window>();
        EnumWindows(delegate(IntPtr window, IntPtr context) {
            int owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner != pid) return true;
            var title = new StringBuilder(256);
            var name = new StringBuilder(256);
            GetWindowTextW(window, title, title.Capacity);
            GetClassNameW(window, name, name.Capacity);
            found.Add(new SvapnaLa2Window { Handle = window, Class = name.ToString(), Title = title.ToString(), Visible = IsWindowVisible(window), Owned = GetWindow(window, 4) != IntPtr.Zero });
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }
    public static void Close(IntPtr window) { if (!PostMessageW(window, 0x0010, IntPtr.Zero, IntPtr.Zero)) throw new Win32Exception(); }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool SetEnvironmentVariableW(string name, string value);
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool IsProcessInJob(IntPtr process, IntPtr job, out bool result);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool QueryInformationJobObject(IntPtr job, int infoClass, IntPtr info, int length, out int returned);
    public static bool InOurJob(int pid) {
        bool inJob;
        if (!IsProcessInJob(GetCurrentProcess(), IntPtr.Zero, out inJob)) throw new Win32Exception();
        if (!inJob) return false;
        for (int n = 1024; ; n *= 4) {
            int size = 8 + IntPtr.Size * n;
            IntPtr buf = Marshal.AllocHGlobal(size);
            try {
                int returned;
                if (QueryInformationJobObject(IntPtr.Zero, 3, buf, size, out returned)) {
                    int count = Marshal.ReadInt32(buf, 4);
                    for (int i = 0; i < count; i++) { if (Marshal.ReadIntPtr(buf, 8 + i * IntPtr.Size).ToInt64() == pid) return true; }
                    return false;
                }
                if (Marshal.GetLastWin32Error() != 234) throw new Win32Exception();
            }
            finally { Marshal.FreeHGlobal(buf); }
        }
    }
}
'@
$script:bundlePlaceholder = '__TAURI_BUNDLE_TYPE_VAR_UNK'
$script:bundleNsis = '__TAURI_BUNDLE_TYPE_VAR_NSS'

$script:failures = New-Object System.Collections.Generic.List[string]
$script:passed = 0
$script:homeProblems = New-Object System.Collections.Generic.List[string]
$script:root = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()
if (-not $BuildTarget) { $BuildTarget = Join-Path $script:root 'target\installer' }
$script:base = Join-Path $env:RUNNER_TEMP ('svapna-la2-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
[void](New-Item -ItemType Directory -Force -Path $script:base)
$version = ([regex]::Match([System.IO.File]::ReadAllText((Join-Path $script:root 'Cargo.toml')), '(?ms)^\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"')).Groups[1].Value
$builtSetup = Join-Path $BuildTarget "setup\svapna-setup-$version.exe"
if (-not (Test-Path -LiteralPath $builtSetup)) { Write-Host "launcher-la2: $builtSetup not found; run scripts\build-installer.ps1 first."; exit 1 }
$script:setup = Join-Path $script:base "svapna-setup-$version.exe"
Copy-Item -LiteralPath $builtSetup -Destination $script:setup
$builtApp = Join-Path $BuildTarget 'release\svapna.exe'
$builtDaemon = Join-Path $BuildTarget 'release\svapna-daemon.exe'
$publisher = ([System.IO.File]::ReadAllText((Join-Path $script:root 'app\src-tauri\tauri.release.conf.json')) | ConvertFrom-Json).bundle.publisher
$profileDir = [Environment]::GetFolderPath('UserProfile')
$script:dataHome = Join-Path $profileDir '.svapna'
$script:uninstKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\svapna'
$script:startLnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'svapna.lnk'
$script:worktree = Join-Path $env:RUNNER_TEMP 'svapna-update'
$script:updateTarget = Join-Path $env:RUNNER_TEMP 'svapna-update-target'
$defaultDir = Join-Path $env:LOCALAPPDATA 'svapna'
$webviewCache = Join-Path $env:LOCALAPPDATA 'io.github.parilsanghvi.svapna'
$hash = "$(& git -C $script:root rev-parse HEAD)".Trim()

# SEED: a data folder, a key entry and a browser cache with known content.
foreach ($rel in @('chats\c1\events.jsonl', 'logs\daemon.log', 'daemon\note.txt', 'settings.json')) {
    $f = Join-Path $script:dataHome $rel
    [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $f))
    [System.IO.File]::WriteAllText($f, "seed $rel $([guid]::NewGuid())")
}
$script:credTarget = 'svapna-la2-seed'
& cmdkey "/generic:$($script:credTarget)" '/user:gemini-la2' "/pass:$([guid]::NewGuid().ToString('N'))" | Out-Null
[void](New-Item -ItemType Directory -Force -Path (Join-Path $webviewCache 'EBWebView'))
[System.IO.File]::WriteAllText((Join-Path $webviewCache 'EBWebView\marker'), 'seed')
$script:homeSnap = Get-Snap $script:dataHome
$hklmBefore = Get-HklmSnap
$custom = $null
$elsewhere = $null
$githubOrigin = $null

try {
    Test-Case 'T-L-10' 'the installer and uninstaller ask for no elevation (LA2, LC21)' {
        $m = [regex]::Match([System.Text.Encoding]::UTF8.GetString([System.IO.File]::ReadAllBytes($script:setup)), 'requestedExecutionLevel\s+level="(\w+)"')
        if (-not $m.Success -or $m.Groups[1].Value -ne 'asInvoker') { "the installer's manifest asks for $(if ($m.Success) { $m.Groups[1].Value } else { 'nothing' })" }
    }

    Test-Case 'T-L-11' 'a silent install is per-user, with a Start menu entry, the uninstall key and no desktop shortcut (LA2, L1, L3, L11)' {
        $r = Invoke-Setup $script:setup @('/S')
        Test-HomeIntact 'the install'
        if ($r.Code -ne 0) { "the installer exited $($r.Code): $($r.Out)"; return }
        $files = [string[]]@(Get-ChildItem -LiteralPath $defaultDir -Recurse -Force | ForEach-Object { $_.FullName.Substring($defaultDir.Length + 1) })
        [Array]::Sort($files, [StringComparer]::OrdinalIgnoreCase)
        if (($files -join ',') -ne 'svapna-daemon.exe,svapna.exe,uninstall.exe') { "the install folder holds: $($files -join ', ')" }
        if ((Get-LnkTarget $script:startLnk) -ine (Join-Path $defaultDir 'svapna.exe')) { "the Start menu entry points at '$(Get-LnkTarget $script:startLnk)'" }
        if (-not (Test-Path -LiteralPath $script:uninstKey)) { 'no HKCU uninstall key'; return }
        $k = Get-ItemProperty -LiteralPath $script:uninstKey
        $want = @{ DisplayName = 'svapna'; DisplayVersion = $version; Publisher = $publisher }
        foreach ($n in $want.Keys) { if ("$($k.$n)" -cne $want[$n]) { "uninstall key $n is '$($k.$n)', expected '$($want[$n])'" } }
        if ("$($k.InstallLocation)".Trim('"') -ine $defaultDir) { "InstallLocation is $($k.InstallLocation)" }
        if ("$($k.UninstallString)".Trim('"') -ine (Join-Path $defaultDir 'uninstall.exe')) { "UninstallString is $($k.UninstallString)" }
        foreach ($l in (Get-DesktopLinks)) { "a desktop shortcut exists: $l" }
        if ((Get-HklmSnap) -ne $hklmBefore) { 'the install changed HKLM (LC21)' }
        $remembered = "HKCU:\Software\$publisher\svapna"
        if (-not (Test-Path -LiteralPath $remembered)) { "no remembered install folder at $remembered" }
        elseif ("$((Get-ItemProperty -LiteralPath $remembered).'(default)')" -ine $defaultDir) { "$remembered holds '$((Get-ItemProperty -LiteralPath $remembered).'(default)')'" }
    }

    Test-Case 'T-L-08' 'the installed exes are the built exes, with no VC++ redistributable or WebView2Loader import (LA6, LA1)' {
        foreach ($pair in @(@('svapna.exe', $builtApp), @('svapna-daemon.exe', $builtDaemon))) {
            $inst = Join-Path $defaultDir $pair[0]
            if (-not (Test-Path -LiteralPath $inst)) { "$inst is missing"; continue }
            if ($pair[0] -eq 'svapna.exe') { Compare-BuiltApp $inst $pair[1] }
            elseif ((Get-Sha $inst) -ne (Get-Sha $pair[1])) { "$($pair[0]) differs from the build output" }
            $text = [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($inst))
            if (-not $text.Contains($hash) -or $text.Contains("$hash-dirty")) { "$($pair[0]) does not carry the clean build id $hash" }
        }
        $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
        $dumpbin = @(& $vswhere -latest -products '*' -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Sort-Object)[-1]
        foreach ($exe in @('svapna.exe', 'svapna-daemon.exe')) {
            $deps = @(& $dumpbin /nologo /dependents (Join-Path $defaultDir $exe) | ForEach-Object { $_.Trim() } | Where-Object { $_ -match '\.dll$' })
            foreach ($d in $deps) { if ($d -imatch '^(vcruntime140|msvcp140|concrt140|vccorlib140|webview2loader)') { "$exe imports $d" } }
        }
        $u = [regex]::Match([System.Text.Encoding]::UTF8.GetString([System.IO.File]::ReadAllBytes((Join-Path $defaultDir 'uninstall.exe'))), 'requestedExecutionLevel\s+level="(\w+)"')
        if (-not $u.Success -or $u.Groups[1].Value -ne 'asInvoker') { 'the uninstaller''s manifest is not asInvoker (T-L-10)' }
    }

    Test-Case 'T-L-21' 'the installed app, on a temp home, starts its daemon from the install folder and the daemon outlives the window (LA3)' {
        $daemonExe = Join-Path $defaultDir 'svapna-daemon.exe'
        $run = Start-Isolated (Join-Path $defaultDir 'svapna.exe') -OutsideJob
        try {
            if ([SvapnaLa2Env]::InOurJob($run.Process.Id)) { 'the app started inside the test''s job object, not outside it as a user''s would'; return }
            $window = Wait-Window $run.Process 30
            if (-not $window) { 'no window within 30 s'; return }
            if ($window.Title -ne 'svapna') { "the window title is '$($window.Title)'" }
            $pipe = Get-PipeName $run.Home
            if (-not (Wait-Until { Test-PipeServing $pipe } 15)) { 'no daemon serves the temp home' }
            if (@(Get-ProcsAt $daemonExe).Count -ne 1) { "$(@(Get-ProcsAt $daemonExe).Count) daemons run from the install folder" }
            if (-not (Test-Path -LiteralPath (Join-Path $run.Home 'daemon\token'))) { 'no token file in the temp home' }
            Write-Host "     windows before the close, topmost first: $([SvapnaLa2Env]::WindowsOf($run.Process.Id) -join '; ')"
            [SvapnaLa2Env]::Close($window.Handle)
            if (-not $run.Process.WaitForExit(15000)) { "the app did not exit within 15 s of closing; its windows: $([SvapnaLa2Env]::WindowsOf($run.Process.Id) -join '; ')" }
            elseif ((Get-ExitCode $run.Process) -ne 0) { "the app exited $($run.Process.ExitCode)" }
            Start-Sleep -Seconds 5
            if (@(Get-ProcsAt $daemonExe).Count -ne 1 -or -not (Test-PipeServing $pipe)) { 'the daemon did not outlive the window' }
            $log = Join-Path $run.Home 'logs\app.log'
            if ((Test-Path -LiteralPath $log) -and ((Read-SharedText $log) -match 'close with the app')) { 'app.log says the daemon will close with the app' }
            if (@(Get-ChildItem -LiteralPath $run.WebView -Force -ErrorAction SilentlyContinue).Count -eq 0) { 'nothing was written to the temp WebView2 folder' }
            if (Test-Path -LiteralPath (Join-Path $webviewCache 'EBWebView\Default')) { 'the app used the installed WebView2 folder' }
        }
        finally { Stop-At (Join-Path $defaultDir 'svapna.exe'); Stop-At $daemonExe }
        Test-HomeIntact 'LA3'
    }

    Test-Case 'T-L-14' 'install refuses, changing nothing and killing nothing, while the installed daemon or app runs (LA2, L6, LC12, LC13)' {
        foreach ($which in @('svapna-daemon.exe', 'svapna.exe')) {
            $exe = Join-Path $defaultDir $which
            $before = Get-InstallState $defaultDir
            $run = Start-Isolated $exe
            try {
                if ($which -eq 'svapna.exe') { [void](Wait-Window $run.Process 30) } else { Start-Sleep -Seconds 2 }
                $r = Invoke-Setup $script:setup @('/S')
                if ($r.Code -ne 2) { "with $which running the installer exited $($r.Code), expected 2" }
                if ($r.Out -notmatch [regex]::Escape('Open svapna, choose Quit daemon, close it, then run this again.')) { "with $which running the installer's output lacks the message: $($r.Out)" }
                Compare-InstallState $before (Get-InstallState $defaultDir) | ForEach-Object { "with $which running, $_" }
                if ($run.Process.HasExited) { "$which was killed" }
            }
            finally { Stop-At $exe; Stop-At (Join-Path $defaultDir 'svapna-daemon.exe') }
        }
        Test-HomeIntact 'refused installs'
    }

    Test-Case 'T-L-15' 'uninstall refuses, changing nothing and killing nothing, while the installed daemon or app runs (LA2, L6, LC13)' {
        foreach ($which in @('svapna-daemon.exe', 'svapna.exe')) {
            $exe = Join-Path $defaultDir $which
            $before = Get-InstallState $defaultDir
            $run = Start-Isolated $exe
            try {
                if ($which -eq 'svapna.exe') { [void](Wait-Window $run.Process 30) } else { Start-Sleep -Seconds 2 }
                $u = Invoke-Uninstall $defaultDir @('/S') 30
                if ($u.Gone) { "with $which running the uninstaller removed svapna" }
                Compare-InstallState $before (Get-InstallState $defaultDir) | ForEach-Object { "with $which running, $_" }
                if ($run.Process.HasExited) { "$which was killed" }
            }
            finally { Stop-At $exe; Stop-At (Join-Path $defaultDir 'svapna-daemon.exe') }
        }
        Test-HomeIntact 'refused uninstalls'
    }

    $elsewhere = Join-Path (New-TempDir 'elsewhere') 'svapna-daemon.exe'
    Copy-Item -LiteralPath (Join-Path $defaultDir 'svapna-daemon.exe') -Destination $elsewhere
    $other = Start-Isolated $elsewhere

    Test-Case 'T-L-16' 'a same-named daemon running from another folder blocks neither install nor uninstall (L6)' {
        Start-Sleep -Seconds 2
        $r = Invoke-Setup $script:setup @('/S', '/UPDATE')
        if ($r.Code -ne 0) { "the update install exited $($r.Code) with another folder's daemon running: $($r.Out)" }
        if ($other.Process.HasExited) { 'the other folder''s daemon was killed' }
    }

    Test-Case 'T-L-17' 'silent uninstall removes exactly the program; the data folder and key stay; the browser cache goes (LA2, L5)' {
        $u = Invoke-Uninstall $defaultDir @('/S', '/DELETEAPPDATA') 90
        if (-not $u.Gone) { 'the uninstall did not finish within 90 s' }
        if (Test-Path -LiteralPath $defaultDir) { 'the install folder is still there' }
        if (Test-Path -LiteralPath $script:startLnk) { 'the Start menu entry is still there' }
        if (Test-Path -LiteralPath $script:uninstKey) { 'the uninstall key is still there' }
        foreach ($l in (Get-DesktopLinks)) { "a desktop shortcut exists: $l" }
        if (Test-Path -LiteralPath $webviewCache) { 'the app''s browser cache was not removed' }
        if (Test-Path -LiteralPath "HKCU:\Software\$publisher\svapna") { "/DELETEAPPDATA left HKCU\Software\$publisher\svapna" }
        if ($other.Process.HasExited) { 'the other folder''s daemon was killed by the uninstall (T-L-16)' }
        if ((Get-HklmSnap) -ne $hklmBefore) { 'the uninstall changed HKLM' }
        Test-HomeIntact 'the uninstall'
    }
    if ($elsewhere) { Stop-At $elsewhere }

    # update-app builds origin/main, and GitHub's main is older than the commit under test until this run passes (C24.31).
    $githubOrigin = "$(& git -C $script:root remote get-url origin)".Trim()
    $localOrigin = Join-Path $script:base 'origin.git'
    & git clone --quiet --bare $script:root $localOrigin
    & git -C $localOrigin update-ref refs/heads/main $hash
    & git -C $script:root remote set-url origin $localOrigin

    Test-Case 'T-L-60' 'the checkout''s origin is a local copy whose main is the tested commit (C24.31)' {
        $at = "$(& git -C $script:root ls-remote origin refs/heads/main)"
        if ($at -notmatch "^$hash\s") { "origin's main is '$at', not the tested commit $hash" }
        if ("$(& git -C $script:root remote get-url origin)".Trim() -ine $localOrigin) { 'origin is not the local copy' }
    }

    Test-Case 'T-L-24' 'update-app refuses, changing nothing, when svapna isn''t installed (LA4, L8, LC20)' {
        $before = Get-RefState
        $r = Start-Update
        if ($r.Code -eq 0) { 'update-app succeeded with svapna not installed' }
        if ($r.Out -notmatch 'not installed') { "no 'not installed' message: $($r.Out)" }
        $after = Get-RefState
        foreach ($k in $before.Keys) { if ($before[$k] -ne $after[$k]) { "update-app changed git state ($k)" } }
        if (Test-Path -LiteralPath $script:worktree) { 'update-app created its worktree' }
    }

    Test-Case 'T-L-57' 'the installer refuses an install folder in a svapna data folder (LC18)' {
        foreach ($d in @((Join-Path $script:dataHome 'app'), $script:dataHome, (Join-Path $profileDir '.svapna-dev\app'))) {
            $r = Invoke-Setup $script:setup @('/S', "/D=$d")
            if ($r.Code -ne 2) { "/D=$d exited $($r.Code), expected 2" }
            if (Test-Path -LiteralPath $script:uninstKey) { "/D=$d wrote the uninstall key"; Uninstall-IfInstalled }
            foreach ($exe in @('svapna.exe', 'svapna-daemon.exe', 'uninstall.exe')) { if (Test-Path -LiteralPath (Join-Path $d $exe)) { "/D=$d installed $exe" } }
        }
        $devHome = Join-Path $profileDir '.svapna-dev'
        if (Test-Path -LiteralPath $devHome) { Remove-Item -LiteralPath $devHome -Recurse -Force }
        $leftover = Join-Path $script:dataHome 'app'
        if ((Test-Path -LiteralPath $leftover) -and @(Get-ChildItem -LiteralPath $leftover -Force).Count -eq 0) { Remove-Item -LiteralPath $leftover -Force }
        Test-HomeIntact 'the data-folder refusals'
    }

    Test-Case 'T-L-12' 'desktop shortcuts: a foreign svapna.lnk survives /S; /P adds none (L6, N1)' {
        $desk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'svapna.lnk'
        $notepad = Join-Path $env:WINDIR 'System32\notepad.exe'
        New-Lnk $desk $notepad
        try {
            Install-Fresh @('/S')
            if ((Get-LnkTarget $desk) -ine $notepad) { "the foreign desktop link now points at '$(Get-LnkTarget $desk)'" }
        }
        finally { Remove-Item -LiteralPath $desk -Force -ErrorAction SilentlyContinue; Uninstall-IfInstalled }
        Install-Fresh @('/P')
        foreach ($l in (Get-DesktopLinks)) { "a passive install left a desktop shortcut: $l" }
        Uninstall-IfInstalled
        Test-HomeIntact 'the shortcut installs'
    }

    $custom = Join-Path (New-TempDir 'custom') 'svapna app'
    Test-Case 'T-L-13' 'a custom install folder is remembered by /S /UPDATE, which adds no desktop shortcut (L6, L8, L11)' {
        Install-Fresh @('/S', "/D=$custom")
        if (-not (Test-Path -LiteralPath (Join-Path $custom 'svapna.exe'))) { "nothing was installed in $custom"; return }
        if ("$((Get-ItemProperty -LiteralPath $script:uninstKey).InstallLocation)".Trim('"') -ine $custom) { 'InstallLocation is not the custom folder' }
        $installed = @{}
        foreach ($exe in @('svapna.exe', 'svapna-daemon.exe')) {
            $f = Join-Path $custom $exe
            $installed[$exe] = Get-Sha $f
            [System.IO.File]::WriteAllBytes($f, [byte[]](1..16))
        }
        $r = Invoke-Setup $script:setup @('/S', '/UPDATE')
        if ($r.Code -ne 0) { "the update install exited $($r.Code)" }
        foreach ($exe in $installed.Keys) {
            $f = Join-Path $custom $exe
            if (-not (Test-Path -LiteralPath $f)) { "the update left no $exe in the custom folder" }
            elseif ((Get-Sha $f) -ne $installed[$exe]) { "the update did not rewrite the custom folder's tampered $exe" }
        }
        if (Test-Path -LiteralPath $defaultDir) { 'the update installed into the default folder' }
        foreach ($l in (Get-DesktopLinks)) { "a desktop shortcut exists: $l" }
    }

    Test-Case 'T-L-25' 'update-app refuses at the start while the installed daemon or app runs (LA4, L8, LC20)' {
        foreach ($which in @('svapna-daemon.exe', 'svapna.exe')) {
            $exe = Join-Path $custom $which
            $state = Get-InstallState $custom
            $refs = Get-RefState
            $run = Start-Isolated $exe
            try {
                if ($which -eq 'svapna.exe') { [void](Wait-Window $run.Process 30) } else { Start-Sleep -Seconds 2 }
                $r = Start-Update
                if ($r.Code -eq 0) { "update-app succeeded with $which running" }
                Compare-InstallState $state (Get-InstallState $custom) | ForEach-Object { "with $which running, $_" }
                $after = Get-RefState
                foreach ($k in $refs.Keys) { if ($refs[$k] -ne $after[$k]) { "with $which running, update-app changed git state ($k)" } }
                if (Test-Path -LiteralPath $script:worktree) { 'update-app created its worktree' }
                if ($run.Process.HasExited) { "$which was killed" }
            }
            finally { Stop-At $exe; Stop-At (Join-Path $custom 'svapna-daemon.exe') }
        }
    }

    Test-Case 'T-L-26' 'update-app refuses when the daemon starts after its first check, before installing (L8)' {
        $state = Get-InstallState $custom
        $u = Start-Update -NoWait
        $daemon = Join-Path $custom 'svapna-daemon.exe'
        $run = $null
        try {
            if (-not (Wait-Until { Test-Path -LiteralPath $script:updateTarget } 1200)) { 'the update build never started' }
            $run = Start-Isolated $daemon
            $u.Proc.WaitForExit()
            if ((Get-ExitCode $u.Proc) -eq 0) { 'update-app succeeded with the daemon started mid-run' }
            Compare-InstallState $state (Get-InstallState $custom) | ForEach-Object { $_ }
            if ($run.Process.HasExited) { 'the daemon was killed' }
        }
        finally { Stop-At $daemon }
    }

    Test-Case 'T-L-27' 'a successful update installs origin/main''s build into the custom folder, moving no branch (LA4, L8, LC6)' {
        $refs = Get-RefState
        $r = Start-Update
        if ($r.Code -ne 0) { "update-app exited $($r.Code): $($r.Out)"; return }
        $main = "$(& git -C $script:root rev-parse origin/main)".Trim()
        if ($main -ne $hash) { "origin/main is $main after the update, not the tested commit $hash (T-L-60)" }
        $wt = "$(& git -C $script:worktree rev-parse HEAD)".Trim()
        if ($wt -ne $main) { "the worktree is at $wt, not origin/main $main" }
        if ("$(& git -C $script:worktree symbolic-ref -q HEAD)") { 'the worktree is on a branch, not detached' }
        $after = Get-RefState
        foreach ($k in @('Head', 'Status')) { if ($refs[$k] -ne $after[$k]) { "the main checkout's $k changed" } }
        $heads = { param($s) @($s -split "`n" | Where-Object { $_ -like 'refs/heads/*' }) -join "`n" }
        if ((& $heads $refs.Heads) -ne (& $heads $after.Heads)) { 'a branch moved' }
        foreach ($exe in @('svapna.exe', 'svapna-daemon.exe')) {
            $inst = Join-Path $custom $exe
            $built = Join-Path $script:updateTarget "release\$exe"
            if ($exe -eq 'svapna.exe') { Compare-BuiltApp $inst $built | ForEach-Object { "against the update build, $_" } }
            elseif ((Get-Sha $inst) -ne (Get-Sha $built)) { "the installed $exe is not the update build's" }
            $text = [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($inst))
            if (-not $text.Contains($main) -or $text.Contains("$main-dirty")) { "the installed $exe does not carry origin/main's clean build id" }
        }
        if (Test-Path -LiteralPath $defaultDir) { 'the update installed into the default folder' }
        Test-HomeIntact 'the update'
    }

    Test-Case 'T-L-28' 'a second update reuses the worktree and its target folder (L8)' {
        $r = Start-Update
        if ($r.Code -ne 0) { "update-app exited $($r.Code): $($r.Out)" }
        $wts = @(& git -C $script:root worktree list --porcelain | Where-Object { $_ -like 'worktree *' })
        if ($wts.Count -ne 2) { "git lists $($wts.Count) worktrees, expected the checkout and one update worktree" }
        $rebuilt = @([regex]::Matches(($r.Out -replace '\x1b\[[0-9;]*m', ''), '(?m)^\s*Compiling\s+(\S+)\s') | ForEach-Object { $_.Groups[1].Value } | Where-Object { $_ -notin @('svapna-daemon', 'svapna-app') } | Sort-Object -Unique)
        if ($rebuilt.Count -gt 0) { "the second update recompiled $($rebuilt -join ', ') (target folder not reused)" }
    }

    Test-Case 'T-L-29' 'a dirty update worktree stops the update, installing nothing (L8, L7)' {
        $state = Get-InstallState $custom
        $stray = Join-Path $script:worktree 'stray-la2.txt'
        [System.IO.File]::WriteAllText($stray, 'x')
        try {
            $r = Start-Update
            if ($r.Code -eq 0) { 'update-app succeeded with a dirty worktree' }
            Compare-InstallState $state (Get-InstallState $custom) | ForEach-Object { $_ }
        }
        finally { Remove-Item -LiteralPath $stray -Force -ErrorAction SilentlyContinue }
    }

    Test-Case 'T-L-32' 'with nothing set (or both empty), dev-app uses .svapna-dev and its own WebView2 folder (LA5, L9, LC14, LC15)' {
        $stubDir = New-TempDir 'stub'
        $record = Join-Path $stubDir 'record.txt'
        [System.IO.File]::WriteAllText((Join-Path $stubDir 'pnpm.cmd'), "@echo SVAPNA_HOME=%SVAPNA_HOME%>`"$record`"`r`n@echo WEBVIEW2=%WEBVIEW2_USER_DATA_FOLDER%>>`"$record`"`r`n@exit /b 0`r`n")
        $devHome = Join-Path $profileDir '.svapna-dev'
        $devWv = Join-Path $env:LOCALAPPDATA 'svapna-dev\webview2'
        $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $script:root 'target' }
        $devDaemon = [System.IO.Path]::GetFullPath((Join-Path $target 'debug\svapna-daemon.exe'))
        $oldPath = $env:PATH
        foreach ($mode in @('unset', 'empty')) {
            Remove-Item -LiteralPath $record -Force -ErrorAction SilentlyContinue
            try {
                $env:PATH = "$stubDir;$oldPath"
                Remove-Item Env:SVAPNA_HOME, Env:WEBVIEW2_USER_DATA_FOLDER -ErrorAction SilentlyContinue
                if ($mode -eq 'empty') { [void][SvapnaLa2Env]::SetEnvironmentVariableW('SVAPNA_HOME', ''); [void][SvapnaLa2Env]::SetEnvironmentVariableW('WEBVIEW2_USER_DATA_FOLDER', '') }
                & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $script:root 'scripts\dev-app.ps1') | Out-Null
                $code = $LASTEXITCODE
            }
            finally {
                $env:PATH = $oldPath
                Remove-Item Env:SVAPNA_HOME, Env:WEBVIEW2_USER_DATA_FOLDER -ErrorAction SilentlyContinue
            }
            if ($code -ne 0) { "($mode) dev-app exited $code" }
            $rec = if (Test-Path -LiteralPath $record) { [System.IO.File]::ReadAllLines($record) } else { @() }
            if ($rec -notcontains "SVAPNA_HOME=$devHome") { "($mode) pnpm saw: $($rec -join ' | ')" }
            if ($rec -notcontains "WEBVIEW2=$devWv") { "($mode) pnpm saw: $($rec -join ' | ')" }
            if (-not (Test-PipeServing (Get-PipeName $devHome))) { "($mode) no daemon serves .svapna-dev" }
            if ((Get-PipeName $devHome) -eq (Get-PipeName $script:dataHome)) { 'the dev pipe equals the installed app''s' }
            if (Test-PipeServing (Get-PipeName $script:dataHome)) { "($mode) a daemon serves .svapna" }
            Stop-At $devDaemon
        }
        Test-HomeIntact 'dev-app'
        Remove-Item -LiteralPath $devHome, (Join-Path $env:LOCALAPPDATA 'svapna-dev') -Recurse -Force -ErrorAction SilentlyContinue
    }

    Test-Case 'T-L-18' 'the data folder and key stay untouched through every step (L5, LA7)' {
        Test-HomeIntact 'the final check'
        @($script:homeProblems)
    }
}
finally {
    if ($elsewhere) { Stop-At $elsewhere }
    foreach ($d in @($defaultDir, $custom)) { if ($d) { foreach ($exe in @('svapna.exe', 'svapna-daemon.exe')) { Stop-At (Join-Path $d $exe) } } }
    try { Uninstall-IfInstalled } catch { Write-Host "launcher-la2: clean-up uninstall failed: $($_.Exception.Message)" }
    if (Test-Path -LiteralPath $script:worktree) { & git -C $script:root worktree remove --force $script:worktree 2>$null }
    if ($githubOrigin) { & git -C $script:root remote set-url origin $githubOrigin }
    & cmdkey "/delete:$($script:credTarget)" 2>$null | Out-Null
    Remove-Item -LiteralPath $script:dataHome, $webviewCache, $script:base -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host ''
if ($script:failures.Count -gt 0) {
    Write-Host "launcher-la2: $($script:failures.Count) failed, $($script:passed) passed:"
    $script:failures | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "launcher-la2: all $($script:passed) checks passed."
exit 0
