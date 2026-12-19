# Passaggio di consegne - Fantino

Aggiornato il 19/12/2026. Serve a chi riprende il lavoro con un contesto nuovo. Chi lavora sul PC di sviluppo trova anche `HANDOFF.local.md`, non pubblicato, con percorsi, worktree, script e agenti.

## Obiettivo

Fantino è un IDE leggero per leggere, cercare e modificare codice in molti linguaggi, con Git e un supporto in più per .NET. È scritto in Rust, Tauri 2 e CodeMirror 6, per Windows e Linux.

- Metodo spec-driven: prima i requisiti, poi il codice. Piano in `docs/piano.md`, requisiti in `docs/spec/srs.md` (fase 1) e `docs/spec/srs-fase2.md` ... `srs-fase6.md`, guida in `docs/ux/guida.md`.
- Numeri dei requisiti: fase 1 1-189 (tutti usati); fase 2 190-309 (tutti usati); fase 3 310-429 (425-427 usati dalla fase 2, 428-429 liberi); fase 4 da 430, fase 5 da 510, fase 6 da 610 a 689. I requisiti nuovi prendono numeri da 690 in su (REQ-690 è il menu «Aiuto», nella fase 2).
- Ogni requisito non ancora realizzato porta la nota «(da fare)» e una riga nel registro delle modifiche del suo documento.

## Stato attuale

**Fase 1:** conclusa, compresi i requisiti che il 17/12 erano «(da fare)»: le schede informative dei file binari (REQ-103, REQ-189, REQ-165), fatte il 18/12. Nessun requisito della fase 1 è più «(da fare)».

**Fase 2 «File e Git»**, a blocchi:

| Blocco | Stato |
|---|---|
| 1. Commit e push | pubblicato con revisione (`c752470`, `539fd8f`) |
| 2. Fetch e pull | pubblicato con revisione |
| 3. Branch | pubblicato con revisione (`dc3a5e9`) |
| 4. Scarto e confronto affiancato | pubblicato con revisione (`2f62822`, `ef78dab`) |
| 5. File dall'albero | pubblicato (`e83f1d9`), revisione pubblicata (`b790968`) |
| 6. Cronologia | pubblicato su `main`, provato su Windows e Ubuntu, con revisione |
| 7. Modifiche ad albero | pubblicato su `main`, provato su Windows e Ubuntu, con revisione |
| 8. Scrittura nel testo | pubblicato su `main`, provato su Windows e Ubuntu, con revisione |

