; TaskbarIsland engine installer include fragment (v0.13.2).
;
; installer\installer.iss pulls this file in once, from its [Components]
; section: the two installers were merged into one, so this fragment now
; lives inside the main setup (the separate converters pack is gone). The
; [Code] header below switches sections on purpose: ISCC processes includes
; inline, so a section opened here is continued (and reopened later by the
; main script) without conflict - verified against Inno Setup 6.7.3.
;
; The wizard offers exactly the engines the separate pack offered, but
; nothing engine-related is PACKED into the setup any more: Setup downloads
; only the engines the user keeps ticked, from the pinned `engines-v1`
; release, verifies each archive against the SHA-256 compiled in here and
; extracts it into {app}\engines\<name> with Windows' own tar.exe. That is
; what keeps TaskbarIsland-Setup.exe a few MB - the old converters pack was
; a 128.7 MB installer of its own - and it means a user who only wants
; Pandoc downloads 40 MB instead of ~198 MB.
;
; Which engines are offered is decided by what is pinned below, not by a
; local payload: the four "pending drop-in" engines (LibreOffice, Poppler,
; qpdf, Ghostscript) have no archive yet, so they are not offered - same as
; the last pack. Bumping an engine = upload a new archive to the engines
; release and update that engine's size/hash lines here (docs/engines.md
; has the flow); an archive whose SHA-256 does not match never reaches {app}.
;
; Owner decisions kept from the pack (2026-11-10): LibreOffice would start
; unticked if it ever ships; Ghostscript's AGPL-3.0 is spelled out in
; THIRD_PARTY_LICENSES.md, which travels with every install.

#ifndef MyAppName
  #error Pass /DMyAppName=<product name> to ISCC (tools\build.ps1 reads it from Cargo.toml).
#endif
#ifndef MyAppVersion
  #error Pass /DMyAppVersion=<x.y.z> to ISCC (tools\build.ps1 reads it from Cargo.toml).
#endif

; The tray's "Manage engines..." entry reruns this setup from the copy the
; installer keeps beside the app (installer\installer.iss, KeepSetupCopy).
#define SetupCopyName "TaskbarIsland-Setup.exe"

; Pinned payload release. Each asset is the whole engine folder zipped, so
; the extracted layout is exactly what src\engines probes at runtime.
#ifndef EngineBaseUrl
  #define EngineBaseUrl "https://github.com/NyX-cod3r/taskbar-island/releases/download/engines-v1"
#endif
; Sizes are download sizes - the wait the user is agreeing to on the
; components page, not the 644 MB the old pack expanded to on disk.
#define EngineSizeFfmpeg "101 MB download"
#define EngineSizePandoc "40 MB download"
#define EngineSizeTesseract "57 MB download"
; The hashes are what makes a download safe: an archive that does not match
; never reaches {app}. They are overridable on the ISCC command line only so
; a test can build a poisoned variant and prove that (same pattern as
; update-config.iss); nothing else may ever pass these flags.
#ifndef EngineShaFfmpeg
  #define EngineShaFfmpeg "25009f2a6557958ecd472cfdc5577921806d3f526485138c089431ab3f95273b"
#endif
#ifndef EngineShaPandoc
  #define EngineShaPandoc "55d49db35431f3b9ef8e3f3a1d022661ae0df26a6e180a9cd6866506b445d5e6"
#endif
#ifndef EngineShaTesseract
  #define EngineShaTesseract "4cb0e6d67b12daad315a2db29a93f11c509803acdc00d4966b984c2dd5ca44c5"
#endif

