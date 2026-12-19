# Drives the setup.exe wizard page by page, in Portuguese, the way a person
# would click through it, and keeps a screenshot and the texts of each page
# (ADR-0030: the screenshots stand for the person who looked at the wizard).
#   tests\candidate\wizard.ps1 -Setup <setup.exe> -Version <X.Y.Z> -Round <compiler|no-compiler> -Out <folder>
# compiler:    the runner's C compilers on the PATH, every task as offered
#              (MT-INST-001).
# no-compiler: the compilers left out of the PATH and "Compilador C Clang"
#              unchecked; the finish page offers Clang, its box is kept and
#              Concluir downloads it (MT-INST-005).
# Each page is <Out>\<round>-NN.png with <Out>\<round>-NN.txt beside it.
# Ends with Grizzly uninstalled. Needs a desktop that can be captured, which
# GitHub's Windows runners have.
param(
    [Parameter(Mandatory = $true)][string]$Setup,
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][ValidateSet('compiler', 'no-compiler')][string]$Round,
    [Parameter(Mandatory = $true)][string]$Out
)
$ErrorActionPreference = 'Stop'
# The program prints UTF-8; read it as such. The file is saved with a BOM so
# Windows PowerShell reads its Portuguese text correctly.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Win32 {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    public static void Click(int x, int y) {
        SetCursorPos(x, y);
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
        mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
    }
}
'@
[void][Win32]::SetProcessDPIAware()

$PageTimeoutSeconds = 300   # a page whose texts do not change; the download page shows its progress
$MaxPages = 25
$SettleMilliseconds = 1500
$Ui = [System.Windows.Automation.AutomationElement]
$Tree = [System.Windows.Automation.TreeScope]
$App = Join-Path $env:LOCALAPPDATA 'Programs\Grizzly'
New-Item -ItemType Directory -Force -Path $Out | Out-Null

function Fail([string]$Message) { throw "FAIL: $Message" }

# The PATH of a machine without a C compiler, as installer\test\setup-exe.ps1 makes it.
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

# The windows of the installer: the wizard and its dialogs belong to the
# setup process or to the temporary process it starts (is-*.tmp).
function Get-InstallerWindows {
    $ids = @(Get-Process | Where-Object { $_.ProcessName -like 'is-*' -or $_.Path -eq $script:SetupPath -or $_.ProcessName -like '*.tmp' -or $_.ProcessName -like 'grizzly-*setup*' } | ForEach-Object { $_.Id })
    $all = $Ui::RootElement.FindAll($Tree::Children, [System.Windows.Automation.Condition]::TrueCondition)
    $found = @()
    foreach ($w in $all) {
        try {
            if ($ids -contains $w.Current.ProcessId -and -not $w.Current.IsOffscreen) { $found += $w }
        } catch { }
    }
    # A dialog over the wizard comes first.
    return @($found | Sort-Object { if ($_.Current.ClassName -eq 'TWizardForm') { 1 } else { 0 } })
}

