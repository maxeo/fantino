# Fantino

Un IDE leggero per leggere, cercare e ritoccare il codice e controllare le modifiche Git, pensato prima di tutto per i progetti .NET. Scritto in Rust con Tauri e CodeMirror, per Windows e Linux.

> [!WARNING]
> **Beta molto precoce (0.0.1).** Si possono leggere, cercare e modificare i file, con salvataggio automatico: usalo su progetti sotto controllo di versione. Molte funzioni mancano, altre possono rompersi o cambiare senza preavviso. Non ci sono ancora versioni pronte da scaricare.

Nasce per chi trova Rider troppo pesante quando deve solo consultare il codice, cercare, fare piccole modifiche e controllare le modifiche, magari scritte da un agente. Non vuole sostituirlo per il refactoring e l'analisi avanzata.

## Cosa funziona

- Apertura di soluzioni `.sln` e `.slnx` o di semplici cartelle
- Albero con vista Soluzione e vista Cartelle, con i file collegati raggruppati (`.razor` con `.razor.cs`, `.cs` con `.resx`)
- Creazione, rinomina, spostamento ed eliminazione nel Cestino di file e cartelle dall'albero, insieme ai file collegati; Git vede un file rinominato e i vecchi `.csproj` che elencano i file si aggiornano
- Più progetti aperti in schede in una sola finestra, elenco dei recenti con ricerca
- Barra di menu e scorciatoie di Rider; `Ctrl+Shift+T` riapre l'ultima scheda chiusa
- Modifica dei file in schede, con salvataggio automatico, più cursori, cerca e sostituisci; codifica e fine riga restano quelli originali
- Se un file cambia su disco mentre lo si modifica, Fantino chiede quale versione tenere
- Ricerca in tutti i file con `Ctrl+Shift+F`, anche di blocchi su più righe, con anteprima; ricerca dei file per nome con `Ctrl+Shift+N`
- Colorazione di C#, Razor, XML, JSON, HTML, CSS, JavaScript, TypeScript, Python, Rust, Go, C e C++, Java, PHP, SQL, shell e molti altri linguaggi, ognuno caricato solo quando serve; tema scuro
- Anteprima dei file Markdown
- Elenco dei file modificati rispetto all'ultimo commit, con righe aggiunte e tolte, confronto unificato o affiancato e scarto delle modifiche di un file; stessi colori e numeri nell'albero
- Blame di Git accanto alle righe
- Commit dei file scelti con le caselle nella vista Modifiche (`Ctrl+K`, `Ctrl+Invio`), senza toccare quanto preparato da altri programmi
- Fetch e pull (`Ctrl+T`), con merge quando serve: mai un rebase, e se i commit ricevuti toccano file modificati o sono in conflitto non cambia nulla
- Cambio e creazione dei branch dal nome sulla scheda del progetto, con ricerca tra locali e remoti
- Push (`Ctrl+Shift+K`) con l'elenco dei commit da inviare, numeri ↑ e ↓ sulla scheda, richieste di password di Git dentro Fantino; Fantino non salva mai password

Come si usa: [guida](docs/ux/guida.md).

## Cosa manca

Il resto della fase 2 porta la cronologia, secondo questi [requisiti](docs/spec/srs-fase2.md). Dopo verranno compilazione, avvio e debug, comandi per gli agenti, NuGet e salto alla definizione. L'ordine previsto è nel [piano](docs/piano.md).

## Piattaforme

| Sistema | Stato |
|---|---|
| Windows 11 | Provato, è quello usato per lo sviluppo |
| Ubuntu | Provato in WSL con desktop XFCE |
| macOS | Mai provato |

## Compilare

Servono [Rust](https://rustup.rs), [Node.js](https://nodejs.org) e Git. Su Linux servono anche i [pacchetti richiesti da Tauri](https://tauri.app/start/prerequisites/#linux).

```sh
npm install
npm run build
cargo build --release
```

Il programma è in `target/release/fantino`. Si può avviare passando una cartella o una soluzione:

```sh
target/release/fantino percorso/del/progetto
```

## Licenza

[MIT](LICENSE)
