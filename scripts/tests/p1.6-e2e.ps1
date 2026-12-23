# On-demand P1.6 E2E tests (p1.6-app-tests.md; P1.0 C16, C17, C20): test-seam app with the crash stand-in daemon, so nothing touches the network, Credential Manager or real home.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$AppExe,
    [Parameter(Mandatory = $true)][string]$StandIn,
    [Parameter(Mandatory = $true)][string]$TauriDriver,
    [Parameter(Mandatory = $true)][string]$EdgeDriver,
    [string[]]$Only = @()
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$Only = @($Only | ForEach-Object { $_ -split "," } | Where-Object { $_ })
foreach ($exe in @($AppExe, $StandIn, $TauriDriver, $EdgeDriver)) { if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { Write-Host "p1.6-e2e: no file at '$exe'."; exit 2 } }
$script:results = New-Object System.Collections.Generic.List[string]
$script:failed = 0
$script:wd = 'http://127.0.0.1:4444'
# P1.6 F4: every run's app copy, home, WebView2 data and chat folder live under one new temp folder that the run removes.
$script:tempRoot = [System.IO.Path]::GetTempPath()
$script:leftBefore = @(Get-ChildItem -LiteralPath $script:tempRoot -Filter 'svapna-e2e-*' -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
$canaryKey = 'AI' + 'zaE2eCanaryKey-P16-5c1d9e7a3b2f4a6c8e0d1b3f5a7c9e2d'

function Get-Json($Value) { ConvertTo-Json -InputObject $Value -Depth 30 -Compress }

# One SSE chunk as P1.4's support builds it: parts, and on the last chunk the finish reason and usage.
function New-Chunk([object[]]$Parts, [string]$Finish) {
    $cand = [ordered]@{ content = [ordered]@{ parts = @($Parts); role = 'model' }; index = 0 }
    $c = [ordered]@{ modelVersion = 'gemini-4-hydrogen-001' }
    if ($Finish) {
        $cand.finishReason = $Finish
        $c.usageMetadata = [ordered]@{ promptTokenCount = 40; candidatesTokenCount = 3; totalTokenCount = 43 }
    }
    $c.candidates = @($cand)
    @{ chunk = "data: $(Get-Json $c)`n`n" }
}

function New-Reply([object[]]$Steps) { [ordered]@{ status = 200; steps = @($Steps) } }
function Text([string]$T) { @{ text = $T } }
function Call([string]$Name, $ArgsObj) { @{ functionCall = [ordered]@{ name = $Name; args = $ArgsObj } } }
function Say([string]$T) { New-Reply @((New-Chunk @(Text $T) $null), (New-Chunk @() 'STOP')) }
function Gate([string]$Name) { @{ gate = $Name } }

function New-Run([string]$Label, [object[]]$Script = @(), [string]$Config = '', [switch]$NoKey) {
    $base = Join-Path $script:tempRoot ("svapna-e2e-$Label-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $run = @{
        Label = $Label; Base = $base
        T = Join-Path $base 'app'; H = Join-Path $base 'home'; W = Join-Path $base 'webview'; F = Join-Path $base "chat-$Label"
        NoKey = [bool]$NoKey; Driver = $null; Session = $null
    }
    try {
        foreach ($d in @($run.T, $run.H, $run.W, $run.F, (Join-Path $run.H 'control'))) { New-Item -ItemType Directory -Force -Path $d | Out-Null }
        Copy-Item -LiteralPath $AppExe -Destination (Join-Path $run.T 'svapna-app.exe')
        Copy-Item -LiteralPath $StandIn -Destination (Join-Path $run.T 'svapna-daemon.exe')
        [System.IO.File]::WriteAllText((Join-Path $run.F 'README.md'), "line one`nline two`nline three`n")
        $run.FolderBefore = @(Get-ChildItem -LiteralPath $run.F -Recurse -Force | ForEach-Object { "$($_.FullName)|$($_.Length)|$($_.LastWriteTimeUtc.Ticks)" })
        [System.IO.File]::WriteAllText((Join-Path $run.H 'standin-script.json'), (Get-Json @($Script)))
        if ($Config) { [System.IO.File]::WriteAllText((Join-Path $run.H 'config.toml'), $Config) }
    }
    catch {
        Remove-Item -LiteralPath $run.Base -Recurse -Force -ErrorAction SilentlyContinue
        throw
    }
    return $run
}

function Open-Gate($Run, [string]$Name) { [System.IO.File]::WriteAllText((Join-Path $Run.H "control\$Name"), 'open') }

function Invoke-Wd([string]$Method, [string]$Path, $Body = $null) {
    $req = @{ Method = $Method; Uri = "$script:wd$Path"; ContentType = 'application/json; charset=utf-8'; TimeoutSec = 60 }
    if ($null -ne $Body) { $req.Body = [System.Text.Encoding]::UTF8.GetBytes((Get-Json $Body)) }
    $r = Invoke-RestMethod @req
    return $r.value
}

function Start-Run($Run) {
    $env:SVAPNA_HOME = $Run.H
    $env:SVAPNA_TEST_DAEMON_ROLE = 'scripted'
    $env:SVAPNA_TEST_KEY = if ($Run.NoKey) { 'none' } else { 'standin-test-key' }
    $env:WEBVIEW2_USER_DATA_FOLDER = $Run.W
    if ($Run.ContainsKey('OwnDaemon') -and $Run.OwnDaemon -and @(Get-AppProcesses $Run 'svapna-daemon').Count -eq 0) {
        # T-P1.6-16: a daemon started outside the WebDriver job, so closing the window (which ends that job) cannot take it down.
        Start-Process -FilePath (Join-Path $Run.T 'svapna-daemon.exe') -WindowStyle Hidden | Out-Null
        Start-Sleep -Seconds 2
    }
    $Run.Driver = Start-Process -FilePath $TauriDriver -ArgumentList @('--port', '4444', '--native-driver', $EdgeDriver) -PassThru -WindowStyle Hidden
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $deadline) {
        try { Invoke-RestMethod -Uri "$script:wd/status" -TimeoutSec 2 | Out-Null; break } catch { Start-Sleep -Milliseconds 200 }
    }
    $caps = @{ capabilities = @{ alwaysMatch = @{ 'tauri:options' = @{ application = (Join-Path $Run.T 'svapna-app.exe') } } } }
    $s = Invoke-Wd POST '/session' $caps
    $Run.Session = $s.sessionId
    Wait-Until $Run 30 'the window is connected' { (Exec $Run 'return document.querySelector(".statusbar .conn.connected") !== null') -eq $true }
    Exec $Run 'window.__errs = []; const ce = console.error; console.error = (...a) => { window.__errs.push("console " + a.map(x => String(x && (x.stack || x))).join(" ").slice(0, 600)); ce(...a); }; window.addEventListener("error", e => window.__errs.push(String(e.message) + " " + (e.error && e.error.stack))); window.addEventListener("unhandledrejection", e => window.__errs.push("rejection " + String(e.reason && (e.reason.stack || e.reason.message || JSON.stringify(e.reason))))); return true' | Out-Null
}