function Get-Texts($Window) {
    $items = $Window.FindAll($Tree::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $texts = foreach ($e in $items) {
        try {
            $name = $e.Current.Name
            if ($name) { "$($e.Current.ControlType.ProgrammaticName.Replace('ControlType.', '')): $name" }
        } catch { }
    }
    return @($texts)
}

function Save-Page($Window, [int]$Number) {
    $base = Join-Path $Out ('{0}-{1:d2}' -f $Round, $Number)
    [void][Win32]::SetForegroundWindow([IntPtr]$Window.Current.NativeWindowHandle)
    Start-Sleep -Milliseconds 300
    $r = $Window.Current.BoundingRectangle
    $bitmap = New-Object System.Drawing.Bitmap ([int]$r.Width), ([int]$r.Height)
    $g = [System.Drawing.Graphics]::FromImage($bitmap)
    $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $bitmap.Size)
    # A desktop that cannot be captured gives one color.
    $colors = @{}
    for ($x = 0; $x -lt $bitmap.Width; $x += [Math]::Max(1, [int]($bitmap.Width / 20))) {
        for ($y = 0; $y -lt $bitmap.Height; $y += [Math]::Max(1, [int]($bitmap.Height / 20))) {
            $colors[$bitmap.GetPixel($x, $y).ToArgb()] = 1
        }
    }
    $bitmap.Save("$base.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bitmap.Dispose()
    if ($colors.Count -lt 3) { Fail "the screenshot $base.png has one color: the runner's desktop cannot be captured" }
    $texts = Get-Texts $Window
    Set-Content -Path "$base.txt" -Value (@("Window: $($Window.Current.Name) [$($Window.Current.ClassName)]") + $texts) -Encoding UTF8
    return $texts
}

# $Type is a pattern of control types: Inno Setup's own controls show as
# `Pane` to UI Automation, the task dialog's command links too.
function Find-Control($Window, [string]$Type, [string]$Pattern) {
    $items = $Window.FindAll($Tree::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $items) {
        try {
            if ($e.Current.ControlType.ProgrammaticName -match "^ControlType\.($Type)$" -and ($e.Current.Name -replace '&', '') -match $Pattern -and $e.Current.IsEnabled -and -not $e.Current.IsOffscreen) { return $e }
        } catch { }
    }
    return $null
}

function Invoke-Control($Element) {
    $pattern = $null
    if ($Element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) { $pattern.Invoke(); return }
    if ($Element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) { $pattern.Select(); return }
    # The command links of a task dialog offer no pattern: a click in the
    # middle, as a person does.
    $r = $Element.Current.BoundingRectangle
    if ($r.Width -gt 0 -and $r.Height -gt 0) {
        [Win32]::Click([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2))
        return
    }
    Fail "cannot press $($Element.Current.Name)"
}

# One step: answers the window on top and returns a short name of the page.
function Step-Window($Window, $Texts) {
    $joined = $Texts -join "`n"
    # Inno Setup's Portuguese: "Instalar só pra mim".
    $forMe = Find-Control $Window 'Button|Pane' 'p(a)?ra mim'
    if ($forMe) { Invoke-Control $forMe; return 'privileges' }
    $accept = Find-Control $Window 'RadioButton|Pane' '^Eu aceito'
    if ($accept) {
        $sel = $null
        if ($accept.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$sel)) {
            if (-not $sel.Current.IsSelected) { $sel.Select() }
        } else {
            Invoke-Control $accept
        }
        Start-Sleep -Milliseconds 500
    }
    foreach ($label in '^Avançar', '^Instalar$', '^Concluir', '^OK$', '^Sim$') {
        $button = Find-Control $Window 'Button|Pane' $label
        if ($button) { Invoke-Control $button; return ($label -replace '[\^\$]', '') }
    }
    return ''
}

# ------------------------------------------------------------------ round

$script:SetupPath = (Resolve-Path $Setup).Path
# A new machine: a Grizzly left by an earlier round is uninstalled first.
$leftover = Join-Path $App 'unins000.exe'
if (Test-Path $leftover) {
    Write-Host "uninstalling the Grizzly an earlier round left"
    Start-Process -FilePath $leftover -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
    Start-Sleep -Seconds 3
}
$log = Join-Path $Out "$Round-setup.log"
$arguments = @('/LANG=brazilianportuguese', "/LOG=$log")
$savedPath = $env:Path
if ($Round -eq 'no-compiler') {
    $env:Path = Get-PathWithoutCompilers
    Remove-Item Env:CC -ErrorAction SilentlyContinue
    $arguments += '/MERGETASKS=!clang'
}
Write-Host "== $Round`: $Setup $($arguments -join ' ')"
$process = Start-Process -FilePath $script:SetupPath -ArgumentList $arguments -PassThru

