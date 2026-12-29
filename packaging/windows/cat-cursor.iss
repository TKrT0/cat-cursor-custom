; Cat Cursor Windows Installer (Inno Setup 6)
; Zero-UAC per-user install to %LOCALAPPDATA%\CatCursor

#define MyAppName "Cat Cursor"
#define MyAppVersion "0.5.2"
#define MyAppPublisher "Cat Cursor Project"
#define MyAppURL "https://github.com/TKrT0/cat-cursor-kde"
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
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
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