function Stop-App($Run) {
    if ($Run.Session) { try { Invoke-Wd DELETE "/session/$($Run.Session)" | Out-Null } catch { Write-Verbose 'session already gone' } }
    $Run.Session = $null
    if ($Run.Driver) { try { Stop-Process -Id $Run.Driver.Id -Force -ErrorAction Stop } catch { Write-Verbose 'driver already gone' } }
    $Run.Driver = $null
    Get-Process -Name 'msedgedriver' -ErrorAction SilentlyContinue | Where-Object { $_.Path -ieq $EdgeDriver } | Stop-Process -Force -ErrorAction SilentlyContinue
    Get-AppProcesses $Run 'svapna-app' | Stop-Process -Force -ErrorAction SilentlyContinue
}

# Removes the run's temp folder and answers what could not be removed (P1.6 F4, A20); only processes started from or pointed at that folder are stopped.
function Stop-Run($Run) {
    Stop-App $Run
    Get-AppProcesses $Run 'svapna-daemon' | Stop-Process -Force -ErrorAction SilentlyContinue
    @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -and $_.CommandLine.IndexOf($Run.W, [System.StringComparison]::OrdinalIgnoreCase) -ge 0 }) |
        ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    for ($i = 0; $i -lt 20 -and (Test-Path -LiteralPath $Run.Base); $i++) {
        Start-Sleep -Milliseconds 500
        Remove-Item -LiteralPath $Run.Base -Recurse -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path -LiteralPath $Run.Base) {
        $left = @(Get-ChildItem -LiteralPath $Run.Base -Recurse -Force -ErrorAction SilentlyContinue | Select-Object -First 5 | ForEach-Object { $_.FullName })
        return "the run's temp folder was not removed: $($left -join ', ')"
    }
    return $null
}

function Get-AppProcesses($Run, [string]$Name) {
    @(Get-Process -Name $Name -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($Run.T, [System.StringComparison]::OrdinalIgnoreCase) })
}

function Exec($Run, [string]$Js, [object[]]$ArgList = @()) {
    Invoke-Wd POST "/session/$($Run.Session)/execute/sync" @{ script = $Js; args = @($ArgList) }
}

function Exec-Async($Run, [string]$Js, [object[]]$ArgList = @()) {
    Invoke-Wd POST "/session/$($Run.Session)/execute/async" @{ script = $Js; args = @($ArgList) }
}

function Find-El($Run, [string]$Css) {
    $e = Invoke-Wd POST "/session/$($Run.Session)/element" @{ using = 'css selector'; value = $Css }
    $id = $e.PSObject.Properties['element-6066-11e4-a52e-4f735466cecf']
    if ($null -eq $id) { throw "no element for '$Css': $(Get-Json $e)" }
    return $id.Value
}

function Click-El($Run, [string]$Css) { Invoke-Wd POST "/session/$($Run.Session)/element/$(Find-El $Run $Css)/click" @{} | Out-Null }

function Send-Keys($Run, [string]$Css, [string]$Text) {
    Invoke-Wd POST "/session/$($Run.Session)/element/$(Find-El $Run $Css)/value" @{ text = $Text } | Out-Null
}

function Wait-Until($Run, [int]$Seconds, [string]$What, [scriptblock]$Cond) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        $ok = $false
        try { $ok = [bool](& $Cond) } catch { $ok = $false }
        if ($ok) { return }
        Start-Sleep -Milliseconds 250
    }
    throw "timed out after $Seconds s waiting until $What"
}

function Get-Rows($Run) { @(Exec $Run 'return Array.from(document.querySelectorAll(".row-slot")).map(e => e.textContent.trim())') }

function Read-Records($Run) {
    $dirs = @(Get-ChildItem -LiteralPath (Join-Path $Run.H 'chats') -Directory -ErrorAction SilentlyContinue)
    $out = @()
    foreach ($d in $dirs) {
        $f = Join-Path $d.FullName 'messages.jsonl'
        if (Test-Path -LiteralPath $f) { $out += @(Get-Content -LiteralPath $f -Encoding UTF8 | Where-Object { $_.Trim() } | ForEach-Object { $_ | ConvertFrom-Json }) }
    }
    return $out
}

