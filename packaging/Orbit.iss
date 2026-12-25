[Setup]
AppId=OrbitDesktop.sreeram8
AppName=Orbit Desktop
AppVersion=0.2.0
AppPublisher=Orbit Desktop
AppPublisherURL=https://github.com/sreeram-8/orbit-desktop
DefaultDirName={localappdata}\Programs\Orbit Desktop
DefaultGroupName=Orbit Desktop
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
WizardStyle=modern
OutputDir=..\dist
OutputBaseFilename=Orbit-Desktop-0.2.0-Setup-x64
UninstallDisplayIcon={app}\orbit-desktop.exe
Compression=lzma2/fast
SolidCompression=yes
CloseApplications=no
RestartApplications=no
InfoBeforeFile=before.txt

[Files]
Source: "..\bundle\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Orbit Dock"; Filename: "{app}\orbit-desktop.exe"
Name: "{group}\Orbit Files (RustyFiles)"; Filename: "{app}\orbit-desktop.exe"; Parameters: "files"; IconFilename: "{app}\RustyFiles\current\rustyfiles.exe"
Name: "{group}\Orbit Tasks"; Filename: "{app}\orbit-desktop.exe"; Parameters: "tasks"
Name: "{group}\Uninstall Orbit Desktop"; Filename: "{uninstallexe}"
