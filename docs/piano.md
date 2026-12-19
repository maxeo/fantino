# Fantino - piano dell'IDE leggero

Stato: **fase 1 conclusa, fase 2 in corso**. 16/12/2026. I requisiti sono negli SRS della [fase 1](spec/srs.md) e della [fase 2](spec/srs-fase2.md).

## 1. Obiettivo

Un programma leggero per il lavoro quotidiano sul codice, in molti linguaggi e con un supporto in più per i progetti .NET: leggere il codice, cercare, navigare, fare piccole modifiche, gestire Git e NuGet, compilare e avviare. Rider resta installato per refactoring e analisi avanzata.

Il codice è scritto in buona parte da agenti, quindi contano soprattutto la lettura, la revisione delle modifiche e la possibilità per un agente di mostrare qualcosa nella finestra aperta.

## 2. Decisioni prese

| Tema | Decisione |
|---|---|
| Tecnologia | Logica in Rust, interfaccia Tauri + CodeMirror |
| Utenti | Uso personale su più PC, forse in seguito altre persone |
| Finestra | Una sola, con cambio rapido di repo |
| Piattaforme | Windows, Linux e, in seguito, Mac |
| Tema | Darcula Solid, con i colori presi dal tema di Rider |
| Aspetto | Scorciatoie e disposizione di Rider, interfaccia più essenziale, testi in italiano |
| Lingua del codice | In inglese il codice e la sua struttura: nomi di cartelle e file, identificatori, nomi dei test, script e pipeline, anche negli strumenti di prova e nei progetti finti usati dalle prove. In italiano i testi dell'interfaccia, i commenti, i messaggi di commit e i documenti (requisiti, piano, guida, README) |
| Albero file | Doppia vista come in Rider: soluzione e cartelle |
| Scrittura | Poca: completamento delle sole parole chiave del linguaggio, niente errori in tempo reale |
| Git | Stato, diff, commit, fetch, pull, push, branch, cronologia, blame |
| NuGet | Cercare, installare, rimuovere, aggiornare, pre-release, più repo insieme |
| Debug | Prima avvio con debugger attaccato, poi breakpoint |
| Agenti | Possono mostrare, cercare, compilare e avviare. Non modificano file e non fanno commit |
| Requisiti | Inclusi nel pacchetto, nessun percorso fisso |

## 3. Funzioni

### File ed editor
- Vista soluzione da `.sln` e `.slnx`, con file collegati raggruppati come in Rider: `.Designer.cs` e `.resx` sotto il `.cs`, `.razor.cs` e `.razor.css` sotto il `.razor`.
- Icone per cartelle, progetti e tipi di file. Le repo senza soluzione si aprono come cartelle.
- **Mostra tutti i file**: pulsante che nella vista soluzione aggiunge file e cartelle nascosti, ignorati da Git o fuori dai progetti, segnati "fuori indice" e letti solo all'apertura.
- Comprimi tutto ed espandi tutto.
- Aprendo un file, anche dalla ricerca, l'albero si apre nel punto giusto e lo evidenzia. La barra in basso mostra il percorso del file aperto; un clic lo riporta in vista nell'albero.
- Colori sempre attivi nell'albero: blu i file modificati, verde quelli nuovi. I file non ancora in `git add` valgono come nuovi, non sono rossi come in Rider.
- Creare, rinominare, spostare ed eliminare file; l'eliminazione passa dal Cestino.
- Schede, modifica, salvataggio, annulla, cerca e sostituisci nel file.
- Codifica e fine riga originali sempre conservati.
- Se un file cambia su disco, per esempio per mano di un agente, la scheda si aggiorna da sola. Se ci sono modifiche non salvate, il programma chiede cosa fare.
- Colorazione: C#, Razor, csproj, XML, JSON, HTML, CSS, JavaScript, TypeScript, PowerShell, Python, YAML, Markdown e, caricati solo quando servono, gli altri linguaggi più comuni.