**Altre fasi:**
- Fase 3 «Compilare, avviare, agenti», a blocchi (requisiti scritti, comprese impostazioni e aggiornamenti, REQ-419 - REQ-424):

  | Blocco | Stato |
  |---|---|
  | 1. Compilare | unito su `main` (`c6cb9aa`), rivisto e corretto, provato su Windows e su Ubuntu (arresto con il guardiano, `guard-test.mjs`) |
  | 2. Avviare | unito su `main` (`65cc213`, correzioni finali `1bf687f`), con quattro giri di revisione; provato su Windows (`tools/e2e/run.mjs`) e su Ubuntu (prova Linux di «Avvia» e «Ferma» con figli che ignorano SIGTERM o usano `setsid`); alpha.15 |
  | 3. Debugger attaccato | unito su main dopo la revisione; provato su Windows (`tools/e2e/debug.mjs`) e su Ubuntu con `netcoredbg` 3.2.0-1092 per Linux (una copia della prova con i comandi di Linux al posto di PowerShell) |
  | 4. Agenti: mostrare e leggere | unito su `main` con squash dopo due giri di correzioni (revisione di Astra e ricontrollo indipendente); provato su Windows (`tools/e2e/agents.mjs`, più `menu`, `startup` e `open`) e su Ubuntu (canale con permessi 600, comandi, MCP, file fuori dal progetto rifiutati, cartella privata `canale` nei dati quando `XDG_RUNTIME_DIR` non è privata, socket rimasto dopo una chiusura improvvisa, client chiusi a metà) |
  | 5. Agenti: compilare e avviare | nel branch `t3/fase3-agenti-compila-avvia`, da rivedere: `compila`, `avvia` e `output` dalla riga di comando e da MCP; provato su Windows (`tools/e2e/agents-run.mjs`, più `agents`, `run`, `menu` e `build`); da provare su Ubuntu |
  | 6. Installazione | unito su `main`, senza revisione indipendente (credito esaurito), da rivedere: `netcoredbg` nei pacchetti con le licenze, impostazioni e aggiornamenti firmati; provato su Windows (`tools/e2e/updates.mjs`, `memory.mjs`, più `menu`, `debug`, `startup`, `agents`), nella CI (impronta di `netcoredbg`, installer, permessi del debugger in `.deb`, `.rpm` e AppImage) e su Ubuntu con la versione portatile e il debugger incluso; da provare su un PC pulito, su Linux con il pacchetto installato e la firma in una alpha (sotto). Le alpha si pubblicano solo dopo aver caricato i segreti `FANTINO_UPDATE_KEY` e `FANTINO_UPDATE_KEY_PASSWORD` |

  Il blocco 3 ha il protocollo DAP con `netcoredbg` in `crates/fantino-core/src/run/debug.rs` (messaggi, eccezioni, ricerca del debugger), l'avvio in `crates/fantino-app/src/debugops.rs`, la barra dell'app ferma nel debugger in `ui/src/run/halt.ts` e la prova `tools/e2e/debug.mjs`. Il debugger parte con `process::session`, come la compilazione ma con l'ingresso aperto; su Linux il guardiano riceve quel canale come fd 3 (`--build-guard <pid> --input ...`). Le letture scelte sono nel registro di `docs/spec/srs-fase3.md`.

  `netcoredbg` si cerca solo nella cartella `netcoredbg` accanto all'eseguibile di Fantino (REQ-365): il blocco 6 lo metterà lì nei pacchetti. Per lo sviluppo si scarica la release di Samsung/netcoredbg (`netcoredbg-win64.zip` o `netcoredbg-linux-amd64.tar.gz`, provata la versione che si presenta come «NET Core debugger 3.2.0-1») e si estrae in `target/<nome>/release/netcoredbg/`, accanto a `fantino.exe`, mai nel repository. Senza quella cartella «Avvia con debugger» è disattivato con «Debugger non trovato: reinstalla Fantino».

  Il blocco 4 ha il modulo `crates/fantino-core/src/agents/` (messaggi sul canale, parametri, riga di comando, server MCP, progetto di un percorso, `leggi`, `cerca`, percorso a tappe, testi dei confronti), il canale nei due sensi in `crates/fantino-app/src/instance*.rs`, `agentcli.rs` (comandi e `fantino mcp`, prima di aprire la finestra) e `agentops.rs` (coda dei comandi per l'interfaccia), l'interfaccia in `ui/src/agents/` (esecuzione dei comandi, evidenziazione, barra del percorso, «Collega un agente...») e la prova `tools/e2e/agents.mjs`, che usa solo la cartella dei dati temporanea e controlla che il canale sia separato da quello dell'utente. La prova `search.mjs` ha un controllo rosso già prima del blocco 4: REQ-142 cerca `.scope` e trova per primo il `<select class="scope">` del pannello NuGet. Le parti Linux del canale (cartella privata, `SO_PEERCRED`, pulizia del socket) stanno in `crates/fantino-core/src/agents/peer.rs`, con test che girano solo su Linux. Da provare su Linux: apertura di Fantino da un comando (`process_group`), Ctrl+Alt+frecce sui desktop che le usano.

  Il blocco 5 passa dall'interfaccia, come «Compila» e «Avvia»: `ui/src/agents/run.ts` (comandi), `compileFor` in `ui/src/build/runner.ts` (esito completo e «chiesta da un agente»), `agentLaunch` e `agentBlock` in `ui/src/run/runner.ts`, le risposte che arrivano più tardi in `ui/src/agents/reply.ts`. Nel programma: `crates/fantino-app/src/agentrun.rs` (progetto aperto del comando, programma aperto, ultime righe dei pannelli), `build_problems` in `buildops.rs`, lo stato finale degli avvii (`ended`) in `runops.rs` e `debugops.rs`. Nel core: `run/holders.rs` (cartelle di output dei progetti da compilare e processi con il loro eseguibile, per REQ-400) e `agents/outcome.rs` (errori e primi 200 avvisi). `compila` e `avvia` hanno 2 ore per rispondere (`args::answer_time`), gli altri comandi 10 minuti. Da provare su Linux: processi letti da `/proc` per REQ-400 (solo quelli dell'utente), `avvia` di un'app che legge l'ingresso, `output` con il debugger fermo su un'eccezione (la prova Windows non ha il debugger).

  Il blocco 6 ha:
  - nella pipeline la versione fissa di `netcoredbg` (3.2.0-1092) con l'impronta SHA-256 degli archivi, il debugger nell'installer (`installer/setup.iss`, cartella `netcoredbg` accanto all'eseguibile), nelle versioni portatili e nei pacchetti Linux (`/usr/lib/Fantino/netcoredbg`, dove `debug::find_for` lo cerca su Linux), con il controllo che sia eseguibile in `.deb`, `.rpm` e AppImage; `LICENSE` e `installer/THIRD-PARTY-NOTICES.txt` accanto all'eseguibile;
  - impostazioni e aggiornamenti: nel core `crates/fantino-core/src/update/` (versioni, release di GitHub, `update.json`, scelte in `impostazioni.json`, firma minisign con la chiave pubblica `update.pub`), nell'app `updatenet.rs` (ureq con rustls e ring, certificati del sistema; `FANTINO_UPDATES_URL` cambia l'indirizzo dell'elenco, e tutte le prove lo puntano a un indirizzo locale) e `updateops.rs` (download in `aggiornamenti`, installazione silenziosa all'uscita con `/ATTENDI=1`, `/RIAPRI`, `/MERGETASKS=!git`), l'interfaccia in `ui/src/updates/` (finestra «Impostazioni», icona e riquadro, controllo automatico partito dal menu dell'app perché `main.ts` è al limite delle righe) e `closeWindow` in `ui/src/window.ts`;
  - nella pipeline la firma dell'installer con `tauri signer sign` e i segreti `FANTINO_UPDATE_KEY` e `FANTINO_UPDATE_KEY_PASSWORD`, il controllo della firma con la chiave pubblica di Fantino (`cargo run -p fantino-core --example update_descriptor`) e i file `update.json` e `.minisig` nella release. **Senza i due segreti nel repository la release, anche alpha, non si pubblica**: vanno caricati prima della prossima alpha (la chiave privata è sul PC di sviluppo, vedi `HANDOFF.local.md`);
  - la misura di REQ-417 in `tools/e2e/memory.mjs` (con i comandi degli agenti: file, ricerche, tre compilazioni, avvio con debugger di 100.000 righe, percorso di 50 tappe): 148 MB di picco sulla soluzione di prova. Sul progetto di riferimento va fatta su una sua copia, perché compila, insieme alla cronologia di REQ-299 (`history.mjs` con `FANTINO_BIG_REPO`).

  Provati con la CI: download e impronta di `netcoredbg`, installer con la cartella `netcoredbg`, risorse dei pacchetti Linux e permessi del debugger (`dpkg-deb -c` elenca i percorsi senza `./`). Da provare con la prima alpha: firma e `update.json`. Da provare su un PC Windows pulito (REQ-412): installazione con WebView2 e Git mancanti, «Avvia con debugger» su una soluzione reale, PATH, «Apri con», aggiornamento da una alpha alla successiva con «Installa e riavvia» e con «Scarica e installa alla chiusura» (Fantino deve riaprirsi o restare chiuso), aggiornamento con `fantino mcp` di un agente aperto (deve riaprire Fantino senza cambiare nulla), disinstallazione che lascia i dati. Da provare su Ubuntu appena installato: `apt install` del `.deb`, comando `fantino` e voce nel menu, «Avvia con debugger» con il debugger in `/usr/lib/Fantino/netcoredbg`, icona e riquadro con «Apri la pagina della release», le scelte disattivate in «Impostazioni», `requestIdleCallback` mancante in WebKitGTK (c'è un'alternativa). Il `.rpm` non è mai stato provato.

  Il blocco 2 ha il modulo `crates/fantino-core/src/run/` (configurazioni automatiche e mie, `launchSettings.json`, programma da avviare chiesto a MSBuild), i comandi in `crates/fantino-app/src/runops.rs`, l'interfaccia in `ui/src/run/` (selettore, finestre delle configurazioni e dei valori, pannello «Avvio») e la prova `tools/e2e/run.mjs`. L'app avviata passa da `process::stream` come la compilazione: job su Windows, guardiano su Linux, che ora scrive anche il PID del comando.

  Il blocco 1 ha il modulo `crates/fantino-core/src/build/` (piano, parser degli errori MSBuild, output, collegamenti), i processi in `crates/fantino-core/src/process/` (job su Windows, gruppo e guardiano `--build-guard` su Linux), i comandi in `crates/fantino-app/src/buildops.rs`, l'interfaccia in `ui/src/build/` e la prova `tools/e2e/build.mjs`.
