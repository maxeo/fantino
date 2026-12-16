# Fantino

Un IDE leggero per leggere, cercare e ritoccare progetti .NET, scritto in Rust con Tauri e CodeMirror.

> [!WARNING]
> **Beta molto precoce (0.0.1).** Si possono leggere, cercare e modificare i file, con salvataggio automatico: usalo su progetti sotto controllo di versione. Molte funzioni mancano, altre possono rompersi o cambiare senza preavviso. Non ci sono ancora versioni pronte da scaricare.

Nasce per chi trova Rider troppo pesante quando deve solo consultare il codice, cercare, fare piccole modifiche e controllare le modifiche, magari scritte da un agente. Non vuole sostituirlo per il refactoring e l'analisi avanzata.

## Cosa funziona

- Apertura di soluzioni `.sln` e `.slnx` o di semplici cartelle
- Albero con vista Soluzione e vista Cartelle, con i file collegati raggruppati (`.razor` con `.razor.cs`, `.cs` con `.resx`)
- Più progetti aperti in schede in una sola finestra, elenco dei recenti
- Modifica dei file in schede, con salvataggio automatico, più cursori, cerca e sostituisci; codifica e fine riga restano quelli originali
- Se un file cambia su disco mentre lo si modifica, Fantino chiede quale versione tenere
- Ricerca in tutti i file con `Ctrl+Shift+F`, anche di blocchi su più righe, con anteprima; ricerca dei file per nome con `Ctrl+Shift+N`
- Colorazione di C#, Razor, XML, JSON, HTML, CSS, JavaScript, PowerShell, YAML e Markdown, tema scuro
- Anteprima dei file Markdown
- Elenco dei file modificati rispetto all'ultimo commit, con righe aggiunte e tolte e confronto
- Blame di Git accanto alle righe

Come si usa: [guida](docs/ux/guida.md).

## Cosa manca

Creare, rinominare ed eliminare file, commit, pull e push, compilazione, avvio e debug, NuGet, salto alla definizione, comandi per gli agenti. L'ordine previsto è nel [piano](docs/piano.md).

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