$page = 0
$lastKey = ''
$waitedSince = Get-Date
$finishTexts = @()
while (-not $process.HasExited) {
    $windows = Get-InstallerWindows
    if ($windows.Count -eq 0) {
        if (((Get-Date) - $waitedSince).TotalSeconds -gt $PageTimeoutSeconds) {
            Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
            Fail "no window of the setup for $PageTimeoutSeconds seconds after page $page"
        }
        Start-Sleep -Milliseconds 500
        continue
    }
    $window = $windows[0]
    Start-Sleep -Milliseconds $SettleMilliseconds
    try { $texts = Get-Texts $window } catch { continue }
    $key = $window.Current.Name + '|' + ($texts -join '|')
    if ($key -ne $lastKey) {
        $page++
        if ($page -gt $MaxPages) { Fail "more than $MaxPages pages" }
        $texts = Save-Page $window $page
        Write-Host ("page {0:d2}: {1}" -f $page, ($texts -join ' / '))
        $lastKey = $key
        $waitedSince = Get-Date
        if (($texts -join "`n") -match 'Concluir') { $finishTexts = $texts }
    }
    $action = Step-Window $window $texts
    if ($action) {
        Write-Host "  pressed: $action"
        $lastKey = ''
        Start-Sleep -Milliseconds 800
    } elseif (((Get-Date) - $waitedSince).TotalSeconds -gt $PageTimeoutSeconds) {
        [void](Save-Page $window 99)
        Write-Host (Get-Texts $window | Out-String)
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
        Fail "page $page did not move on in $PageTimeoutSeconds seconds"
    }
}
$env:Path = $savedPath
if ($process.ExitCode -ne 0) { Fail "the setup exited with $($process.ExitCode)" }
if ($page -lt 5) { Fail "only $page pages were seen" }

# ---------------------------------------------------------------- results

$all = (Get-ChildItem $Out -Filter "$Round-*.txt" | Sort-Object Name | ForEach-Object { Get-Content $_.FullName -Raw -Encoding UTF8 }) -join "`n"
if ($all -notmatch 'Avançar') { Fail 'the wizard is not in Portuguese' }
$grizzly = Join-Path $App 'bin\grizzly.exe'
if (-not (Test-Path $grizzly)) { Fail "no $grizzly" }
$clang = Join-Path $App 'toolchain\bin\clang.exe'
if (-not (Test-Path $clang)) { Fail "Clang was not installed in $clang" }
$finish = $finishTexts -join "`n"
if ($Round -eq 'no-compiler') {
    if ($finish -notmatch 'Baixar e instalar o compilador C Clang agora') { Fail 'the finish page does not offer Clang' }
    if ($finish -notmatch 'winget install') { Fail 'the finish page does not show the winget command' }
    $env:Path = (@(Get-PathWithoutCompilers) + (Join-Path $App 'bin')) -join ';'
} else {
    if ($finish -match 'Baixar e instalar o compilador C Clang agora') { Fail 'the finish page offers Clang on a machine that has it' }
    # Not $version: names are case-insensitive, and $Version is the [string]
    # parameter, which would join the lines into one.
    $printed = @(((& $grizzly --version) | Out-String) -split "`r?`n" | Where-Object { $_ })
    Write-Host ($printed -join "`n")
    if ($printed[0] -ne "grizzly $Version") { Fail "--version printed '$($printed[0])'" }
    if ($printed[1] -notmatch 'C compiler:.*Programs\\Grizzly\\toolchain\\bin\\clang\.exe') { Fail '--version does not name the installed Clang' }
}
$hello = Join-Path $Out 'hello.grz'
[IO.File]::WriteAllText($hello, "import std.io;`n`nvoid main() {`n    io.println(`"Olá, mundo!`");`n}`n", (New-Object System.Text.UTF8Encoding $false))
$got = (& $grizzly run $hello | Out-String).Trim()
$env:Path = $savedPath
if ($got -ne 'Olá, mundo!') { Fail "the program printed '$got'" }
Write-Host "the program printed: $got"

$uninstaller = Join-Path $App 'unins000.exe'
Start-Process -FilePath $uninstaller -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
for ($i = 0; $i -lt 180 -and (Test-Path $App); $i++) { Start-Sleep -Seconds 1 }
if (Test-Path $App) { Fail "$App is still there after uninstalling" }
Write-Host "ok: $page pages"
