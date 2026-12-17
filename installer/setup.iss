; Installer di Fantino per Windows, con Inno Setup 6. Impacchetta l'eseguibile di
; `cargo build --release` (Tauri incorpora l'interfaccia, quindi basta un file solo).
;
; Valori passati dalla pipeline, con un default per compilarlo anche a mano:
;   /DMyAppVersion=0.0.1-alpha.2   versione mostrata e nel nome del file
;   /DMyAppNumVersion=0.0.1        versione numerica per le proprietà dell'exe
;   /DSourceDir=...                cartella con fantino.exe
;   /DOutputDir=...                cartella dove scrivere l'installer

#define MyAppName      "Fantino"
#define MyAppPublisher "maxeo"
#define MyAppURL       "https://github.com/maxeo/fantino"
#define MyAppExeName   "fantino.exe"
#define AppId          "{{F810C3F3-8362-4938-B65D-814DA55A5EBC}"
#define MyAppRegKey    "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\" + Copy(AppId, 2, Len(AppId) - 1) + "_is1"

#ifndef MyAppVersion
  #define MyAppVersion "0.0.0-dev"
#endif
#ifndef MyAppNumVersion
  #define MyAppNumVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\target\release"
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

; Chiude Fantino se è aperto: senza "force" l'aggiornamento si ferma sull'errore
; "L'installazione non è riuscita a chiudere automaticamente tutte le applicazioni".
CloseApplications=force
; Fantino viene riavviato dalla voce [Run], non dal Restart Manager: evita la doppia istanza.
RestartApplications=no
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#SourceDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE";                    DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}";       Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
; Forza la rilettura della cache delle icone: il percorso dell'exe non cambia, e senza questo
; Explorer continua a mostrare l'icona vecchia.
Filename: "{sys}\ie4uinit.exe"; Parameters: "-show"; Flags: runhidden skipifdoesntexist
; Niente "skipifsilent": Fantino deve ripartire anche dopo un aggiornamento silenzioso (/VERYSILENT).
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall

[Code]
const
  SHCNE_ASSOCCHANGED = $08000000;
  SHCNF_IDLIST       = $0000;
  // Chiave del runtime WebView2 Evergreen, la stessa letta da Tauri.
  WebView2Key = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

procedure SHChangeNotify(wEventId: LongInt; uFlags: Cardinal; dwItem1, dwItem2: Cardinal);
  external 'SHChangeNotify@shell32.dll stdcall';

// A fine installazione avvisa la shell che le icone sono cambiate, così i collegamenti
// rileggono l'icona incorporata nell'exe invece di quella in cache.
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, 0, 0);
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
// solito sì, ma se manca l'installazione andrebbe a buon fine e Fantino non si aprirebbe.
function HasWebView2(): Boolean;
begin
  Result := HasWebView2Value(HKLM, 'SOFTWARE\WOW6432Node\' + WebView2Key)
         or HasWebView2Value(HKLM, 'SOFTWARE\' + WebView2Key)
         or HasWebView2Value(HKCU, 'Software\' + WebView2Key);
end;

function InitializeSetup(): Boolean;
begin
  Result := True;
  if HasWebView2() then
    Exit;

  Result := False;
  MsgBox('Per usare Fantino serve "Microsoft Edge WebView2 Runtime", che non risulta installato'
       + ' su questo computer.' + #13#10#13#10
       + 'Scaricalo da https://developer.microsoft.com/microsoft-edge/webview2 (versione'
       + ' "Evergreen Bootstrapper"), installalo e riavvia questa installazione.',
       mbCriticalError, MB_OK);
end;
