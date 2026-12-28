; Grizzly installer for Windows (Inno Setup 6). Saved as UTF-8 with a BOM, so
; Inno Setup reads the Portuguese messages correctly.
;
; Built by the release workflow from the files of the Windows release archive:
;
;   iscc /DAppVersion=0.1.0 /DSourceDir=<folder> /O<output folder>
;        /Fgrizzly-v0.1.0-x86_64-windows-setup installer\windows\grizzly.iss
;
; <folder> holds grizzly.exe, grz.exe, README.md, LICENSE, LICENSE-RUNTIME,
; NOTICE and share\grizzly\debug with the debugger's scripts. The installer
; runs for the current user without administrator rights by default
; (%LOCALAPPDATA%\Programs\Grizzly), or for all users when chosen
; (Program Files\Grizzly). Silent install: setup.exe /VERYSILENT /CURRENTUSER.

#ifndef AppVersion
  #error Pass the version: /DAppVersion=X.Y.Z
#endif
#ifndef SourceDir
  #error Pass the folder with the files to install: /DSourceDir=<folder>
#endif

; The Clang C compiler the installer can download (LLVM-MinGW, UCRT, x86_64),
; pinned with its SHA-256 (ADR 0009). Change the three together, in a pull
; request; CI installs it. /DClangSha256=... overrides the hash for tests.
#define ClangTag "20261202"
#define ClangArchive "llvm-mingw-" + ClangTag + "-ucrt-x86_64"
#define ClangUrl "https://github.com/mstorsjo/llvm-mingw/releases/download/" + ClangTag + "/" + ClangArchive + ".zip"
#ifndef ClangSha256
  #define ClangSha256 "89853ceeae5863c9e69b13576d0da910b586aff5b250a3a4c2951cd71b497158"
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
; build.ps1 passes LICENSE converted to rich text; without it, the plain file.
#ifdef LicenseRtf
LicenseFile={#LicenseRtf}
#else
LicenseFile={#SourceDir}\LICENSE
#endif
UninstallDisplayIcon={app}\grizzly.ico
UninstallDisplayName=Grizzly {#AppVersion}
OutputBaseFilename=grizzly-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Images made from assets/brand by assets/render.py, one per display scaling.
SetupIconFile=assets\grizzly.ico
WizardImageFile=assets\wizard-164x314.bmp,assets\wizard-192x386.bmp,assets\wizard-246x459.bmp,assets\wizard-273x556.bmp,assets\wizard-328x604.bmp
WizardSmallImageFile=assets\wizard-small-55x55.bmp,assets\wizard-small-64x68.bmp,assets\wizard-small-83x80.bmp,assets\wizard-small-92x97.bmp,assets\wizard-small-110x106.bmp,assets\wizard-small-119x123.bmp,assets\wizard-small-138x140.bmp
ShowLanguageDialog=auto
SetupLogging=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
english.AddToPath=&Add Grizzly to the PATH (recommended)
brazilianportuguese.AddToPath=&Adicionar o Grizzly ao PATH (recomendado)
english.ClangTask=&Clang C compiler (LLVM-MinGW {#ClangTag}: downloads 182 MB, uses 720 MB)
brazilianportuguese.ClangTask=&Compilador C Clang (LLVM-MinGW {#ClangTag}: baixa 182 MB, ocupa 720 MB)
english.ClangPathTask=Also add &Clang to the PATH (at its end, after the compilers you already have)
brazilianportuguese.ClangPathTask=Adicionar também o &Clang ao PATH (no fim, depois dos compiladores que você já tem)
english.ClangDownloading=Downloading the Clang C compiler...
brazilianportuguese.ClangDownloading=Baixando o compilador C Clang...
english.ClangExtracting=Unpacking the Clang C compiler...
brazilianportuguese.ClangExtracting=Descompactando o compilador C Clang...
english.ClangFailed=The Clang C compiler was not installed: %1
brazilianportuguese.ClangFailed=O compilador C Clang não foi instalado: %1
english.ClangInstalled=The Clang C compiler was installed with Grizzly, which uses it automatically.
brazilianportuguese.ClangInstalled=O compilador C Clang foi instalado com o Grizzly, que o usa automaticamente.
english.ClangFinishBox=&Download and install the Clang C compiler now (recommended)
brazilianportuguese.ClangFinishBox=&Baixar e instalar o compilador C Clang agora (recomendado)
english.NoCCompilerBox=Grizzly needs a C compiler to build programs, and none was found. Keep the box below checked and click Finish to download and install Clang (182 MB). Or install a compiler yourself in a terminal:%n    winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT
brazilianportuguese.NoCCompilerBox=O Grizzly precisa de um compilador C para gerar os programas, e nenhum foi encontrado. Deixe a caixa abaixo marcada e clique em Concluir para baixar e instalar o Clang (182 MB). Ou instale um compilador você mesmo pelo terminal:%n    winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT
english.NewTerminal=Open a new terminal and run: grizzly --version
brazilianportuguese.NewTerminal=Abra um novo terminal e rode: grizzly --version
english.NoCCompiler=Grizzly needs its Clang C compiler to build programs, and it is not installed. Run this installer again with the Clang task checked, or install the same Clang in a terminal:%n%n    winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT%n%nthen open a new terminal.
brazilianportuguese.NoCCompiler=O Grizzly precisa do seu compilador C Clang para gerar os programas, e ele não está instalado. Rode este instalador de novo com a tarefa do Clang marcada, ou instale o mesmo Clang pelo terminal:%n%n    winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT%n%ne depois abra um novo terminal.

[Tasks]
Name: "addtopath"; Description: "{cm:AddToPath}"
; Always checked: the Clang installed with Grizzly is the C compiler it
; supports (ADR 0021), whatever other compilers the machine has. Unchecking it
; is for machines that install the same LLVM-MinGW some other way.
; checkablealone: the box can be checked on its own, without its subtask.
Name: "clang"; Description: "{cm:ClangTask}"; Flags: checkablealone
Name: "clang\path"; Description: "{cm:ClangPathTask}"; Flags: unchecked dontinheritcheck

[Files]
Source: "{#SourceDir}\grizzly.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "{#SourceDir}\grz.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE-RUNTIME"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\share\grizzly\debug\grizzly_gdb.py"; DestDir: "{app}\share\grizzly\debug"; Flags: ignoreversion
Source: "{#SourceDir}\share\grizzly\debug\grizzly_lldb.py"; DestDir: "{app}\share\grizzly\debug"; Flags: ignoreversion
Source: "assets\grizzly.ico"; DestDir: "{app}"; Flags: ignoreversion

[UninstallDelete]
Type: filesandordirs; Name: "{app}\toolchain"
Type: filesandordirs; Name: "{app}\toolchain.new"

[Code]
const
  UserEnvKey = 'Environment';
  SystemEnvKey = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';

var
  CCompilerFound: Boolean;
  DownloadPage: TDownloadWizardPage;
  ClangDownloaded: Boolean;
  ClangError: String;
  ClangInstalled: Boolean;
  ClangFinishBox: TNewCheckBox;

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

{ Whether some C compiler is reachable at all, for the finish page: CC, then
  clang, cc and gcc on the PATH. Only the toolchain installed with Grizzly is
  supported (ADR 0021). }
function HasCCompilerOnPath: Boolean;
var
  Dirs: String;
begin
  Dirs := GetEnv('PATH');
  Result := (GetEnv('CC') <> '') or (FileSearch('clang.exe', Dirs) <> '') or
    (FileSearch('cc.exe', Dirs) <> '') or (FileSearch('gcc.exe', Dirs) <> '');
end;

function ToolchainDir: String;
begin
  Result := ExpandConstant('{app}\toolchain');
end;

{ The toolchain is current when its marker holds the pinned tag. }
function ToolchainIsCurrent: Boolean;
var
  Tag: AnsiString;
begin
  Result := FileExists(ToolchainDir + '\bin\clang.exe') and
    LoadStringFromFile(ToolchainDir + '\.grizzly-toolchain', Tag) and
    (Trim(String(Tag)) = '{#ClangTag}');
end;

{ /TASKS or /MERGETASKS on the command line decide the tasks themselves. }
function TasksGivenOnCommandLine: Boolean;
var
  Tail: String;
begin
  Tail := Uppercase(GetCmdTail);
  Result := (Pos('/TASKS=', Tail) > 0) or (Pos('/MERGETASKS=', Tail) > 0);
end;

{ The Clang task: what the person chose in the wizard or with /TASKS or
  /MERGETASKS; in silent mode without them, always. }
function ClangWanted: Boolean;
begin
  if WizardSilent and not TasksGivenOnCommandLine then
    Result := True
  else
    Result := WizardIsTaskSelected('clang');
end;

function NeedsClangDownload: Boolean;
begin
  Result := ClangWanted and not ToolchainIsCurrent and not ClangDownloaded;
end;

procedure InitializeWizard;
begin
  DownloadPage := CreateDownloadPage(SetupMessage(msgWizardPreparing),
    CustomMessage('ClangDownloading'), nil);
  { Shown on the finish page when there is still no C compiler. }
  ClangFinishBox := TNewCheckBox.Create(WizardForm);
  ClangFinishBox.Parent := WizardForm.FinishedPage;
  ClangFinishBox.Caption := CustomMessage('ClangFinishBox');
  ClangFinishBox.Checked := True;
  ClangFinishBox.Visible := False;
  Log('C compiler on the PATH: ' + IntToStr(Ord(HasCCompilerOnPath)));
end;

{ Downloads the pinned archive to the temporary folder. Inno Setup checks its
  SHA-256, but does not always raise when it fails, so the file is checked
  again here before it counts as downloaded. A failure never stops the
  installation. }
procedure DownloadClang(Silent, KeepPageShown: Boolean);
var
  Zip, Hash: String;
begin
  Zip := ExpandConstant('{tmp}\clang.zip');
  ClangError := '';
  try
    if Silent then
      DownloadTemporaryFile('{#ClangUrl}', 'clang.zip', '{#ClangSha256}', nil)
    else
    begin
      DownloadPage.Clear;
      DownloadPage.Add('{#ClangUrl}', 'clang.zip', '{#ClangSha256}');
      DownloadPage.Show;
      try
        DownloadPage.Download;
      finally
        if not KeepPageShown then
          DownloadPage.Hide;
      end;
    end;
    if not FileExists(Zip) then
      RaiseException('the download did not complete');
    Hash := GetSHA256OfFile(Zip);
    if CompareText(Hash, '{#ClangSha256}') <> 0 then
    begin
      DeleteFile(Zip);
      RaiseException('the download does not match the pinned SHA-256 (' + Hash + ')');
    end;
    ClangDownloaded := True;
    Log('Downloaded and verified {#ClangArchive}.zip');
  except
    ClangError := GetExceptionMessage;
    Log('Clang download failed: ' + ClangError);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  Log('Before installing: Clang wanted: ' + IntToStr(Ord(ClangWanted)) +
    '; toolchain current: ' + IntToStr(Ord(ToolchainIsCurrent)));
  if NeedsClangDownload and (ClangError = '') then
    DownloadClang(True, False);
end;

{ Unpacks the archive with the tar.exe that ships with Windows 10 and 11, into
  toolchain.new, then swaps it in place of the old toolchain. }
procedure InstallClang;
var
  NewDir, Unpacked: String;
  Code: Integer;
begin
  NewDir := ExpandConstant('{app}\toolchain.new');
  DelTree(NewDir, True, True, True);
  ForceDirectories(NewDir);
  WizardForm.StatusLabel.Caption := CustomMessage('ClangExtracting');
  if not Exec(ExpandConstant('{sys}\tar.exe'),
      '-xf "' + ExpandConstant('{tmp}\clang.zip') + '" -C "' + NewDir + '"',
      '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
  begin
    ClangError := 'tar.exe could not unpack the archive (' + IntToStr(Code) + ')';
    DelTree(NewDir, True, True, True);
    exit;
  end;
  Unpacked := NewDir + '\{#ClangArchive}';
  if not FileExists(Unpacked + '\bin\clang.exe') then
  begin
    ClangError := 'the archive does not hold bin\clang.exe';
    DelTree(NewDir, True, True, True);
    exit;
  end;
  DelTree(ToolchainDir, True, True, True);
  if not RenameFile(Unpacked, ToolchainDir) then
  begin
    ClangError := 'could not move the toolchain into ' + ToolchainDir;
    DelTree(NewDir, True, True, True);
    exit;
  end;
  DelTree(NewDir, True, True, True);
  SaveStringToFile(ToolchainDir + '\.grizzly-toolchain', '{#ClangTag}', False);
  Log('Installed the Clang C compiler in ' + ToolchainDir);
end;

procedure InstallClangOrLog;
begin
  InstallClang;
  if ClangError <> '' then
    Log('Clang was not installed: ' + ClangError);
end;

{ The finish page's box: download and unpack Clang without leaving the
  installer, showing the download page while it works. }
procedure InstallClangFromFinishPage;
begin
  ClangError := '';
  ClangDownloaded := False;
  DownloadClang(False, True);
  try
    if ClangError = '' then
    begin
      DownloadPage.SetText(CustomMessage('ClangExtracting'), '');
      InstallClangOrLog;
    end;
  finally
    DownloadPage.Hide;
  end;
  if (ClangError = '') and ToolchainIsCurrent then
    SuppressibleMsgBox(CustomMessage('ClangInstalled'), mbInformation, MB_OK, IDOK)
  else
    SuppressibleMsgBox(FmtMessage(CustomMessage('ClangFailed'), [ClangError]) + #13#10#13#10 +
      CustomMessage('NoCCompiler'), mbError, MB_OK, IDOK);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpReady) and NeedsClangDownload and (ClangError = '') then
    DownloadClang(False, False);
  if (CurPageID = wpFinished) and ClangFinishBox.Visible and ClangFinishBox.Checked then
    InstallClangFromFinishPage;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    if WizardIsTaskSelected('addtopath') then
      AddToPath(ExpandConstant('{app}\bin'));
    if ClangDownloaded and (ClangError = '') then
      InstallClangOrLog;
    ClangInstalled := ToolchainIsCurrent;
    if WizardIsTaskSelected('clang\path') and ClangInstalled then
      AddToPath(ToolchainDir + '\bin');
    CCompilerFound := ClangInstalled or HasCCompilerOnPath;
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
    if ClangInstalled and ClangWanted then
      Text := Text + #13#10#13#10 + CustomMessage('ClangInstalled');
    if ClangError <> '' then
      Text := Text + #13#10#13#10 + FmtMessage(CustomMessage('ClangFailed'), [ClangError]);
    if not CCompilerFound then
      Text := Text + #13#10#13#10 + CustomMessage('NoCCompilerBox');
    WizardForm.FinishedLabel.Caption := Text;
    WizardForm.FinishedLabel.AdjustHeight;
    { In silent mode there is nobody to clear the box. }
    if not CCompilerFound and not WizardSilent then
    begin
      ClangFinishBox.Left := WizardForm.FinishedLabel.Left;
      ClangFinishBox.Width := WizardForm.FinishedLabel.Width;
      ClangFinishBox.Top := WizardForm.FinishedLabel.Top + WizardForm.FinishedLabel.Height + ScaleY(12);
      ClangFinishBox.Visible := True;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RemoveFromPath(ExpandConstant('{app}\bin'));
    RemoveFromPath(ExpandConstant('{app}\toolchain\bin'));
  end;
end;
