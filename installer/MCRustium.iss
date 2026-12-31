; MCRustium installer for Inno Setup 6 (https://jrsoftware.org/isinfo.php)
;
; Built in CI after the "Assemble release folder" step has populated
; ..\release\MCRustium. Pass the version on the command line:
;
;   ISCC.exe /DAppVersion=0.1.0 installer\MCRustium.iss
;
; It reads the staging folder and writes the setup program to
; ..\release\installer\MCRustium-Setup-<version>-windows-x64.exe.

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
; Numeric-only form of AppVersion (x.x.x.x) for the setup executable's own
; version resource, so tags like v0.2.0-beta still compile.
#ifndef AppVersionNumeric
  #define AppVersionNumeric "0.1.0.0"
#endif

#define AppName "MCRustium"
#define AppPublisher "sgdev-official"
#define AppURL "https://github.com/sgdev-official/MCRustium"
#define AppExeName "MCRustium.exe"

[Setup]
; A stable application id keeps upgrades and uninstall entries in one place.
AppId={{7D3B6C2A-9E14-4F0B-B6A7-5C2E8F1D4A93}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}
VersionInfoVersion={#AppVersionNumeric}
VersionInfoProductVersion={#AppVersionNumeric}

; Per-user install (%LOCALAPPDATA%\Programs\MCRustium): no UAC prompt, and the
; engine can write prepared resources into .local\ beside itself.
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
AllowNoIcons=yes
LicenseFile=..\LICENSE

OutputDir=..\release\installer
OutputBaseFilename={#AppName}-Setup-{#AppVersion}-windows-x64
SetupIconFile=..\icon.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}

Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupLogging=yes
; Files locked by a running MCRustium.exe or game are closed before upgrading.
CloseApplications=yes
RestartApplications=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
; Everything the package job assembled: MCRustium.exe, horizon-client.exe,
; horizon-prepare.exe, research-lock.json, mods\, crates\, icons, licenses.
Source: "..\release\MCRustium\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\icon.ico"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Prepared resources and the exporter cache are rebuilt on demand; settings and
; saves live in %APPDATA%\MCRustium and are left alone.
Type: filesandordirs; Name: "{app}\.local"