- Fase 5:

  | Blocco | Stato |
  |---|---|
  | 1. Indice e strumento di prova | Motore in `main`; indice del progetto attivo, salvataggi e sorveglianza collegati con il blocco 2 |
  | 2. Dichiarazione in C# | Ctrl+clic e Ctrl+B, tabella, menu «Vai», clic destro e posizioni visitate; prova `tools/e2e/goto.mjs` verde su Windows e Ubuntu |
  | 3. Razor | Ctrl+clic, Ctrl+B, sottolineatura e menu nei file `.razor` e `.cshtml` (tag, attributi, `@bind-`, `RenderFragment`, code-behind); prova `tools/e2e/goto-razor.mjs` verde su Windows e Ubuntu |
  | 4. Utilizzi | unito su `main` (`4ff7143`), con tre giri di revisione: Ctrl+clic e Ctrl+B sulla dichiarazione, Alt+F7, Ctrl+Alt+F7, menu; tabella che si riempie man mano, Esc che ferma la ricerca; prova `tools/e2e/usages.mjs` verde su Windows e Ubuntu; alpha.16 |
  | 5. Classe madre e derivate | nel branch `fase5-gerarchia`, da rivedere: Ctrl+U, Ctrl+Alt+B (anche dal codice del tasto, per X11), menu «Vai» e clic destro, `@inherits`/`@implements` e tag in Razor; comando `nav_hierarchy` in `navops.rs`; prova `tools/e2e/hierarchy.mjs` verde su Windows, da provare su Ubuntu. Due revisioni (Astra) corrette: catene di override, implementazioni esplicite, più tipi sulla stessa riga, alias, generici qualificati, annullamento, salto annullabile fino all'attivazione della scheda; test in `nav/tests_hierarchy.rs`. Manca la misura finale della memoria (REQ-595) sul progetto di riferimento |
