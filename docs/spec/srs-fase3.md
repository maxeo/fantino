# SRS · Fantino - Fase 3 "Avviare e agenti"

Questo documento dice cosa deve fare Fantino alla fine della fase 3. La fase è conclusa quando, su un PC appena
installato con il solo .NET SDK e Git, si installa Fantino, si apre una soluzione reale e la sua app parte con il
debugger attaccato; e quando un agente può mostrare all'utente file, righe, differenze e un percorso a tappe, cercare,
leggere ciò che l'utente ha aperto, compilare e avviare, senza modificare nulla.

I requisiti delle fasi 1 e 2 restano validi ([srs.md](srs.md), [srs-fase2.md](srs-fase2.md)). Quelli che cambiano sono
elencati in «Requisiti delle fasi 1 e 2 che cambiano»; il loro testo si aggiorna nel documento della fase quando il
blocco che li tocca viene fatto.

Parole usate, oltre a quelle delle fasi 1 e 2:
- **Progetto con .NET**: un progetto aperto in Fantino che è una soluzione, oppure una cartella che contiene almeno un
  file `.csproj`, `.fsproj` o `.vbproj` non fuori indice.
- **Progetto .NET eseguibile**: un progetto .NET che produce un programma da avviare: nel file di progetto `OutputType`
  vale `Exe` o `WinExe`, oppure il progetto usa `Microsoft.NET.Sdk.Web`. Sono esclusi i progetti di test, cioè quelli
  con `IsTestProject` uguale a `true` o con un riferimento a `Microsoft.NET.Test.Sdk`.
- **Progetto classico**: un progetto .NET nel formato precedente allo stile SDK, come in REQ-292.
- **Configurazione di avvio**: cosa avviare e come: progetto .NET eseguibile, argomenti, cartella di lavoro, variabili
  d'ambiente.
- **App avviata**: il programma partito con «Avvia» o «Avvia con debugger», insieme ai processi che ha fatto partire.
- **Operazione di esecuzione**: una compilazione, o un avvio con la compilazione che lo precede, chiesti a Fantino
  dall'utente o da un agente.
- **Cartella di output**: la cartella in cui la compilazione scrive il programma, per esempio `bin/Debug/net10.0`.
- **Agente**: un programma, per esempio un assistente di programmazione, che dà comandi a Fantino dalla riga di comando
  o con il protocollo MCP.
- **Canale locale**: il collegamento tra i lanci di Fantino già usato per la finestra unica (REQ-39): una named pipe su
  Windows, un socket Unix su Linux.
- **Pannelli in basso**: i pannelli che stanno sotto l'area dei file e sopra la barra di stato: «Git» (REQ-260),
  «Compilazione» e «Avvio».

## Regole comuni alla compilazione e all'avvio

REQ-310: i comandi di questa fase per compilare e avviare esistono solo nei progetti con .NET. Negli altri progetti la barra di esecuzione (REQ-321) non compare, le voci del menu «Esegui» sono disattivate con il suggerimento «Il progetto non contiene progetti .NET», le scorciatoie di compilazione e avvio non hanno effetto e Fantino non cerca .NET SDK, MSBuild o debugger.
REQ-311: per compilare Fantino usa il .NET SDK installato, con il comando `dotnet build`, rispettando il `global.json` del progetto se c'è. Fantino cerca `dotnet` nel PATH e nelle cartelle d'installazione predefinite del sistema, a ogni operazione di esecuzione: un SDK installato mentre Fantino è aperto si usa senza riaprire Fantino. Fantino non scarica e non installa SDK.
REQ-312: se il .NET SDK non si trova, l'operazione di esecuzione non parte e il riquadro di avviso dice «.NET SDK non trovato: installalo per compilare e avviare», con il pulsante «Scarica .NET SDK», che apre nel browser predefinito la pagina https://dotnet.microsoft.com/download.
REQ-313: se il `global.json` chiede una versione del .NET SDK che non è installata, l'operazione di esecuzione non parte e il riquadro di avviso dice «La soluzione chiede il .NET SDK <versione> (global.json), che non è installato», con i pulsanti «Scarica .NET SDK» e «Dettagli», che mostra il testo completo restituito da `dotnet`.
REQ-314: su Windows, se ciò che si compila contiene almeno un progetto classico, Fantino usa MSBuild della versione più recente di Visual Studio o di Build Tools for Visual Studio installata, trovata con `vswhere.exe`. Se non c'è, usa `dotnet build`; se la compilazione non riesce, il riquadro di avviso aggiunge «La soluzione contiene progetti nel formato classico: per compilarla può servire Visual Studio o Build Tools for Visual Studio». Su Linux Fantino usa sempre `dotnet build`.
REQ-315: in un progetto c'è al massimo un'operazione di esecuzione alla volta e al massimo un'app avviata. Mentre una compilazione è in corso «Compila», «Avvia» e «Avvia con debugger» sono disattivati con il suggerimento «È in corso una compilazione», oppure «È in corso una compilazione chiesta da un agente»; «Ferma» resta attivo. Progetti diversi hanno operazioni e app indipendenti.
REQ-316: durante una compilazione e mentre un'app è avviata l'interfaccia resta utilizzabile come in REQ-191: si scrive nei file, si scorre, si cerca, si usano i menu, si fanno operazioni Git e si cambia progetto.
REQ-317: prima di ogni compilazione, anche quella che precede un avvio, Fantino salva il testo non salvato delle schede del progetto. Se per un file il salvataggio non riesce o è sospeso (REQ-96, REQ-99, REQ-101), l'operazione non parte e il riquadro di avviso elenca i file e il motivo per ciascuno.
REQ-318: cambiando progetto la compilazione e l'app avviata continuano. La scheda del progetto mostra un segno di attività durante la compilazione, un triangolo verde se c'è un'app avviata e un insetto verde se è avviata con il debugger; il suggerimento dice, per esempio, «Compilazione in corso» o «Officina.Web avviata con debugger».
REQ-319: chiudendo un progetto con una compilazione in corso o un'app avviata compare la conferma «Nel progetto <nome> è avviata <configurazione>» oppure «Nel progetto <nome> è in corso una compilazione», con i pulsanti «Ferma e chiudi» e «Annulla». Chiudendo la finestra compare un'unica conferma con l'elenco dei progetti interessati. Questa conferma viene prima di quelle di REQ-201, REQ-27 e REQ-31.
REQ-320: se Fantino termina in modo improvviso, le app avviate e le compilazioni partite da Fantino terminano anche loro. Restano solo i processi che il .NET SDK tiene aperti di proposito per velocizzare le compilazioni successive.

Fuori da questa funzione: più app avviate nello stesso progetto, più compilazioni insieme nello stesso progetto, compilazioni di progetti che non sono .NET.

## Barra di esecuzione e menu «Esegui»

REQ-321: nella riga in alto, a destra prima dei pulsanti della finestra, c'è la barra di esecuzione: il selettore della configurazione, con il nome della configurazione scelta e una freccia, e i pulsanti con icona «Compila» (martello, Ctrl+F9), «Avvia» (triangolo verde, Maiusc+F10), «Avvia con debugger» (insetto verde, Maiusc+F9) e «Ferma» (quadrato rosso, Ctrl+F2). Il suggerimento mostra nome e scorciatoia, per «Avvia» e «Avvia con debugger» anche la configurazione: «Avvia Officina.Web (Maiusc+F10)». «Ferma» è attivo solo se nel progetto attivo c'è una compilazione in corso o un'app avviata. Se la riga è stretta si restringono prima le schede dei progetti.
REQ-322: un clic sul selettore apre l'elenco delle configurazioni del progetto attivo, raggruppate come in REQ-345, con la configurazione scelta segnata da una spunta e in fondo «Modifica configurazioni...». Scegliendo una configurazione questa diventa quella scelta; la scelta resta per ogni progetto, anche riaprendo Fantino. Al primo uso è scelta la prima configurazione dell'elenco.
REQ-323: se il progetto non ha configurazioni il selettore mostra «Nessuna configurazione»; «Avvia» e «Avvia con debugger» sono disattivati con il suggerimento «Nessun progetto da avviare: crea una configurazione»; «Compila» resta attivo.
REQ-324: Alt+Maiusc+F10 apre l'elenco del selettore; freccia su e freccia giù scelgono, Invio sceglie la configurazione e la avvia, Esc chiude. Alt+Maiusc+F9 fa lo stesso con il debugger.
REQ-325: nella barra dei menu di REQ-180, dopo «Git», c'è il menu «Esegui» con «Compila» (Ctrl+F9), «Avvia» (Maiusc+F10), «Avvia con debugger» (Maiusc+F9), «Ferma» (Ctrl+F2) e, separate, «Avvia...» (Alt+Maiusc+F10), «Avvia con debugger...» (Alt+Maiusc+F9) e «Modifica configurazioni...». In «Visualizza» si aggiungono «Compilazione» e «Avvio» (Alt+4). Maiusc+F10 non apre mai il menu del clic destro. Nella stessa barra «Vai» segue «Visualizza» (REQ-578 della fase 5).

