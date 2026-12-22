#ifndef Version
  #error Falta Version
#endif
#ifndef Origen
  #define Origen "..\target\paquete"
#endif
[Setup]
AppId={{4E0B9C52-6A0F-4C1B-9E55-6B3C5D0F7A21}
AppName=Gorrión
AppVersion={#Version}
AppPublisher=SOV VENTURES
AppPublisherURL=https://gorrion.app
AppSupportURL=https://github.com/rubensovgv/gorrion
DefaultDirName={autopf}\Gorrion
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.18362
OutputDir=..\target\instaladores
OutputBaseFilename=Gorrion-{#Version}-x64
SetupIconFile=gorrion.ico
UninstallDisplayIcon={app}\gorrion.exe
UninstallDisplayName=Gorrión
VersionInfoVersion={#Version}
LicenseFile=..\..\LICENSE.md
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.Cierra=Cierra Gorrión y vuelve a intentarlo.
en.Cierra=Quit Gorrión and try again.

[Files]
Source: "{#Origen}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Gorrión"; Filename: "{app}\gorrion.exe"; AppUserModelID: "app.gorrion.Gorrion"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Gorrion"; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\gorrion.exe"; Description: "{cm:LaunchProgram,Gorrión}"; Flags: nowait postinstall skipifsilent

[Code]
function Cerrada(): Boolean;
var
  Codigo: Integer;
begin
  Result := True;
  if FileExists(ExpandConstant('{app}\gorrion.exe')) then
    Result := Exec(ExpandConstant('{app}\gorrion.exe'), '--salir', '', SW_HIDE, ewWaitUntilTerminated, Codigo) and (Codigo = 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not Cerrada() then
    Result := CustomMessage('Cierra');
end;

function InitializeUninstall(): Boolean;
begin
  Result := Cerrada();
  if not Result then
    SuppressibleMsgBox(CustomMessage('Cierra'), mbError, MB_OK, IDOK);
end;
