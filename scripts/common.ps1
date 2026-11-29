# Helpers shared by ci.ps1 and check-lint-policy.ps1: UTF-8 stdout and unquoted NUL-separated git paths, since PowerShell 5.1 garbles both.

# Quotes one argument for a Windows command line.
function ConvertTo-NativeArgument([string]$Arg) {
    if ($Arg -ne '' -and $Arg -notmatch '[\s"]') { return $Arg }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('"')
    $slashes = 0
    foreach ($c in $Arg.ToCharArray()) {
        if ($c -eq '\') { $slashes++; continue }
        if ($c -eq '"') { [void]$sb.Append('\', 2 * $slashes + 1) }
        elseif ($slashes -gt 0) { [void]$sb.Append('\', $slashes) }
        $slashes = 0
        [void]$sb.Append($c)
    }
    if ($slashes -gt 0) { [void]$sb.Append('\', 2 * $slashes) }
    [void]$sb.Append('"')
    $sb.ToString()
}

# Returns @{ Code; Out = <stdout as UTF-8 text> }; stderr goes straight to the console.
function Invoke-NativeUtf8([string]$File, [string[]]$ArgumentList, [string]$WorkDir = (Get-Location).Path) {
    $exe = (Get-Command $File -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $exe
    $psi.Arguments = (@($ArgumentList) | ForEach-Object { ConvertTo-NativeArgument $_ }) -join ' '
    $psi.WorkingDirectory = $WorkDir
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.StandardOutputEncoding = New-Object System.Text.UTF8Encoding($false)
    $p = [System.Diagnostics.Process]::Start($psi)
    $out = $p.StandardOutput.ReadToEnd()
    $p.WaitForExit()
    @{ Code = $p.ExitCode; Out = $out }
}

# The caller passes -z or the command's own NUL switch.
function Get-GitRecords([string[]]$ArgumentList) {
    $r = Invoke-NativeUtf8 'git' (@('-c', 'core.quotePath=false') + $ArgumentList)
    if ($r.Code -ne 0) { throw "git $($ArgumentList -join ' ') failed (exit code $($r.Code))." }
    @($r.Out.Split([char]0) | Where-Object { $_ -ne '' })
}
