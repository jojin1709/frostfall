; Inno Setup script for Frostfall.
; Build: ISCC.exe /DAppVersion=0.1.0 installer\frostfall.iss
; Expects target\release\app.exe to exist (cargo build --release -p app).

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
AppId={{8E3F8C09-6B2E-4E7F-9C39-3B0B7F0A9D51}
AppName=Frostfall
AppVersion={#AppVersion}
AppVerName=Frostfall {#AppVersion}
AppPublisher=Jojin John
AppPublisherURL=https://github.com/jojin1709/frostfall
AppSupportURL=https://github.com/jojin1709/frostfall/issues
AppUpdatesURL=https://github.com/jojin1709/frostfall/releases
DefaultDirName={autopf}\Frostfall
DefaultGroupName=Frostfall
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=Frostfall-Setup-{#AppVersion}
SetupIconFile=frostfall.ico
UninstallDisplayIcon={app}\Frostfall.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\app.exe"; DestDir: "{app}"; DestName: "Frostfall.exe"; Flags: ignoreversion
Source: "..\site\img\*.png"; DestDir: "{app}\wallpapers"; Flags: ignoreversion

[Icons]
Name: "{group}\Frostfall"; Filename: "{app}\Frostfall.exe"
Name: "{group}\{cm:UninstallProgram,Frostfall}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Frostfall"; Filename: "{app}\Frostfall.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Frostfall.exe"; Description: "{cm:LaunchProgram,Frostfall}"; Flags: nowait postinstall skipifsilent
