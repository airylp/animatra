; Windows installer of Animatra (Inno Setup 6).
; Built by .github/workflows/release.yml:  iscc /DAppVersion=0.1.0 windows\animatra.iss
; Needs target\release\animatra.exe.
;
; Installs for the current user (no administrator rights) in
; %LOCALAPPDATA%\Programs\animatra.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
; Fixed identifier: Windows uses it to recognize updates. Never change it.
AppId={{1D065087-C1FE-4E97-9CA5-C54A1BBA0A8C}
AppName=animatra
AppVersion={#AppVersion}
AppVerName=animatra {#AppVersion}
AppPublisher=airylp
AppPublisherURL=https://github.com/airylp/animatra
AppSupportURL=https://github.com/airylp/animatra/issues
AppUpdatesURL=https://github.com/airylp/animatra/releases
DefaultDirName={autopf}\animatra
DefaultGroupName=animatra
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\instalador
OutputBaseFilename=animatra-{#AppVersion}-setup
SetupIconFile=animatra.ico
UninstallDisplayIcon={app}\animatra.exe
UninstallDisplayName=animatra
LicenseFile=..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Offers to close Animatra if it is open.
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\animatra.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\animatra"; Filename: "{app}\animatra.exe"
Name: "{autodesktop}\animatra"; Filename: "{app}\animatra.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\animatra.exe"; Description: "{cm:LaunchProgram,animatra}"; Flags: nowait postinstall skipifsilent

[Code]
// Leaves the chosen language in the settings of the application, unless it already has them.
procedure CurStepChanged(CurStep: TSetupStep);
var
  Dir: String;
begin
  if CurStep <> ssPostInstall then
    Exit;
  Dir := ExpandConstant('{userappdata}\animatra');
  if not FileExists(Dir + '\settings.json') then
  begin
    ForceDirectories(Dir);
    SaveStringToFile(Dir + '\settings.json', '{ "lang": "' + ActiveLanguage + '" }', False);
  end;
end;
