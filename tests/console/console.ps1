# BUG-024: a program in a real Windows console. The program runs in a console
# of its own, through cmd.exe, which writes the console's code page to a file
# once the program has ended. This script attaches to that console, types the
# answers as a person would (with accented letters) and reads the screen.
# It fails unless the screen shows the program's UTF-8 text as written and
# the console has its own code page back after the program.
param(
    [Parameter(Mandatory = $true)][string]$Program,
    [Parameter(Mandatory = $true)][string]$Work
)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class GrzConsole {
    [StructLayout(LayoutKind.Sequential)]
    public struct Coord { public short X; public short Y; }

    [StructLayout(LayoutKind.Sequential)]
    public struct BufferInfo {
        public Coord Size; public Coord Cursor; public ushort Attributes;
        public short Left, Top, Right, Bottom; public Coord MaxWindow;
    }

    [StructLayout(LayoutKind.Explicit)]
    public struct KeyRecord {
        [FieldOffset(0)] public ushort EventType;
        [FieldOffset(4)] public int KeyDown;
        [FieldOffset(8)] public ushort RepeatCount;
        [FieldOffset(10)] public ushort VirtualKey;
        [FieldOffset(12)] public ushort ScanCode;
        [FieldOffset(14)] public char Char;
        [FieldOffset(16)] public uint ControlKeys;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool FreeConsole();
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool AttachConsole(uint pid);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern IntPtr CreateFileW(string name, uint access, uint share, IntPtr security,
                                            uint disposition, uint flags, IntPtr template);
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool GetConsoleScreenBufferInfo(IntPtr output, out BufferInfo info);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool ReadConsoleOutputCharacterW(IntPtr output, [Out] char[] text, uint length,
                                                          Coord at, out uint read);
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool WriteConsoleInputW(IntPtr input, KeyRecord[] records, uint count,
                                                 out uint written);

    static IntPtr Open(string name) {
        IntPtr h = CreateFileW(name, 0xC0000000u, 3u, IntPtr.Zero, 3u, 0u, IntPtr.Zero);
        if (h == new IntPtr(-1)) throw new Exception(name + ": error " + Marshal.GetLastWin32Error());
        return h;
    }

    public static void Attach(uint pid) {
        FreeConsole();
        for (int i = 0; i < 100; i++) {
            if (AttachConsole(pid)) return;
            System.Threading.Thread.Sleep(100);
        }
        throw new Exception("AttachConsole: error " + Marshal.GetLastWin32Error());
    }

    public static string Screen() {
        IntPtr output = Open("CONOUT$");
        try {
            BufferInfo info;
            if (!GetConsoleScreenBufferInfo(output, out info)) throw new Exception("GetConsoleScreenBufferInfo");
            int width = info.Size.X;
            int lines = info.Cursor.Y + 1;
            char[] text = new char[width * lines];
            uint read;
            if (!ReadConsoleOutputCharacterW(output, text, (uint)text.Length, new Coord(), out read))
                throw new Exception("ReadConsoleOutputCharacterW");
            var all = new System.Text.StringBuilder();
            for (int y = 0; y < lines; y++)
                all.Append(new string(text, y * width, width).TrimEnd()).Append('\n');
            return all.ToString();
        } finally {
            CloseHandle(output);
        }
    }

    public static void Type(string keys) {
        IntPtr input = Open("CONIN$");
        try {
            var records = new KeyRecord[keys.Length * 2];
            for (int i = 0; i < keys.Length; i++) {
                char c = keys[i];
                ushort vk = (ushort)(c == '\r' ? 0x0D : 0);
                records[2 * i] = new KeyRecord { EventType = 1, KeyDown = 1, RepeatCount = 1, VirtualKey = vk, Char = c };
                records[2 * i + 1] = new KeyRecord { EventType = 1, KeyDown = 0, RepeatCount = 1, VirtualKey = vk, Char = c };
            }
            uint written;
            if (!WriteConsoleInputW(input, records, (uint)records.Length, out written))
                throw new Exception("WriteConsoleInputW: error " + Marshal.GetLastWin32Error());
        } finally {
            CloseHandle(input);
        }
    }
}
'@

$Program = (Resolve-Path $Program).Path
New-Item -ItemType Directory -Force -Path $Work | Out-Null
$Work = (Resolve-Path $Work).Path
$pageFile = Join-Path $Work 'page.txt'
Remove-Item -Force -ErrorAction SilentlyContinue $pageFile
$script = Join-Path $Work 'run.cmd'
@(
    '@echo off'
    "`"$Program`""
    "chcp > `"$pageFile`""
    'pause > nul'
) | Set-Content -Encoding ASCII $script

# The console the program starts with has the system's code page, which is
# not UTF-8 on a default Windows: the case that showed the defect.
[GrzConsole]::FreeConsole() | Out-Null
$shell = Start-Process -FilePath cmd.exe -ArgumentList '/c', "`"$script`"" -PassThru
[GrzConsole]::Attach([uint32]$shell.Id)

function Wait-Screen([string]$text) {
    for ($i = 0; $i -lt 300; $i++) {
        $screen = [GrzConsole]::Screen()
        if ($screen.Contains($text)) { return $screen }
        Start-Sleep -Milliseconds 100
    }
    throw "the console never showed '$text'; it shows:`n$([GrzConsole]::Screen())"
}

$failed = $false
try {
    Wait-Screen 'Digite um' | Out-Null
    [GrzConsole]::Type("7`r")
    Wait-Screen 'Seu nome' | Out-Null
    [GrzConsole]::Type("João`r")
    for ($i = 0; $i -lt 300 -and -not (Test-Path $pageFile); $i++) { Start-Sleep -Milliseconds 100 }
    Start-Sleep -Milliseconds 300
    $screen = [GrzConsole]::Screen()
    $page = if (Test-Path $pageFile) { (Get-Content -Raw $pageFile).Trim() } else { '(no page written)' }
    [GrzConsole]::Type("`r")
} finally {
    [GrzConsole]::FreeConsole() | Out-Null
}
$shell.WaitForExit(10000) | Out-Null

# The output of this script goes to its own standard output, a pipe, written
# as UTF-8 bytes: without a console, PowerShell cannot change its encoding.
$stdout = [Console]::OpenStandardOutput()
function Say([string]$text) {
    $bytes = [System.Text.Encoding]::UTF8.GetBytes($text + "`n")
    $stdout.Write($bytes, 0, $bytes.Length)
    $stdout.Flush()
}
Say "screen:"
Say $screen
Say "code page after the program: $page"
foreach ($expected in @('Digite um número: 7', 'Seu nome: João', 'Olá, João! O número é 7.')) {
    if (-not $screen.Contains($expected)) {
        Say "missing on the screen: $expected"
        $failed = $true
    }
}
if ($page -notmatch '\d' -or $page -match '65001') {
    Say "the console did not get its code page back: $page"
    $failed = $true
}
if ($failed) { exit 1 }
Say "ok"
