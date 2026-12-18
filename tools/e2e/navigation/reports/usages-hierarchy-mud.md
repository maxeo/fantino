# Utilizzi e gerarchia: MudBlazor

| Utilizzi | Simboli | Usi del compilatore | Trovati tra certi e possibili | Certi giusti |
|---|---|---|---|---|
| Totale | 50 | 298 | 93.6% | 100.0% |

Fuori dal conto: 14 utilizzi nei tag dei componenti, che il compilatore non riporta, e 0 in file che la soluzione non compila.

Tempo della ricerca completa: massimo 252 ms per i nomi che compaiono al più 1.000 volte; la ricerca più lunga 252 ms, per un nome che compare 794 volte; le prime righe arrivano al più dopo 19 ms.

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
| utilizzi | src/MudBlazor/Components/TreeView/TreeViewItemContext.cs:18:38 | `Item` | mancano src/MudBlazor/Components/TreeView/MudTreeView.razor:43:106 | certi in più  |
| utilizzi | src/MudBlazor/Components/Chart/Charts/HeatMap.razor.cs:113:48 | `color` | partenza: nessuno: Nessuna dichiarazione di color nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione | 3 usi |
| utilizzi | src/MudBlazor/Components/Tabs/MudTabs.razor.cs:1043:71 | `rect` | partenza: nessuno: Nessuna dichiarazione di rect nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione | 1 usi |
| utilizzi | src/MudBlazor.Analyzers/Internal/ComponentDescriptor.cs:7:23 | `ComponentDescriptor` | mancano src/MudBlazor.UnitTests.Analyzers/Analyzers/ParameterMigrationCatalogTests.cs:16:77 | certi in più  |
| utilizzi | src/MudBlazor.UnitTests/Components/Charts/LineChartTests.cs:1149:21 | `Top` | partenza: nessuno: Nessuna dichiarazione di Top nel progetto: può venire da .NET o da un pacchetto | 1 usi |
| utilizzi | src/MudBlazor.UnitTests.Viewer/TestComponents/Table/TableLoadingBodyTest.razor:56:18 | `FilterFunc` | mancano src/MudBlazor.UnitTests.Viewer/TestComponents/Table/TableLoadingBodyTest.razor:2:65 | certi in più  |
| utilizzi | src/MudBlazor.UnitTests.Viewer/TestComponents/Tabs/ClosableTabsWithHeaderTest.razor:42:36 | `_tabs` | partenza: nessuno: Nessuna dichiarazione di _tabs nel progetto: può venire da .NET o da un pacchetto | 11 usi |