### Progetti
- Menu in alto a sinistra: apri soluzione, apri cartella, progetto aperto e cronologia dei recenti, importata da Rider al primo avvio.
- Ogni progetto aperto ha una scheda nella riga in alto; solo la scheda attiva mostra il branch. Tornando su una scheda si ritrovano vista, cartelle aperte e file.
- Nessuna barra del sistema: riduci, ingrandisci e chiudi stanno nella stessa riga delle schede.
- Il cambio avviene nella stessa finestra. Solo il progetto aperto è indicizzato e sorvegliato; degli altri si legge lo stato Git quando serve.

### Ricerca
- Il testo selezionato nell'editor precompila la ricerca, anche su **più righe**; il blocco si trova con qualsiasi fine riga ed è evidenziato per intero nell'anteprima.
- Opzione per includere i file fuori indice.
- Ctrl+Shift+F: risultati progressivi, anteprima, maiuscole, parola intera, regex, filtro per tipo di file, ambito soluzione, progetto o cartella.
- Ricerca dei file per nome. Esclusi i file ignorati da Git, `bin` e `obj`.

### Git
- Usa il Git installato, con le credenziali e gli hook già configurati.
- **Modifiche**: pulsante in alto a sinistra accanto a Soluzione e Cartelle, con il numero di file e il totale delle righe (`5 +16 -431`) sempre visibili da qualsiasi vista. Filtra l'elenco ai soli file modificati, nuovi, eliminati o rinominati, con righe aggiunte e tolte (`+5 -4`). Un clic apre il diff. Si aggiorna da solo quando un file cambia dall'esterno.
- **Altri progetti e Progetti recenti**: sotto le modifiche del progetto aperto compaiono, in due sezioni, gli altri progetti aperti nelle schede e i recenti non aperti che ne hanno, con branch e totale delle righe. Si espandono per vedere file e diff senza cambiare progetto; i recenti sono chiusi all'inizio e si leggono solo da aperti.
- Pull e push sono visibili solo per il progetto aperto.
- Diff unificato o affiancato e scelta dei file da committare.
- Branch: cercare, cambiare, creare. Cronologia del repo e del file, blame.
- Nessun force-push. Stash, rebase e conflitti sono esclusi: in caso di conflitto il programma lo segnala e si ferma.

### Build, avvio e debug
- Pulsanti Compila, Avvia, Avvia con debugger e Ferma, con output ed errori cliccabili.
- Configurazioni di avvio con argomenti e variabili d'ambiente.
- App avviata con `netcoredbg`, cartella WebView2 separata, chiusura della sola app interessata prima di ricompilare.
- L'utente da impersonare si chiede a ogni avvio e non viene riproposto in automatico.
- In una fase successiva: breakpoint, passo passo, stack e variabili.

### NuGet
- Pacchetti installati e aggiornabili, ricerca, installazione, rimozione, scelta di versione e progetti, pre-release.
- Feed privati e credenziali presi dal `nuget.config` esistente.
- Aggiornamento su più repo: si sceglie il pacchetto, si vedono le repo che lo usano con la versione attuale, si selezionano quelle da aggiornare e si legge l'esito di ognuna. Nessun commit automatico. Le repo con file di progetto già modificati sono segnalate e non selezionate.

### Navigazione nel codice
- Ctrl+click su un uso: va alla definizione.
- Ctrl+click sulla definizione: apre la tabella degli utilizzi; se l'utilizzo è uno solo, ci va direttamente.
- Salto alla classe madre e alle classi derivate. Vale anche per i componenti Razor.
- Avanti e indietro tra le posizioni visitate.
- Indice salvato fuori dalla repo, aggiornato solo per i file cambiati.

### CLI e MCP
- Stessi comandi interni per interfaccia, CLI e MCP, usati anche dai test automatici.
- Aprire un file a una riga, evidenziare, mostrare un diff, cercare, leggere file e selezione correnti, compilare, avviare.
- Percorso a tappe: l'agente prepara una sequenza di punti del codice con una nota ciascuno, e l'utente li scorre con Avanti e Indietro.
- Solo accesso locale. Se l'app da compilare è già aperta, l'agente riceve un errore e non la chiude.

## 4. Fasi