# The native folder picker, driven through UI Automation: the folder box, then the default button.
function Select-Folder([string]$Path) {
    $root = [System.Windows.Automation.AutomationElement]::RootElement
    $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Pick a folder for the chat')
    $dlg = $null
    $deadline = (Get-Date).AddSeconds(15)
    while ($null -eq $dlg -and (Get-Date) -lt $deadline) {
        $dlg = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
        if ($null -eq $dlg) { Start-Sleep -Milliseconds 300 }
    }
    if ($null -eq $dlg) { throw 'the folder picker did not appear' }
    $T = [System.Windows.Automation.TreeScope]::Descendants
    $isEdit = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)
    $isButton = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
    $box = $dlg.FindFirst($T, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, '1152')))
    if ($null -eq $box) { throw 'the folder picker has no folder box' }
    $edit = if ($box.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit) { $box } else { $box.FindFirst($T, $isEdit) }
    if ($null -eq $edit) { throw 'the folder box has no edit field' }
    $okPane = $dlg.FindFirst($T, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, '1')))
    $ok = if ($null -ne $okPane -and $okPane.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button) { $okPane } elseif ($null -ne $okPane) { $okPane.FindFirst($T, $isButton) } else { $null }
    for ($attempt = 0; $attempt -lt 3; $attempt++) {
        $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($Path)
        $pattern = $null
        if ($null -ne $ok -and $ok.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) { $pattern.Invoke() }
        else {
            Add-Type -AssemblyName System.Windows.Forms
            $edit.SetFocus()
            [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
        }
        $gone = (Get-Date).AddSeconds(5)
        while ((Get-Date) -lt $gone) {
            if ($null -eq $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)) { return }
            Start-Sleep -Milliseconds 200
        }
    }
    throw "the folder picker stayed open; its folder box holds '$($edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value)'"
}

# Creates a chat on the run's folder through Ctrl+N and the native picker, and waits for it to open.
function New-ChatOnFolder($Run) {
    Exec $Run 'window.dispatchEvent(new KeyboardEvent("keydown", { key: "n", ctrlKey: true, bubbles: true })); return true' | Out-Null
    Select-Folder $Run.F
    try { Wait-Until $Run 20 'the chat opens' { (Exec $Run 'return document.querySelector("textarea[aria-label=Message]") !== null') -eq $true } }
    catch { throw "the chat did not open; window says: $(Exec $Run 'return document.body.textContent.slice(0, 300) + " || " + document.body.outerHTML.split(String.fromCharCode(10)).join(" ").slice(0, 700) + " || visibility=" + document.visibilityState')" }
}

function Send-Message($Run, [string]$Text) {
    Send-Keys $Run 'textarea[aria-label=Message]' $Text
    Send-Keys $Run 'textarea[aria-label=Message]' ([string][char]0xE007)
}

function Test-E2e([string]$Id, [string]$Title, [object[]]$Script, [hashtable]$Opts, [scriptblock]$Body) {
    if ($Only.Count -gt 0 -and $Only -notcontains $Id) { return }
    $run = New-Run ($Id -replace '[^0-9A-Za-z]', '') -Script $Script -Config ($Opts['Config']) -NoKey:([bool]$Opts['NoKey'])
    $run.OwnDaemon = [bool]$Opts['OwnDaemon']
    $problems = @()
    try {
        Start-Run $run
        $problems = @(& $Body $run | Where-Object { $null -ne $_ -and "$_" -ne '' })
    }
    catch { $problems = @("exception: $($_.Exception.Message)") }
    finally {
        if ($problems.Count -gt 0 -and $run.Session) { try { $problems += "window errors: $(Exec $run 'return JSON.stringify(window.__errs ?? null)')" } catch { $problems += 'window errors: unavailable' } }
        $left = Stop-Run $run
        if ($left) { $problems += $left }
    }
    if ($problems.Count -eq 0) { $script:results.Add("PASS $Id $Title"); Write-Host "PASS $Id $Title" }
    else {
        $script:failed += 1
        $script:results.Add("FAIL $Id $Title")
        Write-Host "FAIL $Id $Title"
        $problems | ForEach-Object { Write-Host "     - $_" }
    }
}

Test-E2e 'T-P1.6-01' 'pick a folder, send, stream, tool line expands to the stored result' @(
    (New-Reply @((New-Chunk @(Text 'Looking.') $null), (New-Chunk @(Call 'list' @{}) $null), (New-Chunk @() 'STOP'))),
    (New-Reply @((New-Chunk @(Text '**Done**.') $null), (New-Chunk @() 'STOP')))
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'hi'
    Wait-Until $run 20 'the answer ends' { (Get-Rows $run) -contains 'Done.' -and (Exec $run 'return document.querySelector("button.send") !== null') -eq $true }
    $rows = Get-Rows $run
    if ($rows[0] -ne 'hi' -or $rows[1] -ne 'Looking.' -or $rows[-1] -ne 'Done.') { "rows: $($rows -join ' | ')" }
    if ((Exec $run 'return document.querySelector(".row.model strong")?.textContent') -ne 'Done') { 'Done is not bold' }
    $records = Read-Records $run
    $result = $records | Where-Object { $_.type -eq 'toolResult' } | Select-Object -First 1
    $user = $records | Where-Object { $_.type -eq 'userMessage' } | Select-Object -First 1
    if ($user.author -ne 'user' -or @($user.spans).Count -ne 1 -or $user.spans[0].text -ne 'hi' -or $user.spans[0].origin -ne 'typed') { "userMessage: $(Get-Json $user)" }
    $line = @($rows | Where-Object { $_ -like "*$($result.display)*" })
    if ($line.Count -ne 1) { "no single tool line for '$($result.display)'" }
    Click-El $run 'button.fold'
    Wait-Until $run 10 'the result shows' { (Exec $run 'return document.querySelectorAll(".tool-detail pre").length') -eq 2 -and (Exec $run 'return document.querySelectorAll(".tool-detail pre")[1].textContent !== "Loading\u2026"') -eq $true }
    $shown = Exec $run 'return document.querySelectorAll(".tool-detail pre")[1].textContent'
    $copy = if ($null -ne $result.modelCopy.PSObject.Properties['output']) { "$($result.modelCopy.output)" } else { Get-Json $result.modelCopy }
    if ($shown.Trim() -ne $copy.Trim()) { "expanded result differs from the stored modelCopy" }
    Click-El $run 'button.fold'; Click-El $run 'button.fold'
    Start-Sleep -Milliseconds 500
    $log = Get-Content -LiteralPath (Join-Path $run.H 'logs\app.log') -Raw -ErrorAction SilentlyContinue
    $fetches = ([regex]::Matches("$log", 'chat\.toolResult')).Count
    if ($fetches -ne 1) { "app.log has $fetches chat.toolResult lines, expected 1" }
    $after = @(Get-ChildItem -LiteralPath $run.F -Recurse -Force | ForEach-Object { "$($_.FullName)|$($_.Length)|$($_.LastWriteTimeUtc.Ticks)" })
    if (($after -join ';') -ne ($run.FolderBefore -join ';')) { 'something was written in the picked folder' }
}

