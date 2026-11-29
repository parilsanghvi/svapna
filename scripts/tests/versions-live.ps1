<#
.SYNOPSIS
    On-demand live versions check for P1.0 A7, M12, M12a (T-P1.0-45, C17):
    for every row in docs/versions.md, looks up the registry and checks the
    pin was the newest stable release published on or before its "Checked"
    date, or that the row gives a reason (M12a). Needs network access.

      powershell -NoProfile -ExecutionPolicy Bypass -File scripts/tests/versions-live.ps1

.DESCRIPTION
    Sources: crates.io, registry.npmjs.org, nodejs.org/dist/index.json,
    static.rust-lang.org, and the GitHub REST API (unauthenticated) for CI
    actions, whose tag must also resolve to the pinned commit. The runner
    image and the Rust edition are reported, not checked.
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$root = "$(& git -C $PSScriptRoot rev-parse --show-toplevel)".Trim()
$md = [System.IO.File]::ReadAllText((Join-Path $root 'docs/versions.md'))
$headers = @{ 'User-Agent' = 'svapna-versions-check'; 'Accept' = 'application/json' }

$problems = New-Object System.Collections.Generic.List[string]
$notes = New-Object System.Collections.Generic.List[string]

function Get-Json([string]$Url) { Invoke-RestMethod -Uri $Url -Headers $headers -UseBasicParsing }
function Test-Stable([string]$V) { $V -match '^\d+\.\d+\.\d+$' }
function ConvertTo-Ver([string]$V) { [version]($V -replace '^v', '') }
# End of the pin day in UTC. All registry times are compared in UTC.
function Get-DayEnd([string]$Day) { [datetime]::SpecifyKind([datetime]::ParseExact($Day, 'yyyy-MM-dd', [Globalization.CultureInfo]::InvariantCulture).AddDays(1), 'Utc') }
function ConvertTo-Utc($Value) { ([datetimeoffset]::Parse("$Value", [Globalization.CultureInfo]::InvariantCulture)).UtcDateTime }

# Rows of the tables under a "## <Section>" heading, as arrays of cells.
function Get-Rows([string]$Section) {
    $m = [regex]::Match($md, '(?ms)^##\s+' + [regex]::Escape($Section) + '.*?(?=^##\s|\z)')
    if (-not $m.Success) { return @() }
    $rows = @()
    foreach ($line in ($m.Value -split "`r?`n")) {
        if ($line -notmatch '^\|' -or $line -match '^\|\s*-' ) { continue }
        $cells = @($line.Trim('|') -split '\|' | ForEach-Object { $_.Trim() })
        if ($cells[0] -in @('What', 'Crate', 'Package', 'Action', 'Item')) { continue }
        $rows += , $cells
    }
    return $rows
}
function Get-Day($Cells) { foreach ($c in $Cells) { if ($c -match '^2026-\d{2}-\d{2}$') { return $c } }; return $null }

function Test-Pin([string]$What, [string]$Pinned, [string]$Latest, [string]$Why) {
    if ($null -eq $Latest) { $problems.Add("${What}: no stable release found on or before the pin date"); return }
    if ($Pinned -eq $Latest) { Write-Host "  ok    $What $Pinned"; return }
    if ($Why) { $notes.Add("${What}: pinned $Pinned, newest on the pin date was $Latest; reason given: $Why"); Write-Host "  m12a  $What $Pinned (newest $Latest, reason given)"; return }
    $problems.Add("${What}: pinned $Pinned, but $Latest was the newest stable release on the pin date and no reason is given (M12, M12a)")
}

function Get-NewestNpm([string]$Name, [datetime]$Until) {
    $doc = Get-Json ("https://registry.npmjs.org/" + $Name.Replace('/', '%2F'))
    $cap = ConvertTo-Ver $doc.'dist-tags'.latest
    $best = $null
    foreach ($p in $doc.time.PSObject.Properties) {
        if (-not (Test-Stable $p.Name)) { continue }
        if ((ConvertTo-Utc $p.Value) -ge $Until) { continue }
        # A version above dist-tags.latest is on a pre-release channel (for
        # example pnpm's next-12), so it never counts as the latest stable.
        if ((ConvertTo-Ver $p.Name) -gt $cap) { continue }
        if ($null -eq $best -or (ConvertTo-Ver $p.Name) -gt (ConvertTo-Ver $best)) { $best = $p.Name }
    }
    return $best
}
function Get-NewestCrate([string]$Name, [datetime]$Until) {
    $doc = Get-Json "https://crates.io/api/v1/crates/$Name"
    $best = $null
    foreach ($v in $doc.versions) {
        if ($v.yanked -or -not (Test-Stable $v.num) -or (ConvertTo-Utc $v.created_at) -ge $Until) { continue }
        if ($null -eq $best -or (ConvertTo-Ver $v.num) -gt (ConvertTo-Ver $best)) { $best = $v.num }
    }
    return $best
}

