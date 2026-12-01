# On-demand window test for P1.0 A8 (T-P1.0-49, C16, C17): one "svapna" window appears, stays up, and closes cleanly.
[CmdletBinding()]
param([string]$ExePath, [int]$TimeoutSeconds = 30)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()

if (-not $ExePath) {
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
    $ExePath = Join-Path $targetDir 'release/svapna-app.exe'
}
if (-not (Test-Path -LiteralPath $ExePath)) { Write-Host "window-test: $ExePath not found; build the app first."; exit 1 }

# Launcher L10: the app and any daemon it starts use a temp home and WebView2 folder, so the test never reaches the installed or dev daemon.
$runDir = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-window-test-' + [guid]::NewGuid().ToString('N'))
$daemonPath = [System.IO.Path]::GetFullPath((Join-Path (Split-Path -Parent ([System.IO.Path]::GetFullPath($ExePath))) 'svapna-daemon.exe'))
$daemonsBefore = @(Get-Process -Name 'svapna-daemon' -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
$savedHome = $env:SVAPNA_HOME
$savedWebView = $env:WEBVIEW2_USER_DATA_FOLDER
$env:SVAPNA_HOME = Join-Path $runDir 'home'
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $runDir 'webview2'

$problems = New-Object System.Collections.Generic.List[string]
$p = Start-Process -FilePath $ExePath -PassThru
$env:SVAPNA_HOME = $savedHome
$env:WEBVIEW2_USER_DATA_FOLDER = $savedWebView
try {
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
        $p.Refresh()
        if ($p.HasExited) { break }
        if ($p.MainWindowHandle -ne [IntPtr]::Zero) { break }
    }
    if ($p.HasExited) { $problems.Add("the app exited early with code $($p.ExitCode)") }
    elseif ($p.MainWindowHandle -eq [IntPtr]::Zero) { $problems.Add("no main window within $TimeoutSeconds s") }
    else {
        if ($p.MainWindowTitle -ne 'svapna') { $problems.Add("window title is '$($p.MainWindowTitle)', expected 'svapna'") }
        Start-Sleep -Seconds 3
        $p.Refresh()
        if ($p.HasExited) { $problems.Add("the app exited within 3 s of opening (code $($p.ExitCode))") }
        else {
            $null = $p.CloseMainWindow()
            if (-not $p.WaitForExit(15000)) { $problems.Add('the process did not end within 15 s of closing the window') }
            elseif ($p.ExitCode -ne 0) { $problems.Add("the process ended with code $($p.ExitCode) after the window closed") }
        }
    }
}
finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    # The daemon the app started for the temp home outlives the window (P1.1 C1); only one started during this run is stopped.
    Get-Process -Name 'svapna-daemon' -ErrorAction SilentlyContinue | Where-Object {
        $daemonsBefore -notcontains $_.Id -and $_.Path -and ([System.IO.Path]::GetFullPath($_.Path) -ieq $daemonPath)
    } | ForEach-Object { Stop-Process -Id $_.Id -Force; $_.WaitForExit(10000) | Out-Null }
    if (Test-Path -LiteralPath $runDir) { Remove-Item -LiteralPath $runDir -Recurse -Force -ErrorAction SilentlyContinue }
}

if ($problems.Count) {
    Write-Host 'FAIL T-P1.0-49 the app window opens and closes cleanly'
    $problems | ForEach-Object { Write-Host "     - $_" }
    exit 1
}
Write-Host 'PASS T-P1.0-49 the app window opens and closes cleanly'
exit 0
