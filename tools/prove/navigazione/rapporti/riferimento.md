# Progetto di riferimento

Solo numeri (REQ-586): il progetto si legge soltanto e non si nomina. Misure con `prova-navigazione misura`, versione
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
