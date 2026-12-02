# On-demand launcher cases (docs/specs/launcher-tests.md): build-installer.ps1 run with stub tools in a temp clone, a real build with -Real, and local launch checks on temp homes; it never installs, uninstalls or reads the real data folder.
[CmdletBinding()]
param(
    [string[]]$Only = @(),
    [switch]$Real,
    [string]$TargetDir = '',
    [switch]$KeepTemp
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$OutputEncoding = New-Object System.Text.UTF8Encoding $false

$root = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()
$root = [System.IO.Path]::GetFullPath($root)
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
$script:failures = New-Object System.Collections.Generic.List[string]
$script:passed = 0
$script:skipped = 0
$base = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-la-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
[void](New-Item -ItemType Directory -Force -Path $base)
if (-not $TargetDir) { $TargetDir = Join-Path $root 'target\installer' }
$TargetDir = [System.IO.Path]::GetFullPath($TargetDir)

function Select-Case([string]$Id) { $Only.Count -eq 0 -or $Only -contains $Id }

function Test-Case([string]$Id, [string]$Title, [scriptblock]$Body) {
    if (-not (Select-Case $Id)) { return }
    $problems = @()
    try { $problems = @(& $Body | Where-Object { $null -ne $_ -and "$_" -ne '' }) }
    catch { $problems = @("exception: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber)") }
    if ($problems.Count -eq 1 -and "$($problems[0])" -like 'SKIP:*') { Write-Host "SKIP $Id $Title ($($problems[0].Substring(5).Trim()))"; $script:skipped++; return }
    if ($problems.Count -eq 0) { Write-Host "PASS $Id $Title"; $script:passed++ }
    else {
        Write-Host "FAIL $Id $Title"
        foreach ($p in $problems) { Write-Host "     - $p" }
        $script:failures.Add("$Id $Title")
    }
}

function Get-Sha([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash }
function Get-Latin1([string]$Path) { [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($Path)) }

# Runs a native command; output and exit code, never throwing on stderr.
function Invoke-Quiet([string]$Exe, [string[]]$ArgList) {
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { $global:LASTEXITCODE = 0; $out = & $Exe @ArgList 2>&1; $code = $LASTEXITCODE }
    finally { $ErrorActionPreference = $old }
    @{ Code = $code; Out = (@($out | ForEach-Object { "$_" }) -join "`n") }
}

# P1.1 S1's pipe name for a home path; the path is only hashed, never opened.
function Get-PipeName([string]$SvapnaHome) {
    $canonical = [System.IO.Path]::GetFullPath($SvapnaHome).TrimEnd('\', '/').ToLowerInvariant()
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { $digest = $sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes($canonical)) } finally { $sha.Dispose() }
    $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    "svapna-$sid-" + (-join ($digest[0..5] | ForEach-Object { $_.ToString('x2') }))
}
function Test-PipeServing([string]$Pipe) { @([System.IO.Directory]::GetFiles('\\.\pipe\') | Where-Object { [System.IO.Path]::GetFileName($_) -ieq $Pipe }).Count -gt 0 }
$realPipe = Get-PipeName (Join-Path ([Environment]::GetFolderPath('UserProfile')) '.svapna')

function Get-ProcsAt([string]$Exe) {
    $full = [System.IO.Path]::GetFullPath($Exe)
    @(Get-Process -ErrorAction SilentlyContinue | Where-Object { try { $_.Path -and ([System.IO.Path]::GetFullPath($_.Path) -ieq $full) } catch { $false } })
}
function Stop-At([string]$Exe) { foreach ($p in (Get-ProcsAt $Exe)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; [void]$p.WaitForExit(10000) } }

function Wait-Until([scriptblock]$Condition, [int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) { if (& $Condition) { return $true }; Start-Sleep -Milliseconds 250 }
    [bool](& $Condition)
}

function Find-Dumpbin {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $vswhere)) { return $null }
    $found = @(& $vswhere -latest -products '*' -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Where-Object { $_ } | Sort-Object)
    if ($found.Count) { $found[-1] } else { $null }
}

# Normal and delay-load imports, from dumpbin's two lists.
function Get-Imports([string]$Dumpbin, [string]$Exe) {
    $lines = @(& $Dumpbin /nologo /dependents $Exe)
    $section = ''
    $r = @{ Normal = @(); Delay = @() }
    foreach ($l in $lines) {
        if ($l -match 'has the following dependencies') { $section = 'Normal'; continue }
        if ($l -match 'has the following delay load dependencies') { $section = 'Delay'; continue }
        if ($section -and $l.Trim() -match '^[^\s:\\]+\.dll$') { $r[$section] += $l.Trim() }
    }
    $r
}
$forbidden = '^(vcruntime140.*|msvcp140.*|concrt140.*|vccorlib140.*|webview2loader)\.dll$'

# Every case runs with a temp home and WebView2 folder, so nothing it launches can reach the real ones.
$savedEnv = @{}
foreach ($n in @('SVAPNA_HOME', 'WEBVIEW2_USER_DATA_FOLDER')) { $savedEnv[$n] = [Environment]::GetEnvironmentVariable($n) }
$runHome = Join-Path $base 'home'
$runWebView = Join-Path $base 'webview2'
[void](New-Item -ItemType Directory -Force -Path $runHome, $runWebView)
$env:SVAPNA_HOME = $runHome
$env:WEBVIEW2_USER_DATA_FOLDER = $runWebView

# --- TC, the temp clone at this checkout's HEAD, and STUB, the recording pnpm and cargo.
$sha = "$(& git -C $root rev-parse HEAD)".Trim()
$tc = Join-Path $base 'repo'
$tcReady = $false
function Initialize-Clone {
    if ($script:tcReady) { return }
    $r = Invoke-Quiet 'git' @('clone', '-q', '--no-hardlinks', $root, $tc)
    if ($r.Code -ne 0) { throw "git clone failed: $($r.Out)" }
    $r = Invoke-Quiet 'git' @('-C', $tc, 'checkout', '-q', '--detach', $sha)
    if ($r.Code -ne 0) { throw "git checkout failed: $($r.Out)" }
    $script:tcReady = $true
}
function Reset-Clone {
    [void](Invoke-Quiet 'git' @('-C', $tc, 'reset', '-q', '--hard', $sha))
    [void](Invoke-Quiet 'git' @('-C', $tc, 'clean', '-fdq'))
}

$fx = Join-Path $base 'fx'
$fxReady = $false
# Small real PEs: crt-static (passes), dynamic CRT (imports vcruntime140.dll), a delay-loaded WebView2Loader.dll, and a fake makensis that records being run.
function Initialize-Fixtures {
    if ($script:fxReady) { return }
    [void](New-Item -ItemType Directory -Force -Path $fx)
    $src = @{
        'good'     = 'fn main() { println!("svapna fixture"); }'
        'dyncrt'   = 'fn main() { println!("svapna fixture"); }'
        'wv2'      = "#[link(name = `"WebView2Loader`", kind = `"raw-dylib`")]`nextern `"system`" { fn GetAvailableCoreWebView2BrowserVersionString(a: *const u16, b: *mut *mut u16) -> i32; }`nfn main() { if std::env::args().count() > 9 { unsafe { GetAvailableCoreWebView2BrowserVersionString(std::ptr::null(), std::ptr::null_mut()); } } }"
        'makensis' = 'fn main() { let p = std::env::current_exe().unwrap().with_file_name("ran.txt"); std::fs::write(p, "ran").unwrap(); }'
    }
    $flags = @{
        'good' = @('-C', 'target-feature=+crt-static'); 'dyncrt' = @(); 'makensis' = @('-C', 'target-feature=+crt-static')
        'wv2' = @('-C', 'target-feature=+crt-static', '-C', 'link-arg=/DELAYLOAD:WebView2Loader.dll', '-C', 'link-arg=delayimp.lib')
    }
    foreach ($n in $src.Keys) {
        $rs = Join-Path $fx "$n.rs"
        [System.IO.File]::WriteAllText($rs, $src[$n])
        $r = Invoke-Quiet 'rustc' (@('--edition', '2021', '-O', '-o', (Join-Path $fx "$n.exe")) + $flags[$n] + @($rs))
        if ($r.Code -ne 0) { throw "rustc could not build the $n fixture: $($r.Out)" }
    }
    $script:fxReady = $true
}

$stubDir = Join-Path $base 'stub'
[void](New-Item -ItemType Directory -Force -Path $stubDir)
$stub = @'
$argv = [Environment]::GetCommandLineArgs()
$i = 0
while ($i -lt $argv.Count -and $argv[$i] -notlike '*la-stub.ps1') { $i++ }
$tool = $argv[$i + 1]
$rest = @(if ($argv.Count -gt $i + 2) { $argv[($i + 2)..($argv.Count - 1)] })
$td = $env:CARGO_TARGET_DIR
$entry = [ordered]@{ tool = $tool; args = ($rest -join ' '); cwd = (Get-Location).Path; NSIS_PATH = $env:NSIS_PATH; PATH = $env:PATH; RUSTFLAGS = $env:RUSTFLAGS; CARGO_INCREMENTAL = $env:CARGO_INCREMENTAL; CARGO_TARGET_DIR = $td; sidecar = '' }
function Write-Fake([string]$Spec, [string]$Out) {
    $name, $marker = $Spec -split '\|', 2
    [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Out))
    $bytes = [System.IO.File]::ReadAllBytes((Join-Path $env:SVAPNA_LA_FX "$name.exe")) + [System.Text.Encoding]::ASCII.GetBytes("`0SVAPNA_FIXTURE $marker`0")
    [System.IO.File]::WriteAllBytes($Out, $bytes)
}
if ($env:SVAPNA_LA_STDERR -eq '1') { [Console]::Error.WriteLine("   Compiling stub-$tool v0.1.0") }
if ($tool -eq 'cargo' -and $entry.args -like 'build *') { Write-Fake $env:SVAPNA_LA_DAEMON (Join-Path $td 'release\svapna-daemon.exe') }
if ($tool -eq 'pnpm' -and $entry.args -like '*tauri build*') {
    $side = Join-Path (Get-Location).Path 'app\src-tauri\binaries\svapna-daemon-x86_64-pc-windows-msvc.exe'
    if (Test-Path -LiteralPath $side) { $entry.sidecar = (Get-FileHash -LiteralPath $side -Algorithm SHA256).Hash }
    Write-Fake $env:SVAPNA_LA_APP (Join-Path $td 'release\svapna.exe')
    $nsis = Join-Path $td 'release\bundle\nsis'
    [void](New-Item -ItemType Directory -Force -Path $nsis)
    [System.IO.File]::WriteAllText((Join-Path $nsis "svapna_$($env:SVAPNA_LA_VERSION)_x64-setup.exe"), "fake setup $([guid]::NewGuid())")
    if ($env:SVAPNA_LA_DIRTY -eq 'tracked') { Add-Content -LiteralPath 'README.md' -Value 'dirtied by the stub build' }
    if ($env:SVAPNA_LA_DIRTY -eq 'untracked') { [System.IO.File]::WriteAllText((Join-Path (Get-Location).Path 'stray-la.txt'), 'x') }
}
Add-Content -LiteralPath $env:SVAPNA_LA_RECORD -Value (ConvertTo-Json -InputObject $entry -Compress) -Encoding UTF8
exit 0
'@
[System.IO.File]::WriteAllText((Join-Path $stubDir 'la-stub.ps1'), $stub)
foreach ($t in @('pnpm', 'cargo')) { [System.IO.File]::WriteAllText((Join-Path $stubDir "$t.cmd"), "@powershell -NoProfile -ExecutionPolicy Bypass -File `"%~dp0la-stub.ps1`" $t %*`r`n") }
$version = ([regex]::Match([System.IO.File]::ReadAllText((Join-Path $root 'Cargo.toml')), '(?ms)^\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"')).Groups[1].Value

# Runs the clone's build-installer.ps1 in this process (it relaunches itself as a child, LC7) with STUB first on PATH; returns @{ Code; Out; Calls; Td }.
function Invoke-StubBuild {
    param([string]$Daemon = "good|$sha", [string]$App = "good|$sha", [string]$Dirty = '', [string]$Td = $null, [switch]$DefaultTarget, [hashtable]$ExtraEnv = @{})
    Initialize-Clone
    Initialize-Fixtures
    if (-not $DefaultTarget -and -not $Td) { $Td = Join-Path $base ('td-' + [guid]::NewGuid().ToString('N').Substring(0, 6)) }
    $record = Join-Path $base ('record-' + [guid]::NewGuid().ToString('N').Substring(0, 6) + '.jsonl')
    $set = @{ SVAPNA_LA_FX = $fx; SVAPNA_LA_DAEMON = $Daemon; SVAPNA_LA_APP = $App; SVAPNA_LA_DIRTY = $Dirty; SVAPNA_LA_RECORD = $record; SVAPNA_LA_VERSION = $version; PATH = "$stubDir;$env:PATH" }
    foreach ($k in $ExtraEnv.Keys) { $set[$k] = $ExtraEnv[$k] }
    $saved = @{}
    foreach ($k in $set.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $set[$k]) }
    $watch = @('NSIS_PATH', 'PATH', 'RUSTFLAGS', 'CARGO_TARGET_DIR', 'CARGO_INCREMENTAL', 'SVAPNA_HOME', 'WEBVIEW2_USER_DATA_FOLDER')
    $pre = @{}
    foreach ($k in $watch) { $pre[$k] = [Environment]::GetEnvironmentVariable($k) }
    $leak = @()
    try {
        $script = Join-Path $tc 'scripts\build-installer.ps1'
        $old = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        $global:LASTEXITCODE = 0
        if ($DefaultTarget) { $out = & $script *>&1 } else { $out = & $script -TargetDir $Td *>&1 }
        $code = $LASTEXITCODE
        $ErrorActionPreference = $old
        foreach ($k in $watch) { if ([Environment]::GetEnvironmentVariable($k) -cne $pre[$k]) { $leak += $k } }
    }
    finally { foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) } }
    $calls = @(if (Test-Path -LiteralPath $record) { [System.IO.File]::ReadAllLines($record) | Where-Object { $_.Trim() } | ForEach-Object { $_ | ConvertFrom-Json } })
    if ($DefaultTarget) { $Td = Join-Path $tc 'target\installer' }
    @{ Code = $code; Out = (@($out | ForEach-Object { "$_" }) -join "`n"); Calls = $calls; Td = $Td; Leak = $leak }
}

