# Utilizzi e gerarchia: eShop

| Utilizzi | Simboli | Usi del compilatore | Trovati tra certi e possibili | Certi giusti |
|---|---|---|---|---|
| Totale | 50 | 122 | 99.2% | 98.1% |

Fuori dal conto: 0 utilizzi nei tag dei componenti, che il compilatore non riporta, e 1 in file che la soluzione non compila.

Tempo della ricerca completa: massimo 4 ms per i nomi che compaiono al più 1.000 volte; la ricerca più lunga 4 ms, per un nome che compare 412 volte; le prime righe arrivano al più dopo 2 ms.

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
| utilizzi | src/Ordering.Infrastructure/Migrations/20261118154013_RemoveSensitivePaymentMethodData.cs:119:17 | `Id` | partenza: nessuno: Nessuna dichiarazione di Id nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione | 1 usi |
| utilizzi | src/WebApp/Services/BasketCheckoutInfo.cs:5:14 | `BasketCheckoutInfo` | mancano  | certi in più src/WebApp/Components/Pages/Checkout/Checkout.razor:69:12, src/WebApp/Components/Pages/Checkout/Checkout.razor:87:20 |

