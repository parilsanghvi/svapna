param([string]$O, [string]$Driver, [string]$Only = 'E1,E5')
$ErrorActionPreference = 'Continue'
$log = "$O\diag\limited.log"; $done = "$O\diag\limited.done"
New-Item -ItemType Directory -Force "$O\diag", "$O\lt" | Out-Null
icacls $O /grant '*S-1-5-32-545:(OI)(CI)M' /T /Q | Out-Null
$look = Join-Path $PSScriptRoot 'end-look.ps1'
$cmd = "$O\limited.cmd"
$lines = @('@echo off', "set TEMP=$O\lt", "set TMP=$O\lt", "whoami /groups > `"$log`" 2>&1",
    "powershell -NoProfile -ExecutionPolicy Bypass -Command `"& '$look' -AppExe '$O\svapna-app.exe' -StandIn '$O\stand-in.exe' -TauriDriver '$O\driver\bin\tauri-driver.exe' -EdgeDriver '$Driver' -Pictures '$O\pics' -Truth '$O\truth' -Only $Only`" >> `"$log`" 2>&1",
    "echo %ERRORLEVEL% > `"$done`"")
[IO.File]::WriteAllLines($cmd, $lines)
runas /trustlevel:0x20000 "cmd /c $cmd" | Write-Host
$end = (Get-Date).AddMinutes(8)
while (-not (Test-Path $done) -and (Get-Date) -lt $end) { Start-Sleep 3 }
if (Test-Path $log) { Get-Content $log | ForEach-Object { Write-Host "L| $_" } }
Write-Host "limited: $(if (Test-Path $done) { "exit $(Get-Content $done)" } else { 'never ended' })"
exit 0
