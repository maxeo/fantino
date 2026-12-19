# Utilizzi e gerarchia: eShop

| Utilizzi | Simboli | Usi del compilatore | Trovati tra certi e possibili | Certi giusti |
|---|---|---|---|---|
| Totale | 50 | 210 | 99.5% | 100.0% |

Fuori dal conto: 0 utilizzi nei tag dei componenti, che il compilatore non riporta, e 7 in file che la soluzione non compila. I nomi degli elementi di tupla non sono dichiarazioni (REQ-524): lo strumento Roslyn non li sceglie come simboli.

Tempo della ricerca completa: massimo 5 ms per i nomi che compaiono al più 1.000 volte; la ricerca più lunga 5 ms, per un nome che compare 412 volte; le prime righe arrivano al più dopo 2 ms.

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
| utilizzi | src/Identity.API/Data/Migrations/20230925223402_InitialMigration.cs:72:21 | `RoleId` | partenza: nessuno: Nessuna dichiarazione di RoleId nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione | 1 usi |

