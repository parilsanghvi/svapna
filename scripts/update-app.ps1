# Updates the installed svapna to origin/main: builds the installer in its own worktree and runs it with /S /UPDATE (launcher spec L8, LA4, LC5, LC7, LC20); usage in docs/launcher.md.
[CmdletBinding()]
param(
    [string]$WorktreePath = 'E:\svapna-update',
    [string]$TargetDir = '',
    [switch]$ChildProcess
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# LC7: the work runs in a child powershell, so no environment change reaches the caller's session; its stderr is never a failure, only its exit code.
if (-not $ChildProcess) {
    $childArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $PSCommandPath, '-ChildProcess', '-WorktreePath', $WorktreePath)
    if ($TargetDir) { $childArgs += @('-TargetDir', $TargetDir) }
    $ErrorActionPreference = 'Continue'
    & powershell @childArgs
    exit $LASTEXITCODE
}

function Stop-Update([string]$Message) {
    Write-Host "update-app: $Message"
    exit 1
}

function Invoke-Git([string[]]$Arguments) {
    $global:LASTEXITCODE = 0
    $ErrorActionPreference = 'Continue'
    $out = & git @Arguments
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { Stop-Update "git $($Arguments -join ' ') failed (exit code $code)." }
    "$out".Trim()
}

# The installed folder from the per-user uninstall key the installer writes, with its quotes stripped.
function Get-InstallFolder {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\svapna'
    $item = Get-ItemProperty -LiteralPath $key -Name 'InstallLocation' -ErrorAction SilentlyContinue
    if ($null -eq $item -or -not "$($item.InstallLocation)".Trim('"').Trim()) { return $null }
    [System.IO.Path]::GetFullPath("$($item.InstallLocation)".Trim().Trim('"'))
}

# Matched by full path, never by name: the dev daemon has the same name.
function Assert-NotRunning([string]$Folder, [string]$When) {
    $exes = @('svapna.exe', 'svapna-daemon.exe') | ForEach-Object { [System.IO.Path]::GetFullPath((Join-Path $Folder $_)) }
    $running = @(Get-Process -Name 'svapna', 'svapna-daemon' -ErrorAction SilentlyContinue | Where-Object {
            $_.Path -and ($exes -icontains [System.IO.Path]::GetFullPath($_.Path))
        })
    if ($running.Count -gt 0) {
        $running | ForEach-Object { Write-Host "  running: $($_.Path) (pid $($_.Id))" }
        Stop-Update "svapna is running from $Folder $When. Open svapna, choose Quit daemon, close it, then run this again."
    }
}

function Get-BuildIdProblem([string]$Exe, [string]$Hash) {
    if (-not (Test-Path -LiteralPath $Exe)) { return "$Exe is missing" }
    $text = [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($Exe))
    if ($text.IndexOf($Hash, [System.StringComparison]::Ordinal) -lt 0) { return "$Exe does not carry build id $Hash" }
    if ($text.IndexOf("$Hash-dirty", [System.StringComparison]::Ordinal) -ge 0) { return "$Exe carries the -dirty build id $Hash-dirty" }
    return $null
}

$install = Get-InstallFolder
if (-not $install) { Stop-Update 'svapna is not installed for this user. Run the installer by hand the first time (docs/launcher.md).' }
Write-Host "update-app: installed in $install"
Assert-NotRunning $install 'now'

$ErrorActionPreference = 'Continue'
$repo = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()
$ErrorActionPreference = 'Stop'
if ($LASTEXITCODE -ne 0 -or -not $repo) { Stop-Update 'not inside a git work tree.' }
$Worktree = [System.IO.Path]::GetFullPath($WorktreePath)
if (-not $TargetDir) { $TargetDir = Join-Path $Worktree 'target\installer' }
$TargetDir = [System.IO.Path]::GetFullPath($TargetDir)

[void](Invoke-Git @('-C', $repo, 'fetch', 'origin'))
$main = Invoke-Git @('-C', $repo, 'rev-parse', '--verify', 'origin/main^{commit}')

if (-not (Test-Path -LiteralPath $Worktree)) {
    [void](Invoke-Git @('-C', $repo, 'worktree', 'prune'))
    [void](Invoke-Git @('-C', $repo, 'worktree', 'add', '--detach', $Worktree, $main))
}
else {
    $top = Invoke-Git @('-C', $Worktree, 'rev-parse', '--show-toplevel')
    if ([System.IO.Path]::GetFullPath($top) -ine $Worktree) { Stop-Update "$Worktree exists but is not a git worktree of its own." }
    $common = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($Worktree, (Invoke-Git @('-C', $Worktree, 'rev-parse', '--git-common-dir'))))
    $repoCommon = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($repo, (Invoke-Git @('-C', $repo, 'rev-parse', '--git-common-dir'))))
    if ($common -ine $repoCommon) { Stop-Update "$Worktree belongs to another repository." }
    $dirty = Invoke-Git @('-C', $Worktree, '--no-optional-locks', 'status', '--porcelain', '--untracked-files=normal')
    if ($dirty) { Stop-Update "$Worktree has changes; it only ever builds origin/main, so remove them and run this again." }
    [void](Invoke-Git @('-C', $Worktree, 'checkout', '--detach', $main))
}
$head = Invoke-Git @('-C', $Worktree, 'rev-parse', '--verify', 'HEAD')
if ($head -ne $main) { Stop-Update "$Worktree is at $head, not origin/main ($main)." }
Write-Host "update-app: building origin/main $main in $Worktree"

$outDir = Join-Path $TargetDir 'setup'
$ErrorActionPreference = 'Continue'
& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Worktree 'scripts\build-installer.ps1') -TargetDir $TargetDir
$buildCode = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
if ($buildCode -ne 0) { Stop-Update "the installer build failed (exit code $buildCode)." }
$setups = @(Get-ChildItem -LiteralPath $outDir -Filter 'svapna-setup-*.exe' -File)
if ($setups.Count -ne 1) { Stop-Update "expected one installer in $outDir, found $($setups.Count)." }

Assert-NotRunning $install 'after the build'
Write-Host "update-app: running $($setups[0].FullName) /S /UPDATE"
$p = Start-Process -FilePath $setups[0].FullName -ArgumentList '/S', '/UPDATE' -Wait -PassThru
if ($p.ExitCode -ne 0) { Stop-Update "the installer failed (exit code $($p.ExitCode)); see the message above if it printed one." }

$problems = @(@('svapna.exe', 'svapna-daemon.exe') | ForEach-Object { Get-BuildIdProblem (Join-Path $install $_) $main } | Where-Object { $_ })
if ($problems.Count -gt 0) {
    $problems | ForEach-Object { Write-Host "  $_" }
    Stop-Update 'the installed exes do not carry the new build id.'
}
Write-Host "update-app: svapna in $install is now at $main."
exit 0
