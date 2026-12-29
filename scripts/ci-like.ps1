# Runs one command the way GitHub's Windows runner would: 4 CPUs, 4 test threads, 4 build jobs, no git identity (docs/development-process.md).
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci-like.ps1 cargo test -p svapna-agent --test p2_2
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# No param block: a declared parameter would swallow the command's own options, such as -Command.
if ($args.Count -lt 1) { Write-Error 'usage: ci-like.ps1 <command> [arguments...]' }
$Command = $args[0]
$Arguments = @($args | Select-Object -Skip 1)

$cpus = 4
$self = [System.Diagnostics.Process]::GetCurrentProcess()
$all = [int64]$self.ProcessorAffinity
$mask = [int64]0
$taken = 0
for ($bit = 0; $bit -lt 64 -and $taken -lt $cpus; $bit++) {
    if ($all -band ([int64]1 -shl $bit)) { $mask = $mask -bor ([int64]1 -shl $bit); $taken++ }
}
# Child processes, git and the test binaries included, inherit this affinity.
$self.ProcessorAffinity = [IntPtr]$mask

$env:RUST_TEST_THREADS = "$cpus"
$env:CARGO_BUILD_JOBS = "$cpus"

$empty = Join-Path ([System.IO.Path]::GetTempPath()) "svapna-ci-like-$PID.gitconfig"
[System.IO.File]::WriteAllText($empty, '')
$env:GIT_CONFIG_GLOBAL = $empty
foreach ($name in 'GIT_AUTHOR_NAME', 'GIT_AUTHOR_EMAIL', 'GIT_COMMITTER_NAME', 'GIT_COMMITTER_EMAIL', 'EMAIL') {
    Remove-Item "Env:$name" -ErrorAction SilentlyContinue
}

Write-Host ("ci-like: {0} CPUs (mask 0x{1:X}), RUST_TEST_THREADS={0}, CARGO_BUILD_JOBS={0}, empty global git config" -f $taken, $mask)
try {
    & $Command @Arguments
    $code = $LASTEXITCODE
} finally {
    Remove-Item $empty -ErrorAction SilentlyContinue
}
exit $code
