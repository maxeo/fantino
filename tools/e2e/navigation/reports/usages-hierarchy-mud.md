# Utilizzi e gerarchia: MudBlazor

| Utilizzi | Simboli | Usi del compilatore | Trovati tra certi e possibili | Certi giusti |
|---|---|---|---|---|
| Totale | 50 | 328 | 99.7% | 100.0% |

Fuori dal conto: 454 utilizzi nei tag dei componenti, che il compilatore non riporta, e 1 in file che la soluzione non compila. I nomi degli elementi di tupla non sono dichiarazioni (REQ-524): lo strumento Roslyn non li sceglie come simboli.

Tempo della ricerca completa: massimo 216 ms per i nomi che compaiono al più 1.000 volte; la ricerca più lunga 216 ms, per un nome che compare 985 volte; le prime righe arrivano al più dopo 39 ms.

| Gerarchia | Casi | Certi uguali al compilatore | Con un risultato giusto mancante |
|---|---|---|---|
| Tipi, Ctrl+U | 50 | 100.0% | 0.0% |
| Tipi, Ctrl+Alt+B | 50 | 100.0% | 0.0% |
| Membri, Ctrl+U | 50 | 100.0% | 0.0% |
| Membri, Ctrl+Alt+B | 50 | 100.0% | 0.0% |
| Totale | 200 | 100.0% | 0.0% |

## Casi sbagliati

| Comando | Posizione | Nome | Fantino | Compilatore |
|---|---|---|---|---|
| utilizzi | src/MudBlazor/Components/Table/TableGroupDefinition.cs:107:21 | `Expandable` | mancano src/MudBlazor.UnitTests/Components/TableTests.cs:3307:25 | certi in più  |