Fuori da questa funzione: menu «Build» e «Run» separati come in Rider, scelta tra Debug e Release, scelta della piattaforma.

## Pannelli Compilazione e Avvio

REQ-326: nei pannelli in basso si vede un pannello alla volta: aprendone uno, quello visibile lascia il posto. Altezza, bordo trascinabile e doppio clic valgono per tutti come in REQ-261. In fondo alla striscia del bordo sinistro, sopra l'icona «Git (Alt+9)», ci sono le icone «Compilazione» e «Avvio (Alt+4)»; quella del pannello aperto è evidenziata.
REQ-327: Alt+4 fa per il pannello «Avvio» quello che Alt+9 fa per il pannello Git (REQ-260). Il pannello «Compilazione» si apre con la sua icona, con «Visualizza» e da solo quando una compilazione non riesce (REQ-334). Esc in un pannello torna al file senza chiuderlo.
REQ-328: i pannelli mostrano la compilazione e l'app del progetto attivo; cambiando progetto mostrano quelle del nuovo progetto. Senza contenuto dicono «Nessuna compilazione in questo progetto» o «Nessuna app avviata in questo progetto».
REQ-329: il testo dell'output si seleziona e si copia. Il clic destro apre un menu con «Copia» (Ctrl+C), «Seleziona tutto» (Ctrl+A) e «Pulisci», che svuota l'output mostrato. Ctrl+F apre la ricerca nel testo dell'output come REQ-109, senza la riga di sostituzione.
REQ-330: ogni pannello tiene, per ogni progetto, le ultime 50.000 righe di output. Oltre, le righe più vecchie si tolgono e la prima riga dice «Righe precedenti tolte: <N>». L'elenco degli errori e degli avvisi (REQ-335) non ha questo limite.
REQ-331: se l'output è mostrato fino in fondo, le righe nuove lo fanno scorrere; se si è scorso più in alto, l'output resta fermo e in basso compare il pulsante «Vai in fondo».
REQ-332: nell'output sono collegamenti, sottolineati al passaggio del mouse: i percorsi di file seguiti da posizione nella forma `<file>(<riga>,<colonna>)`, `<file>:line <riga>` delle tracce delle eccezioni di .NET e `<file>:<riga>`, e gli indirizzi `http://` e `https://`. Un clic su un percorso apre il file alla riga e colonna indicate, con l'albero come in REQ-48; un percorso fuori dal progetto o di un file che non esiste non è un collegamento. Un clic su un indirizzo lo apre nel browser predefinito come in REQ-126.

Fuori da questa funzione: più schede di output per progetto, salvataggio dell'output su file, colori ANSI.

## Compilazione

REQ-333: «Compila» compila, nella configurazione Debug, la soluzione del progetto attivo. In una cartella senza soluzione compila il progetto .NET della configurazione scelta o, se non ce n'è, l'unico file di progetto della cartella; se i file di progetto sono più di uno e non c'è una configurazione, «Compila» è disattivato con il suggerimento «La cartella contiene più progetti .NET: crea una configurazione».
REQ-334: durante la compilazione la barra di stato dice a destra «Compilazione in corso... <secondi> s». Alla fine dice «Compilazione riuscita in <durata>» con, se ci sono, «: <N> avvisi», oppure «Compilazione non riuscita: <N> errori, <M> avvisi». L'esito dipende dal codice di uscita del programma di compilazione, non dal testo. Se la compilazione non riesce si apre il pannello «Compilazione», senza togliere lo stato attivo da dove si trova.
REQ-335: il pannello «Compilazione» ha a sinistra l'elenco «Errori e avvisi» e a destra l'output completo, divisi da un bordo che si trascina. Sopra l'elenco ci sono i pulsanti «Errori <N>» e «Avvisi <M>», entrambi attivi all'inizio, che mostrano o nascondono quel tipo di righe. La prima riga dell'output dice cosa si compila, con quale strumento e versione, per esempio «Officina.sln · .NET SDK 10.0.204», l'ora di inizio e, se vale, «chiesta da un agente».
REQ-336: ogni riga dell'elenco mostra l'icona dell'errore (rossa) o dell'avviso (gialla), il messaggio, il codice (per esempio `CS0103`), il nome del file con «riga <r>, colonna <c>» e il progetto .NET in grigio; il suggerimento mostra il percorso completo. Le righe sono nell'ordine in cui la compilazione le scrive. Lo stesso errore scritto più volte, per esempio nel riepilogo finale o per più framework di destinazione, compare una volta sola. Un errore senza file mostra lo strumento o il progetto che lo segnala.
REQ-337: un clic su una riga dell'elenco apre il file alla riga e colonna dell'errore, porta il cursore lì e l'albero si apre sul file come in REQ-48; lo stato attivo resta nell'elenco e le frecce su e giù passano alle altre righe. Invio fa lo stesso e porta lo stato attivo nel file. Per un errore che indica solo il file di progetto si apre il file di progetto. Se il file non esiste più la barra di stato dice «File non trovato: <percorso>».
REQ-338: l'elenco e l'output restano fino all'inizio della compilazione successiva dello stesso progetto, che li svuota.
REQ-339: «Ferma» durante una compilazione la interrompe e termina i processi partiti per essa; la barra di stato dice «Compilazione fermata».
REQ-340: se la compilazione non riesce perché un file di output è usato da un altro programma (errori `MSB3021`, `MSB3027` o `CS2012`), il riquadro di avviso dice «Compilazione non riuscita: alcuni file di output sono usati da un altro programma» ed elenca i programmi indicati da MSBuild, per esempio «Officina.Web (PID 4120)». Fantino non chiude quei programmi.
REQ-341: se nel progetto c'è un'app avviata, «Compila» apre la conferma «<configurazione> è avviata: per compilare va fermata» con i pulsanti «Ferma e compila», con lo stato attivo, e «Annulla». «Ferma e compila» ferma solo l'app avviata da Fantino in quel progetto, come in REQ-358, e poi compila.

Fuori da questa funzione: ricompila tutto, pulisci, compilazione di un solo progetto .NET scelto dall'albero, errori mostrati nel testo dei file, passaggio da un errore all'altro con una scorciatoia nel file.

## Configurazioni di avvio