- Fase 4 «NuGet»:

  | Blocco | Stato |
  |---|---|
  | 1. Vedere i pacchetti | unito su `main` (`af55394`), con tre giri di revisione; prova `tools/e2e/nuget.mjs` verde su Windows e Ubuntu. Con il .NET SDK 10.0.1xx `dotnet list package` non elenca i progetti con framework di piattaforma e riferimenti condizionati su `TargetFramework`: Fantino lo spiega e la guida lo dice |
  | 2. Cercare, installare e rimuovere | da fare |
  | 3. Aggiornare | da fare |
  | 4. Più repository | da fare |

  Il blocco 1 ha il modulo `crates/fantino-core/src/nuget/` (lettura dei riferimenti, elenco di `dotnet list package`, feed e messaggi di NuGet, restore e controllo dei feed), i comandi in `crates/fantino-app/src/nugetops.rs`, l'interfaccia in `ui/src/nuget/` e le prove `tools/e2e/nuget.mjs` e `tools/e2e/run-nuget.mjs` (avvio e NuGet insieme: controllo dei feed dopo la partenza dell'app, conferme «Ferma e riavvia» e «Ferma e compila», motivi alla chiusura; solo Windows), con un feed V3 locale, un feed che chiede l'accesso e un gestore delle credenziali finto (`tools/e2e/nuget-feed.mjs`). Le letture scelte sono nel registro di `docs/spec/srs-fase4.md`.
- Fase 6: solo requisiti.

**Pipeline** `.github/workflows/build.yml`:
- pubblica una alpha numerata 1, 2, 3 con `gh workflow run build.yml -f alpha=true`, oppure una release con un tag `vX.Y.Z`;
- l'ultima installata sul PC dell'utente è `v0.0.1-alpha.10` (18/12, da `54b6c1f`): sezioni «Altri progetti» e «Progetti recenti», chiusura ricorsiva delle cartelle, blame e colori corretti su Linux. L'installer va lanciato con WMI (`Win32_Process.Create`): i processi avviati dai comandi di un agente in T3 Code muoiono a fine sessione;
- la CI passa all'eseguibile `FANTINO_VERSION`, `FANTINO_COMMIT` e `FANTINO_PUBLISHED`, e `crates/fantino-app/build.rs` scrive commit e modifiche non committate: li mostra «Aiuto > Informazioni su Fantino»;
- dal blocco 6 della fase 3 scarica `netcoredbg` alla versione scritta in cima al file, ne controlla l'impronta e lo mette in tutti i pacchetti; per pubblicare firma l'installer e chiede i segreti `FANTINO_UPDATE_KEY` e `FANTINO_UPDATE_KEY_PASSWORD`, senza i quali la release non esce.

**Fatto il 18/12** (tutto con revisione di Astra e correzioni):
- confronto modificabile sul lato «Su disco» (REQ-90, REQ-230), selezione visibile nel confronto, chiusura da icona (REQ-31, `crates/fantino-app/src/closing.rs`);
- colori già presenti mentre si scorre (plugin `parseAhead` in `ui/src/editor/setup.ts`), parole uguali evidenziate solo dopo il primo clic o tasto (REQ-309), ridisegno della pagina dopo lo sblocco dello schermo (`unlock.rs`), lente al posto di «Cerca nei file», ricerca chiusa con × o clic fuori (REQ-137);
- schede informative: modulo `crates/fantino-core/src/info/` (PE, immagini, certificati, ZIP/NuGet, caratteri), `ui/src/files/info.ts`, prova `tools/e2e/info.mjs`. Un file bloccato o illeggibile ora apre la scheda con il motivo: REQ-107 è stato riscritto di conseguenza. «Apri con il programma predefinito» non avvia programmi e script;
- menu «Aiuto» con «Informazioni su Fantino» (REQ-690).

