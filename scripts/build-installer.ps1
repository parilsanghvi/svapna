# Builds svapna's per-user NSIS installer from a clean checkout and checks both exes before reporting success (launcher spec L7, L4, LA1, LA6, LC1, LC7-LC11, LC22); usage in docs/launcher.md.
[CmdletBinding()]
param(
    [string]$TargetDir = '',
    [switch]$ChildProcess
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# LC7: the work runs in a child powershell, so no environment change reaches the caller's session; its stderr is never a failure, only its exit code.
if (-not $ChildProcess) {
    $childArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $PSCommandPath, '-ChildProcess')
    if ($TargetDir) { $childArgs += @('-TargetDir', $TargetDir) }
    $ErrorActionPreference = 'Continue'
    & powershell @childArgs
    exit $LASTEXITCODE
}

$ErrorActionPreference = 'Continue'
$root = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()
$ErrorActionPreference = 'Stop'
if ($LASTEXITCODE -ne 0 -or -not $root) { Write-Host 'build-installer: not inside a git work tree.'; exit 1 }
$root = [System.IO.Path]::GetFullPath($root)
if (-not $TargetDir) { $TargetDir = Join-Path $root 'target\installer' }
$TargetDir = [System.IO.Path]::GetFullPath($TargetDir)
$outDir = Join-Path $TargetDir 'setup'

$triple = 'x86_64-pc-windows-msvc'
$tauriDir = Join-Path $root 'app\src-tauri'
$releaseConfig = Join-Path $tauriDir 'tauri.release.conf.json'
$sidecarDir = Join-Path $tauriDir 'binaries'
$sidecar = Join-Path $sidecarDir "svapna-daemon-$triple.exe"
$forbiddenImports = '^(vcruntime140.*|msvcp140.*|concrt140.*|vccorlib140.*|webview2loader)\.dll$'

function Stop-Build([string]$Message) {
    Write-Host "build-installer: $Message"
    exit 1
}

# Native tools report failure through $LASTEXITCODE; their stderr is never a failure itself.
function Invoke-Native([string]$What, [scriptblock]$Command) {
    Write-Host ''
    Write-Host "==> $What"
    $global:LASTEXITCODE = 0
    $ErrorActionPreference = 'Continue'
    & $Command
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { Stop-Build "$What failed (exit code $code)." }
}

# P1.1 K2's clean test, the same git status the build id comes from.
function Assert-Clean([string]$When) {
    $ErrorActionPreference = 'Continue'
    $status = @(& git -C $root --no-optional-locks status --porcelain --untracked-files=normal)
    if ($LASTEXITCODE -ne 0) { Stop-Build "git status failed $When." }
    if ($status.Count -gt 0) {
        $status | ForEach-Object { Write-Host "  $_" }
        Stop-Build "the checkout is not clean $When; commit or remove the changes above (P1.1 K2)."
    }
}

# LC11: no dumpbin means no import check, so the build fails.
function Find-Dumpbin {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $vswhere)) { Stop-Build "vswhere.exe was not found at $vswhere; install the Visual Studio Build Tools (README)." }
    $ErrorActionPreference = 'Continue'
    $found = @(& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Where-Object { $_ })
    if ($LASTEXITCODE -ne 0 -or $found.Count -eq 0) { Stop-Build 'dumpbin.exe was not found through vswhere; install the MSVC x64 build tools (README).' }
    @($found | Sort-Object)[-1]
}

function Test-Makensis([string]$Dir) {
    try { Test-Path -LiteralPath (Join-Path $Dir.Trim('"') 'makensis.exe') -PathType Leaf } catch { $false }
}

function Get-ExeText([string]$Exe) {
    [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($Exe))
}

# LA1: the exe carries HEAD's 40-character build id and was not built from a dirty tree.
function Test-BuildId([string]$Exe, [string]$Hash) {
    $text = Get-ExeText $Exe
    if ($text.IndexOf($Hash, [System.StringComparison]::Ordinal) -lt 0) { return "$Exe does not carry HEAD's build id $Hash" }
    if ($text.IndexOf("$Hash-dirty", [System.StringComparison]::Ordinal) -ge 0) { return "$Exe carries the -dirty build id $Hash-dirty" }
    return $null
}

# LA6: no Visual C++ redistributable DLL or WebView2Loader.dll among the imports or delay imports.
function Test-Imports([string]$Dumpbin, [string]$Exe) {
    $ErrorActionPreference = 'Continue'
    $global:LASTEXITCODE = 0
    $lines = @(& $Dumpbin /nologo /dependents $Exe)
    if ($LASTEXITCODE -ne 0) { return @("dumpbin /dependents failed on $Exe (exit code $LASTEXITCODE)") }
    $dlls = @($lines | ForEach-Object { $_.Trim() } | Where-Object { $_ -match '^[^\s:\\]+\.dll$' })
    if ($dlls.Count -eq 0) { return @("dumpbin listed no DLLs for $Exe") }
    Write-Host "    $([System.IO.Path]::GetFileName($Exe)): $($dlls -join ', ')"
    @($dlls | Where-Object { $_ -imatch $forbiddenImports } | ForEach-Object { "$Exe imports $_" })
}

