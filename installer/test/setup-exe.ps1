# Tests the Windows installer: silent install for the current user and for all
# users, PATH, upgrade in place, uninstall, and the Clang download.
#   installer\test\setup-exe.ps1 -Setup <setup.exe> -Version <X.Y.Z> [-DisplayVersion <X.Y.Z-rc.N>] [-BadHashSetup <setup.exe>]
# -DisplayVersion is the version Installed apps shows, the tag's (a
# candidate's keeps its -rc suffix); it is -Version when not given.
# -BadHashSetup is the same installer built with a wrong Clang SHA-256.
# The all-users round needs administrator rights (GitHub's Windows runners have them).
param(
    [Parameter(Mandatory = $true)][string]$Setup,
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$DisplayVersion = '',
    [string]$BadHashSetup = ''
)
if (-not $DisplayVersion) { $DisplayVersion = $Version }
$ErrorActionPreference = 'Stop'

$AppId = '{6E2B3C1A-9F4D-4B7E-A2C5-3D8F1E0B7A64}_is1'
$Logs = Join-Path $env:RUNNER_TEMP 'installer-logs'
if (-not $env:RUNNER_TEMP) { $Logs = Join-Path $env:TEMP 'installer-logs' }
New-Item -ItemType Directory -Force -Path $Logs | Out-Null

$script:LastLog = ''
function Fail($Message) {
    # The installer's own log says what it decided; show it with the failure.
    if ($script:LastLog -and (Test-Path $script:LastLog)) {
        Write-Host "---- $script:LastLog"
        Get-Content $script:LastLog | Select-Object -Last 80 | Write-Host
    }
    throw "FAIL: $Message"
}
function Step($Message) { Write-Host "`n== $Message" }

function Invoke-Setup([string[]]$Arguments, [string]$Log, [string]$Program = $Setup) {
    $script:LastLog = Join-Path $Logs $Log
    $all = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$script:LastLog") + $Arguments
    $p = Start-Process -FilePath $Program -ArgumentList $all -Wait -PassThru
    if ($p.ExitCode -ne 0) { Fail "setup $($Arguments -join ' ') exited with $($p.ExitCode)" }
}

