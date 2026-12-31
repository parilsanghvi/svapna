# The end-to-end helpers: the test-seam app, the scripted stand-in daemon and the WebDriver calls. The script that loads it sets $AppExe, $StandIn, $TauriDriver and $EdgeDriver.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$script:wd = 'http://127.0.0.1:4444'
$script:tempRoot = [System.IO.Path]::GetTempPath()

# One real-app script at a time on a PC: they share the driver's port. Windows frees the name when the script ends, however it ends.
$script:turn = New-Object System.Threading.Mutex($false, 'Local\svapna-e2e')
try { if (-not $script:turn.WaitOne(0)) { Write-Host 'e2e: waiting for another real-app script to end.'; [void]$script:turn.WaitOne() } } catch [System.Threading.AbandonedMutexException] { }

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

function New-Run([string]$Label, [object[]]$Script = @(), [string]$Config = '', [switch]$NoKey, [string]$Folder = "chat-$Label") {
    $base = Join-Path $script:tempRoot ("svapna-e2e-$Label-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $run = @{
        Label = $Label; Base = $base
        T = Join-Path $base 'app'; H = Join-Path $base 'home'; W = Join-Path $base 'webview'; F = Join-Path $base $Folder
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

function Test-PortTaken([int]$Port) { @([System.Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object { $_.Port -eq $Port }).Count -gt 0 }

# Every file under the folders that holds the text in UTF-8 or UTF-16; one that can't be read counts too (EL12).
function Find-Text([string[]]$Folders, [string]$Text) {
    # Latin-1 keeps one letter for each byte, so the text is found from any byte on.
    $latin = [System.Text.Encoding]::GetEncoding(28591)
    $forms = @([System.Text.Encoding]::UTF8, [System.Text.Encoding]::Unicode | ForEach-Object { $latin.GetString($_.GetBytes($Text)) })
    foreach ($dir in $Folders) {
        foreach ($f in @(Get-ChildItem -LiteralPath $dir -Recurse -File -Force -ErrorAction SilentlyContinue)) {
            try { $bytes = [System.IO.File]::ReadAllBytes($f.FullName) } catch { "couldn't read $($f.FullName)"; continue }
            $all = $latin.GetString($bytes)
            if (@($forms | Where-Object { $all.Contains($_) }).Count -gt 0) { "is in $($f.FullName)" }
        }
    }
}

function Start-Run($Run) {
    if (Test-PortTaken 4444) { throw 'something else listens on port 4444, so the driver was not started' }
    $env:SVAPNA_HOME = $Run.H
    $env:SVAPNA_TEST_CLONES = Join-Path $Run.Base 'svwt'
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
    $opened = Get-Date
    try { Wait-Until $Run 90 'the window is connected' { (Exec $Run 'return document.querySelector(".statusbar .conn.connected") !== null') -eq $true } } catch { Show-Start $Run 'never connected'; throw }
    $took = [math]::Round(((Get-Date) - $opened).TotalSeconds, 1)
    if ($took -gt 15) { Show-Start $Run "connected after $took s" }
    Exec $Run 'window.__errs = []; const ce = console.error; console.error = (...a) => { window.__errs.push("console " + a.map(x => String(x && (x.stack || x))).join(" ").slice(0, 600)); ce(...a); }; window.addEventListener("error", e => window.__errs.push(String(e.message) + " " + (e.error && e.error.stack))); window.addEventListener("unhandledrejection", e => window.__errs.push("rejection " + String(e.reason && (e.reason.stack || e.reason.message || JSON.stringify(e.reason))))); return true' | Out-Null
}

function Stop-App($Run) {
    if ($Run.Session) { try { Invoke-Wd DELETE "/session/$($Run.Session)" | Out-Null } catch { Write-Verbose 'session already gone' } }
    $Run.Session = $null
    if ($Run.Driver) {
        $native = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgedriver.exe' AND ParentProcessId = $($Run.Driver.Id)" -ErrorAction SilentlyContinue)
        try { Stop-Process -Id $Run.Driver.Id -Force -ErrorAction Stop } catch { Write-Verbose 'driver already gone' }
        $native | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    }
    $Run.Driver = $null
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
    @(Get-Process -Name $Name -ErrorAction SilentlyContinue | Where-Object { "$($_.Path)".StartsWith($Run.T, [System.StringComparison]::OrdinalIgnoreCase) })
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
    $began = Get-Date
    $checks = 0; $longest = 0.0; $said = 'none'
    # The driver answers only once the page has loaded, so one check can outlast the wait: the last one always starts after it.
    do {
        $at = Get-Date
        $late = ($at - $began).TotalSeconds -ge $Seconds
        $ok = $false
        try { $ok = [bool](& $Cond) } catch { $said = $_.Exception.Message }
        if ($ok) { return }
        $checks++
        $longest = [math]::Max($longest, ((Get-Date) - $at).TotalSeconds)
        if (-not $late) { Start-Sleep -Milliseconds 250 }
    } until ($late)
    throw "timed out after $Seconds s waiting until $What ($checks checks in $([math]::Round(((Get-Date) - $began).TotalSeconds, 1)) s, the longest $([math]::Round($longest, 1)) s, the last error: $said)"
}

# A slow or failed start prints the app's own times: its log goes with the run's folder.
function Show-Start($Run, [string]$Why) {
    Write-Host "     - the start of $($Run.Label): $Why"
    Get-Content -LiteralPath (Join-Path $Run.H 'logs\app.log') -TotalCount 15 -Encoding UTF8 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "       app.log: $_" }
}

# Each row's text without its time, its date and its Copy button (UI-1 CB2, UI-2 TM2).
function Get-Rows($Run) { @(Exec $Run 'return Array.from(document.querySelectorAll(".row-slot")).map(e => { const c = e.cloneNode(true); c.querySelectorAll("time, button.copy").forEach(x => x.remove()); return c.textContent.trim(); })') }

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

# Starts the run's daemon by itself and gives it one line on its standard input, which no environment and no command line holds.
function Start-DaemonWithInput($Run, [hashtable]$More, [string]$Line) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo (Join-Path $Run.T 'svapna-daemon.exe')
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardInput = $true
    $set = @{ SVAPNA_HOME = $Run.H; SVAPNA_TEST_CLONES = (Join-Path $Run.Base 'svwt'); SVAPNA_TEST_DAEMON_ROLE = 'scripted' } + $More
    foreach ($name in $set.Keys) { $psi.EnvironmentVariables[$name] = $set[$name] }
    $p = [System.Diagnostics.Process]::Start($psi)
    $p.StandardInput.WriteLine($Line)
    $p.StandardInput.Close()
    Start-Sleep -Seconds 2
    $p
}

function Send-Message($Run, [string]$Text) {
    Send-Keys $Run 'textarea[aria-label=Message]' $Text
    Send-Keys $Run 'textarea[aria-label=Message]' ([string][char]0xE007)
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
