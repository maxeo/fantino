; Installer di Fantino per Windows, con Inno Setup 6. Impacchetta l'eseguibile di
; `cargo build --release` (Tauri incorpora l'interfaccia, quindi basta un file solo).
;
; Valori passati dalla pipeline, con un default per compilarlo anche a mano:
;   /DMyAppVersion=0.0.1-alpha.2   versione mostrata e nel nome del file
;   /DMyAppNumVersion=0.0.1        versione numerica per le proprietà dell'exe
;   /DSourceDir=...                cartella con fantino.exe
;   /DNetcoredbgDir=...            cartella del debugger netcoredbg (REQ-411), di solito SourceDir\netcoredbg
;   /DOutputDir=...                cartella dove scrivere l'installer
;
; Parametri dell'aggiornamento avviato da Fantino (REQ-423), oltre a /VERYSILENT:
;   /ATTENDI=1   aspetta fino a 30 secondi che Fantino, che si sta chiudendo, sia chiuso
;   /RIAPRI=0    non riapre Fantino alla fine ("Scarica e installa alla chiusura di Fantino")

#define MyAppName      "Fantino"
#define MyAppPublisher "maxeo"
#define MyAppURL       "https://github.com/maxeo/fantino"
#define MyAppExeName   "fantino.exe"
#define AppId          "{{F810C3F3-8362-4938-B65D-814DA55A5EBC}"
#define MyAppRegKey    "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\" + Copy(AppId, 2, Len(AppId) - 1) + "_is1"

; Git per Windows, se manca: si installa l'ultima versione pubblicata (FindLatestGit). Questa è la riserva se GitHub non
; risponde: per cambiarla si aggiornano tutti e tre i valori (SHA-256 dalla release).
#define GitVersion "2.56.1"
#define GitUrl     "https://github.com/git-for-windows/git/releases/download/v2.56.1.windows.2/Git-2.56.1.2-64-bit.exe"
#define GitSha256  "4666c08263a3d9e2b2631cc27a4b4b4fac67ce9815470b8fe10219dc09bd8b1f"

#ifndef MyAppVersion
  #define MyAppVersion "0.0.0-dev"
#endif
#ifndef MyAppNumVersion
  #define MyAppNumVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\target\release"
#endif
#ifndef NetcoredbgDir
  #define NetcoredbgDir SourceDir + "\netcoredbg"
#endif
#ifndef OutputDir
  #define OutputDir "..\target\installer"
#endif

[Setup]
AppId={#AppId}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
VersionInfoVersion={#MyAppNumVersion}
VersionInfoProductVersion={#MyAppNumVersion}
VersionInfoDescription=Installazione di {#MyAppName}

; Icona del setup e di "Programmi e funzionalità" (quella incorporata nell'exe).
SetupIconFile=..\crates\fantino-app\icons\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}

; Solo per l'utente corrente, senza diritti di amministratore.
PrivilegesRequired=lowest

; {autopf} senza amministratore è {localappdata}\Programs. In un aggiornamento GetInstallDir
; restituisce la cartella già usata, così Fantino non cambia posto.
DefaultDirName={code:GetInstallDir|{autopf}\{#MyAppName}}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir={#OutputDir}
OutputBaseFilename=fantino-{#MyAppVersion}-setup
Compression=lzma2/ultra64
SolidCompression=yes

; Fantino aperto: lo si chiede di chiudere nel codice (REQ-408), senza mai terminarlo, così non si perde testo non salvato.
CloseApplications=no
; Avvisa Windows che il PATH è cambiato, all'installazione e alla disinstallazione (REQ-406).
ChangesEnvironment=yes
; Esplora file rilegge «Apri con» all'installazione e alla disinstallazione (REQ-405).
ChangesAssociations=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
; Programmi che mancano: compaiono qui e nel riepilogo solo se servono. WebView2 è obbligatorio e non si può togliere.
#define MissingGroup "Programmi che mancano su questo computer: saranno scaricati e installati solo per il tuo utente"
Name: "webview2"; Description: "Microsoft Edge WebView2 (obbligatorio: disegna l'interfaccia di Fantino)"; GroupDescription: "{#MissingGroup}"; Check: not HasWebView2
Name: "git"; Description: "Git, ultima versione (circa 70 MB: serve per modifiche, commit, branch e cronologia)"; GroupDescription: "{#MissingGroup}"; Check: not HasGit

; Il debugger si rimette ogni volta da capo: di una versione precedente non resta nessun file.
[InstallDelete]
Type: filesandordirs; Name: "{app}\netcoredbg"

[Files]
Source: "{#SourceDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE";                    DestDir: "{app}"; Flags: ignoreversion
; netcoredbg nella sua cartella accanto all'eseguibile, dove Fantino lo cerca, con le licenze sue e dei suoi componenti
; (REQ-365, REQ-411). Senza la cartella l'installer non si compila: non esce mai un pacchetto senza debugger.
Source: "{#NetcoredbgDir}\*";                 DestDir: "{app}\netcoredbg"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "THIRD-PARTY-NOTICES.txt";            DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}";       Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

; «Apri con» sulle soluzioni (REQ-405). Fantino si aggiunge all'elenco: il programma predefinito resta quello dell'utente.
[Registry]
Root: HKCU; Subkey: "Software\Classes\Fantino.Solution"; ValueType: string; ValueData: "Soluzione .NET"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Fantino.Solution\DefaultIcon"; ValueType: string; ValueData: "{app}\{#MyAppExeName},0"
Root: HKCU; Subkey: "Software\Classes\Fantino.Solution\shell\open"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#MyAppName}"
Root: HKCU; Subkey: "Software\Classes\Fantino.Solution\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\.sln\OpenWithProgids"; ValueType: none; ValueName: "Fantino.Solution"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.slnx\OpenWithProgids"; ValueType: none; ValueName: "Fantino.Solution"; Flags: uninsdeletevalue

[Run]
; Forza la rilettura della cache delle icone: il percorso dell'exe non cambia, e senza questo
; Explorer continua a mostrare l'icona vecchia.
Filename: "{sys}\ie4uinit.exe"; Parameters: "-show"; Flags: runhidden skipifdoesntexist
; Niente "skipifsilent": Fantino deve ripartire anche dopo un aggiornamento silenzioso (/VERYSILENT), tranne con /RIAPRI=0.
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall; Check: Reopen

[Code]
const
  SHCNE_ASSOCCHANGED = $08000000;
  SHCNF_IDLIST       = $0000;
  // Chiave del runtime WebView2 Evergreen, la stessa letta da Tauri.
  WebView2Key = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  // Indirizzo fisso di Microsoft per l'Evergreen Bootstrapper.
  WebView2Url = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703';
  EnvironmentKey = 'Environment';

var
  DownloadPage: TDownloadWizardPage;
  // Programmi installati insieme a Fantino, per la pagina finale.
  InstalledToo: string;

procedure SHChangeNotify(wEventId: LongInt; uFlags: Cardinal; dwItem1, dwItem2: Cardinal);
  external 'SHChangeNotify@shell32.dll stdcall';
function SetEnvironmentVariable(Name, Value: string): Boolean;
  external 'SetEnvironmentVariableW@kernel32.dll stdcall';

// PATH dell'utente senza la cartella indicata; le altre voci restano come sono.
function PathWithout(Path, Dir: string): string;
var
  Item: string;
  P: Integer;
begin
  Result := '';
  while Path <> '' do
  begin
    P := Pos(';', Path);
    if P = 0 then
      P := Length(Path) + 1;
    Item := Copy(Path, 1, P - 1);
    Delete(Path, 1, P);
    if (Item <> '') and (CompareText(RemoveBackslashUnlessRoot(Item), RemoveBackslashUnlessRoot(Dir)) <> 0) then
    begin
      if Result <> '' then
        Result := Result + ';';
      Result := Result + Item;
    end;
  end;
end;

// Aggiunge in fondo al PATH dell'utente la cartella di Fantino, o la toglie (REQ-406).
procedure UpdatePath(Add: Boolean);
var
  OldPath, NewPath: string;
begin
  // Se il PATH c'è ma non si legge, non lo si tocca: scriverlo cancellerebbe le altre voci.
  if not RegQueryStringValue(HKCU, EnvironmentKey, 'Path', OldPath) then
  begin
    if RegValueExists(HKCU, EnvironmentKey, 'Path') then
      Exit;
    OldPath := '';
  end;
  NewPath := PathWithout(OldPath, ExpandConstant('{app}'));
  if Add then
  begin
    if NewPath <> '' then
      NewPath := NewPath + ';';
    NewPath := NewPath + ExpandConstant('{app}');
  end;
  if NewPath <> OldPath then
    if not RegWriteExpandStringValue(HKCU, EnvironmentKey, 'Path', NewPath) then
      Log('PATH dell''utente non aggiornato');
end;

// A fine installazione avvisa la shell che le icone sono cambiate, così i collegamenti
// rileggono l'icona incorporata nell'exe invece di quella in cache.
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    UpdatePath(True);
    SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, 0, 0);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    UpdatePath(False);
end;

// Restituisce la cartella di un'installazione precedente, se c'è, altrimenti quella proposta.
function GetInstallDir(Default: string): string;
var
  ExistingPath: string;
begin
  if RegQueryStringValue(HKCU, '{#MyAppRegKey}', 'InstallLocation', ExistingPath) and (ExistingPath <> '') then
  begin
    Result := ExistingPath;
    Exit;
  end;
  Result := Default;
end;

function HasWebView2Value(RootKey: Integer; SubKey: string): Boolean;
var
  Version: string;
begin
  Result := RegQueryStringValue(RootKey, SubKey, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

// Fantino disegna l'interfaccia con WebView2. Su Windows 11 c'è sempre; su Windows 10 di
// solito sì; se manca lo installa InstallWebView2.
function HasWebView2(): Boolean;
begin
  Result := HasWebView2Value(HKLM, 'SOFTWARE\WOW6432Node\' + WebView2Key)
         or HasWebView2Value(HKLM, 'SOFTWARE\' + WebView2Key)
         or HasWebView2Value(HKCU, 'Software\' + WebView2Key);
end;

// Vero se Git si trova nel PATH, dove lo cerca Fantino, o se risulta installato.
function HasGit(): Boolean;
var
  Dir: string;
begin
  Result := FileSearch('git.exe', GetEnv('PATH')) <> '';
  if not Result then
    if RegQueryStringValue(HKLM64, 'SOFTWARE\GitForWindows', 'InstallPath', Dir) or RegQueryStringValue(HKCU, 'Software\GitForWindows', 'InstallPath', Dir) then
      Result := FileExists(AddBackslash(Dir) + 'cmd\git.exe');
end;

procedure InitializeWizard();
begin
  DownloadPage := CreateDownloadPage('Installazione dei programmi che mancano', 'Fantino ne ha bisogno: vengono scaricati dai siti ufficiali e installati solo per il tuo utente.', nil);
  DownloadPage.AbortButton.Caption := 'Interrompi';
end;

procedure CurPageChanged(CurPageID: Integer);
var
  I: Integer;
begin
  // WebView2 si vede nell'elenco, ma non si può togliere.
  if CurPageID = wpSelectTasks then
    for I := 0 to WizardForm.TasksList.Items.Count - 1 do
      if Pos('Microsoft Edge WebView2', WizardForm.TasksList.ItemCaption[I]) = 1 then
      begin
        WizardForm.TasksList.Checked[I] := True;
        WizardForm.TasksList.ItemEnabled[I] := False;
      end;
  if (CurPageID = wpFinished) and (InstalledToo <> '') then
  begin
    WizardForm.FinishedLabel.Caption := WizardForm.FinishedLabel.Caption + #13#10#13#10 + 'Installati insieme a Fantino: ' + InstalledToo + '.';
    WizardForm.AdjustLabelHeight(WizardForm.FinishedLabel);
  end;
end;

// Scarica un programma mostrando l'avanzamento e lo installa in silenzio. Restituisce il motivo se non riesce.
function DownloadAndRun(Name, Url, FileName, Sha256, Params: string): string;
var
  Code: Integer;
begin
  Result := '';
  DownloadPage.Clear;
  DownloadPage.Add(Url, FileName, Sha256);
  DownloadPage.SetText('Scaricamento di ' + Name + '...', '');
  DownloadPage.Show;
  try
    try
      DownloadPage.Download;
      DownloadPage.SetText('Installazione di ' + Name + ' in corso: può durare qualche minuto...', '');
      DownloadPage.ProgressBar.Style := npbstMarquee;
      DownloadPage.AbortButton.Visible := False;
      if not Exec(ExpandConstant('{tmp}\') + FileName, Params, '', SW_HIDE, ewWaitUntilTerminated, Code) then
        Result := SysErrorMessage(Code)
      else if Code <> 0 then
        Result := 'codice ' + IntToStr(Code);
    except
      Result := GetExceptionMessage;
    end;
  finally
    DownloadPage.ProgressBar.Style := npbstNormal;
    DownloadPage.AbortButton.Visible := True;
    DownloadPage.Hide;
  end;
end;

procedure AddInstalled(Name: string);
begin
  if InstalledToo = '' then
    InstalledToo := Name
  else
    InstalledToo := InstalledToo + ' e ' + Name;
end;

// WebView2 è indispensabile (REQ-405): se non si installa, l'installazione di Fantino si ferma con questo motivo.
function InstallWebView2(): string;
begin
  Result := DownloadAndRun('Microsoft Edge WebView2', WebView2Url, 'MicrosoftEdgeWebview2Setup.exe', '', '/silent /install');
  if HasWebView2() then
  begin
    Result := '';
    AddInstalled('Microsoft Edge WebView2');
    Exit;
  end;
  if Result = '' then
    Result := 'installazione non riuscita';
  Result := 'Impossibile installare Microsoft Edge WebView2, che serve a Fantino: ' + Result + #13#10#13#10
          + 'Controlla la connessione e riprova, oppure installalo da https://developer.microsoft.com/microsoft-edge/webview2.';
end;

// Testo tra Prefix e la virgoletta successiva, cercato in Text da Start in poi; vuoto se manca.
function TextAfter(Text, Prefix: string; Start: Integer): string;
var
  P: Integer;
begin
  Result := '';
  Delete(Text, 1, Start - 1);
  P := Pos(Prefix, Text);
  if P = 0 then
    Exit;
  Delete(Text, 1, P + Length(Prefix) - 1);
  Result := Copy(Text, 1, Pos('"', Text) - 1);
end;

// Cerca l'ultima versione stabile di Git per Windows su GitHub; se non la trova lascia quella di riserva.
procedure FindLatestGit(var Version, Url, Sha256: string);
var
  Raw: AnsiString;
  Json, NewVersion, NewUrl, NewSha256: string;
  P: Integer;
begin
  Version := '{#GitVersion}';
  Url := '{#GitUrl}';
  Sha256 := '{#GitSha256}';
  try
    DownloadTemporaryFile('https://api.github.com/repos/git-for-windows/git/releases/latest', 'git-latest.json', '', nil);
    if not LoadStringFromFile(ExpandConstant('{tmp}\git-latest.json'), Raw) then
      Exit;
    Json := String(Raw);
    // Il nome del file è il primo campo del pacchetto; impronta e indirizzo vengono dopo. PortableGit finisce in .7z.exe.
    P := Pos('-64-bit.exe"', Json);
    if P = 0 then
      Exit;
    NewSha256 := TextAfter(Json, '"sha256:', P);
    NewUrl := TextAfter(Json, '"https://github.com/git-for-windows/git/releases/download/', P);
    NewVersion := Copy(NewUrl, Pos('/Git-', NewUrl) + 5, Length(NewUrl));
    if (Length(NewSha256) <> 64) or (Pos('/Git-', NewUrl) = 0) or (Pos('-64-bit.exe', NewVersion) = 0) then
      Exit;
    Version := Copy(NewVersion, 1, Pos('-64-bit.exe', NewVersion) - 1);
    Url := 'https://github.com/git-for-windows/git/releases/download/' + NewUrl;
    Sha256 := NewSha256;
  except
    Log('Ultima versione di Git non trovata: ' + GetExceptionMessage);
  end;
end;

// Senza Git Fantino funziona, ma senza le funzioni Git (REQ-167): se non si installa, si avvisa e si continua.
procedure InstallGit();
var
  Dir, Reason, Version, Url, Sha256: string;
begin
  FindLatestGit(Version, Url, Sha256);
  Log('Git da installare: ' + Version + ' ' + Url);
  Dir := ExpandConstant('{userpf}\Git');
  // L'installer di Git chiederebbe l'amministratore a chi può averlo: così resta nell'utente corrente.
  SetEnvironmentVariable('__COMPAT_LAYER', 'RunAsInvoker');
  Reason := DownloadAndRun('Git ' + Version, Url, 'GitSetup.exe', Sha256, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCANCEL /SP- /DIR="' + Dir + '"');
  SetEnvironmentVariable('__COMPAT_LAYER', '');
  if FileExists(Dir + '\cmd\git.exe') then
  begin
    // Fantino avviato dalla pagina finale eredita questo PATH, letto prima dell'installazione di Git.
    SetEnvironmentVariable('PATH', GetEnv('PATH') + ';' + Dir + '\cmd');
    AddInstalled('Git ' + Version);
    Exit;
  end;
  if Reason = '' then
    Reason := 'installazione non riuscita';
  SuppressibleMsgBox('Git non è stato installato: ' + Reason + #13#10#13#10
    + 'Fantino si installa lo stesso, ma senza le funzioni Git finché non lo installi da https://git-scm.com.', mbInformation, MB_OK, IDOK);
end;

// Vero se Fantino è in esecuzione da questa cartella: Windows non lascia scrivere un eseguibile in uso.
function FantinoIsRunning(): Boolean;
var
  Stream: TFileStream;
begin
  Result := False;
  if not FileExists(ExpandConstant('{app}\{#MyAppExeName}')) then
    Exit;
  try
    Stream := TFileStream.Create(ExpandConstant('{app}\{#MyAppExeName}'), fmOpenReadWrite or fmShareDenyNone);
    Stream.Free;
  except
    Result := True;
  end;
end;

// Chiede di chiudere Fantino finché non è chiuso; falso se l'utente annulla o se l'installazione è silenziosa.
function FantinoClosed(Action: string): Boolean;
begin
  Result := True;
  while FantinoIsRunning() do
    if SuppressibleMsgBox('Fantino è aperto. Chiudilo e premi «Riprova» per continuare ' + Action + '.', mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then
    begin
      Result := False;
      Exit;
    end;
end;

// Falso con /RIAPRI=0: l'aggiornamento è avvenuto alla chiusura di Fantino e Fantino resta chiuso (REQ-423).
function Reopen(): Boolean;
begin
  Result := ExpandConstant('{param:RIAPRI|1}') <> '0';
end;

// Con /ATTENDI=1 l'installazione l'ha avviata Fantino uscendo: si aspetta che sia chiuso, fino a 30 secondi.
procedure WaitForFantino();
var
  I: Integer;
begin
  if ExpandConstant('{param:ATTENDI|0}') <> '1' then
    Exit;
  I := 0;
  while FantinoIsRunning() and (I < 120) do
  begin
    Sleep(250);
    I := I + 1;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): string;
var
  Code: Integer;
begin
  Result := '';
  WaitForFantino();
  if not FantinoClosed('l''installazione') then
  begin
    Result := 'Fantino è ancora aperto: chiudilo e ripeti l''installazione.';
    // Un aggiornamento chiesto da Fantino che non può partire, per esempio perché `fantino mcp` di un agente usa
    // ancora l'eseguibile: Fantino si riapre com'era, senza cambiare nulla.
    if (ExpandConstant('{param:ATTENDI|0}') = '1') and (ExpandConstant('{param:RIAPRI|1}') = '1') then
      ExecAsOriginalUser(ExpandConstant('{app}\{#MyAppExeName}'), '', '', SW_SHOWNORMAL, ewNoWait, Code);
  end
  else if not HasWebView2() then
    Result := InstallWebView2();
  if (Result = '') and WizardIsTaskSelected('git') and not HasGit() then
    InstallGit();
end;

function InitializeUninstall(): Boolean;
begin
  Result := FantinoClosed('la disinstallazione');
end;
