<#
.SYNOPSIS
    Regenerates the TypeScript types that ts-rs derives from the Rust
    protocol types (P1.0 C13). This is the one documented command for it.

.DESCRIPTION
    Empties the output folder, then runs the ts-rs export tests
    (`cargo test export_bindings`) with TS_RS_EXPORT_DIR pointing at it.
    With no ts-rs types in the workspace yet, it produces an empty folder.

.PARAMETER OutDir
    Where to write the types. Defaults to app/src/generated. The CI freshness
    check passes a temporary folder.
#>
[CmdletBinding()]
param(
    [string]$OutDir
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (& git rev-parse --show-toplevel).Trim()
if ($LASTEXITCODE -ne 0) { throw 'gen-types: not inside a git work tree.' }
Set-Location -LiteralPath $root

if (-not $OutDir) { $OutDir = Join-Path $root 'app/src/generated' }
if (Test-Path -LiteralPath $OutDir) {
    Remove-Item -LiteralPath $OutDir -Recurse -Force
}
New-Item -ItemType Directory -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path

$env:TS_RS_EXPORT_DIR = $OutDir
& cargo test --workspace --locked export_bindings
if ($LASTEXITCODE -ne 0) {
    Write-Host 'gen-types: cargo test export_bindings failed.'
    exit 1
}
Write-Host "gen-types: types written to $OutDir"
exit 0
