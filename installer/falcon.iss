; Falcon installer (Inno Setup 6, free). Per-user install: no admin prompt.
; Build: iscc /DAppVersion=0.1.0 /DSourceDir=..\app\build\windows\x64\runner\Release installer\falcon.iss

#ifndef AppVersion
  #define AppVersion "0.3.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\app\build\windows\x64\runner\Release"
#endif

[Setup]
AppId={{6E6C8E2B-6A3B-4C1E-9C55-F1A1C0F0B001}
AppName=Falcon
AppVersion={#AppVersion}
AppVerName=Falcon {#AppVersion}
AppPublisher=Falcon
DefaultDirName={localappdata}\Programs\Falcon
DefaultGroupName=Falcon
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Falcon-{#AppVersion}-setup
SetupIconFile=falcon.ico
UninstallDisplayIcon={app}\falcon.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
CloseApplications=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; Start menu shortcut with the AppUserModelID "Falcon", which Windows notifications need.
Name: "{userprograms}\Falcon"; Filename: "{app}\falcon.exe"; AppUserModelID: "Falcon"
Name: "{autodesktop}\Falcon"; Filename: "{app}\falcon.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\falcon.exe"; Description: "Start Falcon"; Flags: nowait postinstall skipifsilent
; after an update from inside Falcon (quiet install), start it again in the tray
Filename: "{app}\falcon.exe"; Parameters: "--minimized"; Flags: nowait; Check: IsUpdate

[Registry]
; "Start with Windows" writes this value; remove it on uninstall.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Falcon"; ValueType: none; Flags: uninsdeletevalue dontcreatekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueName: "Falcon"; ValueType: none; Flags: uninsdeletevalue dontcreatekey

; Browser extension: register the native messaging host (falcon-host.exe) for each browser.
Root: HKCU; Subkey: "Software\Google\Chrome\NativeMessagingHosts\dev.falcon.host"; ValueType: string; ValueName: ""; ValueData: "{app}\dev.falcon.host.chromium.json"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Edge\NativeMessagingHosts\dev.falcon.host"; ValueType: string; ValueName: ""; ValueData: "{app}\dev.falcon.host.chromium.json"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Chromium\NativeMessagingHosts\dev.falcon.host"; ValueType: string; ValueName: ""; ValueData: "{app}\dev.falcon.host.chromium.json"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\dev.falcon.host"; ValueType: string; ValueName: ""; ValueData: "{app}\dev.falcon.host.chromium.json"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Mozilla\NativeMessagingHosts\dev.falcon.host"; ValueType: string; ValueName: ""; ValueData: "{app}\dev.falcon.host.firefox.json"; Flags: uninsdeletekey

[UninstallRun]
; stop a running Falcon (it may be in the tray) before removing files
Filename: "{sys}\taskkill.exe"; Parameters: "/IM falcon.exe /F"; Flags: runhidden; RunOnceId: "StopFalcon"
Filename: "{sys}\taskkill.exe"; Parameters: "/IM falcon-host.exe /F"; Flags: runhidden; RunOnceId: "StopFalconHost"

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
var
  RemoveData: Boolean;

function IsUpdate: Boolean;
begin
  Result := ExpandConstant('{param:UPDATE|0}') = '1';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    // ask before files go, so the cleanup tool can still run
    RemoveData := (not UninstallSilent) and
      (MsgBox('Also remove your download list, settings and saved logins? Downloaded files are kept.', mbConfirmation, MB_YESNO) = IDYES);
    if RemoveData then
      Exec(ExpandConstant('{app}\falcon-host.exe'), '--uninstall-cleanup', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
  if (CurUninstallStep = usPostUninstall) and RemoveData then
    DelTree(ExpandConstant('{localappdata}\Falcon'), True, True, True);
end;