**Ancora da fare (dai requisiti):** le prove del blocco 6 della fase 3 sui PC appena installati (REQ-412) e la misura di REQ-417 sul progetto di riferimento.

**Regola nuova sulla lingua** (`docs/piano.md`): il codice e la sua struttura vanno in inglese, cioè cartelle, file, identificatori, test, script e pipeline. Interfaccia, commenti, commit e documenti restano in italiano. Cartelle, file, script, test Rust e strumento di navigazione la rispettano dal 17/12. Restano in italiano i contenuti d'esempio scritti dentro le prove (`tools/e2e/*.mjs` e `nav/tests_*.rs`), i nomi dei job e delle variabili nella pipeline e il segno `// vai` dei casi di navigazione, descritto in REQ-581.

## Cosa ha funzionato

- Build veloce:
  1. `npm run build` nella radice;
  2. `CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --release --target-dir target/<nome>`.

  L'app incorpora `dist`, quindi `npm` va lanciato prima. Toolchain Rust GNU.
- Strumento di navigazione: in `tools/e2e/navigation/engine`, `cargo run -- fixture` (232 casi: 93 aggiunti con il blocco 3 e le sue revisioni, 30 con il blocco 4 e le sue revisioni, di cui 23 di utilizzi, 28 di gerarchia con il blocco 5 e la sua revisione, segnati `// madre` e `// derivate`, con l'atteso in `percorso:riga:colonna`; i file `*.unsaved` valgono come testo non salvato); le righe della tabella dei risultati si provano con `node tools/e2e/navigation/rows.mjs`; i nomi sottolineati con Ctrl, in C# e in Razor, si provano con `node tools/e2e/navigation/names.mjs`. I comandi sono `measure`, `cases`, `others`, `fixture` e `go`.
- Test: `cargo test -p fantino-core` (388 test con il blocco 6 della fase 3; `cancel_inside_one_file` misura un tempo e con il PC molto carico va guardato, come le tre prove `*_grow_linearly`, che confrontano la durata con 4 volte le occorrenze). `document::tests::two_saves_on_the_same_version` è fallito una volta su molte, solo con il PC carico: da tenere d'occhio. Il 19/12, con il PC carico, è fallito una volta anche `process::tests::a_chatty_leftover_does_not_extend_the_end` (deve finire entro 3 s); da solo passa. `tools/e2e/goto.mjs` è fallita 2 volte su 5 il 19/12, a passi diversi (anteprima della ricerca, cambio di scheda): erano due gare della prova, ora aspetta l'anteprima stabile e la destinazione effettiva del salto; dopo la correzione 3 giri su 3. Typecheck: `npx tsc --noEmit --strict --target esnext --module esnext --moduleResolution bundler --lib esnext,dom,dom.iterable --types vite/client ui/src/main.ts`.
- Prove sul programma avviato: `tools/e2e/*.mjs`, pilotate da `tools/driver.mjs` (`launchApp`). Impostare sempre `FANTINO_EXE` e una `FANTINO_DATA` temporanea nella stessa shell; altrimenti le prove usano un eseguibile vecchio o finiscono nella finestra dell'utente. Dal 19/12 il driver chiude Fantino con WM_CLOSE, dopo aver chiuso la connessione CDP, e ferma i processi WebView2 della cartella di prova rimasti dopo 15 s.
- Avvio: `FANTINO_EXE=<exe> node tools/bench/startup.mjs <progetto> 5 nuova|riusata|subito` misura finestra, tempo con la finestra nera, navigazione, DOMContentLoaded, albero, chiusura normale e processi WebView2 rimasti. Numeri in `docs/piano.md` (capitolo 5). Controllare prima il carico del PC: con altre compilazioni e l'antivirus l'avvio passa da 1 s a decine di secondi.
- Ubuntu in WSL con `tools/ubuntu/build.sh`. Controllare che stampi i test e la data dell'eseguibile.
- Prove su Ubuntu: si usa la build della CI (`fantino-linux`, versione portatile) e un driver diverso da `tools/driver.mjs`, basato su WebKitWebDriver; la sua copia stabile è `~/fantino-tools/driver-linux.mjs` in WSL. Non sovrascriverlo con quello del repository, che usa CDP e vale solo per Windows. Le prove `file`, `discard` e `search` usano `powershell` o `cmd` e non girano su Linux.
- Flusso per blocco, con autorizzazione permanente a commit e push:
  1. un agente Opus consegna;
  2. commit e push;
  3. revisione di Astra (Codex), che può correggere il codice;
  4. se ha corretto, commit e push;
  5. blocco successivo.

  Le revisioni di Astra trovano ogni volta difetti reali.
- Modifiche ai documenti con piccoli script che controllano che il testo cercato compaia una volta sola. I file di lavoro sono in CRLF: le righe aggiunte vanno uniformate.
- Per committare solo una parte di un file che un agente sta modificando, scrivere la versione voluta con `git hash-object -w` e metterla in stage con `git update-index --cacheinfo`.

## Cosa non ha funzionato

- `tree-sitter-razor`: falliva sul 79% dei file. Il colorante Razor è scritto da noi.
- Docker per Ubuntu è troppo lento: si usa WSL.
- Su Ubuntu, avviando Fantino da fuori del desktop si aspettano 25 s per il timeout D-Bus. Va avviato dal desktop, con `setsid -f`.
- Comandi `wsl ... bash -c '...$(...)'` da Git Bash perdono le variabili: meglio uno script.
- `taskkill //IM fantino.exe` chiude anche il Fantino dell'utente. Fermare solo i processi avviati da sé, filtrando sul percorso.
- Numerare le alpha con il numero dell'esecuzione dava «alpha.15»: ora si contano le alpha già pubblicate.
- Lo stop sulla conversazione principale ferma anche gli agenti delegati.
- Le emoji come icone mancano su Ubuntu: si usano SVG.
- Chiudere Fantino con kill nelle prove: renderer e crashpad di WebView2 restano orfani anche per minuti, e fermandoli a forza mentre il browser esce l'avvio successivo sulla stessa cartella può non caricare mai la pagina. Una connessione CDP aperta trattiene il browser WebView2 dopo l'uscita.

## Prossimi passi

L'utente ha chiesto di andare avanti in autonomia fino alla fine del piano, senza domande di conferma, delegando ad agenti dove conviene.

1. Installata la alpha.10 il 18/12. Blame su Ubuntu corretto (`6ed63c5`, `9aa6a42`). REQ-265 ora dice cosa fare con il commit precedente escluso dai filtri (comportamento già presente). La misura di REQ-299 si fa con quella finale della fase 3 (blocco 6, REQ-417); su un repository grande: `FANTINO_BIG_REPO=<cartella> node tools/e2e/history.mjs`.
2. Su Ubuntu la prova `markdown` passa tutte le verifiche ma si interrompe alla fine nel driver Linux; `languages` legge `dist/index.html` e lì non gira.
3. Lavoro in regia dal 18/12: gli agenti delegati scrivono il codice in worktree, l'altro modello rivede, il regista unisce, prova e pubblica.
4. Fase 3: revisione del blocco 5 degli agenti, poi il blocco 6. `run.mjs` ora legge il PID dell'app dal programma (`run_state`) e non più dalla prima riga del pannello, che con 100.000 righe era già stata tolta. I test del core che girano solo su Linux (guardiano con l'ingresso, `guard_tests.rs`) girano nella CI, che lancia `cargo test -p fantino-core` anche su Ubuntu. `debug.mjs` usa PowerShell: su Ubuntu si prova con una copia che legge `/proc` e usa `sleep 600` come processo figlio. «Ferma» su un `Exec` lungo è provato; resta da capire se un nodo MSBuild riusato (`-m`) può tenere vivo un comando dopo «Ferma». REQ-416 va rimisurato sul progetto di riferimento con il PC scarico.
5. Alla fine di ogni fase: guida utente, verifica finale, README e piano allineati.