# The uninstaller copies itself to a temporary folder and returns at once, so
# wait for the install folder to go away.
function Invoke-Uninstall([string]$App) {
    $uninstaller = Join-Path $App 'unins000.exe'
    if (-not (Test-Path $uninstaller)) { Fail "no uninstaller in $App" }
    Start-Process -FilePath $uninstaller -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
    # The folder goes last, after the toolchain's thousands of files.
    for ($i = 0; $i -lt 180 -and (Test-Path $App); $i++) { Start-Sleep -Seconds 1 }
    if (Test-Path $App) { Fail "$App is still there after uninstalling" }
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
        $got = @(& $Program --version)[0]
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
foreach ($f in 'bin\grizzly.exe', 'bin\grz.exe', 'LICENSE', 'NOTICE', 'README.md', 'grizzly.ico') {
    if (-not (Test-Path (Join-Path $App $f))) { Fail "$f is missing from $App" }
}
if ((Get-EntryCount 'User' $Bin) -ne 1) { Fail "the user Path does not hold $Bin once" }
if ((Get-EntryCount 'Machine' $Bin) -ne 0) { Fail 'a per-user install changed the system Path' }
# The runner has its own compilers, and Clang is installed all the same.
if (-not (Test-Path (Join-Path $App 'toolchain\bin\clang.exe'))) { Fail 'Clang was not installed on a machine with another C compiler' }
Test-NewTerminal 'grizzly'
Test-NewTerminal 'grz'
$entry = Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppId"
if ($entry.DisplayVersion -ne $DisplayVersion) { Fail "Installed apps shows version '$($entry.DisplayVersion)'" }
if ($entry.DisplayIcon -ne (Join-Path $App 'grizzly.ico')) { Fail "Installed apps shows the icon '$($entry.DisplayIcon)'" }

Step 'install again: upgrade in place, no duplicate PATH entry'
Invoke-Setup @('/CURRENTUSER') 'user-reinstall.log'
if ((Get-EntryCount 'User' $Bin) -ne 1) { Fail "the user Path holds $Bin $(Get-EntryCount 'User' $Bin) times" }

Step 'uninstall'
Invoke-Uninstall $App
if ((Get-EntryCount 'User' $Bin) -ne 0) { Fail "the user Path still holds $Bin" }
if (Test-Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppId") { Fail 'Installed apps still lists Grizzly' }
if (Test-Path (Join-Path $App 'grizzly.ico')) { Fail 'the uninstaller left grizzly.ico behind' }

Step 'install without the PATH and Clang tasks'
Invoke-Setup @('/CURRENTUSER', '/MERGETASKS=!addtopath,!clang') 'user-nopath.log'
if (-not (Test-Path (Join-Path $Bin 'grizzly.exe'))) { Fail 'not installed' }
if ((Get-EntryCount 'User' $Bin) -ne 0) { Fail '/MERGETASKS=!addtopath still changed the Path' }
if (Test-Path (Join-Path $App 'toolchain')) { Fail '/MERGETASKS=!clang still installed Clang' }
Invoke-Uninstall $App

# ------------------------------------------------------- the Clang download

# The PATH of a machine without a C compiler: the runner's folders holding
# clang, gcc or cc are left out, and CC is unset, for the installer and grizzly.
function Get-PathWithoutCompilers {
    $kept = foreach ($dir in ($env:Path -split ';')) {
        if ($dir -eq '') { continue }
        $has = $false
        foreach ($exe in 'clang.exe', 'gcc.exe', 'cc.exe') {
            if (Test-Path (Join-Path $dir $exe)) { $has = $true }
        }
        if (-not $has) { $dir }
    }
    return ($kept -join ';')
}

function Read-Log([string]$Log) { return Get-Content -Raw (Join-Path $Logs $Log) }

$Toolchain = Join-Path $App 'toolchain'
$Clang = Join-Path $Toolchain 'bin\clang.exe'
$savedPath = $env:Path
$savedCC = $env:CC
try {
    $env:Path = Get-PathWithoutCompilers
    Remove-Item Env:CC -ErrorAction SilentlyContinue

    Step 'install on a machine without a C compiler: Clang is downloaded'
    Invoke-Setup @('/CURRENTUSER') 'clang-install.log'
    if (-not (Test-Path $Clang)) { Fail "no $Clang" }
    if ((Get-Content (Join-Path $Toolchain '.grizzly-toolchain')).Trim() -eq '') { Fail 'no toolchain marker' }
    if ((Get-EntryCount 'User' (Join-Path $Toolchain 'bin')) -ne 0) { Fail 'the toolchain was put on the PATH without its task' }
    $hello = Join-Path $Logs 'hello.grz'
    Set-Content -Path $hello -Value "import std.io;`n`nvoid main() {`n    io.println(`"ok`");`n}"
    $env:Path = (@(Get-PathWithoutCompilers) + (Get-PathEntries 'User')) -join ';'
    $got = & grizzly run $hello
    if ($LASTEXITCODE -ne 0 -or $got -ne 'ok') { Fail "grizzly run printed '$got' (exit $LASTEXITCODE)" }

    Step 'install again: the same Clang is not downloaded again'
    Invoke-Setup @('/CURRENTUSER') 'clang-reinstall.log'
    if ((Read-Log 'clang-reinstall.log') -match 'Downloaded and verified') { Fail 'the toolchain was downloaded again' }
    if (-not (Test-Path $Clang)) { Fail 'the toolchain is gone after reinstalling' }

    Step 'the Clang PATH task adds the toolchain at the end of the PATH'
    # Another Clang folder already on the PATH must survive the uninstall.
    $otherClang = Join-Path $env:RUNNER_TEMP 'other-llvm\bin'
    if (-not $env:RUNNER_TEMP) { $otherClang = Join-Path $env:TEMP 'other-llvm\bin' }
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    [Environment]::SetEnvironmentVariable('Path', (@($userPath, $otherClang) | Where-Object { $_ }) -join ';', 'User')
    Invoke-Setup @('/CURRENTUSER', '/MERGETASKS=clang,clang\path') 'clang-path.log'
    $entries = Get-PathEntries 'User'
    if ($entries[-1].TrimEnd('\') -ine (Join-Path $Toolchain 'bin')) { Fail "the toolchain is not last in the user Path: $($entries -join ';')" }

    Step 'uninstall removes the toolchain and its PATH entry'
    Invoke-Uninstall $App
    if (Test-Path $Toolchain) { Fail "$Toolchain is still there" }
    if ((Get-EntryCount 'User' (Join-Path $Toolchain 'bin')) -ne 0) { Fail 'the toolchain is still on the user Path' }
    if ((Get-EntryCount 'User' $otherClang) -ne 1) { Fail "uninstall removed another Clang from the Path: $otherClang" }

    if ($BadHashSetup) {
        Step 'a download that does not match the pinned SHA-256 is refused, Grizzly is installed'
        $env:Path = Get-PathWithoutCompilers
        Invoke-Setup @('/CURRENTUSER') 'clang-badhash.log' $BadHashSetup
        if (-not (Test-Path (Join-Path $Bin 'grizzly.exe'))) { Fail 'Grizzly was not installed' }
        if (Test-Path $Clang) { Fail 'a toolchain with the wrong SHA-256 was installed' }
        if ((Read-Log 'clang-badhash.log') -notmatch 'Clang download failed') { Fail 'the log does not report the failed download' }
        Invoke-Uninstall $App
    }

    Step 'grizzly toolchain downloads the Clang that was left out'
    $env:Path = Get-PathWithoutCompilers
    Invoke-Setup @('/CURRENTUSER', '/MERGETASKS=!clang') 'clang-later.log'
    $program = Join-Path $Bin 'grizzly.exe'
    & $program build $hello
    if ($LASTEXITCODE -ne 1) { Fail "a build without a C compiler exited with $LASTEXITCODE" }
    # Another file under the name of the archive is refused.
    $wrong = Join-Path $Logs 'wrong'
    $iss = Get-Content -Raw (Join-Path $PSScriptRoot '..\windows\grizzly.iss')
    $tag = [regex]::Match($iss, '#define ClangTag "([^"]+)"').Groups[1].Value
    New-Item -ItemType Directory -Force -Path (Join-Path $wrong $tag) | Out-Null
    Set-Content -Path (Join-Path $wrong "$tag\llvm-mingw-$tag-ucrt-x86_64.zip") -Value 'another'
    $env:GRIZZLY_DOWNLOAD_URL = $wrong
    & $program toolchain
    if ($LASTEXITCODE -ne 1 -or (Test-Path $Toolchain)) { Fail 'a wrong archive was not refused' }
    Remove-Item Env:GRIZZLY_DOWNLOAD_URL
    & $program toolchain
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $Clang)) { Fail "grizzly toolchain exited with $LASTEXITCODE" }
    $got = & $program run $hello
    if ($LASTEXITCODE -ne 0 -or $got -ne 'ok') { Fail "grizzly run printed '$got' (exit $LASTEXITCODE)" }
    Invoke-Uninstall $App
} finally {
    $env:Path = $savedPath
    Remove-Item Env:GRIZZLY_DOWNLOAD_URL -ErrorAction SilentlyContinue
    if ($savedCC) { $env:CC = $savedCC }
}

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
