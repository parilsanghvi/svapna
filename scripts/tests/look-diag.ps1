param([string]$O, [string]$Driver)
$ErrorActionPreference = 'Continue'
$pub = Join-Path $O 'diag'; New-Item -ItemType Directory -Force $pub | Out-Null
$id = [Security.Principal.WindowsIdentity]::GetCurrent()
Write-Host "admin: $((New-Object Security.Principal.WindowsPrincipal $id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)); temp: $env:TEMP"
$ps = @('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System')
Get-ItemProperty $ps[0] | Select-Object EnableLUA, ConsentPromptBehaviorAdmin | Format-List | Out-String | Write-Host
function Show-All([string]$What) {
    Write-Host "--- $What"
    Get-CimInstance Win32_Process | Where-Object { $_.Name -match 'svapna|webview2|msedge|tauri' } | ForEach-Object { Write-Host "$($_.ProcessId) <- $($_.ParentProcessId) $($_.Name) $(("$($_.CommandLine)").Substring(0, [Math]::Min(900, "$($_.CommandLine)".Length)))" }
    Add-Type -AssemblyName System.Drawing, System.Windows.Forms
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen(0, 0, 0, 0, $bmp.Size); $bmp.Save((Join-Path $pub "$What.png"))
}
foreach ($way in @('plain', 'port', 'driver')) {
    $b = Join-Path (Get-Item $env:RUNNER_TEMP).FullName "d-$way"; foreach ($d in 'app', 'home\control', 'webview') { New-Item -ItemType Directory -Force (Join-Path $b $d) | Out-Null }
    Copy-Item "$O\svapna-app.exe" "$b\app\"; Copy-Item "$O\stand-in.exe" "$b\app\svapna-daemon.exe"; [IO.File]::WriteAllText("$b\home\standin-script.json", '[]')
    $env:SVAPNA_HOME = "$b\home"; $env:SVAPNA_TEST_CLONES = "$b\svwt"; $env:SVAPNA_TEST_DAEMON_ROLE = 'scripted'; $env:SVAPNA_TEST_KEY = 'standin-test-key'; $env:WEBVIEW2_USER_DATA_FOLDER = "$b\webview"
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = if ($way -eq 'port') { '--remote-debugging-port=9333' } else { $null }
    if ($way -eq 'driver') {
        $p = Start-Process $Driver -ArgumentList '--port=4445', '--verbose', "--log-path=$pub\msedgedriver.log" -PassThru -WindowStyle Hidden; Start-Sleep 3
        $caps = @{ capabilities = @{ alwaysMatch = @{ browserName = 'webview2'; 'ms:edgeOptions' = @{ binary = "$b\app\svapna-app.exe"; args = @(); webviewOptions = @{} } } } } | ConvertTo-Json -Depth 9
        $job = Start-Job { param($c) try { Invoke-RestMethod -Method Post -Uri 'http://127.0.0.1:4445/session' -Body $c -ContentType 'application/json' -TimeoutSec 90 | ConvertTo-Json -Depth 5 } catch { "$_" } } -ArgumentList $caps
        Start-Sleep 25; Show-All $way; $job | Wait-Job -Timeout 90 | Receive-Job | Out-String | Write-Host
    }
    else {
        $p = Start-Process "$b\app\svapna-app.exe" -PassThru; Start-Sleep 25; Show-All $way
        Write-Host "app exited: $($p.HasExited) $($p.ExitCode)"
        if ($way -eq 'port') { try { (Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:9333/json/version' -TimeoutSec 5).Content | Write-Host } catch { Write-Host "port: $_" } }
    }
    Get-ChildItem $b -Recurse -File -Force -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^DevToolsActivePort$|\.log$' -and $_.FullName -notmatch 'leveldb|Database' } | ForEach-Object { Write-Host "=== $($_.FullName)"; Get-Content $_.FullName -Tail 40 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host $_ } }
    Get-Process svapna-app, svapna-daemon, msedgedriver, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
}
if (Test-Path "$pub\msedgedriver.log") { Get-Content "$pub\msedgedriver.log" -TotalCount 160 | ForEach-Object { Write-Host $_.Substring(0, [Math]::Min(500, $_.Length)) } }
exit 0
