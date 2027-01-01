# P1.6 E2E tests, on demand and daily on GitHub (p1.6-app-tests.md; P1.0 C16, C17, C20; end look EL17): test-seam app with the crash stand-in daemon, so nothing touches the network, Credential Manager or real home.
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
. (Join-Path $PSScriptRoot 'e2e-lib.ps1')

$Only = @($Only | ForEach-Object { $_ -split "," } | Where-Object { $_ })
foreach ($exe in @($AppExe, $StandIn, $TauriDriver, $EdgeDriver)) { if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { Write-Host "p1.6-e2e: no file at '$exe'."; exit 2 } }
$script:results = New-Object System.Collections.Generic.List[string]
$script:failed = 0
# P1.6 F4: every run's app copy, home, WebView2 data and chat folder live under one new temp folder that the run removes.
$script:leftBefore = @(Get-ChildItem -LiteralPath $script:tempRoot -Filter 'svapna-e2e-*' -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
$canaryKey = 'AI' + 'zaE2eCanaryKey-P16-5c1d9e7a3b2f4a6c8e0d1b3f5a7c9e2d'

function Get-CardTitle($Run) { Exec $Run 'return document.querySelector("[role=dialog] h2")?.textContent' }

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
    if (($rows -join '|') -cne 'hi|Looking.|Listed 1 folder|Done.') { "rows: $($rows -join ' | ')" }
    $side = Exec $run 'return [".group-name", ".chat-row .chat-title", ".chat-row .state"].map(c => [...document.querySelectorAll(c)].map(e => e.textContent).join()).join("|")'
    if ($side -cne "$(Split-Path -Leaf $run.F)|hi|") { "sidebar group, title and state: $side" }
    if ((Exec $run 'return document.querySelector(".row.model strong")?.textContent') -ne 'Done') { 'Done is not bold' }
    $records = Read-Records $run
    $result = $records | Where-Object { $_.type -eq 'toolResult' } | Select-Object -First 1
    $user = $records | Where-Object { $_.type -eq 'userMessage' } | Select-Object -First 1
    if ($user.author -ne 'user' -or @($user.spans).Count -ne 1 -or $user.spans[0].text -ne 'hi' -or $user.spans[0].origin -ne 'typed') { "userMessage: $(Get-Json $user)" }
    Click-El $run '.tool-group button.fold'
    Wait-Until $run 10 'the fold shows its tool line' { (Exec $run 'return document.querySelectorAll(".row.tool").length') -eq 1 }
    $rows = Get-Rows $run
    if (@($rows | Where-Object { $_ -ceq $result.display }).Count -ne 1) { "no single tool line '$($result.display)': $($rows -join ' | ')" }
    Click-El $run '.row.tool button.fold'
    Wait-Until $run 10 'the result shows' { (Exec $run 'return document.querySelectorAll(".tool-detail pre").length') -eq 2 -and (Exec $run 'return document.querySelectorAll(".tool-detail pre")[1].textContent !== "Loading\u2026"') -eq $true }
    $shown = Exec $run 'return document.querySelectorAll(".tool-detail pre")[1].textContent'
    $copy = if ($null -ne $result.modelCopy.PSObject.Properties['output']) { "$($result.modelCopy.output)" } else { Get-Json $result.modelCopy }
    if ($shown.Trim() -ne $copy.Trim()) { "expanded result differs from the stored modelCopy" }
    Click-El $run '.row.tool button.fold'; Click-El $run '.row.tool button.fold'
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
    Wait-Until $run 16 'the died card shows' { (Get-CardTitle $run) -ceq "svapna's daemon stopped" }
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
    Wait-Until $run 10 'the key card shows' { (Get-CardTitle $run) -ceq 'Your API key' }
    Exec $run 'document.querySelector("[role=dialog] button[type=button]").click(); return true' | Out-Null
    New-ChatOnFolder $run
    Send-Message $run 'hi'
    Wait-Until $run 20 'the key card shows again' { (Get-CardTitle $run) -ceq 'Your API key' }
    Send-Keys $run '[role=dialog] input[type=password]' $canaryKey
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
    Find-Text @($run.H, $run.T, $run.W, (Join-Path $env:LOCALAPPDATA 'io.github.parilsanghvi.svapna')) $canaryKey | ForEach-Object { "the key: $_" }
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
    Wait-Until $run 180 'the long answer ends' { (Get-Rows $run)[-1] -ceq 'end' -and (Exec $run 'return document.querySelector("button.send") !== null') -eq $true }
    foreach ($top in @(0, 5000, 12000)) {
        $n = Exec $run "const r = document.querySelector('.rows'); r.scrollTop = $top; r.dispatchEvent(new Event('scroll')); return document.querySelectorAll('.row-slot').length"
        Start-Sleep -Milliseconds 300
        $n = Exec $run 'return document.querySelectorAll(".row-slot").length'
        if ($n -gt 60) { "$n rows mounted at scrollTop $top" }
        if ($top -eq 0) { $first = Get-Rows $run; if (($first[0..1] -join '|') -cne 'hi|t1') { "the first rows are '$($first[0..1] -join "', '")', not 'hi', 't1'" } }
    }
    # A blinking caret alone costs WebView2 about 0.3 s of CPU in 30 s, which is not the app's.
    Exec $run 'document.activeElement.blur(); return true' | Out-Null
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
    Wait-Until $run 20 'the died card shows' { (Get-CardTitle $run) -ceq "svapna's daemon stopped" }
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

Test-E2e 'T-P1.6-202' 'header +, group +, row menu and Ctrl+Shift+N each start a chat in the same folder with no picker' @(
    (Say 'one'), (Say 'two'), (Say 'three'), (Say 'four'), (Say 'five')
) @{} {
    param($run)
    New-ChatOnFolder $run
    Send-Message $run 'a'
    Wait-Until $run 20 'one shows' { (Get-Rows $run) -contains 'one' }
    $steps = @(
        @('header +', 'document.querySelector(".chat-header button.new-here").click(); return true', 'two'),
        @('group +', 'document.querySelector(".group-head button.new-here").click(); return true', 'three'),
        @('row menu', 'document.querySelector(".chat-item:not(.open) .row-more").click(); return new Promise(r => setTimeout(() => { [...document.querySelectorAll(".row-menu [role=menuitem]")].find(b => b.textContent === "New chat in this folder").click(); r(true); }, 300))', 'four'),
        @('Ctrl+Shift+N', 'window.dispatchEvent(new KeyboardEvent("keydown", { key: "N", ctrlKey: true, shiftKey: true, bubbles: true })); return true', 'five')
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
    $side = Exec $run 'return [".group-name", ".chat-row .chat-title", ".chat-where"].map(c => [...document.querySelectorAll(c)].map(e => e.textContent).join()).join("|")'
    if ($side -cne "$(Split-Path -Leaf $run.F)|next,next,next,next,a|") { "sidebar group, titles and other folders: $side" }
    $metas = @(Get-ChildItem -LiteralPath (Join-Path $run.H 'chats') -Directory | ForEach-Object { Get-Content -LiteralPath (Join-Path $_.FullName 'meta.json') -Raw | ConvertFrom-Json })
    if ($metas.Count -ne 5) { "$($metas.Count) chats in the home, expected 5" }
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
