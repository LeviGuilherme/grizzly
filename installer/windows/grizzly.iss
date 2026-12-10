; Grizzly installer for Windows (Inno Setup 6). Saved as UTF-8 with a BOM, so
; Inno Setup reads the Portuguese messages correctly.
;
; Built by the release workflow from the files of the Windows release archive:
;
;   iscc /DAppVersion=0.1.0 /DSourceDir=<folder> /O<output folder>
;        /Fgrizzly-v0.1.0-x86_64-windows-setup installer\windows\grizzly.iss
;
; <folder> holds grizzly.exe, grz.exe, README.md, LICENSE, LICENSE-RUNTIME and
; NOTICE. The installer runs for the current user without administrator rights
; by default (%LOCALAPPDATA%\Programs\Grizzly), or for all users when chosen
; (Program Files\Grizzly). Silent install: setup.exe /VERYSILENT /CURRENTUSER.

#ifndef AppVersion
  #error Pass the version: /DAppVersion=X.Y.Z
#endif
#ifndef SourceDir
  #error Pass the folder with the files to install: /DSourceDir=<folder>
#endif

; The numeric part of the version, for the file properties (0.1.0-rc.1 -> 0.1.0).
#define FileVersion Copy(AppVersion, 1, Pos("-", AppVersion + "-") - 1)