Test-E2e 'T-P1.6-29' 'navigation away and new windows are refused' @() @{} {
    param($run)
    $origin = Exec $run 'return location.origin'
    Exec $run 'location.href = "https://example.invalid/"; return true' | Out-Null
    Start-Sleep -Seconds 1
    if ((Exec $run 'return location.origin') -ne $origin) { 'navigation to example.invalid was allowed' }
    $opened = Exec $run 'return window.open("https://example.invalid/") === null'
    $handles = @(Invoke-Wd GET "/session/$($run.Session)/window/handles")
    if ($handles.Count -ne 1) { "window handles: $($handles.Count)" }
    if ($opened -ne $true) { 'window.open did not return null' }
    Exec $run 'location.href = "file:///C:/"; return true' | Out-Null
    Start-Sleep -Seconds 1
    if ((Exec $run 'return location.origin') -ne $origin) { 'navigation to file:///C:/ was allowed' }
    if ((Exec $run 'return document.querySelector(".statusbar") !== null') -ne $true) { 'the app no longer renders' }
}

Test-E2e 'T-P1.6-28' 'script, onerror and javascript: links do not run; a normal link reaches the recording opener' @(
    (Say ("<script>window.__p6=1</script>`n`n<img src=x onerror=`"window.__p6=2`">`n`n[click](javascript:window.__p6=3)`n`n[ok](https://example.invalid/ok)"))
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'go'
    Wait-Until $run 20 'the answer shows' { (Exec $run 'return document.querySelectorAll(".md a").length') -ge 2 }
    Exec $run 'document.querySelectorAll(".md a").forEach(a => a.click()); return true' | Out-Null
    Start-Sleep -Seconds 1
    if ($null -ne (Exec $run 'return window.__p6 ?? null')) { 'a payload ran' }
    if ((Exec $run 'return document.querySelectorAll(".md script, .md img, .md iframe").length') -ne 0) { 'raw HTML became elements' }
    $opened = @(Get-Content -LiteralPath (Join-Path $run.H 'logs\opened.log') -ErrorAction SilentlyContinue)
    if (($opened -join ',') -ne 'https://example.invalid/ok') { "recording opener saw: $($opened -join ', ')" }
    if (@(Invoke-Wd GET "/session/$($run.Session)/window/handles").Count -ne 1) { 'a new window opened' }
}

Test-E2e 'T-P1.6-31' 'the webview cannot stop the daemon or set the key through daemon_request' @() @{} {
    param($run)
    $r = Exec-Async $run 'const done = arguments[arguments.length - 1]; const inv = window.__TAURI_INTERNALS__.invoke; Promise.allSettled([inv("daemon_request", { method: "daemon.shutdown", params: { reason: "userQuit" } }), inv("daemon_request", { method: "provider.setKey", params: { provider: "gemini", key: "x" } }), inv("quit_old_daemon")]).then(r => done(JSON.stringify(r)));'
    $res = $r | ConvertFrom-Json
    foreach ($i in 0, 1) { if ($res[$i].status -ne 'rejected' -or $res[$i].reason.code -ne -32601) { "call $i was not refused: $($r)" } }
    if ($res[2].status -ne 'rejected') { 'quit_old_daemon while connected was not refused' }
    Start-Sleep -Seconds 1
    if (@(Get-AppProcesses $run 'svapna-daemon').Count -ne 1) { 'the daemon stopped' }
}

Test-E2e 'T-P1.6-98' 'the ACL refuses plugin and unknown commands in the real window' @() @{} {
    param($run)
    $r = Exec-Async $run 'const done = arguments[arguments.length - 1]; const inv = window.__TAURI_INTERNALS__.invoke; Promise.allSettled([inv("plugin:event|listen", { event: "x", handler: 1 }), inv("plugin:opener|open_url", { url: "https://example.invalid" }), inv("plugin:fs|read_file", { path: "C:\\Windows\\win.ini" }), inv("not_a_command")]).then(r => done(JSON.stringify(r.map(x => x.status))));'
    if ($r -ne '["rejected","rejected","rejected","rejected"]') { "statuses: $r" }
    if (Test-Path -LiteralPath (Join-Path $run.H 'logs\opened.log')) { 'something was opened' }
}

Test-E2e 'T-P1.6-17' 'a dropped connection reconnects, the answer catches up, the draft survives, no daemon started' @(
    (New-Reply @((New-Chunk @(Text 'a') $null), (Gate 'g1'), (New-Chunk @(Text 'b') $null), (Gate 'g2'), (New-Chunk @(Text 'c') $null), (New-Chunk @() 'STOP')))
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'go'
    Wait-Until $run 20 'a shows' { (Get-Rows $run) -contains 'a' }
    Send-Keys $run 'textarea[aria-label=Message]' 'half typed'
    $pids = @((Get-AppProcesses $run 'svapna-daemon').Id)
    Exec-Async $run 'const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke("test_drop_connection").then(() => done(true), e => done(String(e)));' | Out-Null
    Open-Gate $run 'g1'
    Wait-Until $run 10 'the banner is gone' { (Exec $run 'return document.querySelector(".main > .notice") === null && document.querySelector(".conn.connected") !== null') -eq $true }
    Open-Gate $run 'g2'
    Wait-Until $run 20 'abc shows' { (Get-Rows $run) -contains 'abc' }
    $rows = Get-Rows $run
    if (@($rows | Where-Object { $_ -match '^a' }).Count -ne 1) { "rows: $($rows -join ' | ')" }
    if ((Exec $run 'return document.querySelector("textarea[aria-label=Message]").value') -ne 'half typed') { 'the draft was lost' }
    if ((@((Get-AppProcesses $run 'svapna-daemon').Id) -join ',') -ne ($pids -join ',')) { 'a daemon was started or replaced' }
}

Test-E2e 'T-P1.6-19' 'a killed daemon shows the died card after the grace; Restart resumes the cut-off chat' @(
    (New-Reply @((New-Chunk @(Text 'a') $null), @{ hang = $true }))
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'go'
    Wait-Until $run 20 'a shows' { (Get-Rows $run) -contains 'a' }
    Exec $run 'window.__errs = []; const ce = console.error; console.error = (...a) => { window.__errs.push("console " + a.map(x => String(x && (x.stack || x))).join(" ").slice(0, 600)); ce(...a); }; window.addEventListener("error", e => window.__errs.push(String(e.message) + " " + (e.error && e.error.stack))); window.addEventListener("unhandledrejection", e => window.__errs.push("rejection " + String(e.reason && (e.reason.stack || e.reason.message || JSON.stringify(e.reason))))); return true' | Out-Null
    Get-AppProcesses $run 'svapna-daemon' | Stop-Process -Force
    $killed = Get-Date
    [System.IO.File]::WriteAllText((Join-Path $run.H 'standin-script.json'), (Get-Json @((Say 'resumed answer'))))
    try { Wait-Until $run 5 'the banner shows' { (Exec $run 'return (document.querySelector(".main > .notice")?.textContent ?? "") === "Reconnecting\u2026"') -eq $true } }
    catch { throw "no Reconnecting banner; daemons alive: $(@(Get-AppProcesses $run 'svapna-daemon').Count); apps alive: $(@(Get-AppProcesses $run 'svapna-app').Count); text: $(Exec $run 'return document.body.textContent.split(String.fromCharCode(10)).join(" ").slice(0, 500)')" }
    Wait-Until $run 16 'the died card shows' { (Exec $run 'return document.querySelector("[role=dialog]")?.getAttribute("aria-label") ?? ""') -eq "svapna's daemon stopped" }
    $after = ((Get-Date) - $killed).TotalSeconds
    if ($after -lt 9.5) { "the died card came after $after s, before the 10 s grace" }
    if (@(Get-AppProcesses $run 'svapna-daemon').Count -ne 0) { 'a daemon was started before Restart' }
    Exec $run 'document.querySelector("[role=dialog] .actions button").click(); return true' | Out-Null
    Wait-Until $run 30 'the resumed answer shows' { (Get-Rows $run) -contains 'resumed answer' }
    $rows = Get-Rows $run
    if ($rows -notcontains 'svapna was restarted while answering.') { "no cut-off line: $($rows -join ' | ')" }
    if ($rows -notcontains 'Resuming after a restart') { "no resumed line: $($rows -join ' | ')" }
    Exec $run 'window.dispatchEvent(new KeyboardEvent("keydown", { key: "l", bubbles: true })); return true' | Out-Null
}

Test-E2e 'T-P1.6-25' 'the key card stores the key; it appears nowhere afterwards; Continue resumes' @(
    (Say 'resumed answer')
) @{ NoKey = $true } {
    param($run)
    Wait-Until $run 10 'the key card shows' { (Exec $run 'return document.querySelector("[role=dialog]")?.getAttribute("aria-label") ?? ""') -eq 'Gemini key' }
    Exec $run 'document.querySelector("[role=dialog] button[type=button]").click(); return true' | Out-Null
    New-ChatOnFolder $run
    Send-Message $run 'hi'
    Wait-Until $run 20 'the key card shows again' { (Exec $run 'return document.querySelector("[role=dialog]")?.getAttribute("aria-label") ?? ""') -eq 'Gemini key' }
    Send-Keys $run 'input[aria-label="Gemini API key"]' $canaryKey
    Exec $run 'document.querySelector("[role=dialog] button[type=submit]").click(); return true' | Out-Null
    Wait-Until $run 10 'Continue shows' { (Exec $run 'return [...document.querySelectorAll("[role=dialog] button")].some(b => b.textContent === "Continue")') -eq $true }
    Exec $run '[...document.querySelectorAll("[role=dialog] button")].find(b => b.textContent === "Continue").click(); return true' | Out-Null
    Wait-Until $run 20 'the resumed answer shows' { (Get-Rows $run) -contains 'resumed answer' }
    $resumed = Read-Records $run | Where-Object { $_.type -eq 'resumed' }
    if (-not $resumed -or $resumed[0].cause -ne 'providerError') { 'no resumed { cause: providerError } record' }
    $dom = Exec $run 'return document.documentElement.outerHTML + [...document.querySelectorAll("input,textarea")].map(e => e.value).join() + JSON.stringify(Object.entries(localStorage)) + JSON.stringify(Object.entries(sessionStorage))'
    if ("$dom".Contains($canaryKey)) { 'the key is in the window' }
    Stop-App $run
    Start-Sleep -Seconds 1
    foreach ($dir in @($run.H, $run.T, $run.W, (Join-Path $env:LOCALAPPDATA 'io.github.parilsanghvi.svapna'))) {
        foreach ($f in @(Get-ChildItem -LiteralPath $dir -Recurse -File -ErrorAction SilentlyContinue)) {
            try { $bytes = [System.IO.File]::ReadAllBytes($f.FullName) } catch { continue }
            foreach ($enc in @([System.Text.Encoding]::UTF8, [System.Text.Encoding]::Unicode)) {
                if ($enc.GetString($bytes).Contains($canaryKey)) { "the key is in $($f.FullName)" }
            }
        }
    }
}

Test-E2e 'T-P1.6-171' 'reload keys keep the page (draft and a page marker survive)' @() @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Keys $run 'textarea[aria-label=Message]' 'keep'
    Exec $run 'window.__mark = 1; return true' | Out-Null
    foreach ($k in @([string][char]0xE035, ([string][char]0xE009 + 'r' + [string][char]0xE000), ([string][char]0xE009 + [string][char]0xE008 + 'r' + [string][char]0xE000))) {
        Send-Keys $run 'textarea[aria-label=Message]' $k
        Start-Sleep -Milliseconds 700
        if ((Exec $run 'return window.__mark ?? null') -ne 1) { 'the page reloaded' }
    }
    if ((Exec $run 'return document.querySelector("textarea[aria-label=Message]").value') -notlike 'keep*') { 'the draft was lost' }
}

Test-E2e 'T-P1.6-42' 'a long chat mounts at most 60 rows; the idle app uses near-zero CPU (T-P1.6-44)' @(
    @(1..300 | ForEach-Object { New-Reply @((New-Chunk @(Text "t$_") $null), (New-Chunk @(Call 'list' @{}) $null), (New-Chunk @() 'STOP')) }) + @(Say 'end')
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'hi'
    Wait-Until $run 180 'the long answer ends' { (Exec $run 'return document.querySelector("button.send") !== null && [...document.querySelectorAll(".row-slot")].some(e => e.textContent.trim() === "end")') -eq $true }
    foreach ($top in @(0, 5000, 12000)) {
        $n = Exec $run "const r = document.querySelector('.rows'); r.scrollTop = $top; r.dispatchEvent(new Event('scroll')); return document.querySelectorAll('.row-slot').length"
        Start-Sleep -Milliseconds 300
        $n = Exec $run 'return document.querySelectorAll(".row-slot").length'
        if ($n -gt 60) { "$n rows mounted at scrollTop $top" }
    }
    Start-Sleep -Seconds 5
    $all = @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId)
    $ids = New-Object System.Collections.Generic.HashSet[int]
    foreach ($p in (Get-AppProcesses $run 'svapna-app')) { [void]$ids.Add($p.Id) }
    do {
        $grew = $false
        foreach ($p in $all) { if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $grew = $true } }
    } while ($grew)
    $daemonIds = @((Get-AppProcesses $run 'svapna-daemon').Id)
    $procs = @($ids | Where-Object { $daemonIds -notcontains $_ } | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
    $cpu0 = ($procs | ForEach-Object { $_.Refresh(); $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
    Start-Sleep -Seconds 30
    $cpu1 = ($procs | ForEach-Object { $_.Refresh(); $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
    $used = $cpu1 - $cpu0
    Write-Host "     (idle CPU over 30 s: $([math]::Round($used, 3)) s across $($procs.Count) app and WebView2 processes)"
    if ($used -gt 0.3) { "the idle app used $used s of CPU in 30 s (working threshold 0.3 s)" }
}

$script:savedClip = $null

function Set-TestClipboard([string]$Text) {
    if ($null -eq $script:savedClip) { $script:savedClip = "$(Get-Clipboard -Raw -ErrorAction SilentlyContinue)" }
    Set-Clipboard -Value $Text
}

function Restore-Clipboard {
    if ($null -ne $script:savedClip) {
        if ($script:savedClip -ne '') { Set-Clipboard -Value $script:savedClip } else { Set-Clipboard -Value ' ' }
        $script:savedClip = $null
    }
}

$ctrl = [string][char]0xE009
$nul = [string][char]0xE000
$enterKey = [string][char]0xE007
$escKey = [string][char]0xE00C

Test-E2e 'T-P1.6-15' 'Stop and Esc each stop the answer with one stopped line; the next send continues the task' @(
    (New-Reply @((New-Chunk @(Text 'Hel') $null), (Gate 'g1'), (New-Chunk @(Text 'lo') $null), (New-Chunk @() 'STOP'))),
    (New-Reply @((New-Chunk @(Text 'Again') $null), (Gate 'g2'), (New-Chunk @(Text '!') $null), (New-Chunk @() 'STOP')))
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'hi'
    Wait-Until $run 20 'Hel shows' { (Get-Rows $run) -contains 'Hel' }
    $t0 = Get-Date
    Click-El $run 'button.stop'
    Wait-Until $run 5 'the stop line shows' { (Exec $run 'return document.querySelectorAll(".row.stop").length') -eq 1 -and (Exec $run 'return document.querySelector("button.send") !== null') -eq $true }
    if (((Get-Date) - $t0).TotalSeconds -gt 2) { 'Stop took longer than 2 s to show' }
    Send-Message $run 'again'
    Wait-Until $run 20 'Again shows' { (Get-Rows $run) -contains 'Again' }
    Send-Keys $run 'textarea[aria-label=Message]' $escKey
    Wait-Until $run 5 'the second stop line shows' { (Exec $run 'return document.querySelectorAll(".row.stop").length') -eq 2 }
    $stops = @(Exec $run 'return [...document.querySelectorAll(".row.stop")].map(e => e.textContent)')
    if (@($stops | Where-Object { $_ -ne 'You stopped this answer.' }).Count -ne 0) { "stop lines: $($stops -join ' | ')" }
    $tasks = @(Get-ChildItem -LiteralPath (Join-Path $run.H 'chats') -Directory | ForEach-Object { Get-Content -LiteralPath (Join-Path $_.FullName 'tasks.jsonl') } | Where-Object { $_.Trim() } | ForEach-Object { $_ | ConvertFrom-Json })
    if (@($tasks | Where-Object { $_.PSObject.Properties['type'] -and $_.type -eq 'continued' }).Count -ne 1) { 'the second send did not continue the stopped task' }
    Open-Gate $run 'g1'; Open-Gate $run 'g2'
}

Test-E2e 'T-P1.6-16' 'closing the window mid-answer and starting the app again catches up with no duplicates' @(
    (New-Reply @((New-Chunk @(Text 'one ') $null), (Gate 'g1'), (New-Chunk @(Text 'two') $null), (New-Chunk @() 'STOP')))
) @{ OwnDaemon = $true } {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'hi'
    Wait-Until $run 20 'one shows' { @(Get-Rows $run | Where-Object { $_ -like 'one*' }).Count -eq 1 }
    Stop-App $run
    Start-Sleep -Seconds 1
    if (@(Get-AppProcesses $run 'svapna-daemon').Count -ne 1) { 'the daemon did not keep running after the window closed' }
    Open-Gate $run 'g1'
    Start-Run $run
    Exec $run 'document.querySelector(".chat-row").click(); return true' | Out-Null
    Wait-Until $run 20 'the caught-up answer shows' { (Get-Rows $run) -contains 'one two' }
    $rows = Get-Rows $run
    if (($rows -join '|') -ne 'hi|one two') { "rows: $($rows -join ' | ')" }
    $log = Get-Content -LiteralPath (Join-Path $run.H 'logs\app.log') -Raw -ErrorAction SilentlyContinue
    if ("$log" -match 'chat\.get') { 'app.log shows chat.get' }
}

Test-E2e 'T-P1.6-46' 'with resume set to wait, Enter in an empty composer resumes a cut-off chat' @(
    (New-Reply @((New-Chunk @(Text 'a') $null), @{ hang = $true }))
) @{ Config = "[tasks]`nresume_after_restart = false`n" } {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'go'
    Wait-Until $run 20 'a shows' { (Get-Rows $run) -contains 'a' }
    Get-AppProcesses $run 'svapna-daemon' | Stop-Process -Force
    [System.IO.File]::WriteAllText((Join-Path $run.H 'standin-script.json'), (Get-Json @((Say 'resumed'))))
    Wait-Until $run 20 'the died card shows' { (Exec $run 'return document.querySelector("[role=dialog]")?.getAttribute("aria-label") ?? ""') -eq "svapna's daemon stopped" }
    Exec $run 'document.querySelector("[role=dialog] .actions button").click(); return true' | Out-Null
    Wait-Until $run 20 'the placeholder asks for Enter' { (Exec $run 'return document.querySelector("textarea[aria-label=Message]")?.placeholder') -eq 'Press Enter to resume' }
    Start-Sleep -Seconds 5
    if ((Get-Rows $run) -contains 'resumed') { 'the chat resumed by itself' }
    Send-Keys $run 'textarea[aria-label=Message]' $enterKey
    Wait-Until $run 20 'the resumed answer shows' { (Get-Rows $run) -contains 'resumed' }
}

Test-E2e 'T-P1.6-49' 'status line: connection, version, usage after a call, data-folder badge, config warning' @(
    (Say 'ok')
) @{ Config = "[agent]`nlayer1_retries = 99`n" } {
    param($run)
    $bar = Exec $run 'return document.querySelector(".statusbar").textContent'
    if ($bar -notmatch 'Connected') { "status line: $bar" }
    if ($bar -notmatch '0 calls') { "no zero usage before a call: $bar" }
    if ($bar -notmatch [regex]::Escape($run.H)) { 'no data-folder badge naming the temp home' }
    if ($bar -notmatch 'agent\.layer1_retries') { 'no config warning naming agent.layer1_retries' }
    New-ChatOnFolder $run
    Send-Message $run 'hi'
    Wait-Until $run 20 'the usage updates' { (Exec $run 'return document.querySelector(".statusbar").textContent') -match '1 calls? . 40 in \(0 cached\) . 3 out' }
}

Test-E2e 'T-P1.6-57' 'two messages queued mid-answer reach the model at the tool boundary and show as user rows' @(
    (New-Reply @((New-Chunk @(Text 'Looking.') $null), (Gate 'g1'), (New-Chunk @(Call 'list' @{}) $null), (New-Chunk @() 'STOP'))),
    (Say 'Done.')
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'hi'
    Wait-Until $run 20 'Looking shows' { (Get-Rows $run) -contains 'Looking.' }
    Send-Message $run 'first'
    Wait-Until $run 10 'one queued row' { (Exec $run 'return document.querySelectorAll(".queued li").length') -eq 1 }
    Send-Message $run 'second'
    Wait-Until $run 10 'two queued rows' { (Exec $run 'return document.querySelectorAll(".queued li").length') -eq 2 }
    if ((Exec $run 'return document.querySelector("textarea[aria-label=Message]").value') -ne '') { 'the draft was not cleared after queueing' }
    Open-Gate $run 'g1'
    Wait-Until $run 20 'Done shows' { (Get-Rows $run) -contains 'Done.' }
    $rows = @(Get-Rows $run)
    $i1 = [array]::IndexOf($rows, 'first'); $i2 = [array]::IndexOf($rows, 'second'); $id = [array]::IndexOf($rows, 'Done.')
    if (-not ($i1 -gt 1 -and $i2 -eq $i1 + 1 -and $id -gt $i2)) { "rows: $($rows -join ' | ')" }
    $users = @(Read-Records $run | Where-Object { $_.type -eq 'userMessage' })
    if ($users.Count -ne 3 -or -not $users[1].PSObject.Properties['queueId'] -or -not $users[2].PSObject.Properties['queueId']) { 'the queued messages are not two userMessage records with queue ids' }
    if ((Exec $run 'return document.querySelectorAll(".queued li").length') -ne 0) { 'queued rows remain' }
}

Test-E2e 'T-P1.6-64' 'a long paste through the real clipboard shows as a chip and is stored as one pasted span (with T-P1.6-11)' @(
    (Say 'ok')
) @{} {
    param($run)
    New-ChatOnFolder $run
    $long = (1..12 | ForEach-Object { "L$_" }) -join "`n"
    try {
        Send-Keys $run 'textarea[aria-label=Message]' 'see '
        Set-TestClipboard $long
        Send-Keys $run 'textarea[aria-label=Message]' ($ctrl + 'v' + $nul)
        Start-Sleep -Milliseconds 500
        Send-Keys $run 'textarea[aria-label=Message]' ' thanks'
        $value = Exec $run 'return document.querySelector("textarea[aria-label=Message]").value'
        if ($value -ne 'see [Pasted text #1 +12 lines] thanks') { "composer shows '$value' (a real Ctrl+V may not reach WebView2 through WebDriver)" }
        else {
            Send-Keys $run 'textarea[aria-label=Message]' $enterKey
            Wait-Until $run 20 'ok shows' { (Get-Rows $run) -contains 'ok' }
            $u = @(Read-Records $run | Where-Object { $_.type -eq 'userMessage' })[0]
            $sp = @($u.spans)
            if ($sp.Count -ne 3 -or $sp[1].origin -ne 'pasted' -or ($sp[1].text -replace "`r", '') -ne $long -or $sp[0].origin -ne 'typed' -or $sp[2].origin -ne 'typed') { "stored spans: $(Get-Json $u.spans)" }
        }
    }
    finally { Restore-Clipboard }
}

function Test-PickerOpens([int]$Seconds) {
    $root = [System.Windows.Automation.AutomationElement]::RootElement
    $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Pick a folder for the chat')
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        if ($null -ne $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)) { return $true }
        Start-Sleep -Milliseconds 250
    }
    return $false
}

