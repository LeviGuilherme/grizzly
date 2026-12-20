# Builds the Windows installer with Inno Setup 6.
#   installer\windows\build.ps1 -Tag v0.1.0 -SourceDir <folder> -OutDir <folder>
# <folder> holds grizzly.exe, grz.exe, README.md, LICENSE, LICENSE-RUNTIME,
# NOTICE and share\grizzly\debug with the debugger's scripts. Writes
# <OutDir>\grizzly-<tag>-x86_64-windows-setup.exe. Installs Inno Setup with
# Chocolatey when it is missing, and fails on any compiler warning.
param(
    [Parameter(Mandatory = $true)][string]$Tag,
    [Parameter(Mandatory = $true)][string]$SourceDir,
    [Parameter(Mandatory = $true)][string]$OutDir,
    # Extra preprocessor defines for tests, such as 'ClangSha256=00...'.
    [string[]]$Define = @(),
    [string]$Name = ''
)
$ErrorActionPreference = 'Stop'

function Find-Iscc {
    $cmd = Get-Command 'iscc' -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($dir in ${env:ProgramFiles(x86)}, $env:ProgramFiles, (Join-Path $env:LOCALAPPDATA 'Programs')) {
        if (-not $dir) { continue }
        $path = Join-Path $dir 'Inno Setup 6\ISCC.exe'
        if (Test-Path $path) { return $path }
    }
    return $null
}

# The license page shows LICENSE, which is Markdown, as rich text: headings in
# bold, the lines of each paragraph joined so the page wraps them, and list
# items with a hanging indent.
function Convert-MarkdownToRtf([string]$Path) {
    function Escape([string]$Text) {
        $sb = [System.Text.StringBuilder]::new()
        foreach ($c in $Text.ToCharArray()) {
            $n = [int]$c
            if ($c -eq '\' -or $c -eq '{' -or $c -eq '}') { [void]$sb.Append('\').Append($c) }
            elseif ($n -gt 127) { [void]$sb.Append("\u$(if ($n -gt 32767) { $n - 65536 } else { $n })?") }
            else { [void]$sb.Append($c) }
        }
        return $sb.ToString()
    }
    $text = (Get-Content -Raw -Encoding UTF8 $Path) -replace "`r", ''
    $rtf = [System.Text.StringBuilder]::new()
    [void]$rtf.Append('{\rtf1\ansi\deff0{\fonttbl{\f0\fswiss Segoe UI;}}\f0\fs18' + "`n")
    foreach ($block in ($text -split "`n\s*`n")) {
        $lines = @($block -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
        if ($lines.Count -eq 0) { continue }
        $joined = Escape ($lines -join ' ')
        if ($joined -match '^(#{1,6}) +(.*)$') {
            $size = @{ 1 = 28; 2 = 24 }[$Matches[1].Length]
            if (-not $size) { $size = 20 }
            [void]$rtf.Append("\pard\sb120\sa120\keepn\b\fs$size $($Matches[2])\b0\fs18\par`n")
        } elseif ($joined -match '^(\d+\.|[-*]) +(.*)$') {
            [void]$rtf.Append("\pard\li360\fi-360\sa80 $($Matches[1])\tab $($Matches[2])\par`n")
        } else {
            [void]$rtf.Append("\pard\sa120 $joined\par`n")
        }
    }
    [void]$rtf.Append('}')
    return $rtf.ToString()
}

$iscc = Find-Iscc
if (-not $iscc) {
    Write-Host 'Inno Setup not found; installing it with Chocolatey'
    choco install innosetup --yes --no-progress | Out-Host
    $iscc = Find-Iscc
    if (-not $iscc) { throw 'Inno Setup could not be installed' }
}

$version = $Tag.TrimStart('v')
$script = Join-Path $PSScriptRoot 'grizzly.iss'
$source = (Resolve-Path $SourceDir).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$out = (Resolve-Path $OutDir).Path
$name = if ($Name) { $Name } else { "grizzly-$Tag-x86_64-windows-setup" }
$defines = @($Define | ForEach-Object { "/D$_" })
$licenseRtf = Join-Path ([System.IO.Path]::GetTempPath()) "grizzly-license-$PID.rtf"
[System.IO.File]::WriteAllText($licenseRtf, (Convert-MarkdownToRtf (Join-Path $source 'LICENSE')), [System.Text.Encoding]::ASCII)
$defines += "/DLicenseRtf=$licenseRtf"

$output = & $iscc "/DAppVersion=$version" "/DSourceDir=$source" @defines "/O$out" "/F$name" $script 2>&1
$code = $LASTEXITCODE
Remove-Item -Force -ErrorAction SilentlyContinue $licenseRtf
$output | Out-Host
if ($code -ne 0) { throw "Inno Setup failed with exit code $code" }
$warnings = @($output | Where-Object { "$_" -match '^\s*Warning' })
if ($warnings.Count -gt 0) { throw "Inno Setup reported $($warnings.Count) warning(s)" }
Write-Host "built $(Join-Path $out "$name.exe")"