function Get-SetupFiles([string]$Td) { @(if (Test-Path -LiteralPath (Join-Path $Td 'setup')) { Get-ChildItem -LiteralPath (Join-Path $Td 'setup') -Filter 'svapna-setup-*.exe' -File }) }

# A run that must fail: non-zero, no success report, no setup left (LC10).
function Test-Refused($R, [string]$Expect, [string]$What) {
    if ($R.Code -eq 0) { "${What}: build-installer succeeded" }
    if ($R.Out -match 'build-installer: installer ') { "${What}: it printed the success report" }
    if ($Expect -and $R.Out -notmatch $Expect) { "${What}: the output lacks /$Expect/: $(($R.Out -split "`n" | Select-Object -Last 6) -join ' / ')" }
    if (@(Get-SetupFiles $R.Td).Count) { "${What}: a setup file is in $($R.Td)\setup" }
}

try {
    if ($Only.Count -eq 0 -or @($Only | Where-Object { $_ -in @('T-L-02', 'T-L-06', 'T-L-43', 'T-L-44', 'T-L-45', 'T-L-46', 'T-L-47') }).Count) { Write-Host "launcher-on-demand: temp clone at $sha, fixtures from rustc (a few seconds)." }

    Test-Case 'T-L-44' 'build-installer refuses a dirty checkout before running anything (L7, P1.1 K2)' {
        Initialize-Clone
        foreach ($v in @('untracked', 'modified', 'staged')) {
            Reset-Clone
            switch ($v) {
                'untracked' { [System.IO.File]::WriteAllText((Join-Path $tc 'stray-la.txt'), 'x') }
                'modified' { Add-Content -LiteralPath (Join-Path $tc 'README.md') -Value 'x' }
                'staged' { Add-Content -LiteralPath (Join-Path $tc 'README.md') -Value 'x'; [void](Invoke-Quiet 'git' @('-C', $tc, 'add', 'README.md')) }
            }
            $r = Invoke-StubBuild
            Test-Refused $r 'not clean before the build' $v
            if ($r.Calls.Count) { "${v}: pnpm or cargo ran ($($r.Calls.Count) calls)" }
        }
        Reset-Clone
    }

    Test-Case 'T-L-43' 'build-installer''s commands, order, environment and target folder; the caller''s environment is untouched (L7, L4, LC7, LC8, LC9)' {
        Reset-Clone
        $bogus = Join-Path $base 'inherited-target'
        $inherited = @{ RUSTFLAGS = '-C debuginfo=1'; CARGO_TARGET_DIR = $bogus; CARGO_INCREMENTAL = '1' }
        $r = Invoke-StubBuild -DefaultTarget -ExtraEnv $inherited
        if ($r.Code -ne 0) { "build-installer exited $($r.Code): $(($r.Out -split "`n" | Select-Object -Last 6) -join ' / ')"; return }
        $want = @(
            @('pnpm', '--dir app install --frozen-lockfile'),
            @('cargo', 'build --release --locked -p svapna-daemon'),
            @('pnpm', "--dir app exec tauri build --config $tc\app\src-tauri\tauri.release.conf.json -- --locked")
        )
        if ($r.Calls.Count -ne $want.Count) { "$($r.Calls.Count) tool calls: $(@($r.Calls | ForEach-Object { "$($_.tool) $($_.args)" }) -join ' | ')" }
        for ($i = 0; $i -lt [Math]::Min($want.Count, $r.Calls.Count); $i++) {
            $c = $r.Calls[$i]
            if ($c.tool -ne $want[$i][0] -or $c.args -ne $want[$i][1]) { "call $($i + 1) was '$($c.tool) $($c.args)', expected '$($want[$i][0]) $($want[$i][1])'" }
            if ($c.cwd -ine $tc) { "call $($i + 1) ran in $($c.cwd)" }
            if ($c.CARGO_INCREMENTAL -ne '0') { "call $($i + 1) saw CARGO_INCREMENTAL=$($c.CARGO_INCREMENTAL)" }
            if ($c.RUSTFLAGS -ne '-C debuginfo=1 -C target-feature=+crt-static') { "call $($i + 1) saw RUSTFLAGS='$($c.RUSTFLAGS)' (LC9 appends)" }
            if ($c.CARGO_TARGET_DIR -ine (Join-Path $tc 'target\installer')) { "call $($i + 1) saw CARGO_TARGET_DIR=$($c.CARGO_TARGET_DIR) (LC8)" }
        }
        if ($r.Calls.Count -eq 3) {
            $daemonHash = Get-Sha (Join-Path $r.Td 'release\svapna-daemon.exe')
            if ($r.Calls[2].sidecar -ne $daemonHash) { 'the sidecar was not staged as the built daemon before tauri build' }
        }
        if (Test-Path -LiteralPath $bogus) { 'the inherited CARGO_TARGET_DIR was used' }
        foreach ($k in $r.Leak) { "build-installer changed the caller's $k (LC7)" }
        Reset-Clone
    }

    Test-Case 'T-L-46 (stub)' 'Tauri never sees NSIS_PATH or a makensis on PATH; the caller keeps both (L7, LC7)' {
        Reset-Clone
        Initialize-Fixtures
        $a = Join-Path $base 'nsisA'; $b = Join-Path $base 'nsisB'; $keep = Join-Path $base 'keep'
        [void](New-Item -ItemType Directory -Force -Path $a, $b, $keep)
        foreach ($d in @($a, $b)) { Copy-Item -LiteralPath (Join-Path $fx 'makensis.exe') -Destination (Join-Path $d 'makensis.exe') -Force }
        $path = "$b;$keep;$env:PATH"
        $r = Invoke-StubBuild -ExtraEnv @{ NSIS_PATH = $a; PATH = "$stubDir;$path" }
        if ($r.Code -ne 0) { "build-installer exited $($r.Code)"; return }
        $expected = @("$stubDir;$path" -split ';' | Where-Object { $_ -and $_ -ne $b })
        foreach ($c in $r.Calls) {
            if ($c.NSIS_PATH) { "$($c.tool) saw NSIS_PATH=$($c.NSIS_PATH)" }
            $entries = @("$($c.PATH)" -split ';' | Where-Object { $_ })
            foreach ($e in $entries) { if (Test-Path -LiteralPath (Join-Path $e.Trim('"') 'makensis.exe') -PathType Leaf) { "$($c.tool) saw a makensis on PATH in $e" } }
            if (($entries -join ';') -ne ($expected -join ';')) { "$($c.tool)'s PATH is not the caller's minus the makensis folder" }
        }
        foreach ($k in $r.Leak) { "build-installer changed the caller's $k (LC7)" }
        foreach ($d in @($a, $b)) { if (Test-Path -LiteralPath (Join-Path $d 'ran.txt')) { "the fake makensis in $d ran" } }
        Reset-Clone
    }

    Test-Case 'T-L-02' 'the build-id check passes a clean HEAD id and fires on another, a -dirty or a missing id (LA1, L7, T-L-01)' {
        Reset-Clone
        $good = Invoke-StubBuild
        if ($good.Code -ne 0) { "a good build exited $($good.Code): $(($good.Out -split "`n" | Select-Object -Last 6) -join ' / ')" }
        $other = ('0123456789abcdef' * 3).Substring(0, 40)
        $cases = @(
            @('another hash in the daemon', @{ Daemon = "good|$other" }, 'svapna-daemon[^\r\n]*does not carry'),
            @('a -dirty id in the app', @{ App = "good|$sha-dirty" }, 'svapna\.exe carries the -dirty build id'),
            @('no id in the app', @{ App = 'good|' }, 'svapna\.exe does not carry')
        )
        foreach ($c in $cases) {
            Reset-Clone
            $p = $c[1]
            $r = Invoke-StubBuild @p
            Test-Refused $r $c[2] $c[0]
            if (Test-Path -LiteralPath (Join-Path $r.Td "release\bundle\nsis\svapna_${version}_x64-setup.exe")) { "$($c[0]): Tauri's setup was not deleted (LC10)" }
        }
        Reset-Clone
    }

    Test-Case 'T-L-06' 'the import and test-seam checks fire, and a missing dumpbin fails the build (LA6, L7, LC11, LC22, T-L-05)' {
        $cases = @(
            @('a dynamic-CRT daemon', @{ Daemon = "dyncrt|$sha" }, '(?i)svapna-daemon[^\r\n]*imports vcruntime140'),
            @('a delay-loaded WebView2Loader in the app', @{ App = "wv2|$sha" }, '(?i)svapna\.exe imports webview2loader\.dll'),
            @('the test seam in the app', @{ App = "good|$sha test_drop_connection" }, 'test_drop_connection')
        )
        foreach ($c in $cases) {
            Reset-Clone
            $p = $c[1]
            Test-Refused (Invoke-StubBuild @p) $c[2] $c[0]
        }
        Reset-Clone
        $empty = Join-Path $base 'no-vs'
        [void](New-Item -ItemType Directory -Force -Path $empty)
        $r = Invoke-StubBuild -ExtraEnv @{ 'ProgramFiles(x86)' = $empty }
        Test-Refused $r 'vswhere\.exe was not found|dumpbin\.exe was not found' 'no dumpbin'
        if ($r.Calls.Count) { "no dumpbin: pnpm or cargo still ran" }
        Reset-Clone
    }

    Test-Case 'T-L-45' 'build-installer refuses when the build dirtied the checkout (L7)' {
        foreach ($v in @('tracked', 'untracked')) {
            Reset-Clone
            $r = Invoke-StubBuild -Dirty $v
            Test-Refused $r 'not clean after the build' "a $v change"
        }
        Reset-Clone
    }

    Test-Case 'T-L-47' 'the copied installer name, the success report, and a failed run removing the old copy (L1, L7, LC10)' {
        Reset-Clone
        $td = Join-Path $base 'td-47'
        $r = Invoke-StubBuild -Td $td
        if ($r.Code -ne 0) { "build-installer exited $($r.Code)"; return }
        $setup = Join-Path $td "setup\svapna-setup-$version.exe"
        $tauri = Join-Path $td "release\bundle\nsis\svapna_${version}_x64-setup.exe"
        if (-not (Test-Path -LiteralPath $setup)) { "$setup is missing" }
        elseif ((Get-Sha $setup) -ne (Get-Sha $tauri)) { 'the copy differs from Tauri''s installer' }
        if (@(Get-SetupFiles $td).Count -ne 1) { "$(@(Get-SetupFiles $td).Count) setup files" }
        if ($r.Out -notmatch "build-installer: installer\s+$([regex]::Escape($setup))") { 'no installer path line' }
        if ($r.Out -notmatch "build-installer: version\s+$([regex]::Escape($version))") { 'no version line' }
        if ($r.Out -notmatch "build-installer: build id\s+$sha") { 'no build id line' }
        Reset-Clone
        $bad = Invoke-StubBuild -Td $td -Daemon 'good|'
        Test-Refused $bad 'does not carry' 'a failing rebuild'
        Reset-Clone
    }

    Test-Case 'T-L-58' 'build-installer survives tool output on stderr when its own output is captured (L7; cargo prints progress to stderr)' {
        Reset-Clone
        $r = Invoke-StubBuild -ExtraEnv @{ SVAPNA_LA_STDERR = '1' }
        if ($r.Code -ne 0) { "with its output captured (*>&1) and a tool writing to stderr, build-installer exited $($r.Code): $(@($r.Out -split "`n" | Where-Object { $_ -match 'Compiling|NativeCommandError' } | Select-Object -First 2) -join ' / ')" }
        if ($r.Out -notmatch 'build-installer: installer ') { 'no success report' }
        Reset-Clone
    }

    Test-Case 'T-L-09''launcher-la2.ps1 refuses to run on this PC (the suite''s safety rule)' {
        $la2 = Join-Path $root 'scripts\tests\launcher-la2.ps1'
        foreach ($v in @(@{ GITHUB_ACTIONS = $null; RUNNER_ENVIRONMENT = $null }, @{ GITHUB_ACTIONS = 'true'; RUNNER_ENVIRONMENT = $null }, @{ GITHUB_ACTIONS = 'true'; RUNNER_ENVIRONMENT = 'self-hosted' })) {
            $saved = @{}
            foreach ($k in $v.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $v[$k]) }
            try { $r = Invoke-Quiet 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $la2) }
            finally { foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) } }
            if ($r.Code -ne 2 -or $r.Out -notmatch 'refused') { "with GITHUB_ACTIONS=$($v.GITHUB_ACTIONS) RUNNER_ENVIRONMENT=$($v.RUNNER_ENVIRONMENT) it exited $($r.Code): $($r.Out)" }
        }
    }

    Test-Case 'T-L-55' 'the package changes no daemon, protocol or window code and adds no dependency (N2, N3, LC19)' {
        $mb = (Invoke-Quiet 'git' @('-C', $root, 'merge-base', 'HEAD', 'main')).Out.Trim()
        if ($mb -notmatch '^[0-9a-f]{40}$') { "no merge base with main: $mb"; return }
        $files = @((Invoke-Quiet 'git' @('-C', $root, 'diff', '--name-only', $mb, 'HEAD')).Out -split "`n" | Where-Object { $_ })
        foreach ($f in $files) {
            if ($f -match '^(crates/|app/src/|app/src-tauri/src/|app/src-tauri/capabilities/|app/src-tauri/permissions/)' -or $f -in @('app/src-tauri/build.rs', 'app/src-tauri/Cargo.toml', 'app/src-tauri/tauri.conf.json', 'app/package.json', 'app/pnpm-lock.yaml')) { "the package changes $f" }
        }
        foreach ($f in @('Cargo.lock', 'Cargo.toml')) {
            $d = (Invoke-Quiet 'git' @('-C', $root, 'diff', '-U0', $mb, 'HEAD', '--', $f)).Out -split "`n"
            foreach ($l in $d) { if ($l -match '^[+-](?![+-])' -and $l -notmatch '^[+-]version = "0\.(0\.0|1\.0)"$') { "${f}: a change beyond the version: $l" } }
        }
    }

    Test-Case 'T-L-31' 'dev-app keeps a preset home and WebView2 folder; T-P1.6-189 still passes (LA5, L9)' {
        $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
        $devDaemon = [System.IO.Path]::GetFullPath((Join-Path $target 'debug\svapna-daemon.exe'))
        if (@(Get-ProcsAt $devDaemon).Count) { 'SKIP: a workspace daemon is running (maybe Paril''s); the dev script''s rebuild would stop it'; return }
        $h = Join-Path $base 'dev-home'; $w = Join-Path $base 'dev-webview2'; $s = Join-Path $base 'dev-stub'
        [void](New-Item -ItemType Directory -Force -Path $h, $w, $s)
        $record = Join-Path $s 'record.txt'
        [System.IO.File]::WriteAllText((Join-Path $s 'pnpm.cmd'), "@echo ARGS=%*>`"$record`"`r`n@echo SVAPNA_HOME=%SVAPNA_HOME%>>`"$record`"`r`n@echo WEBVIEW2=%WEBVIEW2_USER_DATA_FOLDER%>>`"$record`"`r`n@exit /b 0`r`n")
        $saved = @{ PATH = $env:PATH; SVAPNA_HOME = $env:SVAPNA_HOME; WEBVIEW2_USER_DATA_FOLDER = $env:WEBVIEW2_USER_DATA_FOLDER }
        try {
            $env:PATH = "$s;$env:PATH"; $env:SVAPNA_HOME = $h; $env:WEBVIEW2_USER_DATA_FOLDER = $w
            $r = Invoke-Quiet 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $root 'scripts\dev-app.ps1'))
        }
        finally { foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) } }
        try {
            if ($r.Code -ne 0) { "dev-app exited $($r.Code): $(($r.Out -split "`n" | Select-Object -Last 4) -join ' / ')" }
            $rec = @(if (Test-Path -LiteralPath $record) { [System.IO.File]::ReadAllLines($record) })
            if ($rec -notcontains 'ARGS=tauri dev') { "pnpm ran with: $($rec -join ' | ')" }
            if ($rec -notcontains "SVAPNA_HOME=$h") { "pnpm saw: $($rec -join ' | ')" }
            if ($rec -notcontains "WEBVIEW2=$w") { "pnpm saw: $($rec -join ' | ')" }
            if (-not (Wait-Until { Test-Path -LiteralPath (Join-Path $h 'daemon\token') } 10)) { 'the daemon dev-app started does not serve the preset home' }
        }
        finally { Stop-At $devDaemon }
        $r189 = Invoke-Quiet 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $root 'scripts\tests\p1.6-dev-app.ps1'))
        if ($r189.Code -ne 0 -or $r189.Out -notmatch 'PASS T-P1\.6-189') { "T-P1.6-189: $(($r189.Out -split "`n" | Select-Object -Last 4) -join ' / ')" }
    }

    Test-Case 'T-L-37' 'window-test.ps1 runs the app on a temp home and cleans up its daemon (L10, LC17)' {
        $exe = @((Join-Path $TargetDir 'release\svapna.exe'), (Join-Path $root 'target\release\svapna-app.exe')) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
        if (-not $exe) { 'SKIP: no built app (run with -Real, or build the release app)'; return }
        $daemon = Join-Path (Split-Path -Parent $exe) 'svapna-daemon.exe'
        if (@(Get-ProcsAt $daemon).Count) { "SKIP: a daemon from $daemon is already running"; return }
        $realBefore = Test-PipeServing $realPipe
        $tempBefore = @(Get-ChildItem -LiteralPath ([System.IO.Path]::GetTempPath()) -Directory -Filter 'svapna-window-test-*' | ForEach-Object { $_.Name })
        $r = Invoke-Quiet 'powershell' @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $root 'scripts\tests\window-test.ps1'), '-ExePath', $exe)
        if ($r.Code -ne 0 -or $r.Out -notmatch 'PASS T-P1\.0-49') { "window-test: $(($r.Out -split "`n" | Select-Object -Last 4) -join ' / ')" }
        if (@(Get-ProcsAt $daemon).Count) { 'a daemon from the app''s folder is still running'; Stop-At $daemon }
        if ((Test-PipeServing $realPipe) -ne $realBefore) { 'the real home''s pipe changed state' }
        $left = @(Get-ChildItem -LiteralPath ([System.IO.Path]::GetTempPath()) -Directory -Filter 'svapna-window-test-*' | Where-Object { $tempBefore -notcontains $_.Name })
        if ($left.Count) { "window-test left $($left[0].FullName)" }
    }

    if ($Real) {
        $realTd = $TargetDir
        $realLog = Join-Path $base 'real-build.log'
        $realRun = $null
        $nsisA = Join-Path $base 'real-nsisA'; $nsisB = Join-Path $base 'real-nsisB'
        if (@('T-L-03', 'T-L-04', 'T-L-07', 'T-L-46 (real)', 'T-L-22') | Where-Object { Select-Case $_ }) {
            Initialize-Clone
            Reset-Clone
            Initialize-Fixtures
            [void](New-Item -ItemType Directory -Force -Path $nsisA, $nsisB)
            foreach ($d in @($nsisA, $nsisB)) { Copy-Item -LiteralPath (Join-Path $fx 'makensis.exe') -Destination (Join-Path $d 'makensis.exe') -Force }
            Write-Host "launcher-on-demand: real build of $sha in $tc into $realTd (log $realLog)"
            $saved = @{ NSIS_PATH = $env:NSIS_PATH; PATH = $env:PATH }
            try {
                $env:NSIS_PATH = $nsisA
                $env:PATH = "$nsisB;$env:PATH"
                $bp = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $tc 'scripts\build-installer.ps1'), '-TargetDir', $realTd) -Wait -PassThru -NoNewWindow -RedirectStandardOutput $realLog -RedirectStandardError "$realLog.err"
                $realCode = $bp.ExitCode
            }
            finally { foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) } }
            $realRun = @{ Code = $realCode; Out = ([System.IO.File]::ReadAllText($realLog) + "`n" + [System.IO.File]::ReadAllText("$realLog.err")) }
            Write-Host "launcher-on-demand: the real build exited $realCode"
        }

        Test-Case 'T-L-03' 'a real build from a clean clone: one installer, HEAD''s clean id in both exes, own target folder, clean after (LA1, L1, L3, L7, T-L-01, T-L-05)' {
            if ($realRun.Code -ne 0) { "build-installer exited $($realRun.Code): $(($realRun.Out -split "`n" | Select-Object -Last 8) -join ' / ')"; return }
            $setup = Join-Path $realTd "setup\svapna-setup-$version.exe"
            $tauri = Join-Path $realTd "release\bundle\nsis\svapna_${version}_x64-setup.exe"
            if (-not (Test-Path -LiteralPath $setup)) { "$setup is missing" } elseif ((Get-Sha $setup) -ne (Get-Sha $tauri)) { 'the copy differs from Tauri''s installer' }
            if ($realRun.Out -notmatch "build-installer: build id\s+$sha") { 'no build id line with the clone''s HEAD' }
            if ($realRun.Out -notmatch "build-installer: version\s+0\.1\.0") { 'the version is not 0.1.0' }
            foreach ($exe in @('svapna.exe', 'svapna-daemon.exe')) {
                $p = Join-Path $realTd "release\$exe"
                if (-not (Test-Path -LiteralPath $p)) { "$p is missing"; continue }
                $t = Get-Latin1 $p
                if (-not $t.Contains($sha)) { "$exe does not carry $sha" }
                if ($t.Contains("$sha-dirty")) { "$exe carries $sha-dirty" }
            }
            if ((Get-Latin1 (Join-Path $realTd 'release\svapna.exe')).Contains('test_drop_connection')) { 'svapna.exe carries the test seam' }
            if (Test-Path -LiteralPath (Join-Path $tc 'target\release')) { 'the build wrote the clone''s target\release' }
            $st = (Invoke-Quiet 'git' @('-C', $tc, 'status', '--porcelain', '--untracked-files=all')).Out
            if ($st.Trim()) { "the clone is not clean after the build: $st" }
            $sevenZip = @((Get-Command '7z.exe' -ErrorAction SilentlyContinue | ForEach-Object { $_.Source }), (Join-Path $env:ProgramFiles '7-Zip\7z.exe')) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1
            if ($sevenZip) {
                $list = (Invoke-Quiet $sevenZip @('l', '-ba', '-slt', $setup)).Out
                $paths = @([regex]::Matches($list, '(?m)^Path = (.+)$') | ForEach-Object { $_.Groups[1].Value.Trim() } | Where-Object { $_ -notmatch '^\$PLUGINSDIR' -and $_ -notmatch '^\$R0' })
                Write-Host "     payload (7-Zip): $($paths -join ', ')"
            }
        }

        Test-Case 'T-L-04' 'the staged sidecar is the daemon just built, and git ignores it (L7, L1)' {
            if ($realRun.Code -ne 0) { 'SKIP: the real build failed'; return }
            $side = Join-Path $tc 'app\src-tauri\binaries\svapna-daemon-x86_64-pc-windows-msvc.exe'
            if (-not (Test-Path -LiteralPath $side)) { "$side is missing"; return }
            if ((Get-Sha $side) -ne (Get-Sha (Join-Path $realTd 'release\svapna-daemon.exe'))) { 'the staged sidecar differs from the built daemon' }
            if ((Invoke-Quiet 'git' @('-C', $tc, 'check-ignore', '-q', 'app/src-tauri/binaries/svapna-daemon-x86_64-pc-windows-msvc.exe')).Code -ne 0) { 'git does not ignore the staged sidecar' }
        }

        Test-Case 'T-L-07' 'neither built exe imports a VC++ redistributable DLL or WebView2Loader.dll (LA6, L4)' {
            if ($realRun.Code -ne 0) { 'SKIP: the real build failed'; return }
            $dumpbin = Find-Dumpbin
            if (-not $dumpbin) { 'dumpbin not found through vswhere'; return }
            foreach ($exe in @('svapna.exe', 'svapna-daemon.exe')) {
                $imp = Get-Imports $dumpbin (Join-Path $realTd "release\$exe")
                if ($imp.Normal.Count -eq 0) { "dumpbin listed no imports for $exe" }
                foreach ($d in @($imp.Normal + $imp.Delay)) { if ($d -imatch $forbidden) { "$exe imports $d" } }
                Write-Host "     ${exe}: $(@($imp.Normal) -join ', ')$(if ($imp.Delay.Count) { '; delay: ' + (@($imp.Delay) -join ', ') })"
            }
        }

        Test-Case 'T-L-46 (real)' 'the real build used Tauri''s own NSIS, never a makensis from NSIS_PATH or PATH (L7, N3)' {
            if ($null -eq $realRun) { 'SKIP: no real build'; return }
            foreach ($d in @($nsisA, $nsisB)) { if (Test-Path -LiteralPath (Join-Path $d 'ran.txt')) { "the fake makensis in $d ran" } }
            if (-not (Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'tauri\NSIS-3.13'))) { 'Tauri''s NSIS 3.13 is not in %LOCALAPPDATA%\tauri\NSIS-3.13' }
        }

        Test-Case 'T-L-22' 'the built app, copied to a temp folder and run on a temp home, starts its daemon from there and the daemon outlives the window (LA3, K22)' {
            if ($realRun.Code -ne 0) { 'SKIP: the real build failed'; return }
            $dir = Join-Path $base 'app copy'
            [void](New-Item -ItemType Directory -Force -Path $dir)
            foreach ($exe in @('svapna.exe', 'svapna-daemon.exe')) { Copy-Item -LiteralPath (Join-Path $realTd "release\$exe") -Destination (Join-Path $dir $exe) }
            $h = Join-Path $base 'la3-home'; $w = Join-Path $base 'la3-webview2'
            [void](New-Item -ItemType Directory -Force -Path $h, $w)
            $daemon = Join-Path $dir 'svapna-daemon.exe'
            $realBefore = Test-PipeServing $realPipe
            $saved = @{ SVAPNA_HOME = $env:SVAPNA_HOME; WEBVIEW2_USER_DATA_FOLDER = $env:WEBVIEW2_USER_DATA_FOLDER }
            try { $env:SVAPNA_HOME = $h; $env:WEBVIEW2_USER_DATA_FOLDER = $w; $p = Start-Process -FilePath (Join-Path $dir 'svapna.exe') -PassThru }
            finally { foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) } }
            try {
                [void](Wait-Until { $p.Refresh(); $p.HasExited -or $p.MainWindowHandle -ne [IntPtr]::Zero } 30)
                if ($p.HasExited -or $p.MainWindowHandle -eq [IntPtr]::Zero) { 'no window within 30 s'; return }
                if ($p.MainWindowTitle -ne 'svapna') { "the window title is '$($p.MainWindowTitle)'" }
                $pipe = Get-PipeName $h
                if (-not (Wait-Until { Test-PipeServing $pipe } 15)) { 'no daemon serves the temp home' }
                if (@(Get-ProcsAt $daemon).Count -ne 1) { "$(@(Get-ProcsAt $daemon).Count) daemons run from the app's folder" }
                if (-not (Test-Path -LiteralPath (Join-Path $h 'daemon\token'))) { 'no token file in the temp home' }
                [void]$p.CloseMainWindow()
                if (-not $p.WaitForExit(15000)) { 'the app did not exit within 15 s of closing' } elseif ($p.ExitCode -ne 0) { "the app exited $($p.ExitCode)" }
                Start-Sleep -Seconds 5
                if (@(Get-ProcsAt $daemon).Count -ne 1 -or -not (Test-PipeServing $pipe)) { 'the daemon did not outlive the window' }
                $log = Join-Path $h 'logs\app.log'
                if ((Test-Path -LiteralPath $log) -and ([System.IO.File]::ReadAllText($log) -match 'close with the app')) { 'app.log says the daemon will close with the app' }
                if (@(Get-ChildItem -LiteralPath $w -Force -ErrorAction SilentlyContinue).Count -eq 0) { 'nothing was written to the temp WebView2 folder' }
                if ((Test-PipeServing $realPipe) -ne $realBefore) { 'the real home''s pipe changed state' }
            }
            finally { Stop-At (Join-Path $dir 'svapna.exe'); Stop-At $daemon }
        }
    }
}
finally {
    foreach ($n in $savedEnv.Keys) { [Environment]::SetEnvironmentVariable($n, $savedEnv[$n]) }
    if ($KeepTemp) { Write-Host "launcher-on-demand: kept $base" }
    else { Start-Sleep -Milliseconds 500; Remove-Item -LiteralPath $base -Recurse -Force -ErrorAction SilentlyContinue }
}

Write-Host ''
if ($script:failures.Count -gt 0) {
    Write-Host "launcher-on-demand: $($script:failures.Count) failed, $($script:passed) passed, $($script:skipped) skipped:"
    $script:failures | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "launcher-on-demand: all $($script:passed) passed, $($script:skipped) skipped."
exit 0
