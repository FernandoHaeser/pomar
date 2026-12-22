#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\target\release\pomar.exe"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{6F0D2C1B-8E54-4B7A-9C3A-2D5B0A7E41F9}
AppName=Pomar
AppVersion={#AppVersion}
AppVerName=Pomar {#AppVersion}
AppPublisher=Pomar contributors
AppPublisherURL=https://github.com/FernandoHaeser/pomar
AppSupportURL=https://github.com/FernandoHaeser/pomar/issues
AppUpdatesURL=https://github.com/FernandoHaeser/pomar/releases
DefaultDirName={autopf}\Pomar
DefaultGroupName=Pomar
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
OutputDir={#OutputDir}
OutputBaseFilename=pomar-setup-{#AppVersion}
SetupIconFile=..\assets\pomar.ico
UninstallDisplayIcon={app}\pomar.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "startup"; Description: "Start Pomar when I sign in to Windows"; GroupDescription: "Startup:"
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Pomar"; Filename: "{app}\pomar.exe"
Name: "{autodesktop}\Pomar"; Filename: "{app}\pomar.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Pomar"; ValueData: """{app}\pomar.exe"""; Tasks: startup; Flags: uninsdeletevalue

[Run]
Filename: "{app}\pomar.exe"; Description: "Launch Pomar"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM pomar.exe"; Flags: runhidden; RunOnceId: "StopPomar"
Filename: "{app}\pomar.exe"; Parameters: "--restore-taskbar"; Flags: runhidden; RunOnceId: "RestoreTaskbar"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Pomar"
