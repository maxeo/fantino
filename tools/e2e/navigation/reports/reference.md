# Progetto di riferimento

Solo numeri (REQ-586): il progetto si legge soltanto e non si nomina. Misure con `navigation-check measure`, versione
Release, Windows 11, due esecuzioni (17/12/2026).

| Misura | Valore | Obiettivo |
|---|---|---|
| File elencati / nell'indice | 3.412 / 3.014, 2 progetti .NET | |
| Dichiarazioni / stringhe | 51.347 / 38.756 | |
| Prima costruzione dell'indice (REQ-587) | 0,23 - 0,44 s, picco di memoria 40 MB | < 20 s, obiettivo 10 s |
| Memoria dell'indice | 7,7 MB | < 25 MB |
| Salvataggio / dimensione su disco (REQ-527) | 16 ms / 3,0 MB | < 100 MB |
| Riapertura con indice salvato, nessun file cambiato (REQ-588) | pronta in 0,16 - 0,18 s, 0 file riletti | < 1 s |
| Aggiornamento di un file (REQ-589) | 10 ms; con contenuto cambiato, da testo non salvato, 20 ms | < 0,2 s |
| Rilettura di 3.000 file, cambio di branch (REQ-592) | 0,30 s | < 10 s |
| Ctrl+clic su 204 nomi (REQ-590) | 95% entro 1,0 ms, massimo 3,5 ms | 95% entro 0,3 s, mai oltre 1 s |
| Utilizzi di 10 simboli (REQ-591) | completi al più in 29 ms, prime righe entro 3 ms | 1 s |

Le percentuali di correttezza non ci sono: le risposte giuste chiedono a Roslyn il restore e la build di progettazione
del progetto, che eseguono i suoi target MSBuild e scriverebbero fuori dal repository di Fantino.

## Blocco 2 - misure del 18/12/2026

Windows 11, build Release MSVC. Progetto letto in sola lettura. L'indice conteneva 2.975 file e 45.434 dichiarazioni.

| Misura | Valore | Riferimento |
|---|---:|---|
| Elenco dei file e prima costruzione | 0,44 s + 0,92 s | REQ-587, meno di 20 s, obiettivo 10 s |
| Indice a riposo e picco durante la costruzione | 7,2 MB e 25,4 MB | Memoria del solo motore |
| Dimensione su disco | 2,8 MB | REQ-527, massimo 100 MB |
| Riapertura a file invariati | 0,23 s | REQ-588 e REQ-594, entro 1 s |
| Aggiornamento di un file | 10,0 ms | REQ-589, entro 200 ms |
| Rilettura simulata di 2.973 file | 0,49 s | REQ-592, ricaricamento dell'indice dopo una raffica |
| Risoluzione nel motore su 201 nomi | p95 1,7 ms, massimo 10,5 ms | REQ-590, limiti dell'intero salto di 300 ms e 1 s |
| Memoria privata dell'app con l'indice pronto | 115 - 124 MB, inclusi i processi WebView2 | Misura iniziale per REQ-595 |
| Prima costruzione vista nell'app | avanzamento a destra per 0,48 s | REQ-528, REQ-587 |
| Ctrl+clic nell'app su 108 nomi di 3 file grandi | mediana 17 ms, 95% entro 32 ms, massimo 142 ms | REQ-590, 95% entro 300 ms e mai oltre 1 s |
| Memoria privata dell'app dopo quei 108 Ctrl+clic | 174 MB, di cui 76 della pagina con circa 40 schede aperte | REQ-595, sotto 200 MB, sopra l'obiettivo di 150 |

Il tempo di Ctrl+clic va dal tasto del mouse al risultato visibile: file aperto con il nome selezionato, tabella o messaggio
nella barra di stato. L'avvio osservato dal driver è stato tra 1,2 e 2,3 s secondo il carico del PC, che in parallelo
compilava altri progetti; con 2,3 s è oltre i 2 s di REQ-174. Il carico completo di REQ-595 resta da misurare alla fine
della fase.

## Blocco 3 - file Razor, 18/12/2026

Windows 11, build Release MSVC, progetto letto in sola lettura. Le percentuali di correttezza mancano per lo stesso motivo
di sopra. Al loro posto un controllo di coerenza tra interfaccia e motore: i nomi che la sottolineatura riconosce nei file
Razor (`ui/src/nav/names.ts`), uno ogni tre, chiesti al motore come Ctrl+clic.

| Misura | Valore |
|---|---:|
| File `.razor` e `.cshtml` | 772 |
| Nomi riconosciuti dalla sottolineatura / tempo di lettura di tutti i file | 209.748 / 0,39 s |
| Nomi chiesti al motore | 69.916 |
| Dichiarazione certa / possibile | 39,4% / 4,1% |
| Già sulla dichiarazione | 9,9% |
| Namespace (REQ-558) / tipo esterno (REQ-562) / nessuna dichiarazione nel progetto | 9,1% / 6,8% / 17,6% |
| «La navigazione vale solo per il codice C# e Razor» | 12,7% |
| Altri messaggi (`new()` senza tipo, parametro assente) | 0,2% |
| Risposta del motore | 95% entro 1 - 2 ms |

Misura ripetuta dopo la revisione del blocco 3. Il 12,7% senza navigazione è fatto di parole chiave contestuali come `var`, `get`, `set`, `await` (come nel C#) e di
valori di attributi senza `@` di parametri `string` o di componenti esterni al progetto, che non sono codice (REQ-541).
La misura ha trovato una ricorsione infinita su `@using X = X`, corretta nel blocco 3. Dopo la revisione i valori come
`@Formato("x", n)` non spezzano più gli attributi che li seguono: «Nessun parametro» è sceso da 134 casi a 4.
