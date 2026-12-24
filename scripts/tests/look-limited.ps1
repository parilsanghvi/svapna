param([string]$O, [string]$Driver)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force "$O\diag", "$O\lt" | Out-Null
icacls $O /grant '*S-1-5-32-545:(OI)(CI)M' /T /Q | Out-Null
$look = Join-Path $PSScriptRoot 'end-look.ps1'
function Invoke-Look([string]$Name, [string]$More, [int]$Minutes, [bool]$Limited) {
    $log = "$O\diag\$Name.log"; $done = "$O\diag\$Name.done"; $cmd = "$O\$Name.cmd"
    [IO.File]::WriteAllLines($cmd, @('@echo off', "cd /d `"$((Get-Location).Path)`"", "set TEMP=$O\lt", "set TMP=$O\lt", "whoami /groups | findstr Mandatory.Label > `"$log`" 2>&1",
        "powershell -NoProfile -ExecutionPolicy Bypass -Command `"& '$look' -AppExe '$O\svapna-app.exe' -StandIn '$O\stand-in.exe' -TauriDriver '$O\driver\bin\tauri-driver.exe' -EdgeDriver '$Driver' -Pictures '$O\pics-$Name' -Truth '$O\truth-$Name' $More; exit `$LASTEXITCODE`" >> `"$log`" 2>&1",
        "echo %ERRORLEVEL% > `"$done`""))
    if ($Limited) {
        $who = [Security.Principal.WindowsIdentity]::GetCurrent().Name
        Register-ScheduledTask -TaskName "look-$Name" -Force -Action (New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/c `"$cmd`"") -Principal (New-ScheduledTaskPrincipal -UserId $who -LogonType Interactive -RunLevel Limited) -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -Priority 4) | Out-Null
        Start-ScheduledTask -TaskName "look-$Name"
    }
    else { Start-Process cmd.exe -ArgumentList '/c', $cmd | Out-Null }
    $end = (Get-Date).AddMinutes($Minutes)
    while (-not (Test-Path $done) -and (Get-Date) -lt $end) { Start-Sleep 3 }
    Write-Host "== $Name $(if (Test-Path $done) { "exit $(Get-Content $done)" } else { "never ended, task: $((Get-ScheduledTaskInfo "look-$Name" -ErrorAction SilentlyContinue).LastTaskResult)" })"
    $text = @(Get-Content $log -ErrorAction SilentlyContinue); $text | ForEach-Object { Write-Host "L| $_" }
    return [bool]($text -match '^PASS E1')
}
if (Invoke-Look 'task' '-Only E1' 4 $true) { Invoke-Look 'full' '-AllPlants' 30 $true | Out-Null; exit 0 }
Unregister-ScheduledTask -TaskName 'look-task' -Confirm:$false -ErrorAction SilentlyContinue
Get-Process svapna-app, svapna-daemon, msedgedriver, tauri-driver -ErrorAction SilentlyContinue | Stop-Process -Force
$k = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
New-Item -Force $k | Out-Null; New-ItemProperty -Force $k -Name 'svapna-app.exe' -Value '--remote-debugging-port=0' | Out-Null
if (Invoke-Look 'policy' '-Only E1' 4 $false) { Invoke-Look 'full' '-AllPlants' 30 $false | Out-Null }
exit 0