Write-Host '==> toolchains'
foreach ($row in (Get-Rows 'Toolchains')) {
    $name = $row[0]; $ver = $row[1]; $day = Get-Day $row; $why = $row[-1]
    if (-not $day) { $problems.Add("${name}: no 2026 date"); continue }
    $until = Get-DayEnd $day
    try {
        switch -Regex ($name) {
            '^Rust \(' {
                $content = (Invoke-WebRequest -Uri 'https://static.rust-lang.org/dist/channel-rust-stable.toml' -UseBasicParsing -Headers $headers).Content
                $toml = if ($content -is [byte[]]) { [Text.Encoding]::UTF8.GetString($content) } else { "$content" }
                $m = [regex]::Match($toml, '(?ms)^\[pkg\.rust\]\s*\r?\nversion = "(\d+\.\d+\.\d+)')
                $date = [regex]::Match($toml, '(?m)^date = "(\d{4}-\d{2}-\d{2})"').Groups[1].Value
                if ($date -and (Get-DayEnd $date) -le $until) { Test-Pin 'Rust' $ver $m.Groups[1].Value $why }
                else { $notes.Add("Rust: current stable $($m.Groups[1].Value) was released after the pin date; pinned $ver not checked against history") }
            }
            '^Node' {
                $idxDoc = Get-Json 'https://nodejs.org/dist/index.json'
                $idx = @($idxDoc | ForEach-Object { $_ })
                $lts = @($idx | Where-Object { $_.lts -and (Get-DayEnd $_.date) -le $until } | ForEach-Object { $_.version.TrimStart('v') } | Sort-Object { ConvertTo-Ver $_ } -Descending)
                Test-Pin 'Node.js (newest LTS)' $ver ($lts | Select-Object -First 1) $null
            }
            '^pnpm$' { Test-Pin 'pnpm' $ver (Get-NewestNpm 'pnpm' $until) $why }
            '^cargo-deny$' { Test-Pin 'cargo-deny' $ver (Get-NewestCrate 'cargo-deny' $until) $why }
            default { $notes.Add("${name} ${ver}: not checked live (reviewed by hand)") }
        }
    }
    catch { $problems.Add("${name}: lookup failed: $($_.Exception.Message)") }
}

Write-Host '==> Rust crates'
foreach ($row in (Get-Rows 'Rust crates')) {
    $day = Get-Day $row
    try { Test-Pin "crate $($row[0])" $row[1] (Get-NewestCrate $row[0] (Get-DayEnd $day)) $row[-1] }
    catch { $problems.Add("crate $($row[0]): lookup failed: $($_.Exception.Message)") }
}

Write-Host '==> npm packages'
foreach ($row in (Get-Rows 'npm packages')) {
    $day = Get-Day $row
    $why = $row[-1]
    try { Test-Pin "npm $($row[0])" $row[1] (Get-NewestNpm $row[0] (Get-DayEnd $day)) $why }
    catch { $problems.Add("npm $($row[0]): lookup failed: $($_.Exception.Message)") }
}

Write-Host '==> CI actions'
foreach ($row in (Get-Rows 'CI actions')) {
    $action = $row[0]; $tag = $row[1]; $sha = $row[2]; $day = Get-Day $row
    try {
        # PS 5.1 returns a JSON array as one object; assign, then enumerate.
        $relDoc = Get-Json "https://api.github.com/repos/$action/releases?per_page=50"
        $rels = @($relDoc | ForEach-Object { $_ })
        $ok = @($rels | Where-Object { -not $_.draft -and -not $_.prerelease -and $_.published_at -and (ConvertTo-Utc $_.published_at) -lt (Get-DayEnd $day) -and $_.tag_name -match '^v?\d+\.\d+\.\d+$' })
        $newest = $ok | Sort-Object { ConvertTo-Ver $_.tag_name } -Descending | Select-Object -First 1
        Test-Pin "action $action" $tag $(if ($newest) { $newest.tag_name } else { $null }) $null
        $ref = Get-Json "https://api.github.com/repos/$action/git/ref/tags/$tag"
        $target = $ref.object.sha
        if ($ref.object.type -eq 'tag') { $target = (Get-Json "https://api.github.com/repos/$action/git/tags/$($ref.object.sha)").object.sha }
        if ($target -ne $sha) { $problems.Add("action ${action}: tag $tag points to $target, versions.md and the workflow pin $sha") }
    }
    catch { $problems.Add("action ${action}: lookup failed: $($_.Exception.Message)") }
}

Write-Host ''
$notes | ForEach-Object { Write-Host "note: $_" }
if ($problems.Count) {
    Write-Host 'FAIL T-P1.0-45 live versions check'
    $problems | ForEach-Object { Write-Host "     - $_" }
    exit 1
}
Write-Host 'PASS T-P1.0-45 live versions check'
exit 0
