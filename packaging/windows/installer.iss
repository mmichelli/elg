; The Windows installer (Inno Setup).  Built by CI from the published app in "out":
;   iscc packaging\windows\installer.iss
; Installs for the current user, no administrator rights needed.
[Setup]
AppId={{6B3C7C1E-5A0B-4F4E-9B62-6E2A7B1F0D11}
AppName=Elg
AppVersion=0.4.0
AppPublisher=Elg
DefaultDirName={autopf}\Elg
DefaultGroupName=Elg
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\target
OutputBaseFilename=Elg-Setup
SetupIconFile=..\icons\elg.ico
UninstallDisplayIcon={app}\Elg.exe
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern

[Files]
Source: "..\..\out\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Elg"; Filename: "{app}\Elg.exe"
Name: "{autodesktop}\Elg"; Filename: "{app}\Elg.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Put a shortcut on the desktop"; Flags: unchecked

[Run]
Filename: "{app}\Elg.exe"; Description: "Start Elg"; Flags: nowait postinstall skipifsilent
; Installed from the app's "Update now": start the new version in its place.
Filename: "{app}\Elg.exe"; Flags: nowait skipifnotsilent
