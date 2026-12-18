# Dichiarazioni: eShop

| Parte | Casi | Giusti | Sbagliati certi | Sbagliati possibili | Mancati | Certi |
|---|---|---|---|---|---|---|
| C# | 400 | 98.8% | 0.0% | 0.2% | 1.0% | 93.8% |
| Razor | 100 | 100.0% | 0.0% | 0.0% | 0.0% | 88.0% |
| Totale | 500 | 99.0% | 0.0% | 0.2% | 0.8% | 92.6% |

Tempo di risposta: 95% entro 0.4 ms, massimo 0.8 ms.

I nomi degli elementi di tupla non sono dichiarazioni (REQ-524): lo strumento Roslyn non li sceglie come casi.

## Casi sbagliati e mancati

| Esito | Posizione | Nome | Fantino | Compilatore |
|---|---|---|---|---|
| mancato | src/EventBusRabbitMQ/RabbitMQEventBus.cs:25:56 | `SubscriptionClientName` | assente: Nessuna dichiarazione di SubscriptionClientName nel progetto: può venire da .NET o da un pacchetto | src/EventBusRabbitMQ/EventBusOptions.cs:5 |
| mancato | src/Catalog.API/Services/CatalogAI.cs:29:9 | `IsEnabled` | assente: Nessuna dichiarazione di IsEnabled nel progetto: può venire da .NET o da un pacchetto | src/Catalog.API/Services/CatalogAI.cs:25 |
| sbagliato possibile | src/Catalog.API/Apis/CatalogApi.cs:443:84 | `Id` | possibile src/Catalog.API/Infrastructure/CatalogContextSeed.cs:79, src/Catalog.API/Model/CatalogBrand.cs:11, src/Catalog.API/Model/CatalogFacets.cs:3, src/Catalog.API/Model/CatalogItem.cs:9 +2 (tipo prima del punto non noto) | src/Catalog.API/Model/CatalogItem.cs:9 |
| mancato | src/Basket.API/Grpc/BasketService.cs:105:17 | `Quantity` | assente: Nessuna dichiarazione di Quantity nel progetto: può venire da .NET o da un pacchetto | src/Basket.API/Model/BasketItem.cs:10 |
| mancato | src/Ordering.API/Application/Behaviors/TransactionBehavior.cs:5:102 | `TRequest` | assente: Nessuna dichiarazione di TRequest nel progetto: può venire da .NET o da un pacchetto | src/Ordering.API/Application/Behaviors/TransactionBehavior.cs:5 |

