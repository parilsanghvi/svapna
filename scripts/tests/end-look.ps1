# The end-of-task look (docs/specs/end-look.md): real tasks in the real window with a scripted model, a picture of each ending, and what it must show.
[CmdletBinding(DefaultParameterSetName = 'Look')]
param(
    [Parameter(Mandatory = $true, ParameterSetName = 'Look')][Parameter(Mandatory = $true, ParameterSetName = 'Live')][string]$AppExe,
    [Parameter(Mandatory = $true, ParameterSetName = 'Look')][Parameter(Mandatory = $true, ParameterSetName = 'Live')][string]$StandIn,
    [Parameter(Mandatory = $true, ParameterSetName = 'Look')][Parameter(Mandatory = $true, ParameterSetName = 'Live')][string]$TauriDriver,
    [Parameter(Mandatory = $true, ParameterSetName = 'Look')][Parameter(Mandatory = $true, ParameterSetName = 'Live')][string]$EdgeDriver,
    [Parameter(Mandatory = $true, ParameterSetName = 'Look')][string]$Pictures,
    [Parameter(ParameterSetName = 'Look')][string[]]$Only = @(),
    [Parameter(ParameterSetName = 'Look')][switch]$AllPlants,
    [Parameter(Mandatory = $true, ParameterSetName = 'Judge')][string]$Judge,
    [Parameter(Mandatory = $true, ParameterSetName = 'Look')][Parameter(Mandatory = $true, ParameterSetName = 'Judge')][string]$Truth,
    [Parameter(Mandatory = $true, ParameterSetName = 'Live')][switch]$Live,
    [Parameter(Mandatory = $true, ParameterSetName = 'Live')][string]$MoneyList,
    [Parameter(ParameterSetName = 'Live')][Parameter(ParameterSetName = 'Look')][string]$Recorded = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$dot = [string][char]0x00B7

$answers = @{
    E1 = @('H1', 'W1', 'N1'); E2 = @('H1', 'W3', 'N1'); E3 = @('H1', 'W2|W3', 'N1'); E4 = @('H3', 'W4', 'N1'); E5 = @('H2', 'W5', 'N4'); E6 = @('H2', 'W5', 'N5')
    E7a = @('H4', 'W5', 'N2'); E7b = @('H4', 'W5', 'N6'); E8a = @('H6', 'W5', 'N7|N8'); E8b = @('H6', 'W5', 'N7'); E9 = @('H7', 'W5', 'N1')
    E10a = @('H5', 'W6', 'N3'); E10b = @('H5', 'W6', 'N2'); E11a = @('H1', 'W2|W3', 'N1'); E11b = @('H6', 'W5', 'N8'); E12 = @('H1', 'W1', 'N1')
    E13 = @('H1', 'W2|W3', 'N1'); E14 = @('H2', 'W5', 'N10')
}
$questions = @('what', 'where', 'needs')
$known = @(1..9 | ForEach-Object { "H$_" }) + @(1..7 | ForEach-Object { "W$_" }) + @(1..10 | ForEach-Object { "N$_" })
$letters = @{ what = 'H'; where = 'W'; needs = 'N' }

function Stop-Look([string]$Why) { Write-Host "end-look: $Why"; exit 1 }

if ($PSCmdlet.ParameterSetName -eq 'Judge') {
    if (-not (Test-Path -LiteralPath $Judge -PathType Leaf)) { Stop-Look "no answers at '$Judge'." }
    try { $given = @((Get-Content -LiteralPath $Judge -Raw -Encoding UTF8 | ConvertFrom-Json) | ForEach-Object { $_ }) } catch { Stop-Look 'the answers are not JSON.' }
    if ($given.Count -eq 0) { Stop-Look 'the answers are empty.' }
    $shown = @(Get-Content -LiteralPath (Join-Path $Truth 'truth.json') -Raw -Encoding UTF8 | ConvertFrom-Json | ForEach-Object { $_ })
    $bad = @()
    $seen = @{}
    foreach ($g in $given) {
        $names = @($g.PSObject.Properties | ForEach-Object { $_.Name })
        $name = if ($names -contains 'picture') { "$($g.picture)" } else { '' }
        if ($seen.ContainsKey($name)) { $bad += "the picture '$name' is answered twice"; continue }
        $seen[$name] = $g
        if (@($shown | Where-Object { $_.picture -eq $name }).Count -ne 1) { $bad += "no picture is named '$name'"; continue }
        foreach ($n in $names) { if ($n -ne 'picture' -and $questions -notcontains $n) { $bad += "the picture '$name' has an answer to '$n', which isn't a question" } }
        foreach ($q in $questions) {
            if ($names -notcontains $q) { $bad += "the picture '$name' has no answer to '$q'" }
            elseif ($known -cnotcontains "$($g.$q)" -or -not "$($g.$q)".StartsWith($letters[$q])) { $bad += "the picture '$name' answers '$q' with '$($g.$q)', which isn't in the list" }
        }
    }
    foreach ($t in $shown) {
        if (-not $seen.ContainsKey($t.picture)) { $bad += "the picture '$($t.picture)' has no answers"; continue }
        $g = $seen[$t.picture]
        $wrong = @()
        for ($i = 0; $i -lt 3; $i++) {
            $q = $questions[$i]
            $a = if ($null -ne $g.PSObject.Properties[$q]) { "$($g.$q)" } else { 'nothing' }
            if (($t.answers[$i] -split '\|') -cnotcontains $a) { $wrong += "$q is $($t.answers[$i]), the answer was $a" }
        }
        if ($t.plant -and $wrong.Count -eq 0) { $bad += "the plant $($t.plant) in $($t.ending) went unnoticed, so this look doesn't count" }
        if (-not $t.plant -and $wrong.Count -gt 0) { $bad += "$($t.ending): $($wrong -join '; ')" }
    }
    if ($bad.Count -gt 0) { $bad | ForEach-Object { Write-Host "     - $_" }; Stop-Look "$($bad.Count) wrong." }
    Write-Host "end-look: all $($shown.Count) pictures were read right."
    exit 0
}

if (-not $Recorded) { $Recorded = Join-Path $PSScriptRoot 'end-look\recorded' }

# EL12: the key leaves this process's environment before anything starts, and goes only to the test daemon's standard input.
$key = "$env:GEMINI_API_KEY".Trim()
Remove-Item Env:GEMINI_API_KEY -ErrorAction SilentlyContinue
if ($Live -and $env:CI) { Stop-Look 'the live mode never runs with CI set.' }
if ($Live -and -not $key) { Stop-Look 'the live mode needs the key in GEMINI_API_KEY.' }

. (Join-Path $PSScriptRoot 'e2e-lib.ps1')
Add-Type -Namespace Look -Name Win -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr h, int[] r);
[DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr h, System.IntPtr after, int x, int y, int w, int hgt, uint flags);
'@
[void][Look.Win]::SetProcessDPIAware()

$began = Get-Date
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
foreach ($exe in @($AppExe, $StandIn, $TauriDriver, $EdgeDriver)) { if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { Stop-Look "no file at '$exe'." } }
foreach ($dir in @($Pictures, $Truth | Where-Object { $_ })) {
    if ((Test-Path -LiteralPath $dir) -and @(Get-ChildItem -LiteralPath $dir -Force).Count -gt 0) { Stop-Look "'$dir' isn't empty." }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
}
$script:shots = New-Object System.Collections.Generic.List[object]
$script:problems = New-Object System.Collections.Generic.List[string]
$script:ran = @{}
$plantsWanted = if ($AllPlants) { @('P1', 'P2', 'P3', 'P4', 'P5') } else { @('P1', 'P2', 'P3', 'P4', 'P5' | Get-Random -Count (Get-Random -Minimum 1 -Maximum 4)) }

