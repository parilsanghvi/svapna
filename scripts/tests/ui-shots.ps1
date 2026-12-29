# On-demand UI screenshots (UI fix round U0): the preview page on Vite with a mock relay, shot in Edge by ui-shots.mjs; before and after sets go in each UI PR. The daily run starts ui-shots.mjs by itself.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$PlaywrightCore,
    [string]$Out = '',
    [string[]]$Only = @(),
    [int]$Port = 5179
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = [System.IO.Path]::GetFullPath("$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim())
$app = Join-Path $root 'app'
$vite = Join-Path $app 'node_modules\vite\bin\vite.js'
if (-not (Test-Path -LiteralPath (Join-Path $PlaywrightCore 'index.mjs') -PathType Leaf)) { Write-Host "ui-shots: no playwright-core package at '$PlaywrightCore'."; exit 2 }
if (-not (Test-Path -LiteralPath $vite -PathType Leaf)) { Write-Host 'ui-shots: app/node_modules has no Vite; run pnpm install in app first.'; exit 2 }
if (-not $Out) { $Out = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-shots-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
$Out = [System.IO.Path]::GetFullPath($Out)
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })

$log = Join-Path ([System.IO.Path]::GetTempPath()) ('svapna-shots-vite-' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.log')
$server = Start-Process -FilePath 'node' -ArgumentList @("`"$vite`"", '--port', "$Port", '--strictPort') -WorkingDirectory $app -NoNewWindow -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err"
try {
    $url = "http://localhost:$Port"
    $ready = $false
    for ($i = 0; $i -lt 60 -and -not $ready; $i++) {
        Start-Sleep -Milliseconds 500
        if ($server.HasExited) { break }
        try { $ready = (Invoke-WebRequest -Uri "$url/preview/index.html" -UseBasicParsing -TimeoutSec 2).StatusCode -eq 200 } catch { $ready = $false }
    }
    if (-not $ready) { Write-Host "ui-shots: Vite did not answer on $url; see $log."; exit 1 }
    & node (Join-Path $PSScriptRoot 'ui-shots.mjs') --playwright $PlaywrightCore --url $url --out $Out "--only=$($Only -join ',')"
    $code = $LASTEXITCODE
    Write-Host "ui-shots: shots in $Out"
    exit $code
}
finally {
    if (-not $server.HasExited) { & taskkill /PID $server.Id /T /F | Out-Null }
}
