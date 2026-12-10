# Builds the Windows installer with Inno Setup 6.
#   installer\windows\build.ps1 -Tag v0.1.0 -SourceDir <folder> -OutDir <folder>
# <folder> holds grizzly.exe, grz.exe, README.md, LICENSE, LICENSE-RUNTIME and
# NOTICE. Writes <OutDir>\grizzly-<tag>-x86_64-windows-setup.exe. Installs Inno
# Setup with Chocolatey when it is missing, and fails on any compiler warning.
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

$output = & $iscc "/DAppVersion=$version" "/DSourceDir=$source" @defines "/O$out" "/F$name" $script 2>&1
$code = $LASTEXITCODE
$output | Out-Host
if ($code -ne 0) { throw "Inno Setup failed with exit code $code" }
$warnings = @($output | Where-Object { "$_" -match '^\s*Warning' })
if ($warnings.Count -gt 0) { throw "Inno Setup reported $($warnings.Count) warning(s)" }
Write-Host "built $(Join-Path $out "$name.exe")"