foreach ($tool in @('git', 'cargo', 'pnpm')) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { Stop-Build "'$tool' was not found on PATH (README)." }
}
if (-not (Test-Path -LiteralPath $releaseConfig)) { Stop-Build "$releaseConfig is missing." }
$dumpbin = Find-Dumpbin

Assert-Clean 'before the build'
$ErrorActionPreference = 'Continue'
$hash = "$(& git -C $root rev-parse --verify HEAD)".Trim()
$ErrorActionPreference = 'Stop'
if ($LASTEXITCODE -ne 0 -or $hash -notmatch '^[0-9a-f]{40}$') { Stop-Build 'could not read the HEAD commit.' }

# Tauri uses a makensis from NSIS_PATH or PATH before its own hash-checked NSIS download, so neither may offer one.
Remove-Item -LiteralPath 'Env:NSIS_PATH' -ErrorAction SilentlyContinue
$env:PATH = @("$env:PATH" -split ';' | Where-Object { $_ -and -not (Test-Makensis $_) }) -join ';'
$env:CARGO_INCREMENTAL = '0'
$env:RUSTFLAGS = ("$env:RUSTFLAGS".Trim() + ' -C target-feature=+crt-static').Trim()
$env:CARGO_TARGET_DIR = $TargetDir
Set-Location -LiteralPath $root

Invoke-Native 'pnpm install --frozen-lockfile' { & pnpm --dir app install --frozen-lockfile }
Invoke-Native 'cargo build --release --locked -p svapna-daemon' { & cargo build --release --locked -p svapna-daemon }

$daemon = Join-Path $TargetDir 'release\svapna-daemon.exe'
if (-not (Test-Path -LiteralPath $daemon)) { Stop-Build "$daemon was not built." }
if (Test-Path -LiteralPath $sidecarDir) { Remove-Item -LiteralPath $sidecarDir -Recurse -Force }
[void](New-Item -ItemType Directory -Path $sidecarDir)
Copy-Item -LiteralPath $daemon -Destination $sidecar
Write-Host "build-installer: staged the daemon as $sidecar"

Invoke-Native 'tauri build (release config, NSIS)' { & pnpm --dir app exec tauri build --config $releaseConfig '--' --locked }

$version = ([regex]::Match([System.IO.File]::ReadAllText((Join-Path $root 'Cargo.toml')), '(?ms)^\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"')).Groups[1].Value
if (-not $version) { Stop-Build 'could not read [workspace.package] version from Cargo.toml.' }
$tauriSetup = Join-Path $TargetDir "release\bundle\nsis\svapna_${version}_x64-setup.exe"
if (-not (Test-Path -LiteralPath $tauriSetup)) { Stop-Build "Tauri's installer $tauriSetup was not found." }
$app = Join-Path $TargetDir 'release\svapna.exe'
if (-not (Test-Path -LiteralPath $app)) { Stop-Build "$app was not found." }
if (Test-Path -LiteralPath $outDir) { Get-ChildItem -LiteralPath $outDir -Filter 'svapna-setup-*.exe' -File | Remove-Item -Force }

Write-Host ''
Write-Host '==> build id, import and test-seam checks (LA1, LA6, LC22)'
$problems = @()
foreach ($exe in @($app, $sidecar)) {
    $p = Test-BuildId $exe $hash
    if ($p) { $problems += $p }
    $problems += @(Test-Imports $dumpbin $exe)
}
if ((Get-ExeText $app).IndexOf('test_drop_connection', [System.StringComparison]::Ordinal) -ge 0) { $problems += "$app contains the test seam's test_drop_connection command" }
# Claude C6 R8: only a test build may hold our own sign-in.
foreach ($text in @('print-credentials', 'oauth-2025-04-20')) {
    if ((Get-ExeText $sidecar).IndexOf($text, [System.StringComparison]::Ordinal) -ge 0) { $problems += "$sidecar contains the test sign-in's $text" }
}
if ($problems.Count -gt 0) {
    $problems | ForEach-Object { Write-Host "  $_" }
    Remove-Item -LiteralPath $tauriSetup -Force
    Stop-Build 'the built exes failed the checks above, so the installer was deleted.'
}

Assert-Clean 'after the build'

if (-not (Test-Path -LiteralPath $outDir)) { [void](New-Item -ItemType Directory -Path $outDir) }
$setup = Join-Path $outDir "svapna-setup-$version.exe"
Copy-Item -LiteralPath $tauriSetup -Destination $setup

Write-Host ''
Write-Host "build-installer: installer $setup"
Write-Host "build-installer: version   $version"
Write-Host "build-installer: build id  $hash"
exit 0
