# Fantino

Un IDE leggero per leggere, cercare e modificare codice in molti linguaggi e per lavorare con Git. Scritto in Rust con Tauri e CodeMirror, per Windows e Linux.

> [!WARNING]
> **Beta molto precoce (0.0.1).** Si possono leggere, cercare e modificare i file, con salvataggio automatico: usalo su progetti sotto controllo di versione. Molte funzioni mancano, altre possono rompersi o cambiare senza preavviso. Le versioni di prova si scaricano dalle [release](https://github.com/maxeo/fantino/releases): installer e versione portatile per Windows, deb, rpm, AppImage e tar.gz per Linux.

Nasce per chi trova troppo pesante un IDE completo quando deve solo consultare il codice, cercare, fare piccole modifiche e controllare le modifiche, magari scritte da un agente. Non vuole sostituirlo per il refactoring e l'analisi avanzata.

## Cosa funziona

- Apertura di qualsiasi cartella con `Ctrl+O`, con l'albero dei file e la proposta di aprire il repository Git a cui appartiene
- Creazione, rinomina, spostamento ed eliminazione nel Cestino di file e cartelle dall'albero; Git vede un file rinominato
- Più progetti aperti in schede in una sola finestra, elenco dei recenti con ricerca
- Barra di menu e scorciatoie come quelle di Rider; `Ctrl+Shift+T` riapre l'ultima scheda chiusa
- Modifica dei file in schede, con salvataggio automatico, più cursori, cerca e sostituisci; codifica e fine riga restano quelli originali
- Aiuti mentre si scrive: indentazione, chiusura delle parentesi, commenti con `Ctrl+/`, parole chiave del linguaggio suggerite, parole uguali evidenziate
- Se un file cambia su disco mentre lo si modifica, Fantino chiede quale versione tenere
- Ricerca in tutti i file con `Ctrl+Shift+F`, anche di blocchi su più righe, con anteprima; ricerca dei file per nome con `Ctrl+Shift+N`
- Colorazione di JavaScript, TypeScript, HTML, CSS, JSON, XML, Python, Rust, Go, C, C++, C#, Java, PHP, SQL, shell e molti altri linguaggi, ognuno caricato solo quando serve; tema scuro
- Anteprima dei file Markdown
- Per i file che non sono testo, una scheda con le loro informazioni: versione e icona dei programmi, dimensioni delle immagini, dati dei certificati, contenuto degli archivi e dei pacchetti NuGet
- File modificati rispetto all'ultimo commit, raggruppati per cartella o in un elenco unico, con righe aggiunte e tolte, confronto unificato o affiancato, in cui si può anche scrivere, e scarto delle modifiche di un file; stessi colori e numeri nell'albero
- Cronologia dei commit (`Alt+9`), anche di un file, di più elementi o delle sole righe selezionate, con ricerca e differenze di ogni commit
- Blame di Git accanto alle righe
- Commit dei file scelti con le caselle nella vista Modifiche (`Ctrl+K`, `Ctrl+Invio`), senza toccare quanto preparato da altri programmi
- Fetch e pull (`Ctrl+T`), con merge quando serve: mai un rebase, e se i commit ricevuti toccano file modificati o sono in conflitto non cambia nulla
- Cambio e creazione dei branch dal nome sulla scheda del progetto, con ricerca tra locali e remoti
- Push (`Ctrl+Shift+K`) con l'elenco dei commit da inviare, numeri ↑ e ↓ sulla scheda, richieste di password di Git dentro Fantino; Fantino non salva mai password
- Per i progetti .NET: apertura di soluzioni `.sln` e `.slnx` con la vista Soluzione, file collegati raggruppati (`.razor` con `.razor.cs`, `.cs` con `.resx`), vecchi `.csproj` aggiornati quando si creano o spostano file

Come si usa: [guida](docs/ux/guida.md).

## Cosa manca

I [requisiti](docs/spec/srs.md) della prima fase sono tutti fatti. Dopo verranno compilazione, avvio e debug, comandi per gli agenti, NuGet e salto alla definizione. L'ordine previsto è nel [piano](docs/piano.md).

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

Il programma è in `target/release/fantino`. Si può avviare passando una cartella, o una soluzione .NET:

```sh
target/release/fantino percorso/del/progetto
```

## Licenza

[MIT](LICENSE)