; ---------------------------------------------------------- [Components]
; The full type selects every engine; a modify run (the tray's "Manage
; engines..." entry) restores the user's own choice from the registry.
Name: "ffmpeg"; Description: "FFmpeg — video, audio and AVIF conversion ({#EngineSizeFfmpeg})"; Types: full custom
Name: "pandoc"; Description: "Pandoc — document conversion ({#EngineSizePandoc})"; Types: full custom
Name: "tesseract"; Description: "Tesseract — text from images, with English OCR data ({#EngineSizeTesseract})"; Types: full custom

[Code]
{ ENGINES_KEY first: the helpers below read and write it. }
const
  ENGINES_KEY = 'Software\TaskbarIsland\Engines';

var
  { One download page for the engine archives, created in
    EngineInitializeWizard next to update.iss's own update page. }
  EnginePage: TDownloadWizardPage;

{ ------------------------------------------------------- engine metadata }

function EngineArchiveName(Name: String): String;
begin
  Result := 'tbi-engine-' + Name + '.zip';
end;

function EngineUrl(Name: String): String;
begin
  Result := '{#EngineBaseUrl}/' + Name + '.zip';
end;

function EngineSha(Name: String): String;
begin
  if Name = 'ffmpeg' then
    Result := '{#EngineShaFfmpeg}'
  else if Name = 'pandoc' then
    Result := '{#EngineShaPandoc}'
  else
    Result := '{#EngineShaTesseract}';
end;

{ The file whose presence means "this engine is installed": also the layout
  src\engines resolves, so a partial extraction never counts as installed. }
function EngineMarker(Name: String): String;
begin
  if Name = 'ffmpeg' then
    Result := ExpandConstant('{app}\engines\ffmpeg\bin\ffmpeg.exe')
  else if Name = 'pandoc' then
    Result := ExpandConstant('{app}\engines\pandoc\pandoc.exe')
  else
    Result := ExpandConstant('{app}\engines\tesseract\tesseract.exe');
end;

function EngineLabel(Name: String): String;
begin
  if Name = 'ffmpeg' then
    Result := 'FFmpeg'
  else if Name = 'pandoc' then
    Result := 'Pandoc'
  else
    Result := 'Tesseract';
end;

{ The engines the user left ticked, in wizard order. }
function SelectedEngines: TArrayOfString;
begin
  SetArrayLength(Result, 0);
  if WizardIsComponentSelected('ffmpeg') then
  begin
    SetArrayLength(Result, GetArrayLength(Result) + 1);
    Result[GetArrayLength(Result) - 1] := 'ffmpeg';
  end;
  if WizardIsComponentSelected('pandoc') then
  begin
    SetArrayLength(Result, GetArrayLength(Result) + 1);
    Result[GetArrayLength(Result) - 1] := 'pandoc';
  end;
  if WizardIsComponentSelected('tesseract') then
  begin
    SetArrayLength(Result, GetArrayLength(Result) + 1);
    Result[GetArrayLength(Result) - 1] := 'tesseract';
  end;
end;

{ ------------------------------------------------------------- download }

{ Progress callback: the page draws its own bar, True lets the transfer go. }
function EngineDownloadProgress(const Url, FileName: String;
  const Progress, ProgressMax: Int64): Boolean;
begin
  Result := True;
end;

{ /NOENGINES skips every fetch, for unattended installs that must stay
  offline (mirrors update.iss's /NOUPDATE). }
function EngineDownloadDisabled: Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if (CompareText(ParamStr(I), '/NOENGINES') = 0) or
       (CompareText(ParamStr(I), '-NOENGINES') = 0) or
       (CompareText(ParamStr(I), 'NOENGINES') = 0) then
    begin
      Result := True;
      Exit;
    end;
end;

{ One engine's archive in the temp folder, verified against its pinned
  SHA-256. }
function DownloadEngineArchive(Name: String): Boolean;
var
  Err: String;
begin
  Result := False;
  Err := '';

  if WizardSilent then
  begin
    { Silent installs have no wizard form to own a progress page. }
    try
      DownloadTemporaryFile(EngineUrl(Name), EngineArchiveName(Name),
        EngineSha(Name), @EngineDownloadProgress);
      Result := True;
    except
      Err := GetExceptionMessage;
    end;
  end
  else
  begin
    EnginePage.Clear;
    EnginePage.Add(EngineUrl(Name), EngineArchiveName(Name), EngineSha(Name));
    EnginePage.Show;
    try
      try
        EnginePage.Download;
        Result := True;
      except
        if EnginePage.AbortedByUser then
          Err := 'cancelled'
        else
          Err := Format('%s: %s', [EnginePage.LastBaseNameOrUrl, GetExceptionMessage]);
      end;
    finally
      EnginePage.Hide;
    end;
  end;

  if Result then
    Log('engines: ' + Name + ' archive verified (sha256 ' + EngineSha(Name) + ')')
  else
    Log('engines: ' + Name + ' download failed: ' + Err);
end;

{ ------------------------------------------------------------- extract }

{ Unpacks the archive into the install folder's engines\<name> with the
  tar.exe Windows ships (the installer requires Windows 11, so no extractor
  of our own is needed - and none is packed here either). }
function ExtractEngineArchive(Name: String): Boolean;
var
  Args: String;
  Code: Integer;
  EnginesDir, Dest: String;
begin
  Result := False;
  Code := -1;
  EnginesDir := ExpandConstant('{app}\engines');
  Dest := EnginesDir + '\' + Name;

  { PrepareToInstall runs before Setup creates the install folder on a
    fresh install. }
  if not DirExists(ExpandConstant('{app}')) then
    CreateDir(ExpandConstant('{app}'));
  if not DirExists(EnginesDir) then
    CreateDir(EnginesDir);
  if not DirExists(Dest) then
    CreateDir(Dest);

  Args := '-xf "' + ExpandConstant('{tmp}\') + EngineArchiveName(Name) +
    '" -C "' + Dest + '"';
  if Exec(ExpandConstant('{sys}\tar.exe'), Args, '', SW_HIDE,
      ewWaitUntilTerminated, Code) then
    Result := (Code = 0) and FileExists(EngineMarker(Name));

  if Result then
    Log('engines: ' + Name + ' extracted to ' + Dest)
  else
    Log('engines: extraction failed for ' + Name + ' (tar exit ' + IntToStr(Code) + ')');
end;

{ Download + verify + extract one engine; the archive never survives a
  failure, so a half-written file cannot be unpacked later. }
function InstallEngine(Name: String): Boolean;
var
  Archive: String;
begin
  Archive := ExpandConstant('{tmp}\') + EngineArchiveName(Name);
  DeleteFile(Archive);
  Result := False;
  if not DownloadEngineArchive(Name) then
  begin
    DeleteFile(Archive);
    Exit;
  end;
  if not ExtractEngineArchive(Name) then
  begin
    DeleteFile(Archive);
    Exit;
  end;
  DeleteFile(Archive);
  Result := True;
end;

{ Called by Setup after the Ready page and before any file is copied: the
  engines are the only thing this installer fetches. Offline, a declined
  prompt or a hash mismatch never blocks the app itself - the user decides
  to continue without that engine, or to stop. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Names: TArrayOfString;
  I: Integer;
  Name: String;
begin
  Result := '';
  if EngineDownloadDisabled then
  begin
    Log('engines: download skipped (/NOENGINES)');
    Exit;
  end;

  Names := SelectedEngines;
  for I := 0 to GetArrayLength(Names) - 1 do
  begin
    Name := Names[I];
    if FileExists(EngineMarker(Name)) then
    begin
      Log('engines: ' + Name + ' already installed, not re-downloaded');
      Continue;
    end;
    if InstallEngine(Name) then
      Continue;

    if WizardSilent then
    begin
      { An unattended install must not quietly ship a half-configured app. }
      Result := EngineLabel(Name) +
        ' could not be downloaded (network error or SHA-256 mismatch).' +
        ' Reconnect and run Setup again, or pass /NOENGINES to install' +
        ' without the engines.';
      Exit;
    end;
    if SuppressibleMsgBox(
         EngineLabel(Name) + ' could not be downloaded.' + #13#10 + #13#10 +
         'Continue without it? Conversions that need it will stay unavailable.',
         mbConfirmation, MB_YESNO, IDYES) <> IDYES then
    begin
      Result := EngineLabel(Name) + ' could not be downloaded and you chose' +
        ' to stop. Setup has not changed anything yet.';
      Exit;
    end;
  end;
end;

{ ------------------------------------------------- selection persistence }

{ True when setup was started with an explicit /COMPONENTS=... switch. An
  explicit list must win over the remembered selection: scripted installs
  use it to choose engines for this run. }
function CommandLineHas(Switch: String): Boolean;
var
  I: Integer;
  P: String;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    P := Uppercase(ParamStr(I));
    if Pos('/' + Uppercase(Switch) + '=', P) = 1 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

procedure SelectEngine(Name: String);
var
  V: Cardinal;
begin
  if RegQueryDWordValue(HKEY_CURRENT_USER, ENGINES_KEY, Name, V) and (V <> 0) then
    WizardSelectComponents(Name)
  else
    WizardSelectComponents('!' + Name);
end;

{ A fresh install keeps the type defaults above (every engine ticked). A
  modify run - the tray's "Manage engines..." entry reruns this setup from
  its copy beside the app - restores exactly what the user picked last
  time. Engines without an archive are never offered, so no selection is
  recorded for them and no folder of theirs is ever removed. }
procedure PreselectEngines;
begin
  if RegValueExists(HKEY_CURRENT_USER, ENGINES_KEY, 'seeded') and
     (not CommandLineHas('COMPONENTS')) then
  begin
    SelectEngine('ffmpeg');
    SelectEngine('pandoc');
    SelectEngine('tesseract');
  end;
end;

procedure RecordEngines;
begin
  RegWriteDWordValue(HKEY_CURRENT_USER, ENGINES_KEY, 'seeded', 1);
  RegWriteDWordValue(HKEY_CURRENT_USER, ENGINES_KEY, 'ffmpeg', Ord(WizardIsComponentSelected('ffmpeg')));
  RegWriteDWordValue(HKEY_CURRENT_USER, ENGINES_KEY, 'pandoc', Ord(WizardIsComponentSelected('pandoc')));
  RegWriteDWordValue(HKEY_CURRENT_USER, ENGINES_KEY, 'tesseract', Ord(WizardIsComponentSelected('tesseract')));
end;

procedure RemoveDeselectedEngines;
var
  Root: String;
begin
  Root := ExpandConstant('{app}\engines');
  if not WizardIsComponentSelected('ffmpeg') then
    DelTree(Root + '\ffmpeg', True, True, True);
  if not WizardIsComponentSelected('pandoc') then
    DelTree(Root + '\pandoc', True, True, True);
  if not WizardIsComponentSelected('tesseract') then
    DelTree(Root + '\tesseract', True, True, True);
  { Empty folder after removing the last engine; a no-op otherwise. }
  RemoveDir(Root);
end;

{ Kept next to the app so the tray's "Manage engines..." entry can rerun
  this setup in modify mode. Running from that copy skips the self-copy. }
procedure KeepSetupCopy;
var
  Source, Target: String;
begin
  Source := ExpandConstant('{srcexe}');
  Target := ExpandConstant('{app}\{#SetupCopyName}');
  if CompareText(Source, Target) <> 0 then
    if not CopyFile(Source, Target, False) then
      Log('Manage engines: could not keep a setup copy at ' + Target);
end;

<event('InitializeWizard')>
procedure EngineInitializeWizard;
begin
  EnginePage := CreateDownloadPage(SetupMessage(msgWizardPreparing),
    SetupMessage(msgPreparingDesc), @EngineDownloadProgress);
  EnginePage.ShowBaseNameInsteadOfUrl := True;
  { A fresh install keeps the component defaults (every engine ticked); a
    modify run - the tray's "Manage engines..." entry - restores exactly what
    the user picked last time. An explicit /COMPONENTS= on the command line
    wins over both. }
  PreselectEngines;
end;
