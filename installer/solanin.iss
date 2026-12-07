[Setup]
AppName=Solanin
AppVersion=2.1.0
AppPublisher=omarxi
AppPublisherURL=https://github.com/omarxi/Solanin
DefaultDirName={localappdata}\Programs\Solanin
DefaultGroupName=Solanin
PrivilegesRequired=lowest
CloseApplications=yes
OutputDir=..\target\installer
OutputBaseFilename=solanin-setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\solanin.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional shortcuts:"

[Files]
Source: "..\target\release\solanin.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Solanin"; Filename: "{app}\solanin.exe"; IconFilename: "{app}\icon.ico"
Name: "{group}\Uninstall Solanin"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Solanin"; Filename: "{app}\solanin.exe"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\solanin"; ValueType: string; ValueName: ""; ValueData: "URL:Solanin Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\solanin"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\solanin\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\solanin.exe"",0"
Root: HKCU; Subkey: "Software\Classes\solanin\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\solanin.exe"" ""%1"""

[Run]
Filename: "{app}\solanin.exe"; Description: "Launch Solanin"; Flags: nowait postinstall; Check: ShouldRelaunch

[Code]
function ShouldRelaunch: Boolean;
begin
  Result := (not WizardSilent) or (ExpandConstant('{param:relaunch|0}') = '1');
end;
