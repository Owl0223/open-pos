; RunicDevs Open POS: Windows installer (Inno Setup 6)
; Build: iscc /DAppVersion=0.2.0 /DExePath=..\..\target\release\open-pos.exe packaging\windows\installer.iss

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef ExePath
  #define ExePath "..\..\target\release\open-pos.exe"
#endif

#define AppName "RunicDevs Open POS"
#define DataDir "{commonappdata}\RunicDevs Open POS"
; Plain path; each Parameters line quotes it itself ("" is an escaped quote there).
#define DbPath "{commonappdata}\RunicDevs Open POS\open-pos.db"

[Setup]
AppId={{6F1E2C7A-3B9D-4E52-9A41-2D7C8B0F5E13}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=RunicDevs
AppPublisherURL=https://runicdevs.com
AppSupportURL=https://runicdevs.com
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
LicenseFile=..\..\LICENSE
OutputDir=..\..\dist
OutputBaseFilename=RunicDevs-Open-POS-{#AppVersion}-windows-x64-setup
SetupIconFile=..\icons\app.ico
UninstallDisplayIcon={app}\open-pos.exe
UninstallDisplayName={#AppName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
; Remembers the tasks picked last time when upgrading.
UsePreviousTasks=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"
Name: "autostart"; Description: "Start the POS server when Windows starts"; GroupDescription: "Startup:"
Name: "firewall"; Description: "Allow other tills and tablets on this network to connect"; GroupDescription: "Network:"

[Dirs]
; Every Windows user on the till can run the POS against the same database.
Name: "{#DataDir}"; Permissions: users-modify

[Files]
Source: "{#ExePath}"; DestDir: "{app}"; DestName: "open-pos.exe"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
; Starts the server (if it isn't already) and opens the register in the browser.
Name: "{group}\{#AppName}"; Filename: "{app}\open-pos.exe"; Parameters: "--db ""{#DbPath}"" --open"; WorkingDir: "{#DataDir}"; Comment: "Open the register"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\open-pos.exe"; Parameters: "--db ""{#DbPath}"" --open"; WorkingDir: "{#DataDir}"; Tasks: desktopicon
Name: "{commonstartup}\{#AppName} server"; Filename: "{app}\open-pos.exe"; Parameters: "--db ""{#DbPath}"""; WorkingDir: "{#DataDir}"; Tasks: autostart; Flags: runminimized

[Run]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#AppName}"" dir=in action=allow program=""{app}\open-pos.exe"" enable=yes profile=private,domain"; Flags: runhidden; Tasks: firewall
Filename: "{app}\open-pos.exe"; Parameters: "--db ""{#DbPath}"" --open"; WorkingDir: "{#DataDir}"; Description: "Start {#AppName} now"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#AppName}"""; Flags: runhidden; RunOnceId: "RemoveFirewallRule"

[Messages]
FinishedLabel=Setup has installed [name] on your computer.%n%nSign in as Admin with PIN 1234, then change the PIN under Settings > Staff. Your data is kept in C:\ProgramData\RunicDevs Open POS.

[Code]
const
  DataDirName = 'RunicDevs Open POS';

procedure StopServer();
var
  Code: Integer;
begin
  { Running exes can't be replaced or removed; stop the server first. }
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM open-pos.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopServer();
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: String;
begin
  if CurUninstallStep = usUninstall then
    StopServer();
  if CurUninstallStep = usPostUninstall then
  begin
    DataDir := ExpandConstant('{commonappdata}\' + DataDirName);
    if not DirExists(DataDir) then
      exit;
    { Silent uninstalls keep data; interactive ones ask. }
    if UninstallSilent then
      exit;
    if MsgBox('Also delete your sales history, products, staff and settings?' + #13#10 + #13#10 +
              DataDir + #13#10 + #13#10 +
              'Choose No to keep them for a future reinstall.',
              mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(DataDir, True, True, True);
  end;
end;
