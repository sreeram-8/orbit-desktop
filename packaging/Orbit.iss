[Setup]
AppId=OrbitDesktop.sreeram8
AppName=Orbit Desktop
AppVersion=0.3.4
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
OutputBaseFilename=Orbit-Desktop-0.3.4-Setup-x64
UninstallDisplayIcon={app}\orbit-desktop.exe
Compression=lzma2/fast
SolidCompression=yes
CloseApplications=no
RestartApplications=no
InfoBeforeFile=before.txt

[Files]
Source: "..\bundle\orbit-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\bundle\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Orbit Dock"; Filename: "{app}\orbit-desktop.exe"
Name: "{group}\Orbit Files"; Filename: "{app}\orbit-desktop.exe"; Parameters: "files"
Name: "{group}\Orbit Tasks"; Filename: "{app}\orbit-desktop.exe"; Parameters: "tasks"
Name: "{group}\Uninstall Orbit Desktop"; Filename: "{uninstallexe}"