REQ-342: Fantino crea da solo una configurazione per ogni progetto .NET eseguibile, con il nome del progetto .NET. Se il progetto .NET ha il file `Properties/launchSettings.json` con profili di tipo `Project` (`"commandName": "Project"`), al suo posto crea una configurazione per profilo, con il nome «<progetto>: <profilo>», nell'ordine del file. I profili di altro tipo, per esempio IIS Express o Docker, non compaiono.
REQ-343: le configurazioni automatiche si aggiornano da sole quando cambiano la soluzione, un file di progetto o un `launchSettings.json`, anche fuori da Fantino. Se un `launchSettings.json` non è valido, il progetto .NET ha la sola configurazione con il suo nome e la barra di stato dice «launchSettings.json di <progetto> non è valido: <motivo>».
REQ-344: da un profilo di `launchSettings.json` Fantino usa `commandLineArgs` come argomenti, `workingDirectory` come cartella di lavoro, `environmentVariables` come variabili d'ambiente, `applicationUrl` come variabile `ASPNETCORE_URLS`, se le variabili non la contengono già, come fa `dotnet run`, e `launchBrowser` con `launchUrl` per aprire il browser (REQ-355). I valori si usano come sono scritti.
REQ-345: «Modifica configurazioni...» apre la finestra «Configurazioni di avvio». A sinistra c'è l'elenco in due sezioni, «Dai progetti», con le configurazioni automatiche, e «Mie configurazioni», con quelle create dall'utente, ciascuna in ordine alfabetico; sopra l'elenco ci sono i pulsanti «Nuova», «Duplica» ed «Elimina». A destra ci sono i campi della configurazione selezionata. In basso ci sono «OK», che salva tutte le modifiche, e «Annulla», che le scarta.
REQ-346: i campi sono: «Nome»; «Progetto», con i progetti .NET eseguibili della soluzione o della cartella; «Framework di destinazione», solo se il progetto .NET ne ha più di uno, con il primo già scelto; «Argomenti»; «Cartella di lavoro», con il pulsante «Sfoglia...», vuota per usare la cartella del progetto .NET; «Variabili d'ambiente», una tabella con le colonne «Nome», «Valore» e «Chiedi a ogni avvio» e i pulsanti per aggiungere e togliere righe; «Apri il browser», casella da spuntare, con «Indirizzo».
REQ-347: le configurazioni automatiche si vedono ma non si modificano: i campi sono in sola lettura con la nota «Letta da <file>: per cambiarla modifica il file o duplica la configurazione» e un collegamento che apre quel file in una scheda. «Elimina» è disattivato per loro. «Duplica» crea nelle «Mie configurazioni» una copia modificabile con il nome «<nome> (copia)».
REQ-348: «OK» è disattivato, con l'errore sotto il campo, se un nome è vuoto («Scrivi un nome»), se due configurazioni hanno lo stesso nome, anche con maiuscole diverse e anche tra automatiche e mie («Esiste già la configurazione <nome>»), se manca il progetto («Scegli un progetto»), se una variabile ha il nome vuoto o contiene `=` («Nome della variabile non valido») o se due variabili hanno lo stesso nome («Variabile ripetuta: <nome>»).
REQ-349: gli argomenti si scrivono come in una riga di comando: separati da spazi, tra virgolette doppie quelli che contengono spazi. La cartella di lavoro può essere assoluta o relativa alla cartella del progetto .NET. Le variabili d'ambiente si aggiungono a quelle con cui è partito Fantino e, a parità di nome, le sostituiscono.
REQ-350: le mie configurazioni e la configurazione scelta si salvano per ogni progetto nella cartella dei dati di Fantino, non nel repository, e restano riaprendo Fantino. Se il progetto .NET di una mia configurazione non è più nella soluzione, la configurazione resta con la nota «Il progetto <nome> non è più nella soluzione» e non si può avviare.
REQ-351: una variabile con «Chiedi a ogni avvio» non ha un valore salvato. A ogni avvio di quella configurazione, prima della compilazione, compare la finestra «Valori per <configurazione>» con una casella per variabile, con il nome come etichetta, vuota e con il cursore nella prima, e i pulsanti «Avvia» e «Annulla»; Invio vale «Avvia», Esc «Annulla». Una casella lasciata vuota non imposta la variabile. «Annulla» non compila e non avvia.
REQ-352: i valori scritti nella finestra di REQ-351 valgono solo per quell'avvio: non si salvano su disco, non si ripropongono al prossimo avvio e non compaiono nei pannelli né nella barra di stato.

Fuori da questa funzione: configurazioni salvate nel repository, modifica delle configurazioni automatiche, profili di `launchSettings.json` diversi da `Project`, configurazioni che avviano più progetti insieme, compilazione prima dell'avvio disattivabile, valori con macro di MSBuild.

## Avvio e arresto

REQ-353: «Avvia» compila il progetto .NET della configurazione scelta e i progetti da cui dipende, come in REQ-334 e REQ-335. Se la compilazione non riesce l'app non parte. Se riesce, Fantino avvia il programma prodotto con gli argomenti, la cartella di lavoro e le variabili d'ambiente della configurazione, e apre il pannello «Avvio».
REQ-354: la prima riga del pannello «Avvio» dice la configurazione, l'ora di avvio, il PID e, se vale, «con debugger» e «chiesta da un agente». Seguono le righe scritte dall'app: quelle dell'uscita normale nel colore del testo, quelle dell'uscita degli errori in rosso. Un nuovo avvio nello stesso progetto svuota il pannello.
REQ-355: se la configurazione ha «Apri il browser», la prima volta che l'app scrive la riga «Now listening on: <indirizzo>», come fanno le app ASP.NET Core, Fantino apre nel browser predefinito l'indirizzo della configurazione o, se non c'è, il primo indirizzo scritto dall'app. Se l'indirizzo della configurazione è relativo vale rispetto al primo indirizzo di `applicationUrl`.
REQ-356: su Windows Fantino avvia l'app con la variabile `WEBVIEW2_USER_DATA_FOLDER` che punta a una cartella propria di quel progetto .NET dentro la cartella dei dati di Fantino, la stessa a ogni avvio, così l'app non usa la cartella di WebView2 di altre copie della stessa app né una cartella in cui non può scrivere. Se la configurazione imposta già quella variabile vale il suo valore. Su Linux la variabile non si imposta.
REQ-357: l'app non riceve testo dalla console: chi legge dalla console trova subito la fine dell'input. Un'app per console non apre una finestra di console propria; un'app con finestre mostra le sue finestre.
REQ-358: «Ferma» termina subito l'app avviata del progetto attivo, compresi i processi che ha fatto partire e, se c'è, il debugger. Il pannello aggiunge la riga «Processo fermato» e la barra di stato dice «<configurazione> fermata». Fantino non ferma mai altri processi, nemmeno copie dello stesso programma avviate fuori da Fantino.
REQ-359: se 5 secondi dopo «Ferma» l'app non è terminata, il riquadro di avviso dice «Impossibile fermare <configurazione> (PID <n>): <motivo>»; «Ferma» resta attivo per riprovare e il progetto resta segnato con l'app avviata finché il processo non termina.
REQ-360: quando l'app termina da sola, il pannello aggiunge la riga «Processo terminato con codice <n>», in rosso se il codice non è 0, la barra di stato dice «<configurazione> terminata con codice <n>» e il segno sulla scheda del progetto sparisce.
REQ-361: se nel progetto c'è già un'app avviata, «Avvia» e «Avvia con debugger» aprono la conferma «<configurazione> è già avviata» con i pulsanti «Ferma e riavvia», con lo stato attivo, e «Annulla». «Ferma e riavvia» ferma l'app come in REQ-358, poi compila e avvia.
REQ-362: se l'app non riesce a partire, per esempio perché manca il runtime .NET richiesto o il file del programma, il pannello «Avvio» mostra il testo dell'errore e la barra di stato dice «<configurazione> non avviata: <motivo>».
REQ-363: su Linux, per un progetto .NET con framework di destinazione che finisce con `-windows`, o con `UseWindowsForms` o `UseWPF` uguale a `true`, «Avvia» e «Avvia con debugger» sono disattivati con il suggerimento «Questa app funziona solo su Windows». «Compila» resta disponibile.
REQ-364: un progetto .NET per .NET Framework (framework di destinazione `net4…` o progetto classico con `TargetFrameworkVersion` `v4…`) su Windows si avvia con «Avvia» eseguendo direttamente il suo programma; «Avvia con debugger» è disattivato con il suggerimento «Il debugger incluso non supporta .NET Framework: usa Avvia». Su Linux vale REQ-363 con il suggerimento «Le app .NET Framework si avviano solo su Windows».

Fuori da questa funzione: input da tastiera alla console dell'app, chiusura gentile prima della terminazione, ricaricamento a caldo (hot reload), `dotnet watch`, avvio in Docker, IIS Express o WSL, app Blazor WebAssembly autonome, aggancio a un processo già avviato.

## Avvio con debugger

