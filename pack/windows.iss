; The installer for Windows. It needs no admin rights and belongs to one person.
[Setup]
AppId={{6E0C8C2B-6B0B-4A53-9B0B-0E1B7B7C5D10}
AppName=Umber
AppVersion={#Version}
AppVerName=Umber
AppPublisher=jasperdevs
AppPublisherURL=https://github.com/jasperdevs/umber
DefaultDirName={autopf}\Umber
PrivilegesRequired=lowest
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
MinVersion=10.0.17763
DisableProgramGroupPage=yes
DisableDirPage=auto
DisableReadyPage=yes
WizardStyle=modern dynamic
SetupIconFile=..\assets\umber.ico
UninstallDisplayIcon={app}\umber.exe
OutputDir=..\dist
OutputBaseFilename=Umber-Setup-{#Arch}
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no
ChangesEnvironment=yes

[Tasks]
Name: path; Description: "Let me type ""umber"" in a terminal"

[Files]
Source: "..\target\windows\Umber\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Umber"; Filename: "{app}\umber.exe"

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Tasks: path; Check: NotInPath

[Run]
Filename: "{app}\umber.exe"; Description: "Open Umber"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\umber.com"; Parameters: "restore"; Flags: runhidden; RunOnceId: "restore"
Filename: "{app}\umber.com"; Parameters: "quit"; Flags: runhidden; RunOnceId: "quit"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Umber"

[Code]
function NotInPath(): Boolean;
var P: String;
begin
  Result := not RegQueryStringValue(HKCU, 'Environment', 'Path', P) or (Pos(';' + Uppercase(ExpandConstant('{app}')) + ';', ';' + Uppercase(P) + ';') = 0);
end;

{ An open Umber would hold its file. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var Code: Integer;
begin
  if FileExists(ExpandConstant('{app}\umber.com')) then
    Exec(ExpandConstant('{app}\umber.com'), 'quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var P, A: String; I: Integer;
begin
  if Step <> usPostUninstall then exit;
  RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Umber');
  A := ';' + ExpandConstant('{app}');
  if RegQueryStringValue(HKCU, 'Environment', 'Path', P) then begin
    I := Pos(Uppercase(A), Uppercase(P));
    if I > 0 then begin
      Delete(P, I, Length(A));
      RegWriteExpandStringValue(HKCU, 'Environment', 'Path', P);
    end;
  end;
end;