| Fase | Contenuto | È conclusa quando |
|---|---|---|
| **0. Prototipo** | Albero, un file aperto, ricerca; prova di `netcoredbg` | Sono misurati RAM, avvio e ricerca, la colorazione Razor è accettabile e si decide se proseguire |
| **1. Leggere, cercare e scrivere** | Doppia vista, schede, colorazione, ricerca, cambio repo, apertura da CLI, modifica e salvataggio automatico, anteprima Markdown, blame | Si può consultare e ritoccare un progetto reale senza Rider |
| **2. File e Git** | Creare, rinominare, spostare ed eliminare file, diff affiancato, commit, fetch, pull, push, branch, cronologia | Un ciclo modifica-commit-push si fa tutto da qui |
| **3. Avviare e agenti** | Build, avvio, debugger attaccato, MCP, percorso a tappe, installer | Un'app reale parte col debugger su un PC appena installato |
| **4. NuGet** | Gestione pacchetti, poi aggiornamento su più repo | Un pacchetto interno si aggiorna in più repo con esito per ognuna |
| **5. Navigazione** | Indice, definizione, utilizzi, classe madre e derivate | I salti sono corretti su un campione di casi reali |
| **6. Breakpoint** | Breakpoint, passo passo, stack, variabili | Si ferma e si ispeziona un metodo di un'app reale |

Ogni fase produce una versione utilizzabile.

## 5. Obiettivi di leggerezza