REQ-365: «Avvia con debugger» fa quello che fa «Avvia», ma l'app parte sotto il debugger `netcoredbg` incluso in Fantino (REQ-411): nel programma `System.Diagnostics.Debugger.IsAttached` vale `true` fin dall'avvio. Fantino usa solo il `netcoredbg` incluso, mai uno installato altrove.
REQ-366: in questa fase il debugger non ferma l'app su punti scelti dall'utente: non ci sono breakpoint, passo passo, stack delle chiamate né variabili. Il pannello «Avvio» mostra le righe dell'app come in REQ-354 e, in grigio, i messaggi che l'app scrive per il debugger, per esempio con `Debug.WriteLine`; i messaggi interni del debugger, come il caricamento dei moduli, non compaiono.
REQ-367: se nell'app si verifica un'eccezione non gestita, l'app si ferma nel debugger, la finestra di Fantino viene portata in primo piano e si apre il pannello «Avvio». In cima al pannello compare una barra rossa «Eccezione non gestita: <tipo>: <messaggio>», con sotto l'elenco delle chiamate e i pulsanti «Apri riga», «Continua» e «Ferma». Il testo completo, comprese le eccezioni interne, è anche nell'output.
REQ-368: nell'elenco delle chiamate di REQ-367 le righe con file e numero di riga sono collegamenti come in REQ-332. «Apri riga» apre la prima chiamata che ha un file del progetto, con la riga evidenziata in rosso finché il cursore non si sposta. «Continua» lascia proseguire l'app, che di solito termina come farebbe senza debugger; «Ferma» vale come in REQ-358.
REQ-369: se l'app si ferma nel debugger per un altro motivo, per esempio con `Debugger.Break()`, compare la stessa barra con il testo «L'app è ferma nel debugger: <motivo>» e i pulsanti «Continua» e «Ferma». Le eccezioni che l'app gestisce da sola non fermano l'app e non compaiono.
REQ-370: per un progetto .NET con `PlatformTarget` uguale a `x86`, «Avvia con debugger» è disattivato con il suggerimento «Il debugger incluso funziona solo con app a 64 bit».
REQ-371: se il debugger incluso manca, per esempio in una versione di sviluppo di Fantino, «Avvia con debugger» è disattivato con il suggerimento «Debugger non trovato: reinstalla Fantino». Se il debugger non parte o si chiude mentre l'app è avviata, l'app viene fermata, il pannello aggiunge «Il debugger si è chiuso: <motivo>» e il riquadro di avviso dice «Avvio con debugger non riuscito: <motivo>».

Fuori da questa funzione: breakpoint, passo passo, stack delle chiamate, variabili e valutazione di espressioni (fase 6), fermata sulle eccezioni gestite, debugger per .NET Framework e per app a 32 bit.

## Comandi per gli agenti: regole comuni

REQ-372: i comandi per gli agenti esistono in due forme con gli stessi nomi, parametri, effetti ed errori: dalla riga di comando, come `fantino <comando>`, e come strumenti del server MCP avviato con `fantino mcp`. Gli stessi comandi interni servono all'interfaccia e ai test automatici.
REQ-373: i comandi arrivano al Fantino aperto solo attraverso il canale locale, che accetta solo processi dello stesso utente sullo stesso computer: su Windows la named pipe rifiuta i client remoti e gli altri utenti, su Linux il socket è leggibile e scrivibile solo dall'utente. Fantino non apre porte di rete: nessuna pagina web, né in un browser né nelle anteprime di Fantino, può dare comandi.
REQ-374: prima di inviare un comando, `fantino` controlla che il canale appartenga a un Fantino dello stesso utente. Se no, non invia nulla e dice «Il canale di Fantino è occupato da un programma di un altro utente».
REQ-375: un comando va al Fantino che usa la stessa cartella dei dati, come per la finestra unica (REQ-39). Se quel Fantino è di una versione che non capisce il comando, il comando non viene eseguito, nemmeno in parte, e la risposta dice «Il Fantino aperto (versione <x>) non è compatibile con questo comando (versione <y>): chiudilo e riaprilo».
REQ-376: se Fantino non è aperto, i comandi che mostrano qualcosa (`apri`, `evidenzia`, `diff`, `percorso`, `cerca` con `--mostra`) aprono Fantino e poi vengono eseguiti; gli altri rispondono «Fantino non è aperto». Un Fantino aperto da un comando resta aperto anche quando l'agente o il terminale si chiudono.
REQ-377: il progetto di un comando è quello aperto o recente la cui cartella contiene il percorso indicato, il più interno se sono più di uno. Senza percorso vale la cartella da cui è lanciato il comando; se non appartiene a nessun progetto aperto o recente la risposta dice «<cartella> non appartiene a nessun progetto di Fantino: indica un percorso». `compila`, `avvia` e `output` valgono solo per i progetti aperti in Fantino; per gli altri la risposta dice «<progetto> non è aperto in Fantino».
REQ-378: gli agenti non modificano nulla: nessun comando crea, cambia, rinomina o elimina file del progetto, cambia il testo delle schede, fa operazioni Git, chiude schede, progetti o app, o ferma compilazioni. Fa eccezione solo la compilazione, che scrive nelle cartelle di output e salva il testo non salvato come in REQ-317.
REQ-379: ogni comando ricevuto da un agente si vede nella barra di stato, per esempio «Agente: aperto Ordini.cs:42», «Agente: compilazione avviata» o «Agente: ricerca di "Totale"».
REQ-380: i comandi si eseguono nell'ordine di arrivo, da qualsiasi agente. Se un comando trova in corso un'operazione che lo impedisce, non aspetta: risponde con un errore che la nomina, per esempio «È in corso una compilazione nel progetto Officina».
REQ-381: se Fantino sta aspettando una risposta dell'utente in una finestra di conferma, i comandi che mostrano qualcosa rispondono «Fantino sta aspettando una risposta dell'utente» e non cambiano nulla.
REQ-382: dalla riga di comando le risposte sono testo leggibile; con `--json` sono un oggetto JSON con gli stessi dati. Il codice di uscita è 0 se il comando è riuscito, 1 se non è riuscito (per esempio file non trovato o compilazione con errori), 2 se Fantino non è raggiungibile o il comando non è valido. `fantino --help` elenca i comandi e `fantino <comando> --help` ne spiega i parametri, in italiano. `fantino --versione` scrive la versione.
REQ-383: un primo argomento uguale al nome di un comando vale come comando; per aprire una cartella con quel nome si scrive il percorso con la cartella davanti, per esempio `fantino ./cerca`. Gli altri usi di `fantino <percorso>` restano come in REQ-33 - REQ-39.
REQ-384: `fantino mcp` è un server MCP che comunica con il trasporto stdio della specifica MCP, nella versione corrente al momento del blocco, con la negoziazione delle versioni prevista dalla specifica. Sull'uscita normale scrive solo messaggi MCP; eventuali diagnosi vanno sull'uscita degli errori. Gli strumenti hanno i nomi dei comandi e descrizioni e parametri in italiano.
REQ-385: se Fantino si chiude mentre il server MCP è attivo, gli strumenti rispondono come in REQ-376; quando Fantino si riapre funzionano di nuovo senza riavviare il server MCP.
REQ-386: nel menu «File» c'è «Collega un agente...», che apre una finestra con il testo «Gli agenti possono mostrare, cercare, leggere, compilare e avviare. Non modificano file e non fanno commit.», il comando da dare all'agente per collegarsi, con il percorso completo di Fantino e l'argomento `mcp`, un esempio di configurazione MCP in JSON e un pulsante «Copia» per ciascuno.

Fuori da questa funzione: accesso da un altro computer, trasporto MCP via HTTP, risorse e prompt MCP, permessi diversi per agente, registro delle azioni degli agenti salvato su disco.

## Comandi per mostrare e leggere

