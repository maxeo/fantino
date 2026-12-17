# Passaggio di consegne - Fantino

Aggiornato il 17/12/2026. Serve a chi riprende il lavoro con un contesto nuovo. Chi lavora sul PC di sviluppo trova anche `HANDOFF.local.md`, non pubblicato, con percorsi, worktree, script e agenti.

## Obiettivo

Fantino è un IDE leggero per leggere, cercare e modificare codice in molti linguaggi, con Git e un supporto in più per .NET. È scritto in Rust, Tauri 2 e CodeMirror 6, per Windows e Linux.

- Metodo spec-driven: prima i requisiti, poi il codice. Piano in `docs/piano.md`, requisiti in `docs/spec/srs.md` (fase 1) e `docs/spec/srs-fase2.md` ... `srs-fase6.md`, guida in `docs/ux/guida.md`.
- Numeri dei requisiti: fase 1 1-189 (tutti usati); fase 2 190-309 (tutti usati); fase 3 310-429 (425-429 liberi); fase 4 da 430, fase 5 da 510, fase 6 da 610.
- Ogni requisito non ancora realizzato porta la nota «(da fare)» e una riga nel registro delle modifiche del suo documento.

## Stato attuale

**Fase 1:** conclusa.

**Fase 2 «File e Git»**, a blocchi:

| Blocco | Stato |
|---|---|
| 1. Commit e push | pubblicato con revisione (`c752470`, `539fd8f`) |
| 2. Fetch e pull | pubblicato con revisione |
| 3. Branch | pubblicato con revisione (`dc3a5e9`) |
| 4. Scarto e confronto affiancato | pubblicato con revisione (`2f62822`, `ef78dab`) |
| 5. File dall'albero | pubblicato (`e83f1d9`), revisione pubblicata (`b790968`) |
| 6. Cronologia | pubblicato su `main`, provato su Windows, con revisione; prova su Ubuntu da fare |
| 7. Modifiche ad albero | pubblicato su `main`, provato su Windows; revisione di Astra e prova su Ubuntu da fare |
| 8. Scrittura nel testo | solo requisiti (REQ-305 - REQ-309, REQ-273, REQ-274) |

**Altre fasi:**
- Fase 3: requisiti scritti, comprese impostazioni e aggiornamenti (REQ-419 - REQ-424). Il motore di build e avvio è scritto a metà in un worktree locale e non è committato.
- Fase 5: il motore di navigazione è unito in `main` (modulo `nav`), ma l'interfaccia non c'è ancora.
- Fasi 4 e 6: solo requisiti.

**Pipeline** `.github/workflows/build.yml`:
- pubblica una alpha numerata 1, 2, 3 con `gh workflow run build.yml -f alpha=true`, oppure una release con un tag `vX.Y.Z`;
- l'ultima pubblicata è `v0.0.1-alpha.3`, con la cronologia, l'icona nuova e la memoria ridotta, senza la vista Modifiche ad albero.

**Requisiti segnati «(da fare)» il 17/12**, su richiesta dell'utente:
- Apertura e file: «Apri...» unico con una finestra propria e l'albero dei dischi (Ctrl+O; Ctrl+Shift+O per i recenti), proposta di aprire il repository Git che contiene la cartella scelta, file non leggibili aperti in una scheda con informazioni per tipo.
- Albero e schede: icone dei gruppi di file (form, componenti, pagine, finestre), «Chiudi tutte» nel menu della scheda, Inizio e Fine e freccia destra nell'albero, menu del clic destro dell'albero secondo l'elemento (niente «Nuovo file» su file e soluzione).
- Scrittura nel testo: Tab e indentazione, parentesi, Ctrl+D, Ctrl+Y, Ctrl+/, completamento delle parole chiave del linguaggio, parole uguali evidenziate.
- Impostazioni e aggiornamenti nella fase 3.