Valori proposti, da confermare con le misure della fase 0 su un progetto reale (circa 3.400 file, 560 mila righe tra C# e Razor).

| Misura | Obiettivo |
|---|---|
| Memoria privata, WebView2 inclusa, senza app in debug | sotto 200 MB, puntando a 150 (all'inizio erano 400) |
| Avvio fino alla finestra utilizzabile | sotto 2 secondi |
| Primi risultati di Ctrl+Shift+F | sotto 0,5 secondi |

Come riferimento, `git grep` sull'intero repo ha impiegato 0,3 secondi.

### Risultati della fase 0

Misure su un PC Windows con lo stesso progetto, il 16/12/2026.

| Misura | Obiettivo | Risultato |
|---|---|---|
| RAM dopo l'uso, sola memoria privata | 400 MB | circa 170 MB |
| RAM dopo l'uso, totale con le parti condivise contate più volte | 400 MB | circa 450 MB |
| Avvio | 2 s | 1,3-1,7 s; 3,1 s con il profilo WebView2 da creare |
| Ricerca completa su tutta la repo | 0,5 s per i primi risultati | sotto 0,25 s |
| Apertura di un file da 10.900 righe | - | circa 40 ms |
| Controllo colori Razor | accettabile | 0 errori su 13.571 dichiarazioni C# e 31.487 tag in 4 repo |

Strumenti: `tools/bench/general.mjs` per tempi e RAM, `tools/e2e/razor.mjs` per i colori.

Dopo l'ottimizzazione, nelle stesse prove: memoria privata tra 105 e 150 MB, cambio di progetto in 0,07-0,3 s, CPU da fermo circa 0,1 s al minuto dopo l'assestamento iniziale. Le opzioni sperimentali di WebView2 fanno risparmiare solo 5-10 MB e non vengono usate.

Dal 17/12/2026 su Windows se ne usano due, in `tauri.conf.json`: `--disable-gpu-compositing` (la pagina si compone senza scheda grafica) e `--js-flags=--optimize-for-size`. Dopo file, ricerche e cronologia di 130.000 commit scorsa tutta, il picco passa da 243 a 164 MB; con una pagina grande come uno schermo 4K da circa 270 a 191 MB. Scorrimento e CPU restano uguali. Se una versione futura di WebView2 le ignorasse, cambierebbe solo la memoria.

### Avvio, misure del 19/12/2026

Segnalazione: aprendo un progetto la finestra restava nera per alcuni secondi. Misure con `tools/bench/startup.mjs` sul repository di Fantino (356 file), alpha.14 contro la versione corretta, entrambe con LTO; mediane di 5 avvii, tempi dal lancio. «Nero» è il tempo in cui il centro della finestra è #121212. Il carico, dato da altre compilazioni e dall'antivirus, cambiava da una misura all'altra: i confronti al 100% sono indicativi.

| Situazione | alpha.14: albero, nero | Corretta: albero, nero |
|---|---|---|
| PC poco carico, dati nuovi | 0,83 s, 46 ms | 1,0 s, 0 ms |
| PC poco carico, dati riusati | - | 0,87 s, 0 ms |
| PC poco carico, riaperto appena chiuso | 0,92 s, 0-82 ms | 0,90 s, 0-47 ms |
| PC al 100%, dati riusati | 14-23 s, 5-9 s | 1,5-20 s, 0 ms |
| PC al 100%, dati nuovi | 1,4 s, 97 ms (fino a 316) | 2,3 s, 0 ms (fino a 84) |

- La finestra compare a 0,2-0,3 s con il colore del tema. WebView2 si crea in circa 0,5 s; finché la pagina non arriva copre la finestra con un riquadro #121212 che non segue il colore di sfondo, e con il PC carico il riquadro restava per secondi. Ora la WebView resta nascosta fino al caricamento della pagina (`reveal.rs`). Resta talvolta un lampo di 50-90 ms, mentre WebView2 crea il controllo prima che Fantino possa nasconderlo.
- Il resto del tempo dipende dal carico: WebView2 avvia 5-6 processi, che con il PC carico partono lenti; Fantino prima della WebView impiega circa 20 ms e apre il progetto in 100-150 ms.
- Riaprendo subito dopo la chiusura, il browser WebView2 precedente può essere ancora in uscita: Fantino ora aspetta che lasci la cartella dei dati, al massimo 10 s (`profile_lock.rs`).
- La chiusura normale dura 45-125 ms. Con il PC poco carico i processi WebView2 escono entro un secondo; al 100% alcuni restano per decine di secondi. Chiuso con kill, renderer e crashpad restano orfani anche per minuti: il driver delle prove ora chiude con WM_CLOSE.

## 6. Rischi

| Rischio | Come lo gestiamo |
|---|---|
| WebView2 consuma troppo | Misurato nella fase 0, vedi capitolo 5. La logica è separata, quindi l'interfaccia si può cambiare |
| Colorazione Razor imprecisa | Risolto nella fase 0 con un colorante scritto da noi. Il parser pronto (`tree-sitter-razor`) falliva sul 79% dei file |
| Utilizzi imprecisi per metodi con lo stesso nome | L'indice leggero riconosce i nomi, non i tipi: i casi dubbi sono segnalati come "possibili". Se non basta, si valuta Roslyn da accendere a richiesta |
| `netcoredbg` non compatibile con la versione di .NET in uso | Provato su una piccola app .NET 10: breakpoint con condizione, passo, variabili ed espressioni funzionano. Nella fase 3 (blocco 3) eccezioni non gestite, `Debugger.Break()` e `Debug.WriteLine` arrivano bene con il protocollo DAP; dopo un'eccezione non gestita l'app esce con il codice 0 e l'ingresso della console resta aperto. Da riprovare con un'app grande |
| Differenze su Linux e Mac | Su Ubuntu (WSL, desktop XFCE) il prototipo funziona: schede, ricerca, recenti, pulsanti della finestra, finestra di scelta cartella. Avvio 0,35-0,38 s, circa 410 MB in totale (PSS). Le icone vanno disegnate in SVG, perché le emoji possono mancare. Mac non provato. Le app WinForms si avviano solo su Windows |
| Il progetto cresce fino a diventare un altro Rider | Ciò che è fuori dal capitolo 3 richiede una decisione esplicita |

## 7. Esclusioni

Refactoring, completamento, analisi in tempo reale, designer WinForms, database, plugin, test runner, navigazione nei sorgenti dei pacchetti NuGet.

## 8. Da confermare

1. ~~Nome~~: **Fantino**, scelto il 16/12/2026.
2. **Requisiti nel pacchetto**: `netcoredbg` e ricerca sono inclusi. Per .NET SDK e Git la proposta è usare quelli installati, con un avviso chiaro se mancano, perché includerli appesantirebbe molto il pacchetto.
3. **Ordine delle fasi**: la navigazione è alla fase 5, come seconda tornata. Si può anticipare prima di NuGet.

## 9. Passi successivi

Fase 2: requisiti numerati nell'SRS, poi codice a blocchi, ognuno revisionato e provato su Windows e Ubuntu.