REQ-387: `apri <file>[:<riga>[:<colonna>]]` attiva il progetto del file, aprendolo se serve, apre il file in una scheda (REQ-81, REQ-82), porta il cursore alla riga e alla colonna indicate, con la riga al centro dell'area, e l'albero si apre sul file come in REQ-48. La finestra viene portata in primo piano come in REQ-39 e lo stato attivo va nel testo del file. Una riga oltre la fine porta all'ultima riga. Per un file che non esiste, binario o non leggibile la risposta dice il motivo, come in REQ-103 e REQ-107, e nulla cambia; per un file più grande di 10 MB vale la conferma di REQ-104.
REQ-388: `evidenzia <file> <riga>[-<riga fine>] [--nota <testo>]` fa quello che fa `apri` alla prima riga e colora lo sfondo delle righe indicate con un colore diverso da quelli della selezione e della ricerca. Con `--nota` sopra la prima riga compare un riquadro con «Agente» in grigio, il testo della nota e un pulsante ×. Mentre si scrive l'evidenziazione resta attaccata alle sue righe. Sparisce con Esc nel testo del file, con la × della nota o quando arriva un'altra evidenziazione nello stesso progetto.
REQ-389: `diff <file>` apre nella scheda del confronto (REQ-90), nella modalità scelta (REQ-232), le differenze tra l'ultimo commit e il file su disco, come in REQ-164. Con `--rif <commit o branch>` il confronto è tra quella versione e il file su disco, e la scheda si chiama «<file> (<rif>)». Se il riferimento non esiste la risposta dice «Versione <rif> non trovata»; per un file non in Git vale il motivo di REQ-269.
REQ-390: `diff <file> --proposta <file con il testo>` (o `-` per leggerlo dall'ingresso del comando; nello strumento MCP il parametro `testo`) confronta il file su disco, a sinistra, con il testo proposto dall'agente, a destra. La scheda si chiama «<file> (proposta)» e in cima ha la barra «Modifica proposta da un agente: il file non è stato cambiato». Il confronto è in sola lettura e non ha comandi per applicare la proposta. Per un file che non esiste il lato sinistro è vuoto con la scritta «File nuovo». Un testo proposto più grande di 10 MB viene rifiutato.
REQ-391: `cerca <testo> [--regex] [--maiuscole] [--parola] [--filtro <modelli>] [--fuori-indice]` cerca nel progetto come la ricerca nei file (REQ-140 - REQ-153), con le opzioni corrispondenti, e risponde con l'elenco dei risultati: file, riga, colonna e testo della riga, fino a 2.000 e poi con l'indicazione «2000+». Senza `--mostra` l'interfaccia non cambia, salvo la barra di stato (REQ-379). Con `--mostra` apre anche in Fantino la finestra di ricerca (REQ-137) con lo stesso testo, le stesse opzioni e i risultati, e porta la finestra in primo piano.
REQ-392: `stato` risponde senza cambiare nulla con: progetto attivo (nome, percorso, branch), file della scheda attiva (percorso, se ha testo non salvato), posizione del cursore (riga e colonna), le selezioni con inizio, fine e testo di ciascuna, le schede dei file aperte nel progetto attivo e, se c'è, il percorso a tappe con la tappa corrente. Senza una scheda attiva lo dice.
REQ-393: `leggi <file> [--da <riga>] [--a <riga>]` risponde con il testo del file come lo vede l'utente: se il file è aperto in una scheda, il testo della scheda anche se non salvato, con l'indicazione «testo non salvato»; altrimenti il contenuto su disco. Valgono solo i file dei progetti aperti o recenti; per gli altri la risposta dice «Il file non appartiene a un progetto di Fantino». Un file binario viene rifiutato come in REQ-103; un file più grande di 10 MB si legge solo con `--da` e `--a`.

Fuori da questa funzione: applicare una proposta, evidenziare più gruppi di righe con un solo comando, aprire file fuori dai progetti, ricerca per nome dei file da parte degli agenti.

## Percorso a tappe

REQ-394: `percorso <file JSON>` (o `-` per leggerlo dall'ingresso del comando; nello strumento MCP i parametri `titolo` e `tappe`) riceve un titolo e da 1 a 200 tappe, ognuna con file, riga, riga di fine facoltativa e nota. Tutti i file devono appartenere allo stesso progetto. Se una tappa non è valida la risposta indica il numero della tappa e il motivo, e non si mostra nulla.
REQ-395: un percorso valido attiva il suo progetto, porta la finestra in primo piano e mostra sopra il contenuto dei file, sotto le schede dei file, la barra del percorso: a sinistra «Percorso: <titolo>» e «Tappa <n> di <N>», a destra i pulsanti «Indietro» (Ctrl+Alt+freccia su), «Avanti» (Ctrl+Alt+freccia giù), «Elenco» e ×. Sotto, la nota della tappa corrente come testo semplice, fino a 6 righe e poi con lo scorrimento. Il percorso parte dalla prima tappa.
REQ-396: andando a una tappa il file si apre alla riga come con `apri` e le righe della tappa sono evidenziate come in REQ-388, senza il riquadro della nota. «Indietro» è disattivato sulla prima tappa e «Avanti» sull'ultima. «Elenco» apre l'elenco delle tappe, con numero, file e riga e la prima riga della nota, con la tappa corrente segnata; un clic o Invio porta a quella tappa.
REQ-397: se il file di una tappa non esiste, la barra mostra la nota con la scritta «File non trovato: <percorso>» e «Avanti» e «Indietro» funzionano. Una riga oltre la fine del file porta all'ultima riga. Le righe sono quelle indicate dall'agente: se il file è cambiato prima di aprire la tappa, la tappa può non corrispondere più.
REQ-398: il percorso resta mentre si lavora: si possono aprire altri file e cambiare progetto; tornando al progetto la barra è ancora lì, sulla stessa tappa. Un nuovo percorso nello stesso progetto sostituisce il precedente. La × lo chiude; chiudendo il progetto o Fantino il percorso si dimentica. Le scorciatoie di REQ-395 non hanno effetto se il progetto attivo non ha un percorso.

Fuori da questa funzione: più percorsi aperti nello stesso progetto, percorsi salvati su disco, tappe in più progetti, note con formattazione.

## Compilare e avviare dagli agenti

REQ-399: `compila [<percorso>]` fa quello che fa «Compila» (REQ-333 - REQ-340) nel progetto indicato, senza cambiare il progetto attivo; l'output si vede in Fantino con «chiesta da un agente». Il comando aspetta la fine e risponde con l'esito, la durata, tutti gli errori e i primi 200 avvisi, con il totale, ognuno con file, riga, colonna, codice, messaggio e progetto .NET.
REQ-400: prima di compilare, se un programma della cartella di output di un progetto .NET da compilare è in esecuzione, che sia un'app avviata da Fantino o un programma aperto fuori da Fantino, `compila` e `avvia` non fanno nulla e rispondono «<programma> è aperto (PID <n>): chiudilo e riprova». Fantino non chiude quel programma e non chiede nulla all'utente.
REQ-401: `avvia [<percorso>] [--configurazione <nome>] [--debugger]` compila e avvia come «Avvia» o «Avvia con debugger» la configurazione indicata o, senza `--configurazione`, quella scelta nel progetto. Il comando risponde quando l'app è partita, con il PID, oppure quando la compilazione o l'avvio non riescono, con gli errori come in REQ-399; non aspetta la fine dell'app. Se nel progetto c'è già un'app avviata vale REQ-400. Se la configurazione non esiste la risposta elenca quelle disponibili.
REQ-402: se la configurazione ha variabili con «Chiedi a ogni avvio», la finestra di REQ-351 compare all'utente in Fantino, portato in primo piano, e il comando aspetta la sua risposta; con «Annulla» il comando risponde «Avvio annullato dall'utente». Gli agenti non possono dare quei valori né cambiare argomenti, cartella di lavoro o variabili della configurazione.
REQ-403: `output [<percorso>] [--compilazione] [--righe <N>]` risponde con le ultime righe del pannello «Avvio» o, con `--compilazione`, del pannello «Compilazione», 200 se non indicato e al massimo 5.000, e con lo stato: in corso, terminata con il codice, fermata, ferma per un'eccezione non gestita con il suo testo. Non cambia nulla nell'interfaccia.
REQ-404: se l'utente ferma con «Ferma» una compilazione o un avvio chiesti da un agente, il comando risponde «Fermato dall'utente». Se l'agente interrompe la richiesta prima della risposta, l'operazione continua in Fantino e l'utente la può fermare.

Fuori da questa funzione: agenti che fermano app o compilazioni, anche se avviate da loro; argomenti o variabili dati dall'agente; avvio di più configurazioni; attesa della fine dell'app.

## Installazione e pacchetti

REQ-405: per Windows c'è un programma di installazione `Fantino_<versione>_x64-setup.exe` che installa Fantino per l'utente corrente senza diritti di amministratore, con un collegamento nel menu Start; Fantino si disinstalla dalle impostazioni di Windows. Se WebView2 manca, il programma di installazione lo scarica e lo installa; se non riesce, si ferma e dice il motivo. I programmi che mancano, WebView2 e Git (REQ-409), si vedono prima di installare, nelle opzioni e nel riepilogo, durante lo scaricamento con l'avanzamento, e alla fine; si installano solo per l'utente corrente. Fantino compare in «Apri con» di Esplora file sui file `.sln` e `.slnx`, senza cambiare il programma predefinito; la disinstallazione lo toglie.
REQ-406: dopo l'installazione su Windows il comando `fantino` funziona in un terminale aperto dopo l'installazione, perché la cartella di Fantino è aggiunta al PATH dell'utente; la disinstallazione la toglie.
REQ-407: per Linux ci sono i pacchetti `.deb` e `.rpm` per x86_64, con le dipendenze dichiarate, tra cui WebKitGTK 4.1. Installano il comando `fantino` in `/usr/bin` e una voce nel menu delle applicazioni con l'icona di Fantino.
REQ-408: installando una versione nuova sopra una vecchia restano progetti recenti, schede, configurazioni e ogni altro dato dell'utente. Su Windows, se Fantino è aperto, il programma di installazione e la disinstallazione chiedono di chiuderlo e non lo chiudono mai da soli; in modalità silenziosa si fermano senza cambiare nulla. La disinstallazione lascia i dati dell'utente nella cartella dei dati di Fantino.
REQ-409: Fantino non include il .NET SDK né Git e usa quelli installati. Su Windows, se Git manca, il programma di installazione propone di scaricarne e installarne l'ultima versione stabile, cercata al momento su GitHub, o una versione di riserva se la ricerca non riesce: è una scelta già attiva che si può togliere; se non riesce, avvisa e installa comunque Fantino. Disinstallando Fantino, Git e WebView2 restano. Dopo l'installazione se manca Git valgono REQ-167 e REQ-200, se manca il .NET SDK vale REQ-312.
REQ-410: i pacchetti non sono firmati. La guida spiega l'avviso di Windows per i programmi non riconosciuti e come proseguire. Fantino si collega a Internet solo per cercare e scaricare gli aggiornamenti (REQ-421), e anche questo si può disattivare (REQ-420).
REQ-411: i pacchetti includono `netcoredbg` della versione indicata nel repository di Fantino, nella sua cartella, e il programma lo trova senza impostazioni. Includono anche il file della licenza di Fantino e un file con le licenze di `netcoredbg` e dei componenti che contiene.
REQ-412: su un PC Windows appena installato e su un Ubuntu appena installato, con il solo .NET SDK e Git, dopo aver installato Fantino dal suo pacchetto e aperto una soluzione reale, «Avvia con debugger» avvia l'app con `Debugger.IsAttached` uguale a `true`, senza installare altro.

Fuori da questa funzione: firma del codice, Microsoft Store, MSI, AppImage, Flatpak, Snap, Mac, processori ARM, installazione per tutti gli utenti del computer.

## Impostazioni e aggiornamenti

REQ-419: nel menu «File» ci sono «Impostazioni...» (Ctrl+Alt+S, come in Rider) e «Cerca aggiornamenti». «Impostazioni...» apre la finestra «Impostazioni», con a sinistra l'elenco delle sezioni e a destra le scelte della sezione; per ora c'è solo la sezione «Aggiornamenti». Ogni scelta vale subito, per tutti i progetti, e resta riaprendo Fantino, anche dopo un aggiornamento. Esc o «Chiudi» chiudono la finestra.
REQ-420: la sezione «Aggiornamenti» mostra la versione installata, quando si è controllato l'ultima volta e il pulsante «Cerca ora», con tre scelte. «Controlla gli aggiornamenti»: «Ogni 24 ore», scelta iniziale, «A ogni avvio», «Ogni settimana» o «Solo a mano». «Canale»: «Stabile», solo le versioni senza suffisso, o «Alpha», anche le alpha; la scelta iniziale è il canale della versione installata. «Quando c'è una versione nuova»: «Avvisa e chiedi», scelta iniziale, «Scarica e chiedi prima di installare» o «Scarica e installa alla chiusura di Fantino».
REQ-421: il controllo avviene in secondo piano, dopo che la finestra è utilizzabile (REQ-174), e chiede solo l'elenco delle release del repository di Fantino su GitHub, senza mandare altri dati. Una versione è nuova se è più recente di quella installata secondo le regole delle versioni (`0.0.2` viene dopo `0.0.2-alpha.3`, che viene dopo `0.0.2-alpha.2`) e appartiene al canale scelto; una versione stabile più recente si propone anche nel canale «Alpha». Senza connessione, o se GitHub non risponde, il controllo automatico non dice nulla e riprova al giro successivo; «Cerca ora» e «Cerca aggiornamenti» dicono l'esito: «Fantino è aggiornato», la versione nuova o «Impossibile controllare: <motivo>».
REQ-422: quando c'è una versione nuova compare un'icona discreta a destra nella riga in alto, prima dei pulsanti della finestra, con il suggerimento «Fantino <versione> disponibile»; nient'altro interrompe il lavoro. Un clic apre un riquadro con versione, data, note della release mostrate come l'anteprima Markdown (REQ-122) e i pulsanti «Installa e riavvia», «Più tardi», che nasconde l'icona fino al prossimo avvio, e «Salta questa versione», che non la propone più. Con «Scarica e chiedi prima di installare» l'icona compare a download finito; con «Scarica e installa alla chiusura di Fantino» l'icona dice «Fantino <versione> si installerà alla chiusura».
REQ-423: per la versione installata con il programma di installazione di Windows (REQ-405) «Installa e riavvia» scarica il pacchetto mostrando l'avanzamento nel riquadro, ne controlla la firma di REQ-424, poi chiude Fantino passando dalle stesse conferme della chiusura della finestra (REQ-31, REQ-201, REQ-319), installa senza diritti di amministratore e riapre Fantino con i progetti e le schede di prima. Se il download o il controllo della firma non riescono, il riquadro dice il motivo e nulla cambia. Con «Scarica e installa alla chiusura di Fantino» l'installazione avviene alla chiusura, senza riaprire Fantino. Per la versione portatile e per i pacchetti di Linux Fantino non installa nulla: l'icona e il riquadro compaiono lo stesso, con «Apri la pagina della release» al posto di «Installa e riavvia».
REQ-424: la versione scritta nel programma è quella completa della release, per esempio `0.0.2-alpha.3`, la stessa del nome dei pacchetti e del tag. Ogni release pubblica anche il file che descrive l'aggiornamento e la firma del programma di installazione di Windows, fatta con una chiave di aggiornamento tenuta nei segreti del repository e mai nel codice; senza la chiave la release non si pubblica. Fantino installa solo pacchetti con una firma valida per la sua chiave pubblica.

## Prestazioni

Le misure si fanno sul progetto di riferimento della fase 1.

REQ-413: durante una compilazione dell'intera soluzione e con un'app avviata che scrive di continuo, digitazione, scorrimento dell'albero e del testo e cambio di progetto rispondono come senza.
REQ-414: con un'app che scrive 100.000 righe in meno di 10 secondi le righe compaiono nel pannello entro 1 secondo da quando sono scritte, l'interfaccia resta utilizzabile e lo scorrimento del pannello è continuo.
REQ-415: con 5.000 avvisi di compilazione l'elenco scorre senza scatti e i pulsanti «Errori» e «Avvisi» lo aggiornano entro 0,5 secondi.
REQ-416: una compilazione partita da Fantino non dura più del 10% in più della stessa compilazione lanciata da un terminale.
REQ-417: dopo le attività di REQ-299 e in più tre compilazioni dell'intera soluzione, un avvio con debugger che scrive 100.000 righe e un percorso a tappe di 50 tappe, la memoria di Fantino misurata come in REQ-173 resta sotto i 200 MB, con l'obiettivo dei 150 MB. Nella misura non si contano l'app avviata, il debugger e i processi del .NET SDK.
REQ-418: con Fantino aperto, `fantino apri` mostra il file entro 0,5 secondi dal lancio del comando. Il tempo di avvio di REQ-174 non cambia: le configurazioni si leggono dopo che la finestra è utilizzabile.

## Requisiti delle fasi 1 e 2 che cambiano

| Requisito | Cosa cambia |
|---|---|
| REQ-4 | La riga in alto ha a destra la barra di esecuzione (REQ-321); i pannelli in basso comprendono «Compilazione» e «Avvio» (REQ-326). |
| REQ-7 | Nuove scorciatoie di Rider: Ctrl+F9 (REQ-321), Maiusc+F10, Maiusc+F9, Ctrl+F2, Alt+Maiusc+F10, Alt+Maiusc+F9 (REQ-324), Alt+4 (REQ-327), Ctrl+Alt+freccia su e giù con un percorso a tappe (REQ-395), Ctrl+F nei pannelli di output (REQ-329). Alt+5 resta senza effetto fino alla fase 6. |
| REQ-8 | Restano solo di Windows MSBuild per i progetti classici (REQ-314), la cartella di WebView2 (REQ-356), l'avvio delle app per Windows e per .NET Framework (REQ-363, REQ-364) e il programma di installazione (REQ-405). |
| REQ-10, REQ-14 | Il clic destro nei pannelli di output apre il menu di REQ-329; Maiusc+F10 non apre menu (REQ-325). |
| REQ-21, REQ-22 | La scheda del progetto mostra il segno di compilazione o di app avviata (REQ-318). |
| REQ-26, REQ-27, REQ-31, REQ-32, REQ-201 | Con una compilazione in corso o un'app avviata la chiusura passa prima dalla conferma di REQ-319. |
| REQ-33, REQ-34 | Il primo argomento può essere un comando per gli agenti (REQ-382, REQ-383). |
| REQ-39 | Il canale locale porta anche i comandi degli agenti (REQ-373); i comandi che mostrano qualcosa portano la finestra in primo piano (REQ-387). |
| REQ-48 | Aprono il file con l'albero sul file anche l'elenco degli errori, i collegamenti nell'output, i comandi degli agenti e le tappe (REQ-332, REQ-337, REQ-387, REQ-396). |
| REQ-72, REQ-260 | In fondo alla striscia, sopra «Git (Alt+9)», si aggiungono «Compilazione» e «Avvio (Alt+4)»; il pannello Git condivide lo spazio in basso con gli altri due (REQ-326). |
| REQ-261 | Altezza e stato aperto o chiuso valgono per tutti i pannelli in basso (REQ-326). |
| REQ-90 | La scheda del confronto mostra anche i confronti chiesti dagli agenti, con i nomi «<file> (<rif>)» e «<file> (proposta)» (REQ-389, REQ-390). |
| REQ-7, REQ-180 | Ctrl+Alt+S apre le impostazioni; il menu «File» ha «Impostazioni...» e «Cerca aggiornamenti» (REQ-419). |
| REQ-2 | Nella riga in alto, prima dei pulsanti della finestra, può comparire l'icona degli aggiornamenti (REQ-422). |
| REQ-173, REQ-299 | La misura della memoria comprende anche le attività di REQ-417, senza contare app avviata, debugger e processi del .NET SDK. |
| REQ-180, REQ-302 | La barra dei menu ha il menu «Esegui» dopo «Git» (REQ-325); «File» ha «Collega un agente...» (REQ-386); «Visualizza» ha «Compilazione» e «Avvio» (Alt+4). |

## Scelte fatte, da rivedere

Chi ha chiesto il lavoro non era disponibile: queste scelte sono state fatte da sole, cercando la soluzione più
semplice, più sicura e più vicina a Rider.

| N. | Scelta | Alternativa | Motivo |
|---|---|---|---|
| 1 | Nessuna porta di rete: MCP solo con il trasporto stdio, attraverso `fantino mcp`, che passa dal canale della finestra unica (REQ-373, REQ-384). | Server MCP con trasporto HTTP su localhost. | Niente porte occupate, nessun rischio da pagine web (la specifica MCP chiede di difendere il trasporto HTTP dal DNS rebinding) e la protezione per utente esiste già. |
| 2 | Comandi e strumenti MCP con nomi italiani (`apri`, `evidenzia`, `diff`, `cerca`, `stato`, `leggi`, `percorso`, `compila`, `avvia`, `output`). | Nomi inglesi. | Tutti i testi di Fantino sono in italiano; gli agenti leggono nomi e descrizioni degli strumenti. |
| 3 | I comandi che mostrano qualcosa portano Fantino in primo piano e lo aprono se è chiuso; gli altri chiedono Fantino aperto (REQ-376, REQ-387). | Mai in primo piano, solo un avviso. | Lo scopo è mostrare qualcosa all'utente, come fa `code -g` con VS Code. |
| 4 | `compila` e `avvia` degli agenti solo sui progetti già aperti e senza cambiare il progetto attivo (REQ-377, REQ-399). | Aprire il progetto se serve. | Non disturbare chi sta lavorando su un altro progetto. |
| 5 | Gli agenti non fermano app né compilazioni, nemmeno le proprie, e non danno i valori «Chiedi a ogni avvio» (REQ-378, REQ-402). | Permettere di fermare ciò che hanno avviato loro. | Il piano dice che l'agente non chiude l'app; il valore da chiedere a ogni avvio deve sceglierlo l'utente. |
| 6 | Configurazioni salvate nei dati di Fantino, fuori dal repository (REQ-350). | File condivisi nel repository, come `.run/` di Rider. | Fantino non cambia il repository e gli agenti non modificano file. |
| 7 | Configurazioni automatiche in sola lettura, con «Duplica» (REQ-347). | Modificarle direttamente, come Rider. | Una sola fonte per ogni configurazione: chi cambia `launchSettings.json` vede subito il cambiamento. |
| 8 | Solo profili `Project` di `launchSettings.json` (REQ-342). | Anche IIS Express ed Executable. | Sono gli unici che `dotnet run` usa e funzionano anche su Linux. |
| 9 | Cartella di lavoro predefinita: la cartella del progetto .NET (REQ-346). | La cartella di output. | Come `dotnet run` e Visual Studio: le app web trovano `appsettings.json` e `wwwroot`. |
| 10 | Sempre configurazione Debug (REQ-333). | Scelta tra Debug e Release. | Il piano chiede compilazione e avvio per il lavoro quotidiano; il debugger serve in Debug. |
| 11 | «Compila» compila la soluzione, «Avvia» solo il progetto da avviare e le sue dipendenze (REQ-333, REQ-353). | Compilare sempre tutta la soluzione. | Come Rider, e l'avvio è più veloce. |
| 12 | Conferma prima di fermare l'app per compilare o riavviare (REQ-341, REQ-361). | Fermarla senza chiedere. | Come «Stop and Rerun» di Rider: non si perde per sbaglio lo stato dell'app. Il piano chiede di chiudere solo l'app avviata da Fantino, e così avviene. |
| 13 | «Ferma» termina subito l'app e i suoi processi (REQ-358). | Chiusura gentile prima della terminazione. | Come Rider, uguale su Windows e Linux, più semplice. |
| 14 | L'app non riceve input dalla console (REQ-357). | Casella di input nel pannello «Avvio». | Leggerezza; da verificare se `netcoredbg` lo permette prima di aggiungerlo. |
| 15 | Output limitato alle ultime 50.000 righe per pannello e progetto (REQ-330). | Nessun limite, o il limite di Rider di circa 1 MB. | Tenere la memoria sotto i 200 MB anche con output enormi. |
| 16 | Un clic singolo su un errore apre il file (REQ-337). | Doppio clic, come nell'albero. | Il piano chiede errori «cliccabili»; è lo stesso comportamento della vista Modifiche. |
| 17 | Progetti classici su Windows compilati con MSBuild di Visual Studio o Build Tools trovato con `vswhere` (REQ-314). | Sempre `dotnet build`. | `dotnet build` non compila molti progetti .NET Framework, per esempio i progetti web classici; Rider fa la stessa scelta. |
| 18 | Progetti eseguibili riconosciuti leggendo il file di progetto, senza valutare MSBuild (definizione nell'introduzione). | Chiedere le proprietà a MSBuild. | Veloce e senza processi esterni; se `OutputType` sta in un file importato si crea una configurazione a mano. |
| 19 | Valori «Chiedi a ogni avvio» chiesti prima della compilazione, mai salvati e mai mostrati (REQ-351, REQ-352). | Chiederli dopo la compilazione. | L'utente risponde subito e non aspetta la compilazione per poi annullare. |
| 20 | Cartella di WebView2 per progetto .NET nei dati di Fantino, la stessa a ogni avvio (REQ-356). | Una cartella nuova a ogni avvio. | Accessi e impostazioni dell'app restano tra un avvio e l'altro; sotto `dotnet` WebView2 proverebbe a scrivere vicino a `dotnet.exe`. |
| 21 | Un'eccezione non gestita porta Fantino in primo piano (REQ-367). | Solo un segno sulla scheda. | L'app è ferma e senza Fantino non si capisce perché; Rider fa lo stesso. |
| 22 | Percorso a tappe con Ctrl+Alt+freccia giù e su (REQ-395). | Tasti funzione. | In Rider sono «Next Occurrence» e «Previous Occurrence», un significato vicino. Su alcuni desktop Linux spostano tra le aree di lavoro: la guida lo dirà, come per Ctrl+F4. |
| 23 | Nessuna scorciatoia per il pannello «Compilazione»; Alt+5 libero fino alla fase 6. | Ctrl+W, A di Rider. | Ctrl+W chiude la scheda del file (REQ-7); Alt+5 sarà il pannello del debugger. |
| 24 | Un solo menu «Esegui» (REQ-325). | Menu «Build» e «Run» separati come in Rider. | Le voci sono poche. |
| 25 | Windows: programma di installazione Inno Setup per l'utente, senza amministratore; Linux: `.deb` e `.rpm`; solo x86_64 (REQ-405 - REQ-407). | NSIS, MSI, AppImage, Flatpak, ARM. | Meno pacchetti da provare; Inno Setup installa senza amministratore e riusa la cartella già installata; AppImage porta con sé le librerie e pesa molto di più. |
| 26 | `fantino` aggiunto al PATH dell'utente su Windows (REQ-406). | Lasciarlo all'utente. | Senza PATH i comandi per gli agenti non sono pronti dopo l'installazione. |
| 27 | Messaggi di compilazione nella lingua del .NET SDK installato; Fantino riconosce solo le parti fisse (REQ-336). | Forzare l'inglese. | Chi usa l'SDK in italiano legge gli errori in italiano; le parole `error` e `warning` e i codici restano in inglese. |

## Divisione in blocchi

Ogni blocco si può usare da solo e si prova su Windows e Linux prima del successivo. Insieme ai requisiti nuovi, ogni
blocco aggiorna nei documenti delle fasi 1 e 2 i requisiti che tocca.

| Blocco | Contenuto | Requisiti |
|---|---|---|
| 1. Compilare | Regole comuni, barra con «Compila» e «Ferma», menu «Esegui» con «Compila», pannello «Compilazione», elenco degli errori cliccabile, SDK mancante, progetti classici, file bloccati. | REQ-310 - REQ-317, REQ-318 - REQ-320 (per la compilazione), REQ-321 e REQ-325 (per «Compila» e «Ferma»), REQ-326 - REQ-340, REQ-413, REQ-415, REQ-416; fasi 1 e 2: REQ-4, REQ-7 (Ctrl+F9, Ctrl+F2, Ctrl+F), REQ-10, REQ-14, REQ-21, REQ-26, REQ-27, REQ-31, REQ-32, REQ-48, REQ-72, REQ-180, REQ-201, REQ-260, REQ-261, REQ-302 |
| 2. Avviare | Configurazioni automatiche e mie, `launchSettings.json`, valori da chiedere a ogni avvio, «Avvia» e «Ferma», pannello «Avvio», browser per le app web, cartella di WebView2, app per Windows e .NET Framework. | REQ-318 - REQ-320 (per l'app), REQ-321 - REQ-325, REQ-341 - REQ-364, REQ-414; fasi 1 e 2: REQ-7 (Maiusc+F10, Alt+Maiusc+F10, Alt+4), REQ-8, REQ-22 |
| 3. Debugger attaccato | Avvio sotto `netcoredbg`, messaggi per il debugger, eccezioni non gestite, `Debugger.Break()`, casi non supportati. | REQ-365 - REQ-371; fase 1: REQ-7 (Maiusc+F9, Alt+Maiusc+F9) |
| 4. Agenti: mostrare e leggere | Comandi dalla riga di comando e server MCP sul canale locale, `apri`, `evidenzia`, `diff`, `cerca`, `stato`, `leggi`, percorso a tappe, «Collega un agente...». | REQ-372 - REQ-398, REQ-418; fasi 1 e 2: REQ-7 (Ctrl+Alt+frecce), REQ-33, REQ-34, REQ-39, REQ-48, REQ-90, REQ-180 |
| 5. Agenti: compilare e avviare | `compila`, `avvia`, `output`, app già aperta, valori chiesti all'utente. | REQ-399 - REQ-404 |
| 6. Installazione | Programma di installazione per Windows, pacchetti per Linux, `netcoredbg` incluso con le licenze, PATH, prova su PC appena installati, misura finale della memoria. | REQ-405 - REQ-412, REQ-417, REQ-419 - REQ-424 (impostazioni e aggiornamenti); fasi 1 e 2: REQ-173, REQ-299 |

L'ordine segue le dipendenze: l'avvio usa la compilazione, il debugger usa l'avvio, i comandi `compila` e `avvia`
usano i blocchi 1 - 4, e l'installazione chiude la fase con la prova di REQ-412. Il blocco 4 non dipende dai primi tre
e si può anticipare se serve prima agli agenti. La parte più delicata del blocco 3 è la barra dell'eccezione non
gestita, che va provata subito con un'app reale perché dipende da come `netcoredbg` riporta l'eccezione.

## Fuori da questa fase

NuGet (fase 4); navigazione nel codice (fase 5); breakpoint, passo passo, stack, variabili e valutazione di espressioni
(fase 6). Per compilazione e avvio restano fuori: ricompila e pulisci, Release e piattaforme, più app o più
configurazioni insieme, input alla console dell'app, hot reload e `dotnet watch`, Docker, IIS Express e WSL, app Blazor
WebAssembly autonome, aggancio a un processo, errori mostrati nel testo dei file. Per gli agenti restano fuori: modifiche
ai file, applicazione delle proposte, operazioni Git, arresto di app e compilazioni, accesso da altri computer, MCP via
HTTP, risorse e prompt MCP, permessi per agente. Per l'installazione restano fuori: firma del codice, installazione automatica degli aggiornamenti per la versione
portatile e per Linux, MSI, AppImage, Flatpak, Snap, Mac e ARM. Restano sempre esclusi refactoring, completamento semantico, analisi in tempo reale,
designer WinForms, database, plugin, test runner, navigazione nei sorgenti dei pacchetti NuGet.

## Registro delle modifiche

| Data | Requisiti | Cosa cambia | Perché |
|---|---|---|---|
| 2026-12-18 | REQ-325 | La posizione del menu «Vai» è definita da REQ-578. | Navigazione C# della fase 5. |
| 2026-12-17 | REQ-405, REQ-408, REQ-409 | Programmi mancanti mostrati e installati per l'utente corrente, Git compreso; Fantino aperto non viene mai chiuso da solo | Richiesta dell'utente |
| 2026-12-17 | Scelta 25 | Programma di installazione di Windows fatto con Inno Setup, al posto di NSIS | Richiesta dell'utente |
| 2026-12-16 | REQ-310 - REQ-418 | Prima stesura dei requisiti della fase 3: compilazione, configurazioni e avvio, debugger attaccato, comandi per gli agenti da riga di comando e MCP, percorso a tappe, installazione; elenco dei requisiti delle fasi 1 e 2 che cambiano e delle scelte fatte da rivedere | Avvio della fase 3 del piano |
| 2026-12-17 | Cambiato REQ-410; aggiunti REQ-419 - REQ-424 | Finestra delle impostazioni e aggiornamenti: controllo, canale, avviso discreto e installazione scelti dall'utente; versione completa e firma degli aggiornamenti nella pipeline | Richiesta dell'utente |
| 2026-12-17 | REQ-405 | Fantino in «Apri con» sulle soluzioni | Richiesta dell'utente |
| 2026-12-18 | REQ-310 - REQ-317, REQ-326 - REQ-340, REQ-413, REQ-415, REQ-416; REQ-318 - REQ-321 e REQ-325 per la sola compilazione | Realizzati compilazione, «Compila», «Ferma», pannello «Compilazione» e menu «Esegui»; selettore, configurazioni, avvio e pannello «Avvio» restano ai blocchi successivi. Letture scelte: senza configurazioni, in una cartella senza soluzione si compila l'unico progetto .NET e con più progetti «Compila» è disattivato con «La cartella contiene più progetti .NET: crea una configurazione»; l'SDK e il `global.json` si controllano con `dotnet --version` nella cartella di ciò che si compila; MSBuild dei progetti classici riceve `-restore -p:RestorePackagesConfig=true -p:Configuration=Debug -m`; lo stesso errore riportato da più progetti o più framework compare una volta sola; un errore su un file fuori dal progetto resta nell'elenco ma non apre il file e la barra di stato lo dice; nell'elenco le frecce scelgono soltanto la riga e Invio la apre; il pannello si apre da solo solo se la compilazione è del progetto attivo; l'esito di un progetto non attivo ha in barra di stato il prefisso «<progetto> - »; «1 errore», «1 avviso» al singolare; icona e voce «Compilazione» ci sono in ogni progetto, anche senza .NET; REQ-416 è misurato su progetti di prova, non sul progetto di riferimento | Fase 3, blocco 1 «Compilare» |
