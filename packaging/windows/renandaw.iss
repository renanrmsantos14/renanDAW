; Copyright (C) 2026 The Suhina contributors
; SPDX-License-Identifier: GPL-3.0-or-later
;
; renanDAW's Windows installer, built with Inno Setup 7 by the release workflow from the Windows
; package folder (docs/releasing.md › Installers, docs/decisions/0042-installers.md):
;
;   ISCC.exe /DAppVersion=0.1.0-rc.1 /DNumericVersion=0.1.0.0 /DPackageDir=<package folder>
;            /DOutputDir=<folder> /DOutputBaseName=renandaw-0.1.0-rc.1-windows-x86_64-setup
;            packaging\windows\renandaw.iss
;
; It asks who to install for. For the current user (the default) it installs into
; %LOCALAPPDATA%\Programs\renanDAW with no administrator rights, where the in-app updater puts a
; new build in place (docs/spec/updates.md › Installing in place). For all users it installs into
; Program Files after Windows asks for an administrator; renanDAW cannot write there, so its
; updater downloads the next setup and runs it (crates/update/src/setup.rs), with /RELAUNCH=1 so
; the setup starts renanDAW again. Either way the folder can be changed. The uninstall entry
; carries no version: an update from inside renanDAW would leave it naming the old one.

#ifndef AppVersion
  #error Pass the version: /DAppVersion=0.1.0
#endif
#ifndef NumericVersion
  #error Pass the version as four numbers: /DNumericVersion=0.1.0.0
#endif
#ifndef PackageDir
  #error Pass the package folder: /DPackageDir=dist\renandaw-0.1.0-windows-x86_64
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif
#ifndef OutputBaseName
  #define OutputBaseName "renandaw-" + AppVersion + "-windows-x86_64-setup"
#endif

[Setup]
; The id of every renanDAW install; never change it, or a new installer installs beside the old one.
AppId={{9096DA9F-2196-4D8D-B360-3E6369D5EA92}
AppName=renanDAW
AppVerName=renanDAW
AppPublisher=The Suhina contributors
AppPublisherURL=https://github.com/renanrmsantos14/renanDAW
AppSupportURL=https://github.com/renanrmsantos14/renanDAW/issues
AppUpdatesURL=https://github.com/renanrmsantos14/renanDAW/releases
AppCopyright=Copyright (C) 2026 The Suhina contributors, GPL-3.0-or-later
DefaultDirName={autopf}\renanDAW
DefaultGroupName=renanDAW
DisableProgramGroupPage=yes
; Asked on the first page: "Install for me only" (the default) or "Install for all users".
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseName}
SetupIconFile=..\..\assets\brand\renandaw.ico
UninstallDisplayIcon={app}\renandaw.exe
UninstallDisplayName=renanDAW
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Explorer is told when the .renandaw file type changes.
ChangesAssociations=yes
; A running renanDAW is closed (after asking) before its files are replaced.
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#NumericVersion}
VersionInfoProductName=renanDAW
VersionInfoProductTextVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
VersionInfoDescription=renanDAW setup
VersionInfoCompany=The Suhina contributors
VersionInfoCopyright=Copyright (C) 2026 The Suhina contributors, GPL-3.0-or-later

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "finnish"; MessagesFile: "compiler:Languages\Finnish.isl"

[CustomMessages]
english.FileTypes=File types:
finnish.FileTypes=Tiedostotyypit:
english.OpenRenanDawFiles=Open .renandaw projects with renanDAW
finnish.OpenRenanDawFiles=Avaa .renandaw-projektit renanDAWlla
english.RenanDawProject=renanDAW Project
finnish.RenanDawProject=renanDAW-projekti

[Tasks]
Name: "fileassoc"; Description: "{cm:OpenRenanDawFiles}"; GroupDescription: "{cm:FileTypes}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; The whole package: the four programs, the 32-bit plug-in host and the licenses.
Source: "{#PackageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\renanDAW"; Filename: "{app}\renandaw.exe"
Name: "{autodesktop}\renanDAW"; Filename: "{app}\renandaw.exe"; Tasks: desktopicon

[Registry]
; HKA is HKEY_CURRENT_USER for the current user and HKEY_LOCAL_MACHINE for all users. The .renandaw
; file type: renanDAW's icon
; and renanDAW to open it; a second start hands the project to a renanDAW already running.
Root: HKA; Subkey: "Software\Classes\.renandaw"; ValueType: string; ValueName: ""; ValueData: "renanDAW.Project"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.renandaw\OpenWithProgids"; ValueType: string; ValueName: "renanDAW.Project"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\renanDAW.Project"; ValueType: string; ValueName: ""; ValueData: "{cm:RenanDawProject}"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\renanDAW.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\renandaw.exe"",0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\renanDAW.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\renandaw.exe"" ""%1"""; Tasks: fileassoc
; Open with › renanDAW lists only the types renanDAW opens.
Root: HKA; Subkey: "Software\Classes\Applications\renandaw.exe\SupportedTypes"; ValueType: string; ValueName: ".renandaw"; ValueData: ""; Flags: uninsdeletekey
; Run (Win+R) finds `renandaw`.
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\renandaw.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\renandaw.exe"; Flags: uninsdeletekey

[Run]
Filename: "{app}\renandaw.exe"; Description: "{cm:LaunchProgram,renanDAW}"; Flags: nowait postinstall skipifsilent
; An update renanDAW started (crates/update/src/setup.rs): renanDAW starts again, as the person who
; ran it and not as the administrator the setup runs as.
Filename: "{app}\renandaw.exe"; Flags: nowait runasoriginaluser; Check: RelaunchAsked

[Code]
function RelaunchAsked: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

[UninstallDelete]
; What the in-app updater leaves or adds after the install: the files it moved aside
; (renandaw.exe.old, .old2 …), an unfinished download, and programs a newer build brought that this
; installer did not install. Only the names a renanDAW package holds, each with its moved-aside
; copies, so a file of the person's own in the folder stays, and the folder with it.
Type: files; Name: "{app}\renandaw*.exe*"
Type: files; Name: "{app}\README.md*"
Type: files; Name: "{app}\ATTRIBUTION.md*"
Type: files; Name: "{app}\LICENSE*"
Type: files; Name: "{app}\NOTICE*"
Type: filesandordirs; Name: "{app}\faust"
Type: filesandordirs; Name: "{app}\.renandaw-update"
Type: dirifempty; Name: "{app}"