function Get-ChatCount($Run) { [int](Exec $Run 'return document.querySelectorAll(".chat-row").length') }

$closesCopy = 'so it will close when the app closes'

Test-E2e 'T-P1.6-193' 'a daemon the app starts under tauri-driver (breakaway refused) shows the notice and logs it' @() @{} {
    param($run)
    Wait-Until $run 10 'the notice shows' { "$(Exec $run 'return document.querySelector(".statusbar").textContent')".Contains($closesCopy) }
    $log = Get-Content -LiteralPath (Join-Path $run.H 'logs\app.log') -Raw -ErrorAction SilentlyContinue
    if ("$log" -notmatch 'will close with the app') { 'app.log has no line saying the daemon will close with the app' }
    Stop-App $run
    Start-Sleep -Seconds 2
    if (@(Get-AppProcesses $run 'svapna-daemon').Count -ne 0) { 'the notice showed, yet the app-started daemon outlived the window' }
}

Test-E2e 'T-P1.6-193 (control)' 'a daemon started outside the driver job shows no breakaway notice' @() @{ OwnDaemon = $true } {
    param($run)
    Start-Sleep -Seconds 1
    if ("$(Exec $run 'return document.querySelector(".statusbar").textContent')".Contains($closesCopy)) { 'the breakaway notice shows for a daemon the app did not start' }
    $log = Get-Content -LiteralPath (Join-Path $run.H 'logs\app.log') -Raw -ErrorAction SilentlyContinue
    if ("$log" -match 'will close with the app') { 'app.log says the daemon will close with the app' }
}