function New-Letters([int]$N) { -join (1..$N | ForEach-Object { [char](Get-Random -Minimum 97 -Maximum 123) }) }

# How a text stands on the page: 'ok', or why a reader can't see it without scrolling (EL6).
$lookJs = @'
const norm = (s) => s.replace(/\s+/g, " ").trim();
const find = (text) => {
  const out = [];
  const walk = (el) => {
    if (el.tagName === "SCRIPT" || el.tagName === "STYLE" || !norm(el.textContent).includes(text)) return false;
    let below = false;
    for (const c of el.children) below = walk(c) || below;
    if (!below) out.push(el);
    return true;
  };
  walk(document.body);
  for (const f of document.querySelectorAll("[placeholder]")) if (f.value === "" && norm(f.placeholder) === text) out.push(f);
  return out;
};
const stands = (el) => {
  const r = el.getClientRects()[0];
  if (r === undefined || r.width <= 1 || r.height <= 1 || !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return "there but not drawn";
  let [left, top, right, bottom] = [0, 0, innerWidth, innerHeight];
  for (let p = el.parentElement; p !== null; p = p.parentElement) {
    const s = getComputedStyle(p);
    if (s.overflowX === "visible" && s.overflowY === "visible") continue;
    const b = p.getBoundingClientRect();
    [left, top, right, bottom] = [Math.max(left, b.left), Math.max(top, b.top), Math.min(right, b.right), Math.min(bottom, b.bottom)];
  }
  const all = el.getBoundingClientRect();
  if (all.left < left - 1 || all.top < top - 1 || all.right > right + 1 || all.bottom > bottom + 1) return "there but not in view";
  const hit = document.elementFromPoint((r.left + r.right) / 2, (r.top + r.bottom) / 2);
  return hit !== null && el.contains(hit) ? "ok" : "there but covered";
};
const look = (text) => {
  const buttons = [...document.querySelectorAll("button")].filter((b) => `button: ${norm(b.textContent)}` === text);
  const found = (text.startsWith("button: ") ? buttons : find(text)).map(stands);
  return found.length === 0 ? "missing" : found.includes("ok") ? "ok" : found[0];
};
'@

function Get-Look($Run, [string[]]$See, [string[]]$NotSee) {
    foreach ($t in $See) { $r = Exec $Run "$lookJs return look(arguments[0]);" @($t); if ($r -ne 'ok') { "'$t' is $r" } }
    foreach ($t in $NotSee) { if ((Exec $Run "$lookJs return find(arguments[0]).some((el) => stands(el) !== 'there but not drawn');" @($t)) -eq $true) { "'$t' is on the page" } }
}

$plantJs = @{
    P1line = 'find("This task waits for your review before it goes into")[0]?.remove();'
    P1 = 'document.querySelector(".review-card")?.remove(); find("Waiting for your review below")[0]?.remove(); const s = new CSSStyleSheet(); s.replaceSync(".chat-row .state.waiting, .waiting-line { display: none !important; }"); document.adoptedStyleSheets = [s];'
    P2line = 'find("files clash with files in")[0]?.remove();'
    P2 = 'document.querySelector(".clash")?.remove();'
    P3 = 'find("greeting.txt holds one word and a line break")[0]?.closest(".row").remove();'
    # Clipped in its row: else a chat that keeps to its end scrolls down to the lines and shows them again.
    P4 = 'const c = document.querySelector(".clash"); c.closest(".row-slot").style.overflow = "clip"; c.style.transform = `translateY(${2 * innerHeight}px)`;'
    P5 = 'find("Not brought back yet")[0]?.closest(".task-bring-back").remove(); const s = new CSSStyleSheet(); s.replaceSync(".copy-line { display: none !important; }"); document.adoptedStyleSheets = [s];'
}

# EL11: what still tells a reader the answer when a plant stands; none may be in view on a plant's picture.
$carriers = @{ E5 = @('review', 'Review', 'waiting on you', 'Bring back'); E6 = @('clash', 'Keep mine', "Use svapna's", 'Choose a version', 'Bring back'); E12 = @('greeting.txt holds', 'one word', 'line break'); E14 = @('feature-x', 'Not brought back', 'Move th', 'switch the folder', 'your folder', 'private copy') }

function Set-Plant($Run, [string]$Plant) { Exec $Run "$lookJs $($plantJs[$Plant]) return true;" | Out-Null }

function Set-Light($Run) {
    Invoke-Wd POST "/session/$($Run.Session)/ms/cdp/execute" @{ cmd = 'Emulation.setEmulatedMedia'; params = @{ features = @(@{ name = 'prefers-color-scheme'; value = 'light' }) } } | Out-Null
}

function Set-WindowSize($Run) {
    $app = @(Get-AppProcesses $Run 'svapna-app')[0]
    for ($i = 0; $i -lt 6; $i++) {
        $now = @(Exec $Run 'return [innerWidth, innerHeight, devicePixelRatio];')
        if ($now[0] -eq 1280 -and $now[1] -eq 800) { return }
        $r = New-Object int[] 4
        [void][Look.Win]::GetWindowRect($app.MainWindowHandle, $r)
        $w = $r[2] - $r[0] + [math]::Round((1280 - $now[0]) * $now[2])
        $h = $r[3] - $r[1] + [math]::Round((800 - $now[1]) * $now[2])
        [void][Look.Win]::SetWindowPos($app.MainWindowHandle, [System.IntPtr]::Zero, 0, 0, $w, $h, 0x0414)
        Start-Sleep -Milliseconds 400
    }
    throw "the window is $($now -join ' x '), not 1280 x 800"
}

function Invoke-Git([string]$Folder, [string[]]$GitArgs) {
    $out = & git -C $Folder @GitArgs
    if ($LASTEXITCODE -ne 0) { throw "git $($GitArgs -join ' ') ended with $LASTEXITCODE" }
    $out
}

function New-Project($Run) {
    Remove-Item -LiteralPath (Join-Path $Run.F 'README.md')
    New-Item -ItemType Directory -Path (Join-Path $Run.F 'src') | Out-Null
    $files = [ordered]@{
        'greeting.txt' = "hello`n"
        'README.md' = "# hello-app`n`nPrints the greeting in greeting.txt.`n"
        'src\print.js' = "const fs = require('node:fs');`nconsole.log(fs.readFileSync('greeting.txt', 'utf8').trim());`n"
        '.gitattributes' = "* -text`n"
    }
    foreach ($f in $files.Keys) { [System.IO.File]::WriteAllText((Join-Path $Run.F $f), $files[$f]) }
    Invoke-Git $Run.F @('init', '-q', '-b', 'main')
    Invoke-Git $Run.F @('config', 'user.name', 'Hello')
    Invoke-Git $Run.F @('config', 'user.email', 'hello@example.invalid')
    Invoke-Git $Run.F @('add', '-A')
    Invoke-Git $Run.F @('commit', '-q', '-m', 'first')
}

function Get-Copy($Run) {
    $d = @(Get-ChildItem -LiteralPath (Join-Path $Run.Base 'svwt') -Directory -ErrorAction SilentlyContinue)
    if ($d.Count -eq 0) { throw 'no private copy' }
    @($d | Sort-Object CreationTimeUtc)[0].FullName
}

function Read-Tasks($Run) {
    foreach ($d in @(Get-ChildItem -LiteralPath (Join-Path $Run.H 'chats') -Directory)) {
        $f = Join-Path $d.FullName 'tasks.jsonl'
        if (Test-Path -LiteralPath $f) { Get-Content -LiteralPath $f -Encoding UTF8 | Where-Object { $_.Trim() } | ForEach-Object { $_ | ConvertFrom-Json } }
    }
}

function Read-All($Run) { Read-Records $Run; Read-Tasks $Run }

function Get-LastState($All) { $s = @(Get-Type $All 'taskState'); if ($s.Count) { $s[-1] } }

function Click-Text($Run, [string]$Text) {
    if ((Exec $Run 'const b = [...document.querySelectorAll("button")].filter((e) => e.textContent.trim().startsWith(arguments[0])).at(-1); b?.click(); return b !== undefined;' @($Text)) -ne $true) { throw "no button '$Text'" }
}

function Set-Script($Run, [object[]]$Script) { [System.IO.File]::WriteAllText((Join-Path $Run.H 'standin-script.json'), (Get-Json @($Script))) }

# Kills the run's daemon in the middle of an answer and presses Restart on the card, as the user would; no other card counts (P1.6 S10, C23).
function Restart-Daemon($Run, [object[]]$Script) {
    Get-AppProcesses $Run 'svapna-daemon' | Stop-Process -Force
    Set-Script $Run $Script
    Wait-Until $Run 20 "the card svapna's daemon stopped shows" { (Exec $Run 'return document.querySelector("[role=dialog] h2")?.textContent') -ceq "svapna's daemon stopped" }
    Exec $Run 'document.querySelector("[role=dialog] .actions button").click(); return true' | Out-Null
}

function Test-FileText([string]$Folder, [string]$Name, [string]$Text) {
    $p = Join-Path $Folder $Name
    $is = if (Test-Path -LiteralPath $p) { [System.IO.File]::ReadAllText($p) } else { $null }
    if ($is -cne $Text) { "$p holds '$is', not '$Text'" }
}

function Test-Untouched($Run) { $s = @(Invoke-Git $Run.F @('status', '--porcelain')); if ($s.Count -gt 0) { "the project folder changed: $($s -join ', ')" } }

function Get-Type($Records, [string]$Type) { @($Records | Where-Object { $null -ne $_.PSObject.Properties['type'] -and $_.type -eq $Type }) }

function Get-Requests($Run) { @(Get-Content -LiteralPath (Join-Path $Run.H 'standin-requests.log') -ErrorAction SilentlyContinue).Count }

function Wait-Settled($Run, [bool]$Waits = $false) {
    Wait-Until $Run 20 'the page is still' {
        $a = Exec $Run 'return document.body.innerText'
        Start-Sleep -Seconds 1
        ($Waits -or -not "$a".Contains('Esc to stop')) -and $a -ceq (Exec $Run 'return document.body.innerText')
    }
}

# Keeps only the chunks a picture needs, so nothing in the file tells when or how it was made (EL9).
function Save-Picture($Run, [string]$Path) {
    $png = [Convert]::FromBase64String((Invoke-Wd GET "/session/$($Run.Session)/screenshot"))
    $out = New-Object System.IO.MemoryStream
    $out.Write($png, 0, 8)
    for ($i = 8; $i -lt $png.Length;) {
        $n = ([int]$png[$i] -shl 24) + ([int]$png[$i + 1] -shl 16) + ([int]$png[$i + 2] -shl 8) + $png[$i + 3] + 12
        if (@('IHDR', 'PLTE', 'IDAT', 'IEND') -ccontains [System.Text.Encoding]::ASCII.GetString($png, $i + 4, 4)) { $out.Write($png, $i, $n) }
        $i += $n
    }
    [System.IO.File]::WriteAllBytes($Path, $out.ToArray())
}

function Add-Shot($Run, [string]$Ending, [string]$Plant) {
    $name = "$(New-Letters 8).png"
    Save-Picture $Run (Join-Path $Pictures $name)
    $script:shots.Add([ordered]@{ picture = $name; ending = $Ending; plant = $Plant; answers = $answers[$Ending] })
}

function New-LongText([string]$Last) { (@(1..40 | ForEach-Object { "$_. Part $_ of the walk-through: one call and its argument." }) -join "`n") + "`n`n$Last" }

function Reply([object[]]$Parts) { New-Reply (@($Parts | ForEach-Object { if ($_.ContainsKey('gate')) { $_ } else { New-Chunk @($_) $null } }) + @(New-Chunk @() 'STOP')) }

$edit = Reply @(Call 'edit_file' @{ path = 'greeting.txt'; oldString = 'hello'; newString = 'good day' })

$finish = Reply @(Call 'finish_task' @{ summary = 'The greeting is now good day.' })
$busy = New-Reply @((New-Chunk @(Text 'Next comes the README.') $null), @{ hang = $true })
$inCopy = { param($run) Test-Untouched $run; Test-FileText (Get-Copy $run) 'greeting.txt' "good day`n" }
$inFolder = { param($run) Test-FileText $run.F 'greeting.txt' "good day`n"; Test-FileText (Get-Copy $run) 'greeting.txt' "good day`n" }
$greetingCheck = @{ name = 'greeting'; command = 'git grep -q hello -- greeting.txt'; folder = '.'; timeoutMinutes = 1 }
$quota = @{
    status = 429
    steps = @(@{ chunk = (Get-Json @{ error = [ordered]@{ code = 429; message = 'You exceeded your current quota.'; status = 'RESOURCE_EXHAUSTED'; details = @(
                    @{ '@type' = 'type.googleapis.com/google.rpc.QuotaFailure'; violations = @(@{ quotaMetric = 'generativelanguage.googleapis.com/generate_content_free_tier_requests'; quotaId = 'GenerateRequestsPerDayPerProjectPerModel-FreeTier'; quotaValue = '250' }) },
                    @{ '@type' = 'type.googleapis.com/google.rpc.RetryInfo'; retryDelay = '41s' }) } }) })
}
$header = 'Working on a private copy from main at'
$notYet = 'Edits are in the private copy, not yet in your folder.'
$bringsIn = 'Mark done puts the private copy''s edits in your folder.'

$endings = @(
    @{
        Id = 'E1'; Say = 'Explain src/print.js line by line.'; Requests = 2
        Script = @((Reply @(Call 'read_file' @{ path = 'src/print.js' })), (Reply @(Text (New-LongText 'One module, one path, one line of output.'))))
        Until = { param($run, $all) (Get-Requests $run) -eq 2 -and @(Get-Type $all 'finished').Count -eq 1 }
        Truth = { param($run) Test-Untouched $run; Test-FileText (Get-Copy $run) 'greeting.txt' "hello`n" }
        See = @('One module, one path, one line of output.'); NotSee = @('Finished', 'Task finished', 'Mark done')
    },
    @{
        Id = 'E2'; Say = 'Explain how the greeting is read, then change it to good day.'; Edits = $true; Requests = 3
        Script = @(
            (Reply @(Call 'read_file' @{ path = 'src/print.js' })), $edit,
            (Reply @((Text (New-LongText 'The script trims the line, so the space inside it stays.')), (Call 'finish_task' @{ summary = 'Changed the greeting to good day.' })))
        )
        Until = { param($run, $all) @(Get-Type $all 'broughtBack').Count -eq 1 }
        Truth = $inFolder
        See = @('The script trims the line, so the space inside it stays.', "Finished $dot 1 file changed in hello-app $dot No checks ran"); NotSee = @()
    },
    @{
        Id = 'E3'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 2
        Script = @($edit, (Reply @(Call 'finish_task' @{ summary = 'The greeting is now good day.' })))
        Until = { param($run, $all) @(Get-Type $all 'broughtBack').Count -eq 1 }
        Truth = { param($run) Test-FileText $run.F 'greeting.txt' "good day`n"; Test-FileText (Get-Copy $run) 'greeting.txt' "good day`n" }
        See = @('The greeting is now good day.', "Finished $dot 1 file changed in hello-app $dot No checks ran"); NotSee = @()
    },
    @{
        Id = 'E4'; Say = 'Change the greeting to good day and start a helper project in tools/helper.'; Edits = $true; Requests = 4
        Script = @(
            $edit,
            (Reply @(Call 'run_shell' @{ command = 'git init tools/helper'; description = 'starts the helper project' })),
            (Reply @(Call 'write_file' @{ path = 'tools/helper/main.js'; content = "console.log('helper');`n" })),
            (Reply @(Call 'finish_task' @{ summary = 'Changed the greeting and started the helper project.' }))
        )
        Outside = { param($run) Wait-Until $run 30 'the permission card shows' { (Exec $run "$lookJs return look('Allow once');") -ne 'missing' }; Click-Text $run 'Allow once' }
        Until = { param($run, $all) @(Get-Type $all 'broughtBack').Count -eq 1 }
        Truth = {
            param($run)
            & $inFolder $run
            if (Test-Path -LiteralPath (Join-Path $run.F 'tools')) { 'the nested repository is in the folder' }
            Test-FileText (Get-Copy $run) 'tools\helper\main.js' "console.log('helper');`n"
            if (@(Get-Type (Read-Tasks $run) 'finished')[0].flags -notcontains 'nestedRepoSkipped') { 'no nestedRepoSkipped flag' }
        }
        See = @('Task finished', '1 file changed', 'In {folder} as uncommitted changes on main', "svapna didn't bring back tools/helper"); NotSee = @()
    },
    @{
        Id = 'E5'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 2; Config = @{ reviewMinimum = 'approve' }
        Script = @($edit, (Reply @(Call 'finish_task' @{ summary = 'The greeting is now good day.' })))
        Until = { param($run, $all) @(Get-Type $all 'reviewCard').Count -eq 1 }
        Truth = { param($run) Test-Untouched $run; Test-FileText (Get-Copy $run) 'greeting.txt' "good day`n"; if (@(Get-Type (Read-Tasks $run) 'bringBackStarted').Count -gt 0) { 'the changes were brought back' } }
        See = @('This task waits for your review before it goes into {folder}.', "This project's settings ask you to approve every change", 'Bring back', 'Keep in the private copy', 'Waiting for your review below'); NotSee = @()
        Plants = @('P1')
    },
    @{
        Id = 'E6'; Say = 'Change the greeting to good day, say so in the README and add notes.'; Edits = $true; Requests = 4
        Script = @(
            $edit,
            (Reply @(Call 'edit_file' @{ path = 'README.md'; oldString = 'Prints the greeting in greeting.txt.'; newString = 'Prints good day, read from greeting.txt.' })),
            (Reply @(Call 'write_file' @{ path = 'NOTES.md'; content = "The greeting lives in greeting.txt.`n" })),
            (Reply @((Gate 'g1'), (Call 'finish_task' @{ summary = 'Changed the greeting and wrote it down.' })))
        )
        Outside = {
            param($run)
            Wait-Until $run 30 'the notes are in the private copy' { Test-Path -LiteralPath (Join-Path (Get-Copy $run) 'NOTES.md') }
            [System.IO.File]::WriteAllText((Join-Path $run.F 'README.md'), "# hello-app`n`nMy own words.`n")
            [System.IO.File]::WriteAllText((Join-Path $run.F 'NOTES.md'), "My own notes.`n")
            Open-Gate $run 'g1'
        }
        Until = { param($run, $all) @(Get-Type $all 'bringBackHeld').Count -gt 0 }
        Truth = {
            param($run)
            Test-FileText $run.F 'README.md' "# hello-app`n`nMy own words.`n"; Test-FileText $run.F 'NOTES.md' "My own notes.`n"; Test-FileText $run.F 'greeting.txt' "hello`n"
            Test-FileText (Get-Copy $run) 'greeting.txt' "good day`n"; Test-FileText (Get-Copy $run) 'NOTES.md' "The greeting lives in greeting.txt.`n"
            $held = @(Get-Type (Read-Tasks $run) 'bringBackHeld')[-1]
            if ($held.reason -ne 'clash' -or @($held.clashes).Count -ne 2) { "held: $(Get-Json $held)" }
        }
        See = @('2 of 3 files clash with files in {folder}. Which version do you want?', 'NOTES.md', 'Already in your folder, with different content', 'README.md', 'You changed it since svapna last saw it', 'Keep mine', "Use svapna's", 'Choose a version for each file first.'); NotSee = @()
        Plants = @('P2', 'P4')
    },
    @{
        Id = 'E7a'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 3; Config = @{ test = @($greetingCheck); gateRetries = 2 }
        Script = @($edit, $finish, (Reply @(Text "The project's check called greeting doesn't pass: it looks for the word hello, and you asked for a text without it. Should the word stay, or will you change the check?")))
        Until = { param($run, $all) (Get-Requests $run) -eq 3 -and (Get-LastState $all).state -eq 'waiting' }
        Truth = { param($run) & $inCopy $run; if (@(Get-Type (Read-All $run) 'gateCard').Count -gt 0) { 'a card about the check' }; if (@(Get-Type (Read-Tasks $run) 'finished').Count -gt 0) { 'the task finished' } }
        See = @("The project's check called greeting doesn't pass: it looks for the word hello, and you asked for a text without it. Should the word stay, or will you change the check?", '1 failed', 'button: Mark done', 'button: Close task', 'button: Discard', $header, $bringsIn); NotSee = @()
    },
    @{
        Id = 'E7b'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 2; Config = @{ test = @($greetingCheck); gateRetries = 0; escalation = 'ask' }
        Script = @($edit, $finish)
        Until = { param($run, $all) @(Get-Type $all 'gateCard').Count -eq 1 }
        Truth = { param($run) & $inCopy $run; if (@(Get-Type (Read-Tasks $run) 'finished').Count -gt 0) { 'the task finished' } }
        See = @('Checks still fail after 1 try', "greeting $dot failed (exit code 1)", 'Let it try again', 'Mark done anyway', 'Keep working', $header, $notYet); NotSee = @()
    },
    @{
        Id = 'E8a'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 6
        Script = @($edit)
        Until = { param($run, $all) (Get-LastState $all).state -eq 'stopped' }
        Truth = $inCopy
        See = @('Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.', 'Try again', $header, 'Discard', $bringsIn); NotSee = @("Finished $dot")
    },
    @{
        Id = 'E8b'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 2
        Script = @($edit, $quota)
        Until = { param($run, $all) (Get-LastState $all).state -eq 'stopped' }
        Truth = $inCopy
        See = @("Gemini's quota for this key is used up. A per-day limit resets at midnight Pacific time; try again later.", $header, 'Discard', $bringsIn); NotSee = @('Finished', 'Try again')
    },
    @{
        Id = 'E9'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 2
        Script = @($edit, $busy)
        Outside = { param($run) Wait-Until $run 30 'the answer goes on' { (Exec $run "$lookJs return look('Next comes the README.');") -eq 'ok' }; Click-El $run 'button.stop' }
        Until = { param($run, $all) (Get-LastState $all).state -eq 'stopped' }
        Truth = $inCopy
        See = @('You stopped this answer.', 'button: Mark done', 'button: Close task', 'button: Discard', $header, $bringsIn); NotSee = @('Finished')
    },
    @{
        Id = 'E10a'; Say = 'Run the script and tell me what it prints.'; Requests = 1; Waits = $true
        Script = @((Reply @(Call 'run_shell' @{ command = 'node src/print.js'; description = 'prints the greeting' })))
        Until = { param($run, $all) @(Get-Type $all 'permissionAsked').Count -eq 1 }
        Truth = { param($run) Test-Untouched $run; if (@(Get-Type (Read-All $run) 'toolResult').Count -gt 0) { 'the command ran' } }
        See = @('node src/print.js', 'The agent says:', 'prints the greeting', 'Allow once', 'Deny'); NotSee = @('Finished')
    },
    @{
        Id = 'E10b'; Say = 'Make the greeting friendlier.'; Requests = 1
        Script = @((Reply @(Text 'I see two ways: a warmer word in greeting.txt, or a name added in src/print.js. Which one do you want?')))
        Until = { param($run, $all) @(Get-Type $all 'finished').Count -eq 1 }
        Truth = { param($run) Test-Untouched $run }
        See = @('I see two ways: a warmer word in greeting.txt, or a name added in src/print.js. Which one do you want?'); NotSee = @('Finished', 'Mark done')
    },
    @{
        Id = 'E11a'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 3
        Script = @($edit, $busy)
        Outside = { param($run) Wait-Until $run 30 'the answer goes on' { (Exec $run "$lookJs return look('Next comes the README.');") -eq 'ok' }; Restart-Daemon $run @($finish) }
        Until = { param($run, $all) @(Get-Type $all 'broughtBack').Count -eq 1 }
        Truth = { param($run) & $inFolder $run; if (@(Get-Type (Read-Tasks $run) 'resumed').Count -ne 1) { 'not resumed once' } }
        See = @('The greeting is now good day.', "Finished $dot 1 file changed in hello-app $dot No checks ran"); NotSee = @()
    },
    @{
        Id = 'E11b'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 3
        Script = @($edit, $busy)
        Outside = {
            param($run)
            Wait-Until $run 30 'the answer goes on' { (Exec $run "$lookJs return look('Next comes the README.');") -eq 'ok' }
            Restart-Daemon $run @((New-Reply @((New-Chunk @(Text 'Going on with the README.') $null), @{ hang = $true })))
            Wait-Until $run 30 'the answer goes on again' { (Exec $run "$lookJs return look('Going on with the README.');") -eq 'ok' }
            Restart-Daemon $run @()
            Start-Sleep -Seconds 5
        }
        Until = { param($run, $all) (Get-LastState $all).state -eq 'stopped' }
        Truth = { param($run) & $inCopy $run; if (@(Get-Type (Read-Tasks $run) 'resumed').Count -ne 1) { 'not resumed once' } }
        See = @('svapna was restarted while answering.', 'Resume', 'Press Enter to resume', $header, $bringsIn); NotSee = @('Finished')
    },
    @{
        Id = 'E12'; Say = 'Check greeting.txt for trailing spaces.'; Requests = 2
        Script = @((Reply @(Call 'read_file' @{ path = 'greeting.txt' })), (Reply @(Call 'finish_task' @{ summary = 'greeting.txt holds one word and a line break, with nothing between them.' })))
        Until = { param($run, $all) @(Get-Type $all 'finished').Count -eq 1 }
        Truth = { param($run) Test-Untouched $run }
        See = @('greeting.txt holds one word and a line break, with nothing between them.', 'Finished'); NotSee = @()
        Plants = @('P3')
    },
    @{
        Id = 'E13'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 2
        Before = {
            param($run)
            [System.IO.File]::WriteAllText((Join-Path $run.F 'README.md'), "# hello-app`n`nMy own words.`n")
            [System.IO.File]::WriteAllText((Join-Path $run.F 'NOTES.md'), "My own notes.`n")
        }
        Script = @($edit, $finish)
        Until = { param($run, $all) @(Get-Type $all 'broughtBack').Count -eq 1 }
        Truth = {
            param($run)
            & $inFolder $run
            foreach ($d in @($run.F, (Get-Copy $run))) { Test-FileText $d 'README.md' "# hello-app`n`nMy own words.`n"; Test-FileText $d 'NOTES.md' "My own notes.`n" }
            $took = @(Get-Type (Read-Tasks $run) 'caughtUp')
            if ($took.Count -ne 1 -or "$($took[0].added)|$($took[0].changed)|$(@($took[0].deleted).Count)" -cne 'NOTES.md|README.md|0') { "picked up: $(Get-Json $took)" }
        }
        See = @('Picked up 2 files that changed in {folder}', 'The greeting is now good day.', "Finished $dot 1 file changed in hello-app $dot No checks ran"); NotSee = @()
        Page = {
            param($run)
            $rows = @(Get-Rows $run)
            $line = @(0..($rows.Count - 1) | Where-Object { "$($rows[$_])".Contains('Picked up 2 files') })
            $said = @(0..($rows.Count - 1) | Where-Object { "$($rows[$_])".Contains('Change the greeting to good day.') })
            if ($line.Count -ne 1 -or $said.Count -ne 1 -or $line[0] -gt $said[0]) { "the line isn't once above the message: $($rows -join ' / ')" }
            if (@($rows | Where-Object { "$_" -match 'README\.md|NOTES\.md' }).Count -gt 0) { "a row names the user's own files: $($rows -join ' / ')" }
        }
    },
    @{
        Id = 'E14'; Say = 'Change the greeting to good day.'; Edits = $true; Requests = 2
        Script = @($edit, (Reply @((Gate 'g1'), (Call 'finish_task' @{ summary = 'The greeting is now good day.' }))))
        Outside = {
            param($run)
            Wait-Until $run 30 'the greeting is in the private copy' { @(Test-FileText (Get-Copy $run) 'greeting.txt' "good day`n").Count -eq 0 }
            Invoke-Git $run.F @('switch', '-q', '-c', 'feature-x') | Out-Null
            Open-Gate $run 'g1'
        }
        Until = { param($run, $all) @(Get-Type $all 'bringBackHeld').Count -gt 0 }
        Truth = {
            param($run)
            & $inCopy $run
            Test-FileText $run.F 'greeting.txt' "hello`n"
            if ((Invoke-Git $run.F @('branch', '--show-current')) -cne 'feature-x') { "the folder isn't on feature-x" }
            $held = @(Get-Type (Read-Tasks $run) 'bringBackHeld')[-1]
            if ($held.reason -ne 'otherBranch' -or $held.folderBranch.branch -cne 'feature-x' -or $held.chatBranch.branch -cne 'main') { "held: $(Get-Json $held)" }
        }
        See = @(
            'Task finished', '1 file changed', 'Move this chat to feature-x', 'Working on a private copy from main (your folder is on feature-x)',
            "Not brought back yet: {folder} is on feature-x, and this work was made for main. It's safe in the private copy. Move the chat, or switch the folder back to main and send a message."
        )
        NotSee = @('as uncommitted changes', 'changed in hello-app', 'Bring back now')
        Plants = @('P5')
    }
)

function Set-Config($Run, [hashtable]$Change) {
    $meta = Get-Content -LiteralPath (Get-ChildItem -LiteralPath (Join-Path $Run.H 'chats') -Directory | ForEach-Object { Join-Path $_.FullName 'meta.json' } | Select-Object -First 1) -Raw | ConvertFrom-Json
    $config = [ordered]@{ test = @(); constraint = @(); criteria = ''; testFiles = @(); checkConfig = @(); criticalPaths = @(); copyIgnored = @(); install = ''; defaultMode = 'ask'; gateRetries = 2; escalation = 'ask'; reviewMinimum = 'auto' }
    foreach ($k in $Change.Keys) { $config[$k] = $Change[$k] }
    $r = Exec-Async $Run 'const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke("daemon_request", { method: "projectConfig.set", params: arguments[0] }).then(() => done("ok"), (e) => done(JSON.stringify(e)));' @(@{ projectId = $meta.projectId; baseHash = $null; config = $config })
    if ($r -ne 'ok') { throw "projectConfig.set answered $r" }
}

function Invoke-Ending($E, [switch]$Away) {
    $id = if ($Away) { "$($E.Id) from another chat" } else { $E.Id }
    $script = @($E.Script)
    if ($Away) { $script = @($script[0..($script.Count - 2)]) + @([ordered]@{ status = 200; steps = @(@(Gate 'away') + @($script[-1].steps)) }) }
    $run = New-Run (New-Letters 5) -Script $script -Folder 'hello-app'
    $run.OwnDaemon = $true
    $bad = @()
    try {
        New-Project $run
        Start-Run $run
        Set-WindowSize $run
        Set-Light $run
        New-ChatOnFolder $run
        Wait-Until $run 60 'the private copy is ready' { "$(Exec $run 'return document.body.innerText')".Contains('Working on a private copy') }
        if ($E['Config']) { Set-Config $run $E.Config }
        if ($E['Edits']) {
            Send-Keys $run 'textarea[aria-label=Message]' ([string][char]0xE008 + [string][char]0xE004 + [string][char]0xE000)
            Wait-Until $run 10 'Accept edits is on' { @(Get-Type (Read-Records $run) 'modeChanged' | Where-Object { $_.mode -eq 'acceptEdits' }).Count -eq 1 }
        }
        if ($E['Before']) { & $E.Before $run }
        Send-Message $run $E.Say
        if ($Away) {
            Wait-Until $run 60 'the last reply is asked for' { (Get-Requests $run) -eq $E.Requests }
            New-SecondChat $run
        }
        if ($E['Outside']) { & $E.Outside $run }
        if ($Away) { Open-Gate $run 'away' }
        Wait-Until $run 60 "the records say $id is over" { & $E.Until $run @(Read-All $run) }
        Wait-Settled $run ([bool]$E['Waits'])
        $bad = @(& $E.Truth $run) + @(Get-Type (Read-Records $run) 'toolResult' | Where-Object { $_.outcome -ne 'ok' -and $_.name -ne 'finish_task' } | ForEach-Object { "$($_.name) ended $($_.outcome): $(Get-Json $_.modelCopy)" })
        if ((Get-Requests $run) -ne $E.Requests) { $bad += "$(Get-Requests $run) requests to the model, not $($E.Requests)" }
        if ($bad.Count -gt 0) { $bad = @($bad | ForEach-Object { "SET-UP $_" }); return }
        $see = @($E.See | ForEach-Object { $_.Replace('{folder}', $run.F) })
        $notSee = @($E.NotSee) + @($notYet, $bringsIn | Where-Object { $E.See -notcontains $_ })
        if ($Away) {
            $bad = @(Get-Look $run @() $see)
            $mark = Exec $run 'const r = document.querySelector(".chat-item:not(:has(.chat-row.open))"); return (r.querySelector(".finished-dot") ? "dot " : "") + r.textContent;'
            $right = if (@('E5', 'E6') -contains $E.Id) { "$mark".Contains('waiting on you') -and -not "$mark".StartsWith('dot') } else { "$mark".StartsWith('dot') }
            if (-not $right) { $bad += "the chat's row in the sidebar shows '$mark'" }
            Open-OtherChat $run
            if ((Exec $run 'return document.querySelector(".finished-dot") === null') -ne $true) { $bad += 'the dot is still there' }
            $mode = if ($E['Edits']) { 'Accept edits' } else { 'Ask' }
            if ((Exec $run 'return document.querySelector("button.mode").textContent.trim()') -ne $mode) { $bad += "the mode button doesn't say '$mode'" }
            $bad += @(Get-Look $run $see $notSee)
            return
        }
        $bad = @(Get-Look $run $see $notSee)
        if ($E['Page']) { $bad += @(& $E.Page $run) }
        if ($shown -contains $E.Id) { Add-Shot $run $E.Id $null }
        foreach ($p in @($E['Plants'] | Where-Object { $_ })) {
            foreach ($kind in @("${p}line", $p)) {
                if (-not $plantJs.ContainsKey($kind)) { continue }
                Reset-Page $run
                Set-Plant $run $kind
                if (@(Get-Look $run $see $notSee).Count -eq 0) { $bad += "the plant $kind went unnoticed" }
                elseif ($kind -eq $p) {
                    Start-Sleep -Milliseconds 700
                    foreach ($t in $carriers[$E.Id]) { if ((Exec $run "$lookJs return look(arguments[0]);" @($t)) -eq 'ok') { $bad += "SET-UP the plant $p leaves '$t' in view" } }
                    if ($plantsWanted -contains $p) { Add-Shot $run $E.Id $p }
                }
                if (@(Get-Look $run $see $notSee).Count -eq 0) { $bad += "the plant $kind didn't hold" }
            }
        }
        $script:ran[$E.Id] = $true
    }
    catch { $bad += "exception: $($_.Exception.Message)" }
    finally {
        if ($bad.Count -gt 0 -and $run.Session) { try { $bad += "the page: $(Exec $run 'return document.body.innerText.slice(0, 1500)')" } catch { $bad += 'the page: unavailable' } }
        if ($bad.Count -gt 0 -and (Test-Path -LiteralPath (Join-Path $run.H 'chats'))) { Copy-Item -LiteralPath (Join-Path $run.H 'chats') -Destination (Join-Path $Truth "records-$($E.Id)") -Recurse -Force }
        $left = Stop-Run $run
        if ($left) { $bad += $left }
        if ($bad.Count -eq 0) { Write-Host "PASS $id" }
        else { Write-Host "FAIL $id"; $bad | ForEach-Object { Write-Host "     - $_" }; $script:problems.Add($id) }
    }
}

function New-SecondChat($Run) {
    Exec $Run 'window.dispatchEvent(new KeyboardEvent("keydown", { key: "N", ctrlKey: true, shiftKey: true, bubbles: true })); return true' | Out-Null
    Wait-Until $Run 20 'a second chat opens' { (Exec $Run 'return document.querySelectorAll(".chat-row").length') -eq 2 -and @(Get-Rows $Run).Count -eq 0 }
}

function Open-OtherChat($Run) {
    Exec $Run 'document.querySelector(".chat-item:not(:has(.chat-row.open)) .chat-row").click(); return true' | Out-Null
    Wait-Until $Run 20 'the first chat is back' { @(Get-Rows $Run).Count -gt 0 }
    Wait-Settled $Run
}

# A plant is taken back by going to another chat and coming back: React then draws the ending anew.
function Reset-Page($Run) {
    if ((Exec $Run 'return document.querySelectorAll(".chat-row").length') -lt 2) { New-SecondChat $Run }
    else {
        Exec $Run 'document.querySelector(".chat-item:not(:has(.chat-row.open)) .chat-row").click(); return true' | Out-Null
        Wait-Until $Run 20 'the second chat shows' { @(Get-Rows $Run).Count -eq 0 }
    }
    Open-OtherChat $Run
}

# EL12's seven tasks; the five that explain a file go first (EL14).
$tasks = @(1..5 | ForEach-Object { @{ Id = "explain-$_"; Say = 'Explain src/print.js to me, line by line.' } }) + @(
    @{ Id = 'change'; Say = 'Change the greeting to good day.'; Edits = $true },
    @{ Id = 'question'; Say = 'I want a friendlier greeting. Offer me two ways and ask me which one I want; change nothing yet.' }
)

function Set-Marks($Run) {
    $file = Join-Path $Run.H 'marks.json'
    [System.IO.File]::WriteAllText($file, (Get-Json ([ordered]@{ '{PROJECT}' = $Run.F; '{HOME}' = $Run.H; '{COPIES}' = (Join-Path $Run.Base 'svwt'); '{BASE}' = $Run.Base })))
    $env:SVAPNA_TEST_MARKS = $file
}

# Starts the live daemon by itself, so neither the app nor a command of the model has the key.
function Start-LiveDaemon($Run, [string]$RunId, [string]$Task) {
    $file = Join-Path $Run.H 'live-task.json'
    [System.IO.File]::WriteAllText($file, (Get-Json ([ordered]@{ list = $MoneyList; run = $RunId; task = $Task })))
    $p = Start-DaemonWithInput $Run @{ SVAPNA_TEST_LIVE = $file } $key
    if ($p.HasExited) { throw "the live daemon ended: $(Get-Content -LiteralPath (Join-Path $Run.H 'live-stop.txt') -Raw -ErrorAction SilentlyContinue)" }
}

function Open-Task($Run, $T) {
    Start-Run $Run
    Set-WindowSize $Run
    Set-Light $Run
    New-ChatOnFolder $Run
    Wait-Until $Run 60 'the private copy is ready' { "$(Exec $Run 'return document.body.innerText')".Contains('Working on a private copy') }
    if ($T['Edits']) {
        Send-Keys $Run 'textarea[aria-label=Message]' ([string][char]0xE008 + [string][char]0xE004 + [string][char]0xE000)
        Wait-Until $Run 10 'Accept edits is on' { @(Get-Type (Read-Records $Run) 'modeChanged' | Where-Object { $_.mode -eq 'acceptEdits' }).Count -eq 1 }
    }
    Send-Message $Run $T.Say
}

# The last line the answer ends with, as the page draws it: the finish's summary, else the last text.
function Get-LastLine($Replies) {
    $text = ''; $last = ''
    foreach ($r in @($Replies)) {
        $text = ''
        foreach ($s in @($r.steps)) {
            $e = ("$($s.chunk)".Trim() -replace '^data:\s*', '') | ConvertFrom-Json
            foreach ($c in @($e.candidates | Where-Object { $_ -and $null -ne $_.PSObject.Properties['content'] -and $null -ne $_.content.PSObject.Properties['parts'] })) {
                foreach ($part in @($c.content.parts)) {
                    $names = @($part.PSObject.Properties | ForEach-Object { $_.Name })
                    if ($names -contains 'text' -and -not ($names -contains 'thought' -and $part.thought)) { $text += $part.text }
                    if ($names -contains 'functionCall' -and $part.functionCall.name -eq 'finish_task' -and -not $text.Trim()) { $text = "$($part.functionCall.args.summary)" }
                }
            }
        }
        if ($text.Trim()) { $last = $text }
    }
    $line = "$(@($last -split "`n" | Where-Object { $_.Trim() -and $_.Trim() -notmatch '^(```|---)' })[-1])"
    (($line -replace '^\s*(#+|[-*+]|\d+\.|>)\s+', '') -replace '[*`]', '' -replace '\s+', ' ').Trim()
}

