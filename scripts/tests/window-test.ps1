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

$problems = New-Object System.Collections.Generic.List[string]
$p = Start-Process -FilePath $ExePath -PassThru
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
}

if ($problems.Count) {
    Write-Host 'FAIL T-P1.0-49 the app window opens and closes cleanly'
    $problems | ForEach-Object { Write-Host "     - $_" }
    exit 1
}
Write-Host 'PASS T-P1.0-49 the app window opens and closes cleanly'
exit 0
