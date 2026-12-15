; The Windows installer (Inno Setup).  Built by CI from the published app in "out":
;   iscc packaging\windows\installer.iss
; Installs for the current user, no administrator rights needed.
[Setup]
AppId={{6B3C7C1E-5A0B-4F4E-9B62-6E2A7B1F0D11}
AppName=Note Taker
AppVersion=0.1.0
AppPublisher=Note Taker
DefaultDirName={autopf}\Note Taker
DefaultGroupName=Note Taker
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\target
OutputBaseFilename=NoteTaker-Setup
SetupIconFile=..\icons\notetaker.ico
UninstallDisplayIcon={app}\NoteTaker.exe
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern

[Files]
Source: "..\..\out\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Note Taker"; Filename: "{app}\NoteTaker.exe"
Name: "{autodesktop}\Note Taker"; Filename: "{app}\NoteTaker.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Put a shortcut on the desktop"; Flags: unchecked

[Run]
Filename: "{app}\NoteTaker.exe"; Description: "Start Note Taker"; Flags: nowait postinstall skipifsilent