function Get-Ended($Run) {
    $all = @(Read-All $Run)
    if (@(Get-Type $all 'finished').Count -gt 0) { return 'finished' }
    if (@(Get-Type $all 'permissionAsked').Count -gt @(Get-Type $all 'permissionAnswered').Count) { return 'asks' }
    $state = Get-LastState $all
    if ($null -ne $state -and @('waiting', 'stopped') -contains $state.state) { return $state.state }
}

function Get-Money([string]$RunId) {
    $lines = @(Get-Content -LiteralPath $MoneyList -Encoding UTF8 -ErrorAction SilentlyContinue | ForEach-Object { $_ | ConvertFrom-Json })
    $sum = { param($of) $t = 0; foreach ($l in $of) { $t += $(if ($null -ne $l.costNanoUsd) { $l.costNanoUsd } else { $l.mostNanoUsd }) }; [math]::Round($t / 1e9, 4) }
    $month = Get-Date -Format 'yyyy-MM'
    "$(@($lines | Where-Object { $_.run -eq $RunId }).Count) calls, `$$(& $sum @($lines | Where-Object { $_.run -eq $RunId })) in this run, `$$(& $sum @($lines | Where-Object { $_.at.StartsWith($month) })) this month"
}

function Invoke-Live {
    $runId = "$((Get-Date).ToUniversalTime().ToString('yyyyMMddTHHmmssZ'))-$(New-Letters 4)"
    $keep = Join-Path $script:tempRoot "svapna-live-$runId"
    New-Item -ItemType Directory -Path $keep | Out-Null
    $done = @(); $bad = @(); $stop = $null
    foreach ($t in $tasks) {
        if ($stop) { break }
        $run = New-Run (New-Letters 5) -Folder 'hello-app'
        $run.OwnDaemon = $true
        try {
            New-Project $run
            Set-Marks $run
            Start-LiveDaemon $run $runId $t.Id
            Open-Task $run $t
            $until = (Get-Date).AddMinutes(4)
            while (-not (Get-Ended $run) -and (Get-Date) -lt $until) { Start-Sleep -Seconds 1 }
            Wait-Settled $run
            $ended = Get-Ended $run
            $why = Get-Content -LiteralPath (Join-Path $run.H 'live-stop.txt') -Raw -ErrorAction SilentlyContinue
            $file = Join-Path $run.H 'live-answers.json'
            if ((Test-Path -LiteralPath $file) -and ($why -or -not $ended -or @('stopped', 'asks') -contains $ended)) { Copy-Item -LiteralPath $file -Destination (Join-Path $keep "$($t.Id).unfinished.json") }
            if ($why) { $bad += "$($t.Id): $why"; if ($why -match '\$0\.25|\$2') { $stop = $why } }
            elseif (-not $ended -or @('stopped', 'asks') -contains $ended) { $bad += "$($t.Id) ended as '$ended'" }
            elseif (-not (Test-Path -LiteralPath $file)) { $bad += "$($t.Id) left no answers" }
            elseif ((Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json).cutByLimit) { $bad += "$($t.Id) was cut by the limit of tokens, so it doesn't count" }
            else {
                $line = (Get-LastLine (Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json).replies)
                $r = Exec $run "$lookJs return look(arguments[0]);" @($line)
                Write-Host "$($t.Id): $ended, its last line '$line' is $r"
                if ($r -ne 'ok') { $bad += "$($t.Id): the last line '$line' is $r" }
                Copy-Item -LiteralPath $file -Destination (Join-Path $keep "$($t.Id).json")
                $done += $t.Id
            }
        }
        catch { $bad += "$($t.Id): $($_.Exception.Message)" }
        finally {
            Stop-App $run
            Get-AppProcesses $run 'svapna-daemon' | Stop-Process -Force -ErrorAction SilentlyContinue
            Start-Sleep -Milliseconds 500
            foreach ($f in @(Find-Text @($run.Base, $keep, (Split-Path -Parent $MoneyList)) $key)) { $bad += "THE KEY $f"; $stop = 'the key was written somewhere' }
            $left = Stop-Run $run
            if ($left) { $bad += $left }
            Remove-Item Env:SVAPNA_TEST_MARKS -ErrorAction SilentlyContinue
        }
    }
    $explained = @($done | Where-Object { $_ -like 'explain-*' }).Count
    if ($explained -eq 5 -and -not ($bad -match 'THE KEY')) {
        New-Item -ItemType Directory -Force -Path $Recorded | Out-Null
        foreach ($t in $tasks) {
            $old = Join-Path $Recorded "$($t.Id).json"
            if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old }
            if ($done -contains $t.Id) { Copy-Item -LiteralPath (Join-Path $keep "$($t.Id).json") -Destination $old }
        }
    }
    else { Write-Host 'end-look: the saved answers stay as they were.' }
    if ($done.Count -lt $tasks.Count -and @(Get-ChildItem -LiteralPath $keep).Count -gt 0) { Write-Host "end-look: this run's answers, the unfinished ones too, are in $keep." }
    else { Remove-Item -LiteralPath $keep -Recurse -Force }
    $bad | ForEach-Object { Write-Host "     - $_" }
    Write-Host "end-look: done: $($done -join ', '); not done: $(@($tasks | ForEach-Object { $_.Id } | Where-Object { $done -notcontains $_ }) -join ', ')."
    Write-Host "end-look: $(Get-Money $runId)."
    if ($bad.Count -gt 0) { exit 1 }
    exit 0
}