[Setup]
; The AppId never changes: it is how a new version finds and upgrades the old one.
AppId={{6E2B3C1A-9F4D-4B7E-A2C5-3D8F1E0B7A64}
AppName=Grizzly
AppVersion={#AppVersion}
AppVerName=Grizzly {#AppVersion}
AppPublisher=Levi Silveira
AppPublisherURL=https://github.com/LeviGuilherme/grizzly
AppSupportURL=https://github.com/LeviGuilherme/grizzly/issues
AppUpdatesURL=https://github.com/LeviGuilherme/grizzly/releases
AppCopyright=Copyright 2026 Levi Silveira
VersionInfoVersion={#FileVersion}
VersionInfoProductVersion={#FileVersion}
VersionInfoDescription=Grizzly installer
DefaultDirName={autopf}\Grizzly
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesEnvironment=yes
LicenseFile={#SourceDir}\LICENSE
UninstallDisplayIcon={app}\bin\grizzly.exe
UninstallDisplayName=Grizzly {#AppVersion}
OutputBaseFilename=grizzly-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=auto
SetupLogging=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
english.AddToPath=&Add Grizzly to the PATH (recommended)
brazilianportuguese.AddToPath=&Adicionar o Grizzly ao PATH (recomendado)
english.NewTerminal=Open a new terminal and run: grizzly --version
brazilianportuguese.NewTerminal=Abra um novo terminal e rode: grizzly --version
english.NoCCompiler=Grizzly needs a C compiler (Clang, the reference, or GCC) to build programs, and none was found on the PATH. Install one in a terminal, for example:%n%n    winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT%n%nor%n%n    winget install -e --id BrechtSanders.WinLibs.POSIX.UCRT%n%nthen open a new terminal.
brazilianportuguese.NoCCompiler=O Grizzly precisa de um compilador C (Clang, o de referência, ou GCC) para gerar os programas, e nenhum foi encontrado no PATH. Instale um pelo terminal, por exemplo:%n%n    winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT%n%nou%n%n    winget install -e --id BrechtSanders.WinLibs.POSIX.UCRT%n%ne depois abra um novo terminal.

[Tasks]
Name: "addtopath"; Description: "{cm:AddToPath}"

[Files]
Source: "{#SourceDir}\grizzly.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "{#SourceDir}\grz.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE-RUNTIME"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\NOTICE"; DestDir: "{app}"; Flags: ignoreversion

[Code]
const
  UserEnvKey = 'Environment';
  SystemEnvKey = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';

var
  CCompilerFound: Boolean;

{ The Path being changed: the user's for a per-user install, the system's for all users. }
function EnvRoot: Integer;
begin
  if IsAdminInstallMode then
    Result := HKEY_LOCAL_MACHINE
  else
    Result := HKEY_CURRENT_USER;
end;

function EnvKey: String;
begin
  if IsAdminInstallMode then
    Result := SystemEnvKey
  else
    Result := UserEnvKey;
end;

function SameDir(A, B: String): Boolean;
begin
  Result := CompareText(RemoveBackslashUnlessRoot(Trim(A)), RemoveBackslashUnlessRoot(Trim(B))) = 0;
end;

{ Splits a Path value on ';', drops empty entries and, when Drop is not empty,
  the entries naming that folder. Found tells whether Drop was there. }
function FilterPath(Paths, Drop: String; var Found: Boolean): String;
var
  Rest, Entry: String;
  P: Integer;
begin
  Result := '';
  Found := False;
  Rest := Paths;
  while Rest <> '' do
  begin
    P := Pos(';', Rest);
    if P = 0 then
    begin
      Entry := Rest;
      Rest := '';
    end
    else
    begin
      Entry := Copy(Rest, 1, P - 1);
      Rest := Copy(Rest, P + 1, Length(Rest));
    end;
    if Trim(Entry) = '' then
      continue;
    if (Drop <> '') and SameDir(Entry, Drop) then
    begin
      Found := True;
      continue;
    end;
    if Result <> '' then
      Result := Result + ';';
    Result := Result + Entry;
  end;
end;

procedure AddToPath(Dir: String);
var
  Paths, Kept: String;
  Found: Boolean;
begin
  if not RegQueryStringValue(EnvRoot, EnvKey, 'Path', Paths) then
    Paths := '';
  Kept := FilterPath(Paths, Dir, Found);
  if Found then
  begin
    Log('PATH already holds ' + Dir);
    exit;
  end;
  if Kept <> '' then
    Kept := Kept + ';';
  { An expandable string keeps the other entries' %VARIABLES% working. }
  if RegWriteExpandStringValue(EnvRoot, EnvKey, 'Path', Kept + Dir) then
    Log('Added to PATH: ' + Dir)
  else
    Log('Could not add to PATH: ' + Dir);
end;

procedure RemoveFromPath(Dir: String);
var
  Paths, Kept: String;
  Found: Boolean;
begin
  if not RegQueryStringValue(EnvRoot, EnvKey, 'Path', Paths) then
    exit;
  Kept := FilterPath(Paths, Dir, Found);
  if Found then
  begin
    RegWriteExpandStringValue(EnvRoot, EnvKey, 'Path', Kept);
    Log('Removed from PATH: ' + Dir);
  end;
end;

{ The driver's order (ADR 0007): CC, then clang, cc and gcc on the PATH. }
function HasCCompiler: Boolean;
var
  Dirs: String;
begin
  Dirs := GetEnv('PATH');
  Result := (GetEnv('CC') <> '') or (FileSearch('clang.exe', Dirs) <> '') or
    (FileSearch('cc.exe', Dirs) <> '') or (FileSearch('gcc.exe', Dirs) <> '');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    if WizardIsTaskSelected('addtopath') then
      AddToPath(ExpandConstant('{app}\bin'));
    CCompilerFound := HasCCompiler;
    if not CCompilerFound then
      Log('No C compiler found on the PATH');
  end;
end;

procedure CurPageChanged(CurPageID: Integer);
var
  Text: String;
begin
  if CurPageID = wpFinished then
  begin
    Text := WizardForm.FinishedLabel.Caption + #13#10#13#10 + CustomMessage('NewTerminal');
    if not CCompilerFound then
      Text := Text + #13#10#13#10 + CustomMessage('NoCCompiler');
    WizardForm.FinishedLabel.Caption := Text;
    WizardForm.FinishedLabel.AdjustHeight;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveFromPath(ExpandConstant('{app}\bin'));
end;
