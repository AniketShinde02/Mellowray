; Mellowray Inno Setup Script
; Display Comfort for Windows

#define MyAppName "Mellowray"
#define MyAppVersion "0.3.1"
#define MyAppPublisher "Aniket Shinde"
#define MyAppExeName "Mellowray.exe"
#ifndef TargetArch
  #define TargetArch "x64"
#endif

[Setup]
AppId={{B52824C2-F6B2-4A7B-9CE1-6D99C67A3105}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
LicenseFile=..\LICENSE
OutputDir=..\dist
#if TargetArch == "arm64"
OutputBaseFilename=Mellowray-Setup-arm64
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
OutputBaseFilename=Mellowray-Setup-x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
SetupIconFile=..\assets\mellowray.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern light
UsedUserAreasWarning=no
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=commandline
DisableWelcomePage=no
CloseApplications=yes
RestartApplications=no
WizardSmallImageFile=..\assets\brand\mellowray-icon.png

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WelcomeLabel1=Welcome to the {#MyAppName} Setup Wizard
WelcomeLabel2=This will install {#MyAppName} {#MyAppVersion} (Display Comfort for Windows) on your computer.%n%nIt is recommended that you close all other applications before continuing.
ExitSetupTitle=Exit {#MyAppName} Setup
ExitSetupMessage=Setup is not complete. If you exit now, {#MyAppName} will not be installed.%n%nYou may run Setup again at another time to complete the installation.%n%nDo you want to cancel and exit {#MyAppName} Setup?
StatusRollback=Reverting installation changes...

[Code]
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpInstalling then
    WizardForm.CancelButton.Enabled := True;
end;

procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  Confirm := True;
end;

function InitializeUninstall(): Boolean;
var
  ErrorCode: Integer;
begin
  // Terminate any running Mellowray instance prior to uninstallation
  Exec('taskkill.exe', '/F /IM {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ErrorCode);
  Result := True;
end;

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "startup"; Description: "Start Mellowray when I sign in to Windows"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
#if TargetArch == "arm64"
Source: "..\target\aarch64-pc-windows-gnullvm\release\mellowray.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
#else
Source: "..\target\release\mellowray.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
#endif
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#MyAppName}"; ValueData: """{app}\{#MyAppExeName}"" --minimized"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent runasoriginaluser