Test-E2e 'T-P1.6-202' 'header +, row + and Ctrl+Shift+N each start a chat in the same folder with no picker' @(
    (Say 'one'), (Say 'two'), (Say 'three'), (Say 'four')
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'a'
    Wait-Until $run 20 'one shows' { (Get-Rows $run) -contains 'one' }
    $steps = @(
        @('header +', 'document.querySelector(".chat-header button.new-here").click(); return true', 'two'),
        @('row +', 'document.querySelector(".chat-item:not(:has(.chat-row.open)) button.new-here").click(); return true', 'three'),
        @('Ctrl+Shift+N', 'window.dispatchEvent(new KeyboardEvent("keydown", { key: "N", ctrlKey: true, shiftKey: true, bubbles: true })); return true', 'four')
    )
    $n = 1
    foreach ($s in $steps) {
        $name = $s[0]
        Exec $run $s[1] | Out-Null
        if (Test-PickerOpens 3) { "$name opened the folder picker"; Select-Folder $run.F; continue }
        $n += 1
        try { Wait-Until $run 20 "$name opens chat $n" { (Get-ChatCount $run) -eq $n -and @(Get-Rows $run).Count -eq 0 } }
        catch { "$name did not open a new empty chat: $($_.Exception.Message)"; continue }
        if ((Exec $run 'return document.querySelector("[role=dialog]") === null') -ne $true) { "$name showed a card" }
        Send-Message $run 'next'
        Wait-Until $run 20 "$($s[2]) shows" { (Get-Rows $run) -contains $s[2] }
    }
    $folders = @(Exec $run 'return [...document.querySelectorAll(".chat-row .chat-folder")].map(e => e.textContent)')
    if ($folders.Count -ne 4 -or @($folders | Select-Object -Unique).Count -ne 1) { "sidebar folders: $($folders -join ' | ')" }
    $metas = @(Get-ChildItem -LiteralPath (Join-Path $run.H 'chats') -Directory | ForEach-Object { Get-Content -LiteralPath (Join-Path $_.FullName 'meta.json') -Raw | ConvertFrom-Json })
    if ($metas.Count -ne 4) { "$($metas.Count) chats in the home, expected 4" }
    if (@($metas | ForEach-Object { $_.folder } | Select-Object -Unique).Count -ne 1) { "chat folders differ: $(($metas | ForEach-Object { $_.folder }) -join ' | ')" }
    if (@($metas | ForEach-Object { $_.projectId } | Select-Object -Unique).Count -ne 1) { 'the chats are in different projects' }
}

$leftAfter = @(Get-ChildItem -LiteralPath $script:tempRoot -Filter 'svapna-e2e-*' -Force -ErrorAction SilentlyContinue | Where-Object { $script:leftBefore -notcontains $_.Name } | ForEach-Object { $_.FullName })
if ($leftAfter.Count -gt 0) {
    $script:failed += 1
    $script:results.Add("FAIL T-P1.6-204 the run left temp folders behind: $($leftAfter -join ', ')")
}
elseif ($script:results.Count -gt 0) { $script:results.Add('PASS T-P1.6-204 no run left a temp folder behind') }

Write-Host ''
$script:results | ForEach-Object { Write-Host $_ }
if ($script:failed -gt 0) { Write-Host "p1.6-e2e: $script:failed failed."; exit 1 }
Write-Host 'p1.6-e2e: all passed.'
exit 0
