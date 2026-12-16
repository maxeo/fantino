# Fantino

Un IDE leggero per leggere e navigare progetti .NET, scritto in Rust con Tauri e CodeMirror.

> [!WARNING]
> **Beta molto precoce (0.0.1).** È un prototipo: per ora si può solo leggere e cercare, non modificare i file. Molte funzioni mancano, altre possono rompersi o cambiare senza preavviso. Non ci sono ancora versioni pronte da scaricare.

Nasce per chi trova Rider troppo pesante quando deve solo consultare il codice, cercare e controllare le modifiche, magari scritte da un agente. Non vuole sostituirlo per il refactoring e l'analisi avanzata.

## Cosa funziona

- Apertura di soluzioni `.sln` e `.slnx` o di semplici cartelle
- Albero con vista Soluzione e vista Cartelle, con i file collegati raggruppati (`.razor` con `.razor.cs`, `.cs` con `.resx`)
- Più progetti aperti in schede, elenco dei recenti
- Ricerca in tutti i file con `Ctrl+Shift+F`, anche di blocchi su più righe, con anteprima
- Colorazione di C# e Razor, tema scuro
- Elenco dei file modificati rispetto all'ultimo commit, con righe aggiunte e tolte e confronto

## Cosa manca

Modifica dei file, commit, pull e push, compilazione, avvio e debug, NuGet, salto alla definizione, comandi per gli agenti. L'ordine previsto è nel [piano](docs/piano.md).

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