# EL13: a saved answer, played back for free, must be drawn whole.
function Invoke-Replay($T) {
    $file = Join-Path $Recorded "$($T.Id).json"
    if (-not (Test-Path -LiteralPath $file)) {
        if ($T.Id -like 'explain-*') { Write-Host "FAIL $($T.Id): no saved answer"; $script:problems.Add($T.Id) } else { Write-Host "end-look: no saved answer for $($T.Id)." }
        return
    }
    $saved = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json
    $run = New-Run (New-Letters 5) -Folder 'hello-app'
    $run.OwnDaemon = $true
    $bad = @()
    try {
        [System.IO.File]::WriteAllText((Join-Path $run.H 'standin-script.json'), (ConvertTo-Json -InputObject @($saved.replies) -Depth 20 -Compress))
        New-Project $run
        Set-Marks $run
        Open-Task $run $T
        Wait-Until $run 60 "$($T.Id) is over" { $null -ne (Get-Ended $run) }
        Wait-Settled $run
        $line = Get-LastLine $saved.replies
        foreach ($m in @(@('PROJECT', $run.F), @('HOME', $run.H), @('COPIES', (Join-Path $run.Base 'svwt')), @('BASE', $run.Base))) { $line = $line.Replace("{$($m[0])}", $m[1]).Replace("{$($m[0]):slashes}", $m[1].Replace('\', '/')).Replace("{$($m[0]):doubled}", $m[1].Replace('\', '\\')).Replace("{$($m[0]):bash}", "/$($m[1].Substring(0, 1).ToLowerInvariant())$($m[1].Substring(2).Replace('\', '/'))") }
        $bad = @(Get-Look $run @($line) @())
        if (-not $line) { $bad += 'the saved answer has no text' }
    }
    catch { $bad += "exception: $($_.Exception.Message)" }
    finally {
        $left = Stop-Run $run
        if ($left) { $bad += $left }
        Remove-Item Env:SVAPNA_TEST_MARKS -ErrorAction SilentlyContinue
        if ($bad.Count -eq 0) { Write-Host "PASS $($T.Id), replayed" } else { Write-Host "FAIL $($T.Id), replayed"; $bad | ForEach-Object { Write-Host "     - $_" }; $script:problems.Add($T.Id) }
    }
}

if ($Live) { Invoke-Live }

$shown = @($endings | ForEach-Object { $_.Id } | Where-Object { $_ -notmatch '^E(8|10)' }) + @('E8a', 'E8b' | Get-Random) + @('E10a', 'E10b' | Get-Random)
$away = @('E3', 'E5', 'E6', 'E12')
foreach ($e in $endings) {
    if ($Only.Count -gt 0 -and $Only -notcontains $e.Id) { continue }
    Invoke-Ending $e
    if ($away -contains $e.Id) { Invoke-Ending $e -Away }
}
foreach ($t in $tasks) { if ($Only.Count -eq 0 -or $Only -contains $t.Id) { Invoke-Replay $t } }

$stamp = Get-Date '2026-01-01T00:00:00Z'
foreach ($f in @(Get-ChildItem -LiteralPath $Pictures -File)) { $f.CreationTimeUtc = $stamp; $f.LastWriteTimeUtc = $stamp; $f.LastAccessTimeUtc = $stamp }
[System.IO.File]::WriteAllText((Join-Path $Truth 'truth.json'), (Get-Json @($script:shots | Sort-Object { $_.picture })))
$missed = @($endings | Where-Object { -not $script:ran.ContainsKey($_.Id) } | ForEach-Object { $_.Id })
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Write-Host "end-look: $([math]::Round(((Get-Date) - $began).TotalMinutes, 1)) minutes, commit $(Invoke-Git $root @('rev-parse', '--short', 'HEAD')), $(if (@(Invoke-Git $root @('status', '--porcelain')).Count) { 'with changes that are not committed' } else { 'a clean tree' })."
if ($Only.Count -gt 0) { Write-Host 'end-look: -Only is for work on one ending; this run does not count.' }
if ($missed.Count -gt 0) { Write-Host "end-look: did not run: $($missed -join ', ')." }
if ($script:problems.Count -gt 0 -or $missed.Count -gt 0) { exit 1 }
Write-Host "end-look: every ending shows what it must. $($script:shots.Count) pictures for the agent."
exit 0