**Domande aperte per l'utente:**
- Aggiungere «Nuovo progetto...» sulla soluzione, nella fase 4?
- Licenze delle DLL Roslyn incluse con netcoredbg, prima di una release della fase 3: sono le DLL dei pacchetti NuGet `Microsoft.CodeAnalysis.*` 2.3.0, con la licenza «Microsoft .NET Library» (testo in `installer/THIRD-PARTY-NOTICES.txt`), che permette di distribuirle dentro un'applicazione ma chiede che chi la riceve accetti termini che le proteggano almeno altrettanto e di tenere indenne Microsoft. Le alternative: accettarla (eventualmente mostrando le licenze nell'installer), chiedere a Samsung una build con Roslyn MIT, o togliere le quattro DLL se `netcoredbg` funziona senza la valutazione delle espressioni (da provare: servono solo alla fase 6).
- Chiave di aggiornamento: generata dall'agente del blocco 6 sul PC di sviluppo; la pubblica è in `crates/fantino-core/src/update/update.pub`. Se l'utente preferisce una chiave sua, va cambiato quel file (e rifatta la firma di prova `test.minisig`, che i test usano).

**Limiti noti:**
- compilazione: REQ-415 (fotogrammi) e REQ-416 (tempo rispetto al terminale) misurati solo a schermo bloccato (fotogramma da 453 ms; tempo +10-30%), che falsa le misure; a schermo sbloccato l'agente aveva misurato +7,4%. Da rimisurare con `tools/e2e/build.mjs` a PC libero e schermo sbloccato. Su Linux, nel secondo in cui Fantino aspetta l'ultimo output dopo la fine del comando, «Ferma» non raggiunge più i server .NET rimasti (il guardiano è già uscito);
- prova `build.mjs` (compilazione) solo per Windows: usa `ping -n`, `dotnet.exe` e MSBuild classico. Su Ubuntu l'arresto della compilazione si prova con `guard-test.mjs` (target che lancia `sleep 600` ignorando SIGTERM; «Ferma» e `kill -9` di Fantino): nelle prove usare `pgrep -f '^sleep 600'`, perché senza `^` si trova anche la shell della prova;
- Ubuntu, prove di navigazione: dal 19/12 `usages`, `goto` e `goto-razor` passano tutte su Ubuntu. Il Ctrl+clic non navigava perché con WebKitGTK arrivava solo il `mousedown` e CodeMirror spostava la selezione: ora la pressione si gestisce anche da `mousedown`, e una riga della tabella premuta si apre al rilascio anche se la tabella si ridisegna. La finestra che perde il fuoco e un clic fuori dal testo non annullano più l'attesa (REQ-531). Il driver Linux tiene premuti i modificatori durante le azioni del mouse e inserisce il testo su più righe in un colpo solo, come `Input.insertText` su Windows (copia stabile in `~/fantino-tools/driver-linux.mjs`);
- navigazione Razor: i rapporti pubblici di `tools/e2e/navigation/reports` sono rifatti il 18/12 con l'SDK .NET 11 (eShop e MudBlazor ai commit fissati lo chiedono). Sul PC di lavoro l'SDK 11 è solo in una cartella locale, `%LOCALAPPDATA%\fantino-dotnet11`, installata con `dotnet-install.ps1 -Channel 11.0 -InstallDir`; il .NET di sistema resta il 10. Per `sample.sh` si impostano solo nella sua shell `DOTNET_ROOT` su quella cartella, la cartella in testa a `PATH`, `DOTNET_MULTILEVEL_LOOKUP=0` e `DOTNET_ROLL_FORWARD=Major` (lo strumento Roslyn è compilato per net10.0). Dopo la decisione su `=>` e sugli elementi di tupla tutti i numeri sono sopra le soglie: eShop dichiarazioni giuste 99,0%, utilizzi trovati 99,5%, certi giusti 100%; MudBlazor dichiarazioni giuste 96,2%, utilizzi trovati 99,7%, certi giusti 100%; i valori degli attributi dei componenti esterni al progetto, per esempio da un pacchetto, non sono codice, perché il tipo del parametro non si conosce (REQ-541); oltre 256 livelli di blocchi annidati il motore salta il blocco (il contenuto non è codice) e la sottolineatura, oltre qualche migliaio, non riconosce più i nomi, senza errori; quei 256 livelli ricorrono ancora (circa 1 KB ciascuno in release) e stanno nella pila da 2 MiB dei thread dell'indice, non in 64 KB;
- navigazione: durante la prima costruzione dell'indice gli eventi della sorveglianza dei file si accumulano nel canale finché dura; le richieste (una sola in sospeso, numerate) e la scansione oltre 200 file non hanno test dedicati;
- prova `goto.mjs`: una volta su due giri, con il PC carico, si è fermata aspettando l'anteprima della ricerca («attesa scaduta» su `#preview`); al giro dopo è passata;
- prova `goto.mjs`: su un PC veloce l'indice del progetto lento è pronto prima di Esc, e il passo sull'annullamento durante la costruzione lo segnala con «NOTA» invece di verificarlo;
- installer di Windows (`installer/setup.iss`, Inno Setup): provati installazione, aggiornamento, PATH, Fantino aperto e disinstallazione, e lo scaricamento di Git e WebView2; l'installazione vera di Git e WebView2 va ancora provata su un PC che non li ha. Si installa l'ultima versione di Git; in cima al file c'è quella di riserva, se GitHub non risponde. Le modifiche del blocco 6 (cartella `netcoredbg`, `/ATTENDI`, `/RIAPRI`) non sono compilate in locale, dove Inno Setup non c'è: le prova la CI;
- aggiornamenti: l'installazione silenziosa non parte se `fantino.exe` è in uso anche da un `fantino mcp` di un agente; in quel caso riapre Fantino senza cambiare nulla. Il proxy di sistema di Windows non si legge, solo `HTTPS_PROXY`;
- memoria: 171 MB al massimo con la cronologia di 130.000 commit, 157 con 79 file di linguaggi diversi, sotto il limite di 200 ma sopra l'obiettivo di 150. Su Windows dipende anche da due opzioni di WebView2 in `tauri.conf.json`, spiegate in `docs/piano.md`;
- trascinando in fretta la barra della cronologia, in circa un fotogramma su tre il testo non è ancora arrivato: al suo posto c'è una traccia grigia;
- su Ubuntu in WSL, pilotato dalle prove e senza accelerazione grafica, la memoria arriva a 500-600 MB: va misurata su un Linux vero, dal desktop;
- il rpm non è provato;
- avvio: a volte resta un lampo #121212 di 50-90 ms, mentre WebView2 crea il controllo e prima che `reveal.rs` lo nasconda; toglierlo richiederebbe di nascondere la finestra durante la creazione, che con il PC carico dura secondi;
- prove già rosse su `main`, non legate all'avvio: in `closing.mjs` «ridotto a icona, la finestra principale per Windows è un'altra» (anche con l'alpha.14), in `column.mjs` REQ-72, che non conta il pulsante «Compilazione» della striscia;
- avviso del linker di Windows sui manifest multipli;
- su Linux, senza `RENAME_NOREPLACE`, rinominare e spostare danno errore;
- su Linux con XFCE il desktop intercetta Alt+trascinamento e Ctrl+F4.
- utilizzi: restano quadratiche in casi estremi le espressioni lunghissime `x + x + ...`, migliaia di `new Tipo()` di un tipo con moltissimi membri e i componenti Razor omonimi annidati in profondità;
- utilizzi: nei file Razor l'annullamento non si controlla nel lexer dei valori degli attributi, nella lettura della sintassi dopo lo scanner e negli indici dei tag;
- strumento di navigazione: conta come tag anche `Get <Foo>()` e `x <Limite`, con lo spazio prima del `<`.
- prova `usages.mjs`: il 19/12, sul codice unito con l'avvio, il passo «Ricerca fermata: risultati parziali» (Esc durante una ricerca lunga) è fallito una volta su tre; gli altri due giri sono passati.
- debugger: dopo «Continua» su un'eccezione non gestita `netcoredbg` fa uscire l'app con il codice 0 su Windows (senza debugger è -532462766) e con il codice 1 su Linux; staccando il debugger l'app esce con 0xC0000409 e senza testo. Sotto il debugger chi legge dalla console aspetta, perché `netcoredbg` tiene aperto l'ingresso dell'app (REQ-357 vale solo per «Avvia»). Il passaggio in primo piano della finestra quando l'app si ferma non è verificato dalla prova;
- prova `run.mjs`: aspettava la prima riga «Console con chiave · …», che dopo la prova delle 100.000 righe il pannello aveva già tolto; dal blocco 5 degli agenti legge il PID dal programma.
- prova `build.mjs`: il 19/12 la misura di REQ-416 è fallita una volta su due (Fantino 10,3% più lento del terminale, al limite del 10%); al giro dopo è passata.

## Regole di lavoro

- Rispondere in italiano. Trattino «-», mai quello lungo.
- Commit:
  - messaggio in italiano: prima riga al passato entro 60 caratteri, riga vuota, elenco con trattini;
  - senza `Co-Authored-By` né «Generated with»;
  - autore con la mail personale dell'utente, mai quella di lavoro: controllare `git config user.email` su ogni PC;
  - mai force-push senza una richiesta dell'utente. Il 17/12/2026 la storia è stata riscritta, su sua richiesta, per cambiare la mail: i codici dei commit di prima non valgono più e le copie locali vanno riallineate.
- Il repository è pubblico:
  - niente codice, schermate o nomi aziendali, né percorsi del PC o dati personali;
  - `docs/schermate/` è in `.gitignore`;
  - `HANDOFF.local.md` non va mai committato.
- Codice:
  - file sotto le 500 righe;
  - nessuna funzione o file non richiesti;
  - testi dell'interfaccia in italiano.
- Il progetto .NET grande usato per le misure si usa in sola lettura.
- Fermare solo i processi Fantino avviati da sé.
