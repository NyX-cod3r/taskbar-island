; TaskbarIsland - the single per-user installer (Inno Setup 6.7+).
; Build with: .\tools\build.ps1 Installer
;
; Since v0.13.2 there is ONE installer: the app plus optional conversion
; engines (installer\engines.iss). Nothing third-party is packed into this
; file - Setup downloads only the engines the user ticks, from the pinned
; engines release, so the download stays a few MB and the wizard offers the
; same per-engine choices the old separate pack did. The separate
; converters pack (installer\converters.iss) is gone with it.
;
; The product name and version are not written in this file: build.ps1 reads
; them from Cargo.toml (the single source of truth) and passes them as
; /DMyAppName and /DMyAppVersion. CI fails a release tag that disagrees with
; Cargo.toml (.github/workflows/release.yml).

#ifndef MyAppName
  #error Pass /DMyAppName=<product name> to ISCC (tools\build.ps1 reads it from Cargo.toml).
#endif
#ifndef MyAppVersion
  #error Pass /DMyAppVersion=<x.y.z> to ISCC (tools\build.ps1 reads it from Cargo.toml).
#endif

#define MyAppExeName "taskbar-island.exe"

; Where this setup looks for a newer build, plus the local name the payload
; gets while it sits in {tmp}. See update-config.iss and update.iss.
#include "update-config.iss"

; The exe path is a define so CI can point at target\<triple>\release\ when it
; builds with an explicit --target (CARGO_BUILD_TARGET). The default is the
; plain host build tools\build.ps1 produces.
#ifndef AppExePath
  #define AppExePath "..\target\release\{#MyAppExeName}"
#endif