**Regola nuova sulla lingua** (`docs/piano.md`): il codice e la sua struttura vanno in inglese, cioè cartelle, file, identificatori, test, script e pipeline. Interfaccia, commenti, commit e documenti restano in italiano. Cartelle, file, script, test Rust e strumento di navigazione la rispettano dal 17/12. Restano in italiano i contenuti d'esempio scritti dentro le prove (`tools/e2e/*.mjs` e `nav/tests_*.rs`), i nomi dei job e delle variabili nella pipeline e il segno `// vai` dei casi di navigazione, descritto in REQ-581.

## Cosa ha funzionato

- Build veloce:
  1. `npm run build` nella radice;
  2. `CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --release --target-dir target/<nome>`.

  L'app incorpora `dist`, quindi `npm` va lanciato prima. Toolchain Rust GNU.
- Strumento di navigazione: in `tools/e2e/navigation/engine`, `cargo run -- fixture` (78 casi). I comandi sono `measure`, `cases`, `others`, `fixture` e `go`.
- Test: `cargo test -p fantino-core` (195 test). Typecheck: `npx tsc --noEmit --strict --target esnext --module esnext --moduleResolution bundler --lib esnext,dom,dom.iterable --types vite/client ui/src/main.ts`.
- Prove sul programma avviato: `tools/e2e/*.mjs`, pilotate da `tools/driver.mjs` (`launchApp`). Impostare sempre `FANTINO_EXE` e una `FANTINO_DATA` temporanea nella stessa shell; altrimenti le prove usano un eseguibile vecchio o finiscono nella finestra dell'utente.
- Ubuntu in WSL con `tools/ubuntu/build.sh`. Controllare che stampi i test e la data dell'eseguibile.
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

## Prossimi passi

Si riprende solo quando lo dice l'utente.

1. **Blocco 6 «Cronologia»:** prova su Ubuntu; misura di REQ-299 con commit, pull e push nella stessa sessione; se il genitore scelto dal dettaglio è escluso dai filtri, l'elenco tiene selezionato il commit di prima (REQ-265 non dice cosa fare). La misura su un repository grande si lancia con `FANTINO_BIG_REPO=<cartella> node tools/e2e/history.mjs`.
2. Blocco 7 «Modifiche ad albero»: revisione di Astra. Poi blocco 8 della fase 2, poi i requisiti «(da fare)» della fase 1.
3. Motore della fase 3: riprendere dal worktree locale.
4. Alla fine di ogni fase: guida utente, verifica finale, README e piano allineati.

**Domande aperte per l'utente:**
- Aggiungere «Nuovo progetto...» sulla soluzione, nella fase 4?
- Tenere REQ-309 (parole uguali evidenziate), che è una proposta?
- Licenze delle DLL Roslyn incluse con netcoredbg, prima di una release della fase 3.

**Limiti noti:**
- installer di Windows (`installer/setup.iss`, Inno Setup): provati installazione, aggiornamento, PATH, Fantino aperto e disinstallazione, e lo scaricamento di Git e WebView2; l'installazione vera di Git e WebView2 va ancora provata su un PC che non li ha. Si installa l'ultima versione di Git; in cima al file c'è quella di riserva, se GitHub non risponde;
- memoria: 171 MB al massimo con la cronologia di 130.000 commit, 157 con 79 file di linguaggi diversi, sotto il limite di 200 ma sopra l'obiettivo di 150. Su Windows dipende anche da due opzioni di WebView2 in `tauri.conf.json`, spiegate in `docs/piano.md`;
- trascinando in fretta la barra della cronologia, in circa un fotogramma su tre il testo non è ancora arrivato: al suo posto c'è una traccia grigia;
- il rpm non è provato;
- avviso del linker di Windows sui manifest multipli;
- su Linux, senza `RENAME_NOREPLACE`, rinominare e spostare danno errore;
- su Linux con XFCE il desktop intercetta Alt+trascinamento e Ctrl+F4.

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
