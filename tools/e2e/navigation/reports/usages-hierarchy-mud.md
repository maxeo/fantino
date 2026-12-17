# Utilizzi e gerarchia: MudBlazor

| Utilizzi | Simboli | Usi del compilatore | Trovati tra certi e possibili | Certi giusti |
|---|---|---|---|---|
| Totale | 50 | 270 | 100.0% | 98.7% |

Fuori dal conto: 26 utilizzi nei tag dei componenti, che il compilatore non riporta, e 0 in file che la soluzione non compila.

Tempo della ricerca completa: massimo 188 ms per i nomi che compaiono al più 1.000 volte; la ricerca più lunga 1408 ms, per un nome che compare 6027 volte; le prime righe arrivano al più dopo 14 ms.

| Gerarchia | Casi | Certi uguali al compilatore | Con un risultato giusto mancante |
|---|---|---|---|
| Tipi, Ctrl+U | 50 | 100.0% | 0.0% |
| Tipi, Ctrl+Alt+B | 50 | 100.0% | 0.0% |
| Membri, Ctrl+U | 50 | 100.0% | 0.0% |
| Membri, Ctrl+Alt+B | 50 | 98.0% | 0.0% |
| Totale | 200 | 99.5% | 0.0% |

## Casi sbagliati

| Comando | Posizione | Nome | Fantino | Compilatore |
|---|---|---|---|---|
| utilizzi | src/MudBlazor/Components/SwipeArea/MultiDimensionSwipeEventArgs.cs:12:14 | `MultiDimensionSwipeEventArgs` | mancano  | certi in più src/MudBlazor.Docs/Pages/Components/SwipeArea/Examples/RealTimeSwipeExample.razor:23:34, src/MudBlazor.Docs/Pages/Components/SwipeArea/Examples/SwipeBoxExample.razor:19:34 |
| utilizzi | src/MudBlazor/Services/ResizeObserver/IResizeObserver.cs:9:22 | `IResizeObserver` | mancano  | certi in più src/MudBlazor.Docs/Pages/Features/Services/Examples/ResizeObserverExample.razor:13:13 |
| derivate | src/MudBlazor/Components/Dialog/IMudDialogInstance.cs:33:13 | `Title` | possibile src/MudBlazor/Components/Dialog/MudDialogContainer.razor.cs:74, src/MudBlazor/Components/Dialog/MudDialogContainer.razor.cs:399 | src/MudBlazor/Components/Dialog/MudDialogContainer.razor.cs:399 |

