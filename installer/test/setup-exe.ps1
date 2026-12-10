# Tests the Windows installer: silent install for the current user and for all
# users, PATH, upgrade in place and uninstall.
#   installer\test\setup-exe.ps1 -Setup <setup.exe> -Version <X.Y.Z>
# The all-users round needs administrator rights (GitHub's Windows runners have them).
param(
    [Parameter(Mandatory = $true)][string]$Setup,
    [Parameter(Mandatory = $true)][string]$Version
)
$ErrorActionPreference = 'Stop'

$AppId = '{6E2B3C1A-9F4D-4B7E-A2C5-3D8F1E0B7A64}_is1'
$Logs = Join-Path $env:RUNNER_TEMP 'installer-logs'
if (-not $env:RUNNER_TEMP) { $Logs = Join-Path $env:TEMP 'installer-logs' }
New-Item -ItemType Directory -Force -Path $Logs | Out-Null

function Fail($Message) { throw "FAIL: $Message" }
function Step($Message) { Write-Host "`n== $Message" }

function Invoke-Setup([string[]]$Arguments, [string]$Log) {
    $all = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$(Join-Path $Logs $Log)") + $Arguments
    $p = Start-Process -FilePath $Setup -ArgumentList $all -Wait -PassThru
    if ($p.ExitCode -ne 0) { Fail "setup $($Arguments -join ' ') exited with $($p.ExitCode)" }
}

# The uninstaller copies itself to a temporary folder and returns at once, so
# wait for the install folder to go away.
function Invoke-Uninstall([string]$App) {
    $uninstaller = Join-Path $App 'unins000.exe'
    if (-not (Test-Path $uninstaller)) { Fail "no uninstaller in $App" }
    Start-Process -FilePath $uninstaller -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
    for ($i = 0; $i -lt 60 -and (Test-Path (Join-Path $App 'bin\grizzly.exe')); $i++) { Start-Sleep -Seconds 1 }
    if (Test-Path (Join-Path $App 'bin\grizzly.exe')) { Fail "grizzly.exe is still in $App after uninstalling" }
}

function Get-PathEntries([string]$Scope) {
    $value = [Environment]::GetEnvironmentVariable('Path', $Scope)
    if (-not $value) { return @() }
    return @($value -split ';' | Where-Object { $_ -ne '' })
}

function Get-EntryCount([string]$Scope, [string]$Dir) {
    return @(Get-PathEntries $Scope | Where-Object { $_.TrimEnd('\') -ieq $Dir }).Count
}

# Runs grizzly the way a new terminal would: with the Path from the registry.
function Test-NewTerminal([string]$Program) {
    $saved = $env:Path
    try {
        $env:Path = ((Get-PathEntries 'Machine') + (Get-PathEntries 'User')) -join ';'
        $got = & $Program --version
        if ($LASTEXITCODE -ne 0) { Fail "$Program --version exited with $LASTEXITCODE" }
        if ($got -ne "grizzly $Version") { Fail "$Program --version printed '$got', expected 'grizzly $Version'" }
    } finally {
        $env:Path = $saved
    }
}

# ------------------------------------------------------------ current user

$App = Join-Path $env:LOCALAPPDATA 'Programs\Grizzly'
$Bin = Join-Path $App 'bin'

Step 'install for the current user'
Invoke-Setup @('/CURRENTUSER') 'user-install.log'
foreach ($f in 'bin\grizzly.exe', 'bin\grz.exe', 'LICENSE', 'NOTICE', 'README.md') {
    if (-not (Test-Path (Join-Path $App $f))) { Fail "$f is missing from $App" }
}
if ((Get-EntryCount 'User' $Bin) -ne 1) { Fail "the user Path does not hold $Bin once" }
if ((Get-EntryCount 'Machine' $Bin) -ne 0) { Fail 'a per-user install changed the system Path' }
Test-NewTerminal 'grizzly'
Test-NewTerminal 'grz'
$entry = Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppId"
if ($entry.DisplayVersion -ne $Version) { Fail "Installed apps shows version '$($entry.DisplayVersion)'" }

Step 'install again: upgrade in place, no duplicate PATH entry'
Invoke-Setup @('/CURRENTUSER') 'user-reinstall.log'
if ((Get-EntryCount 'User' $Bin) -ne 1) { Fail "the user Path holds $Bin $(Get-EntryCount 'User' $Bin) times" }

Step 'uninstall'
Invoke-Uninstall $App
if ((Get-EntryCount 'User' $Bin) -ne 0) { Fail "the user Path still holds $Bin" }
if (Test-Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppId") { Fail 'Installed apps still lists Grizzly' }

Step 'install without the PATH task'
Invoke-Setup @('/CURRENTUSER', '/MERGETASKS=!addtopath') 'user-nopath.log'
if (-not (Test-Path (Join-Path $Bin 'grizzly.exe'))) { Fail 'not installed' }
if ((Get-EntryCount 'User' $Bin) -ne 0) { Fail '/MERGETASKS=!addtopath still changed the Path' }
Invoke-Uninstall $App

# --------------------------------------------------------------- all users

$AppAll = Join-Path $env:ProgramFiles 'Grizzly'
$BinAll = Join-Path $AppAll 'bin'

Step 'install for all users'
Invoke-Setup @('/ALLUSERS') 'all-install.log'
if (-not (Test-Path (Join-Path $BinAll 'grizzly.exe'))) { Fail "not installed in $AppAll" }
if ((Get-EntryCount 'Machine' $BinAll) -ne 1) { Fail "the system Path does not hold $BinAll once" }
Test-NewTerminal 'grizzly'

Step 'uninstall for all users'
Invoke-Uninstall $AppAll
if ((Get-EntryCount 'Machine' $BinAll) -ne 0) { Fail "the system Path still holds $BinAll" }

Write-Host "`nall setup.exe tests passed"