[Setup]
AppId={{B1E4F6D3-3C13-4CB8-8A9B-6D7F2B1F9D0A}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppName}
AppCopyright=Copyright (C) 2026 {#MyAppName}
VersionInfoCompany={#MyAppName}
VersionInfoDescription={#MyAppName} Setup
VersionInfoProductName={#MyAppName}
VersionInfoVersion={#MyAppVersion}
DefaultDirName={localappdata}\Programs\TaskbarIsland
DefaultGroupName={#MyAppName}
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
AppMutex=TaskbarIsland.SingleInstance
CloseApplications=yes
RestartApplications=no
ChangesAssociations=no
ChangesEnvironment=no
UsePreviousAppDir=yes
OutputDir=..\dist
OutputBaseFilename=TaskbarIsland-Setup
SetupIconFile=..\assets\app.ico
WizardStyle=modern dynamic
WizardImageFile=..\assets\wizard.png
WizardImageFileDynamicDark=..\assets\wizard.png
WizardSmallImageFile=..\assets\wizard-small.png
WizardSmallImageFileDynamicDark=..\assets\wizard-small.png
WizardImageStretch=yes
Compression=lzma2/max
SolidCompression=yes
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "startup"; Description: "Start {#MyAppName} when I sign in to Windows"; GroupDescription: "Startup:"; Flags: checkedonce
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

; Without a [Types] section Inno selects NOTHING that carries a Types/Components
; filter (the [Files] entries and the startup task were silently skipped), so the
; core component must belong to a type explicitly.
[Types]
Name: "full"; Description: "Full installation"
Name: "custom"; Description: "Custom installation"; Flags: iscustom

; One fixed component: the app itself. The engine components come from
; installer\engines.iss, which this file includes right below.
[Components]
Name: "core"; Description: "{#MyAppName} (required)"; Types: full custom; Flags: fixed
#include "engines.iss"

[Files]
; The AfterInstall hook re-copies the freshly downloaded GitHub payload over
; this file once it lands, so the newest build is on disk before [Run starts
; the app. With no update pending the hook is a no-op (see update.iss).
Source: "{#AppExePath}"; DestDir: "{app}"; Flags: ignoreversion; Components: core; AfterInstall: ApplyUpdatePayload
; GPL-3.0 requires the license text to travel with the binary.
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion; Components: core
Source: "..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion; Components: core
; Names every engine, its license and where its source is (incl.
; Ghostscript's AGPL). The engines themselves are downloaded, but this
; travels with the install either way.
Source: "..\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion; Components: core

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "Dynamic Island-style companion for the Windows taskbar"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "TaskbarIsland"; ValueData: """{app}\{#MyAppExeName}"""; Tasks: startup
; Kept so an engine selection recorded by an install must not outlive the
; app that reads it (installer\engines.iss writes this key).
Root: HKCU; Subkey: "Software\TaskbarIsland\Engines"; Flags: uninsdeletekey

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Messages]
WelcomeLabel2=This will install [name/ver] for Windows 11.%n%nTaskbarIsland lives beside your system tray as a compact pill - no main window, no services, and the app itself never connects to the network. On the next pages you can pick the optional conversion engines (FFmpeg, Pandoc, Tesseract): Setup downloads only the ones you keep ticked, each under its own license (THIRD_PARTY_LICENSES.md), and the island works fully without them.
FinishedLabel={#MyAppName} is ready. Look for the island beside your system tray, and right-click its tray icon for startup options and Exit.
FinishedLabelNoIcons={#MyAppName} is ready. Look for the island beside your system tray.

[Code]
#include "update.iss"

{ App-level events only: the engine components, their downloads and the
  "add or remove engines later" flow live in installer\engines.iss. }

{ v0.13.2 merged the separate converters pack into this setup, so an
  upgraded machine can be left with the pack's own Apps & Features entry
  and its 128.7 MB self-copy - both would point at an installer that no
  longer exists as a separate product. Remove them; the engines themselves
  stay (this setup owns the engines folder from now on). }
{ An install folder can hold more than one uninstaller: which unins00X.exe
  this setup owns depends on which of the two installers ran first, so compare
  it against this setup's own uninstaller path instead of guessing a number.
  Whatever else sits beside it is the old pack's, orphaned once its Apps &
  Features entry is gone - the entry alone is not enough, because a machine
  can lose the entry and keep the files. }
procedure RemoveOrphanedPackUninstaller;
var
  FindRec: TFindRec;
  Found, Ours: String;
  Orphans: TArrayOfString;
  I: Integer;
begin
  Ours := ExpandConstant('{uninstallexe}');
  if Ours = '' then
    Exit;
  SetArrayLength(Orphans, 0);
  if FindFirst(ExpandConstant('{app}\unins*.exe'), FindRec) then
  try
    repeat
      Found := ExpandConstant('{app}\') + FindRec.Name;
      if CompareText(Found, Ours) <> 0 then
      begin
        SetArrayLength(Orphans, GetArrayLength(Orphans) + 1);
        Orphans[GetArrayLength(Orphans) - 1] := Found;
      end;
    until not FindNext(FindRec);
  finally
    FindClose(FindRec);
  end;
  { Deleted after the scan: removing a file mid-enumeration can skip entries. }
  for I := 0 to GetArrayLength(Orphans) - 1 do
  begin
    DeleteFile(ChangeFileExt(Orphans[I], '.dat'));
    if DeleteFile(Orphans[I]) then
      Log('setup: removed the obsolete converters pack uninstaller ' + Orphans[I]);
  end;
end;

procedure RemoveObsoletePack;
var
  PackKey, PackUninstaller, PackLog: String;
begin
  PackKey :=
    'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E1F0C7B-4A52-4D9E-9C31-8B7A2D5E4F06}_is1';
  { The pack's own path when it is still recorded - that also covers a pack
    installed into a different folder, which the scan below cannot see. }
  PackUninstaller := '';
  if RegQueryStringValue(HKEY_CURRENT_USER, PackKey, 'UninstallString', PackUninstaller) then
    PackUninstaller := RemoveQuotes(PackUninstaller);
  if RegKeyExists(HKEY_CURRENT_USER, PackKey) then
  begin
    RegDeleteKeyIncludingSubkeys(HKEY_CURRENT_USER, PackKey);
    Log('setup: removed the obsolete converters pack entry');
  end;
  if (PackUninstaller <> '') and FileExists(PackUninstaller) then
  begin
    PackLog := ChangeFileExt(PackUninstaller, '.dat');
    DeleteFile(PackLog);
    if DeleteFile(PackUninstaller) then
      Log('setup: removed the obsolete converters pack uninstaller ' + PackUninstaller);
  end;
  RemoveOrphanedPackUninstaller;
  if DeleteFile(ExpandConstant('{app}\TaskbarIsland-Converters-Setup.exe')) then
    Log('setup: removed the obsolete converters pack copy');
end;

procedure InitializeWizard;
begin
  { An upgrade where autostart is already on should present it that way. }
  if RegValueExists(HKEY_CURRENT_USER,
      'Software\Microsoft\Windows\CurrentVersion\Run', 'TaskbarIsland') then
    WizardSelectTasks('startup');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    { An upgrade with the task unchecked must not keep an old autostart entry. }
    if not WizardIsTaskSelected('startup') then
      RegDeleteValue(HKEY_CURRENT_USER,
        'Software\Microsoft\Windows\CurrentVersion\Run', 'TaskbarIsland');
    { Engine flow (installer\engines.iss): keep the setup copy the tray's
      "Manage engines..." entry reruns, remember the selection for the next
      modify run, and drop engines the user unchecked. }
    KeepSetupCopy;
    RecordEngines;
    RemoveDeselectedEngines;
    RemoveObsoletePack;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RegDeleteValue(HKEY_CURRENT_USER,
      'Software\Microsoft\Windows\CurrentVersion\Run', 'TaskbarIsland');
end;
