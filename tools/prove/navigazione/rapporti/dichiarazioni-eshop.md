# Dichiarazioni: eShop

| Parte | Casi | Giusti | Sbagliati certi | Sbagliati possibili | Mancati | Certi |
|---|---|---|---|---|---|---|
| C# | 400 | 99.0% | 0.0% | 0.2% | 0.8% | 92.8% |
| Razor | 100 | 99.0% | 0.0% | 0.0% | 1.0% | 83.0% |
| Totale | 500 | 99.0% | 0.0% | 0.2% | 0.8% | 90.8% |

Tempo di risposta: 95% entro 0.3 ms, massimo 0.5 ms.

## Casi sbagliati e mancati

| Esito | Posizione | Nome | Fantino | Compilatore |
|---|---|---|---|---|
| mancato | src/Identity.API/Views/Account/Login.cshtml:25:47 | `Username` | assente: La navigazione vale solo per il codice C# e Razor | src/Identity.API/Quickstart/Account/LoginInputModel.cs:10 |
| mancato | src/Catalog.API/Infrastructure/CatalogContextSeed.cs:15:51 | `UseCustomizationData` | assente: Nessuna dichiarazione di UseCustomizationData nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione | src/Catalog.API/CatalogOptions.cs:6 |
| mancato | src/Identity.API/Data/Migrations/20230925223402_InitialMigration.cs:166:40 | `UserId` | assente: Nessuna dichiarazione di UserId nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione | src/Identity.API/Data/Migrations/20230925223402_InitialMigration.cs:156 |
| mancato | src/Identity.API/Data/Migrations/20230925223402_InitialMigration.cs:26:63 | `Id` | assente: Nessuna dichiarazione di Id nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione | src/Identity.API/Data/Migrations/20230925223402_InitialMigration.cs:19 |
| sbagliato possibile | src/Catalog.API/Infrastructure/Migrations/20231009153249_Initial.cs:81:40 | `CatalogTypeId` | possibile src/Catalog.API/Model/CatalogItem.cs:20 (tipo prima del punto non noto) | src/Catalog.API/Infrastructure/Migrations/20231009153249_Initial.cs:62 |

