; Cat Cursor Windows Installer (Inno Setup 6)
; Zero-UAC per-user install to %LOCALAPPDATA%\CatCursor

#define MyAppName "Cat Cursor"
#define MyAppVersion "1.1.0"
#define MyAppPublisher "Cat Cursor Project"
#define MyAppURL "https://github.com/TKrT0/cat-cursor-custom"
#define MyAppExeName "cat-cursor.exe"

[Setup]
AppId={{8E92D6B4-5C18-4D90-9A14-4C3B69D2C107}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
DefaultDirName={localappdata}\CatCursor
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
LicenseFile=..\..\LICENSE
OutputDir=..\..\dist
OutputBaseFilename=CatCursor-Setup-x64-{#MyAppVersion}
SetupIconFile=cat-cursor.ico
UninstallDisplayIcon={app}\cat-cursor.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern dark slate includetitlebar hidebevels
WizardImageFile=wizard-side.bmp
WizardSmallImageFile=wizard-small.bmp
WizardImageStretch=yes
WizardImageBackColor=$111314
WizardSmallImageBackColor=$17191B
PrivilegesRequired=lowest
MinVersion=10.0.17763
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Start Cat Cursor in system tray when Windows starts"; GroupDescription: "Startup:"

[Files]
Source: "..\..\target\release\cat-cursor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "cat-cursor.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\cat-cursor.ico"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\cat-cursor.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "CatCursor"; ValueData: """{app}\{#MyAppExeName}"" --background"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Gracefully stop any running Cat Cursor instance so the system cursor is restored before uninstall
Filename: "taskkill.exe"; Parameters: "/IM cat-cursor.exe /T"; Flags: runhidden; RunOnceId: "StopCatCursor"

[Code]
const
  CAT_WM_IPC_QUIT = $0466; { WM_USER (0x0400) + 102 }
  CAT_SPI_SETCURSORS = $0057;

function FindWindowW(lpClassName: string; lpWindowName: Longint): HWND;
  external 'FindWindowW@user32.dll stdcall';
function PostMessageW(hWnd: HWND; Msg: Cardinal; wParam, lParam: Longint): Boolean;
  external 'PostMessageW@user32.dll stdcall';
function SystemParametersInfoW(uiAction, uiParam: Cardinal; pvParam: Longint; fWinIni: Cardinal): Boolean;
  external 'SystemParametersInfoW@user32.dll stdcall';

procedure StopCatCursorAndRestoreCursor;
var
  H: HWND;
  I: Integer;
begin
  H := FindWindowW('CatCursorIPCWindow', 0);
  if H <> 0 then
  begin
    PostMessageW(H, CAT_WM_IPC_QUIT, 0, 0);
    for I := 0 to 20 do
    begin
      Sleep(50);
      if FindWindowW('CatCursorIPCWindow', 0) = 0 then
        Break;
    end;
  end;
  { Always restore default Windows system cursors directly so the pointer NEVER
    disappears during upgrade, install, or uninstall even if Restart Manager
    force-closed an older running version. }
  SystemParametersInfoW(CAT_SPI_SETCURSORS, 0, 0, 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopCatCursorAndRestoreCursor;
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssInstall) or (CurStep = ssPostInstall) then
    SystemParametersInfoW(CAT_SPI_SETCURSORS, 0, 0, 0);
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpFinished then
    SystemParametersInfoW(CAT_SPI_SETCURSORS, 0, 0, 0);
end;

function InitializeUninstall(): Boolean;
begin
  StopCatCursorAndRestoreCursor;
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    SystemParametersInfoW(CAT_SPI_SETCURSORS, 0, 0, 0);
end;
