# SRS · Fantino - Fase 6 "Breakpoint"

Questo documento dice cosa deve fare Fantino alla fine della fase 6. La fase è conclusa quando, in un'app reale avviata
con «Avvia con debugger» (fase 3), un breakpoint in un metodo C# o in un componente Razor ferma l'app, si leggono stack,
thread, variabili ed espressioni, si va avanti passo passo e si riprende o si ferma l'app, senza aprire Rider; e quando i
breakpoint restano al loro posto mentre si scrive o un agente cambia i file.

I requisiti delle fasi 1 - 5 restano validi ([srs.md](srs.md), [srs-fase2.md](srs-fase2.md), [srs-fase3.md](srs-fase3.md),
[srs-fase4.md](srs-fase4.md), [srs-fase5.md](srs-fase5.md)). Quelli che cambiano sono elencati in «Requisiti delle fasi
precedenti che cambiano»; il loro testo si aggiorna nel documento della fase quando il blocco che li tocca viene fatto.
Questa fase continua il debugger attaccato della fase 3 (REQ-365 - REQ-371).

Parole usate, oltre a quelle delle fasi precedenti:
- **Debugger**: il `netcoredbg` incluso in Fantino (REQ-365, REQ-411), con cui Fantino parla con il protocollo DAP
  (Debug Adapter Protocol).
- **Sessione di debug**: il tempo in cui un'app avviata con «Avvia con debugger» è sotto il debugger, dall'avvio alla
  fine dell'app.
- **Breakpoint**: un segno su una riga di un file C# o Razor dove l'app si ferma. Può essere **attivo** o
  **disattivato** e avere una **condizione**, un'espressione C# che deve essere vera perché l'app si fermi.
- **Breakpoint legato**: un breakpoint che il debugger ha collegato a codice dell'app in esecuzione. **In attesa**: non
  ancora collegato, per esempio perché il codice non è ancora caricato.
- **App ferma**: l'app con tutti i suoi thread fermi nel debugger, per un breakpoint, un passo, una pausa o un'eccezione.
- **Thread**: un filo di esecuzione dell'app. **Thread corrente**: quello che ha causato la fermata, o quello scelto.
- **Stack**: l'elenco delle chiamate del thread scelto, dalla più recente. **Frame**: una riga dello stack.
  **Frame scelto**: quello di cui si vedono variabili ed espressioni.
- **Codice esterno**: i frame senza un file del progetto, per esempio di .NET o dei pacchetti.
- **Punto di esecuzione**: la riga in cui il thread corrente è fermo.
- **Testo compilato**: il contenuto di un file nel momento della compilazione che precede l'avvio con debugger.
- **Espressione osservata**: un'espressione C# scelta dall'utente che Fantino valuta a ogni fermata.
- **Pannello Debug**: il pannello in basso descritto in REQ-648.

## Regole comuni

REQ-610: i breakpoint si mettono nei file C# (`.cs`) e Razor (`.razor`, `.cshtml`) di qualsiasi progetto con .NET. Negli altri file la colonna dei breakpoint non compare e Ctrl+F8 dice nella barra di stato «I breakpoint valgono solo nei file C# e Razor».
REQ-611: i breakpoint esistono anche senza sessione di debug: si mettono, si tolgono e si cambiano in ogni momento. Valgono solo per le app avviate con «Avvia con debugger», anche se avviate da un agente (REQ-401); «Avvia» li ignora.
REQ-612: Fantino usa del debugger solo le funzioni del protocollo DAP elencate in «Fatti verificati». Le funzioni che il debugger non offre non compaiono nell'interfaccia (vedi «Fuori da questa fase»).
REQ-613: ogni progetto ha la sua sessione di debug, come la sua app avviata (REQ-315). Il pannello Debug, i comandi di questa fase e il punto di esecuzione riguardano il progetto attivo; cambiando progetto la sessione dell'altro continua, ferma o in esecuzione.
REQ-614: mentre l'app è ferma l'interfaccia resta utilizzabile come in REQ-316: si scrive, si cerca, si naviga (fase 5), si fanno operazioni Git e si cambia progetto.
REQ-615: gli agenti non mettono né tolgono breakpoint e non comandano il debugger, come in REQ-378. Il comando `output` dice anche se l'app è ferma nel debugger (REQ-403).
REQ-616: Fantino manda al debugger i percorsi dei file come percorsi assoluti nella forma del sistema: su Windows con la lettera del disco e `\`, su Linux con `/`.

Fuori da questa funzione: breakpoint in file JavaScript, TypeScript o di altri linguaggi; breakpoint nelle app avviate senza debugger o fuori da Fantino; aggancio a un processo già avviato; comandi del debugger per gli agenti.

## Breakpoint nel margine

REQ-617: nei file C# e Razor, tra la colonna del blame (REQ-130) e i numeri di riga, c'è la colonna dei breakpoint, larga quanto un cerchio. Un clic nella colonna o sul numero di una riga mette un breakpoint attivo su quella riga, o lo toglie se c'è già. Ctrl+F8 fa lo stesso sulla riga del cursore; con più cursori, sulla riga del cursore principale. C'è al massimo un breakpoint per riga.
REQ-618: i breakpoint si disegnano nella colonna con questi segni, con il suggerimento che dice lo stato e, se c'è, la condizione:
- cerchio rosso pieno: attivo; durante la sessione, legato, con un piccolo segno di spunta;
- cerchio rosso vuoto: disattivato;
- cerchio rosso con «?»: con una condizione;
- cerchio grigio: in attesa durante la sessione, con il motivo nel suggerimento (REQ-628);
- cerchio grigio barrato: tutti i breakpoint del progetto sono disattivati con «Disattiva tutti i breakpoint» (REQ-623);
- cerchio con «!» giallo: la condizione non si è potuta valutare (REQ-622) o la riga è cambiata (REQ-626).
REQ-619: il clic destro su un breakpoint apre accanto al cerchio il riquadro del breakpoint, con il file e la riga, la casella «Attivo», il campo «Condizione» e i pulsanti «Rimuovi» e «Tutti i breakpoint...», che apre la scheda «Breakpoint» del pannello Debug (REQ-650). Invio o un clic fuori chiudono il riquadro salvando; Esc lo chiude senza salvare. Il clic destro nella colonna senza breakpoint apre il menu di REQ-13, con in più «Aggiungi breakpoint» (Ctrl+F8).
REQ-620: la condizione è un'espressione C# che il debugger valuta ogni volta che l'esecuzione arriva alla riga; l'app si ferma solo se vale `true`. Il campo accetta una sola riga. Una condizione vuota vale come nessuna condizione. Fantino non controlla la condizione prima della sessione.
REQ-621: Ctrl+Shift+F8 apre la scheda «Breakpoint» del pannello Debug, anche senza sessione.
REQ-622: se il debugger non riesce a valutare una condizione, l'app si ferma lo stesso su quella riga, come fa il debugger; il pannello Debug mostra in cima la barra gialla «Condizione non valutabile: <condizione>: <errore del debugger>» e il breakpoint prende il segno «!» fino alla fine della sessione o a un cambio della condizione.
REQ-623: «Disattiva tutti i breakpoint», nella barra del pannello Debug e nel menu «Esegui», è una casella: accesa, nessun breakpoint del progetto ferma l'app, ma le eccezioni continuano a fermarla (REQ-671). Spegnendola tornano attivi i breakpoint che lo erano. Vale anche durante una sessione.

Fuori da questa funzione: più breakpoint sulla stessa riga, breakpoint dentro una lambda in mezzo a una riga, conteggio dei passaggi (hit count), breakpoint che scrivono un messaggio senza fermare (logpoint), breakpoint su una funzione per nome, breakpoint che dipendono da altri, gruppi di breakpoint, condizioni su più righe.

## Breakpoint e testo che cambia

REQ-624: mentre si scrive, ogni breakpoint resta sulla sua riga di testo come le evidenziazioni di REQ-388: righe aggiunte o tolte sopra lo spostano. Se la riga del breakpoint viene eliminata, il breakpoint si toglie e la barra di stato dice «Breakpoint tolto: riga <n> eliminata». Se due breakpoint finiscono sulla stessa riga, resta il primo.
REQ-625: quando il file di una scheda aperta cambia su disco e la scheda si aggiorna (REQ-98), per esempio per mano di un agente, Fantino confronta riga per riga il testo di prima con quello nuovo e sposta i breakpoint con le loro righe, come in REQ-624.
REQ-626: per i file non aperti in una scheda, Fantino ricorda con ogni breakpoint il testo della sua riga. Quando vede che il file è cambiato, rimette ogni breakpoint sulla riga con lo stesso testo, senza contare gli spazi all'inizio e alla fine: la stessa riga se il testo coincide, altrimenti la riga uguale più vicina entro 50 righe. Se non la trova, il breakpoint resta alla stessa riga con il segno «!» e il suggerimento «La riga è cambiata: controlla il breakpoint»; il segno sparisce quando si sposta, si cambia o si rimette il breakpoint.
REQ-627: rinominando o spostando un file con Fantino (fase 2) i suoi breakpoint lo seguono. Se il file sparisce, per esempio per un cambio di branch, i breakpoint restano nell'elenco con il segno grigio e la nota «File non trovato» e tornano al loro posto, come in REQ-626, se il file ricompare. Si tolgono solo a mano.
REQ-628: durante la sessione un breakpoint in attesa ha uno di questi motivi: «Il codice non è ancora caricato o la riga non ha codice» finché il debugger non lo lega; «Il file è cambiato dopo la compilazione: vale dal prossimo avvio con debugger» (REQ-632); «Il file non fa parte dell'app avviata» se il file non appartiene a nessun progetto .NET compilato per l'avvio.
REQ-629: i breakpoint di ogni progetto si salvano nella cartella dei dati di Fantino, non nel repository, con percorso relativo, riga, testo della riga, condizione e stato; restano riaprendo il progetto e Fantino. Lo stesso vale per «Disattiva tutti i breakpoint», per «Ferma su tutte le eccezioni» (REQ-671) e per le espressioni osservate (REQ-665).

Fuori da questa funzione: breakpoint salvati nel repository o condivisi, importazione dei breakpoint di Rider.

## Avvio e legame

REQ-630: all'avvio con debugger Fantino manda al debugger tutti i breakpoint attivi del progetto prima che l'app esegua il proprio codice, così si ferma anche sulle prime righe del programma. Con «Disattiva tutti i breakpoint» acceso non ne manda nessuno.
REQ-631: un breakpoint messo, tolto, attivato, disattivato o cambiato durante la sessione si manda subito al debugger, anche mentre l'app è in esecuzione.
REQ-632: Fantino ricorda il testo compilato di ogni file C# e Razor del progetto, preso dopo il salvataggio di REQ-317. Se durante la sessione un file è diverso dal suo testo compilato, Fantino confronta i due testi riga per riga: per un breakpoint su una riga non cambiata manda al debugger il numero della riga nel testo compilato; un breakpoint su una riga aggiunta o cambiata non si manda e resta in attesa con il motivo di REQ-628.
REQ-633: allo stesso modo, il punto di esecuzione, le righe dello stack e le righe indicate dal debugger per i breakpoint legati si traducono dal testo compilato al testo attuale. Se la riga del punto di esecuzione è stata cambiata o eliminata, il pannello Debug mostra in cima la barra gialla «<file> è cambiato dopo la compilazione: la riga mostrata può non corrispondere al codice in esecuzione» e il punto di esecuzione va sulla riga più vicina che corrisponde.
REQ-634: se il debugger lega un breakpoint a una riga diversa, per esempio perché la riga scelta è vuota, è un commento o contiene solo markup Razor, il breakpoint si sposta su quella riga e resta lì anche dopo la sessione; la barra di stato dice «Breakpoint spostato alla riga <n>, la prima con codice». Un breakpoint che non si lega mai resta in attesa e torna normale alla fine della sessione.
REQ-635: nei file Razor si legano i breakpoint sulle righe con codice C#: blocchi `@code`, `@{ ... }`, espressioni `@...` nel markup, istruzioni `@if`, `@foreach` e simili, valori degli attributi con `@`. Le righe di solo markup seguono REQ-634.

Fuori da questa funzione: modifica del codice durante la sessione con effetto immediato (Edit and Continue, hot reload), controllo delle somme di controllo dei file nei simboli di debug.

## Fermata

REQ-636: quando l'app si ferma, per un breakpoint, la fine di un passo, una pausa, un'eccezione o `Debugger.Break()`, Fantino: porta la finestra in primo piano come in REQ-367; attiva il progetto dell'app se non è quello attivo; apre il pannello Debug sulla scheda «Debugger»; apre il file del punto di esecuzione alla riga, con la riga al centro se non era visibile, e porta lì lo stato attivo; colora lo sfondo della riga del punto di esecuzione con un colore diverso da selezione, ricerca ed evidenziazioni degli agenti, e mette una freccia nella colonna dei breakpoint. La scheda del progetto mostra il segno di pausa al posto dell'insetto (REQ-318).
REQ-637: tutti i thread dell'app si fermano insieme. Il thread corrente è quello che ha causato la fermata; il frame scelto è il primo frame del thread corrente con un file del progetto. Se nessun frame ha un file del progetto, nessun file si apre e la scheda «Debugger» dice «L'app è ferma in codice esterno».
REQ-638: la barra di stato dice il motivo e il posto, per esempio «Fermo al breakpoint: Ordini.cs:42», «Fermo dopo il passo: Ordini.cs:43», «In pausa: Ordini.cs:42», «Eccezione non gestita: Ordini.cs:57».
REQ-639: Alt+F10 riapre il file del punto di esecuzione alla riga, come in REQ-636 senza portare in primo piano la finestra.
REQ-640: quando l'app riprende, il colore della riga e la freccia spariscono, la scheda «Debugger» dice «L'app è in esecuzione» e le variabili si svuotano. Quando la sessione finisce, il pannello Debug dice «Nessuna app avviata con il debugger in questo progetto» e il segno di pausa sparisce.

Fuori da questa funzione: valori delle variabili scritti accanto alle righe nel testo, valore al passaggio del mouse (Ctrl+Alt+F8 e Alt+clic di Rider), notifiche del sistema.

## Passo passo

REQ-641: i comandi del debugger sono, con le scorciatoie di Rider: «Riprendi» (F9), «Pausa» (Ctrl+Pausa), «Passo» (F8), «Entra» (F7), «Esci» (Maiusc+F8), «Fino al cursore» (Alt+F9) e «Ferma» (Ctrl+F2, REQ-358). Stanno nella barra del pannello Debug e nel menu «Esegui». «Riprendi», «Passo», «Entra», «Esci» e «Fino al cursore» sono attivi solo con l'app ferma; «Pausa» solo con l'app in esecuzione; fuori da una sessione di debug F7, F8, F9, Maiusc+F8 e Alt+F9 non fanno nulla.
REQ-642: «Passo» esegue la riga del punto di esecuzione e si ferma alla riga successiva dello stesso metodo, o al chiamante se il metodo finisce. «Entra» entra nel metodo chiamato sulla riga se è codice del progetto; il codice esterno si salta come con «Passo». «Esci» finisce il metodo corrente e si ferma nel chiamante.
REQ-643: in un metodo `async`, «Passo» su una riga con `await` si ferma alla riga successiva dello stesso metodo, anche se il codice riprende su un altro thread; il pannello segue il nuovo thread.
REQ-644: «Fino al cursore» fa riprendere l'app fino alla riga del cursore, nel file della scheda attiva, come con un breakpoint provvisorio che non compare nella colonna. L'app si ferma prima se incontra un breakpoint o un'eccezione; alla prima fermata, per qualsiasi motivo, il breakpoint provvisorio sparisce. Se la riga non ha codice vale REQ-634 senza spostare nulla.
REQ-645: se durante un passo un altro thread arriva a un breakpoint, l'app si ferma lì e la barra di stato dice «Fermo al breakpoint nel thread <nome>».
REQ-646: «Pausa» ferma l'app dove si trova; se il thread principale è in codice esterno, per esempio in attesa, vale REQ-637.
REQ-647: un comando dato mentre il debugger non ha ancora risposto al precedente, per esempio durante una valutazione lenta (REQ-662), aspetta il suo turno; la barra di stato dice «In attesa del debugger...». Premere più volte F8 mentre un passo è in corso non accumula passi: i tasti premuti mentre l'app è in esecuzione si ignorano.

Fuori da questa funzione: «Smart Step Into» (Maiusc+F7), «Run to Cursor Non-Stop», spostare il punto di esecuzione (Set Next Statement), tornare indietro, passo passo nel codice esterno o decompilato.

## Pannello Debug

REQ-648: nei pannelli in basso (REQ-326) si aggiunge il pannello «Debug». La sua icona sta nella striscia del bordo sinistro sopra «Avvio», con il suggerimento «Debug (Alt+5)». Alt+5 fa per il pannello Debug quello che Alt+4 fa per «Avvio» (REQ-327). Il pannello si apre anche con la voce «Debug» (Alt+5) del menu «Visualizza» e da solo alla prima fermata (REQ-636). Esc nel pannello torna al file senza chiuderlo.
REQ-649: in alto il pannello ha la barra con i comandi di REQ-641, «Disattiva tutti i breakpoint» (REQ-623) e «Ferma su tutte le eccezioni» (REQ-671), con icone e suggerimenti con nome e scorciatoia. Sotto ci sono tre schede: «Debugger», «Breakpoint» e «Output».
REQ-650: la scheda «Breakpoint» elenca i breakpoint del progetto per file e riga, ognuno con la casella «Attivo», il file con la riga, il testo della riga e la condizione, e il segno di REQ-618. Un doppio clic o Invio aprono il file alla riga; Canc toglie il breakpoint scelto; il clic destro offre «Modifica condizione», «Rimuovi» e «Rimuovi tutti», che chiede conferma con «Rimuovere tutti i <N> breakpoint del progetto?».
REQ-651: la scheda «Output» mostra le righe dell'app avviata con il debugger: le stesse del pannello «Avvio» (REQ-354, REQ-366), con lo stesso limite di righe e gli stessi comandi (REQ-329 - REQ-332). Non è una copia: pulire una delle due pulisce anche l'altra.
REQ-652: la scheda «Debugger» ha a sinistra il selettore del thread e sotto lo stack, a destra le espressioni osservate e le variabili del frame scelto, divisi da un bordo che si trascina. Fuori da una sessione dice «Nessuna app avviata con il debugger in questo progetto».

Fuori da questa funzione: finestre separate per stack e variabili, disposizione personalizzabile delle schede, più sessioni nello stesso pannello.

## Thread e stack

REQ-653: il selettore del thread elenca i thread dell'app con il nome dato dall'app, o «Thread <numero>» se non ne ha, con il thread corrente segnato. Scegliendo un altro thread si vede il suo stack e il frame scelto diventa il suo primo frame con un file del progetto.
REQ-654: ogni riga dello stack mostra il nome del metodo come lo dà il debugger, e in grigio il nome del file con la riga. I frame di codice esterno consecutivi diventano una sola riga «Codice esterno», che un clic apre e chiude.
REQ-655: un clic su un frame lo rende il frame scelto: apre il suo file alla riga, con un colore più tenue di quello del punto di esecuzione, e mostra variabili ed espressioni di quel frame. Il punto di esecuzione resta colorato. Un frame con un file fuori dal progetto mostra variabili ed espressioni, e la barra di stato dice «Il file non appartiene al progetto: <percorso>».
REQ-656: lo stack mostra i primi 50 frame; se ce ne sono altri, l'ultima riga «Altri frame» carica i 50 successivi.
REQ-657: il clic destro sullo stack offre «Copia stack», che copia tutti i frame come testo, una riga per frame con metodo, file e riga.

## Variabili

REQ-658: le variabili del frame scelto sono quelle date dal debugger, nel suo ordine: per esempio `this`, parametri e variabili locali. Ogni riga mostra nome, valore e, in grigio, tipo. Le righe con un contenuto, come oggetti e liste, hanno una freccia che le apre; il contenuto si chiede al debugger solo all'apertura. I membri statici stanno nella riga «Membri statici».
REQ-659: una riga con molti elementi, per esempio un array o il contenuto di una lista, mostra i primi 100 e in fondo la riga «Altri <N>», che ne carica altri 100. Un oggetto con 200.000 elementi si apre senza bloccare il pannello.
REQ-660: un valore più lungo di 1.000 caratteri si mostra troncato con «...»; «Copia valore» copia il valore completo dato dal debugger.
REQ-661: una proprietà che lancia un'eccezione mostra come valore il tipo dell'eccezione, in rosso, e si apre per leggerne messaggio e dettagli, come la dà il debugger. Un valore che il debugger non riesce a leggere mostra «Errore di valutazione» in rosso, con il testo del debugger nel suggerimento.
REQ-662: se il debugger impiega più di mezzo secondo a rispondere per una riga, per esempio per una proprietà lenta, la riga mostra «Valutazione...» e il resto del pannello e di Fantino resta utilizzabile. Il debugger non permette di interrompere una valutazione: la riga aspetta la risposta, e «Ferma» resta sempre disponibile.
REQ-663: dopo un passo, le righe aperte restano aperte se nel nuovo stato esiste ancora una riga con lo stesso percorso di nomi, nello stesso metodo.
REQ-664: il clic destro su una variabile offre «Copia valore», «Copia nome» e «Aggiungi alle espressioni».

Fuori da questa funzione: modifica del valore delle variabili, valori cambiati evidenziati, viste semplificate di liste e dizionari, visualizzatori di testo, JSON o immagini, scelta dei membri da mostrare.

## Espressioni

REQ-665: in cima alle variabili c'è il campo «Valuta o osserva un'espressione». Invio valuta l'espressione nel frame scelto e la aggiunge in cima alle espressioni osservate, che stanno sopra le variabili con lo stesso aspetto.
REQ-666: le espressioni osservate si rivalutano a ogni fermata e a ogni cambio del frame scelto. Il risultato si mostra come una variabile (REQ-658 - REQ-662); se la valutazione non riesce compare «Errore: <testo del debugger>» in rosso.
REQ-667: un doppio clic su un'espressione osservata la modifica; Canc o il pulsante × la tolgono. Restano per il progetto anche tra una sessione e l'altra (REQ-629); fuori dall'app ferma mostrano solo il testo.
REQ-668: Alt+F8 apre sopra il testo la finestra «Valuta espressione», con il campo già riempito con il testo selezionato o con il nome sotto il cursore, il pulsante «Valuta» (Invio), il risultato come in REQ-666 e il pulsante «Osserva», che la aggiunge alle espressioni osservate. Esc la chiude. Fuori dall'app ferma Alt+F8 dice nella barra di stato «Disponibile quando l'app è ferma nel debugger».
REQ-669: le espressioni si valutano davvero nell'app: possono chiamare metodi e cambiare dati. Fantino non ne limita il contenuto; ciò che il debugger non sa valutare dà l'errore di REQ-666.
REQ-670: le espressioni osservate e la finestra «Valuta espressione» valgono anche nei file Razor, nel frame scelto.

Fuori da questa funzione: completamento nelle espressioni, valutazione al passaggio del mouse, cronologia delle espressioni valutate, espressioni con effetti limitati.

## Eccezioni

REQ-671: come nella fase 3, l'app si ferma sulle eccezioni non gestite. Con «Ferma su tutte le eccezioni» acceso si ferma anche sulle eccezioni lanciate dal codice del progetto e poi gestite; le eccezioni lanciate e gestite dentro il codice esterno non la fermano. La casella è spenta all'inizio.
REQ-672: alla fermata per un'eccezione vale REQ-636, con la riga del punto di esecuzione in rosso al posto del colore normale. Il pannello Debug mostra in cima la barra rossa «Eccezione non gestita: <tipo>: <messaggio>» o, per un'eccezione gestita, «Eccezione: <tipo>: <messaggio>», con il pulsante «Dettagli», che mostra il testo completo con lo stack e le eccezioni interne, selezionabile e copiabile.
REQ-673: tra le variabili, in cima, compare la riga «Eccezione» con l'oggetto dell'eccezione, che si apre come le altre variabili.
REQ-674: «Riprendi» dopo un'eccezione non gestita lascia proseguire l'app, che di solito termina come farebbe senza debugger (REQ-368). Dopo un'eccezione gestita l'app prosegue nel suo `catch`.
REQ-675: `Debugger.Break()` ferma l'app come un breakpoint, con il motivo «Debugger.Break()» nella barra di stato.

Fuori da questa funzione: scelta delle eccezioni per tipo, eccezioni dei thread esterni, filtri per modulo.

## Chiusura e casi limite

REQ-676: «Ferma» con l'app ferma nel debugger termina subito l'app e il debugger, come in REQ-358.
REQ-677: chiudendo il progetto o la finestra con l'app ferma nel debugger vale la conferma di REQ-319, con il testo «<configurazione> è ferma nel debugger»; «Ferma e chiudi» termina l'app e il debugger. Se Fantino termina in modo improvviso vale REQ-320.
REQ-678: «Compila» o un nuovo avvio con l'app ferma valgono come con l'app avviata (REQ-341, REQ-361).
REQ-679: se il debugger si chiude durante la sessione vale REQ-371; i breakpoint restano come sono.
REQ-680: se il debugger non risponde a un comando entro 30 secondi, la barra di stato dice «Il debugger non risponde» e il pannello offre «Ferma» per chiudere app e debugger.
REQ-681: su Linux valgono gli stessi requisiti, con i limiti di REQ-363 e REQ-364 per le app solo Windows e .NET Framework.

## Comandi, menu e scorciatoie

REQ-682: nel menu «Esegui» (REQ-325), dopo «Ferma», si aggiungono separate «Riprendi» (F9), «Pausa» (Ctrl+Pausa), «Passo» (F8), «Entra» (F7), «Esci» (Maiusc+F8), «Fino al cursore» (Alt+F9), «Valuta espressione...» (Alt+F8), «Mostra il punto di esecuzione» (Alt+F10) e, ancora separate, «Aggiungi o togli breakpoint» (Ctrl+F8), «Breakpoint...» (Ctrl+Shift+F8), «Disattiva tutti i breakpoint» e «Ferma su tutte le eccezioni». In «Visualizza» si aggiunge «Debug» (Alt+5).
REQ-683: le scorciatoie di questa fase seguono lo schema predefinito di Rider. Sulle tastiere senza il tasto Pausa restano il pulsante e il menu.

## Prestazioni

Le misure si fanno su un'app del progetto di riferimento della fase 1 avviata con il debugger, sul PC delle misure della
fase 0.

REQ-684: dalla fermata del debugger alla riga colorata nel file, con stack e variabili mostrati, passa meno di mezzo secondo, senza contare proprietà lente.
REQ-685: un «Passo» su una riga che esegue in meno di 10 millisecondi mostra la nuova riga entro mezzo secondo.
REQ-686: con 200 breakpoint nel progetto l'app parte con il debugger al massimo 1 secondo più tardi che senza breakpoint.
REQ-687: in un file con 100 breakpoint la digitazione e lo scorrimento rispondono come senza.
REQ-688: aprire una lista di 200.000 elementi mostra i primi 100 entro mezzo secondo.
REQ-689: dopo le attività di REQ-595 e in più una sessione di debug con 50 fermate, 200 passi, l'apertura di una lista di 200.000 elementi e 20 espressioni osservate, la memoria di Fantino misurata come in REQ-173 resta sotto i 200 MB, con l'obiettivo dei 150 MB. Nella misura non si contano l'app e il debugger.

## Requisiti delle fasi precedenti che cambiano

| Requisito | Cosa cambia |
|---|---|
| REQ-7 | Nuove scorciatoie di Rider: Ctrl+F8 (REQ-617), Ctrl+Shift+F8 (REQ-621), F9, Ctrl+Pausa, F8, F7, Maiusc+F8, Alt+F9 (REQ-641), Alt+F8 (REQ-668), Alt+F10 (REQ-639), Alt+5 (REQ-648). |
| REQ-13 | Il clic destro sui numeri di riga di un file C# o Razor offre anche «Aggiungi breakpoint»; sul cerchio di un breakpoint apre il riquadro di REQ-619. |
| REQ-92, REQ-130 | Nei file C# e Razor c'è la colonna dei breakpoint tra il blame e i numeri di riga; un clic sul numero di riga mette o toglie un breakpoint (REQ-617). |
| REQ-72, REQ-326 | I pannelli in basso comprendono «Debug»; la sua icona sta sopra «Avvio» (REQ-648). |
| REQ-180, REQ-325 | «Esegui» ha i comandi del debugger e dei breakpoint; «Visualizza» ha «Debug» (Alt+5) (REQ-682). |
| REQ-318 | La scheda del progetto mostra il segno di pausa quando l'app è ferma nel debugger (REQ-636). |
| REQ-319 | La conferma di chiusura dice anche «<configurazione> è ferma nel debugger» (REQ-677). |
| REQ-366 | Con il debugger ci sono breakpoint, passo passo, stack, variabili ed espressioni (questa fase); restano i messaggi per il debugger in grigio. |
| REQ-367, REQ-368, REQ-369 | La fermata per un'eccezione non gestita o per `Debugger.Break()` passa dal pannello Debug (REQ-636, REQ-672 - REQ-675); la barra rossa del pannello «Avvio» non c'è più. |
| REQ-388 | Il colore delle evidenziazioni degli agenti è diverso da quello del punto di esecuzione e del frame scelto (REQ-636, REQ-655). |
| REQ-403 | Lo stato dato da `output` comprende «ferma nel debugger: <motivo> in <file>:<riga>» (REQ-615). |
| REQ-173, REQ-299, REQ-417, REQ-499, REQ-595 | La misura della memoria comprende anche le attività di REQ-689, senza contare app e debugger. |

## Fatti verificati

Prove locali del 17/12/2026 su Windows, in una cartella temporanea nuova, con `netcoredbg` 3.2.0-1092 scaricato dalla
release ufficiale ([Samsung/netcoredbg 3.2.0-1092](https://github.com/Samsung/netcoredbg/releases/tag/3.2.0-1092),
`netcoredbg-win64.zip`), avviato con `--interpreter=vscode`, .NET SDK 10.0.204, un'app console con una libreria
referenziata e un'app Blazor Server con un componente, un code-behind `.razor.cs` e un componente figlio. Su Linux le
prove non sono state fatte (vedi «Rischi»).

| Fatto | Fonte |
|---|---|
| Capacità dichiarate da `initialize`: `supportsConfigurationDoneRequest`, `supportsConditionalBreakpoints`, `supportsFunctionBreakpoints`, `supportsSetVariable`, `supportsSetExpression`, `supportsExceptionInfoRequest`, `supportsExceptionFilterOptions`, `supportsTerminateRequest`, `supportTerminateDebuggee`, `supportsCancelRequest`; filtri delle eccezioni `all` e `user-unhandled`; `supportsExceptionOptions` falso. Non dichiara logpoint, conteggio dei passaggi, Set Next Statement, passo indietro, breakpoint sui dati, `breakpointLocations`, `restartFrame`. | Prova locale |
| Sul percorso del file: con `/` su Windows i breakpoint restano in attesa per sempre; con `\` si legano (REQ-616). | Prova locale |
| I breakpoint mandati dopo `launch` e prima di `configurationDone` rispondono `verified: false` con «The breakpoint is pending...» e poi arrivano eventi `breakpoint` con `reason: changed` e `verified: true`; si ferma anche sulla riga 3 del programma (REQ-630). | Prova locale |
| Un breakpoint in una libreria non ancora caricata si lega al caricamento (REQ-628). Un breakpoint messo con l'app in esecuzione si lega subito e ferma l'app (REQ-631). | Prova locale |
| Un breakpoint su una riga vuota si lega alla riga successiva con codice, anche in un altro metodo: riga 2 → 3, riga 22 → 24. In un file `.razor` le righe 1 (`@page`) e 3 (`<PageTitle>`) si legano alla riga 6 con `@Calcola(3)`. Una riga oltre la fine resta in attesa (REQ-634). | Prova locale |
| Con il file cambiato dopo la compilazione (due righe aggiunte in cima), il breakpoint alla riga 11 si lega alla riga 11 del testo compilato, senza avvisi: per questo Fantino traduce le righe (REQ-632, REQ-633). | Prova locale |
| Breakpoint in `.razor` nel blocco `@code`, in un'espressione del markup e in un componente figlio, e nel `.razor.cs`, si legano e fermano l'app; lo stack indica il file `.razor` con riga e colonne. | Prova locale |
| Con una condizione (`i == 2`) l'app si ferma solo quando è vera. Una condizione non valutabile non è rifiutata in anticipo: l'app si ferma a ogni passaggio e il debugger scrive nell'output «Breakpoint error: The condition for a breakpoint failed to execute...» (REQ-622). | Prova locale |
| Le fermate hanno `allThreadsStopped: true` e i comandi di passo e `continue` rispondono con `allThreadsContinued: true` (REQ-637). `next`, `stepIn` e `stepOut` funzionano; `next` su `await` si ferma alla riga successiva dello stesso metodo su un altro thread (REQ-643). `pause` funziona con il numero di un thread e fallisce con `threadId: 0`. | Prova locale |
| I frame di .NET hanno `source` assente e riga 0; i nomi dei metodi sono quelli del compilatore, per esempio `Program.<<Main>$>g__Lavoro|0_4()` o `MoveNext()` per i metodi `async` (REQ-654). | Prova locale |
| `variables` di una `List<int>` da 200.000 elementi dà i campi interni (`_items`, `_size`, `Count`...); `_items` dà tutti i 200.000 elementi in circa 2,2 secondi senza paginazione, e 5 elementi in pochi millisecondi con `start` e `count` (REQ-659, REQ-688). | Prova locale |
| Una proprietà che lancia un'eccezione compare con il tipo dell'eccezione come valore e figli da aprire; una proprietà che dura 10 secondi blocca la risposta per 10 secondi e dà `<error>` in `variables`, il valore in `evaluate`. `cancel` risponde «CancelRequest is not supported for requestId» (REQ-661, REQ-662). | Prova locale |
| `evaluate` valuta accesso ai membri, indici, operazioni, confronti e chiamate di metodi, anche statici; non valuta lambda, `?:`, cast, `typeof`, `is`, `new` e `await` («SyntaxKindNotImplementedException») (REQ-669). `$exception` dà l'oggetto dell'eccezione (REQ-673). `setVariable` funziona ma non è usato. | Prova locale |
| Con `user-unhandled` l'eccezione non gestita ferma l'app; `exceptionInfo` dà tipo, messaggio, `breakMode: unhandled` e lo stack in testo. Con `all` e Just My Code si ferma sull'eccezione gestita dell'app console e non si ferma in un'app Blazor che ne gestisce solo dentro .NET (REQ-671, REQ-672). | Prova locale |
| `disconnect` con `terminateDebuggee: true` e `terminate` con l'app ferma chiudono l'app (REQ-676, REQ-677). | Prova locale |
| Scorciatoie di Rider: Ctrl+F8 «Toggle Line Breakpoint», Ctrl+Shift+F8 «View Breakpoints», F8 «Step Over», F7 «Step Into», Maiusc+F7 «Smart Step Into», Maiusc+F8 «Step Out», Alt+F9 «Run to Cursor», F9 «Resume», Ctrl+Pausa «Pause», Ctrl+F2 «Stop», Alt+F8 «Evaluate Expression», Ctrl+Alt+F8 «Quick Evaluate», Alt+F10 «Show Execution Point», Alt+5 finestra Debug; la condizione si cambia con il clic destro sul breakpoint. | [Breakpoint](https://www.jetbrains.com/help/rider/Using_Breakpoints.html), [Passo passo](https://www.jetbrains.com/help/rider/Stepping_Through_the_Program.html), [Valutare espressioni](https://www.jetbrains.com/help/rider/Evaluating_Expressions.html), [Finestra Debug](https://www.jetbrains.com/help/rider/Debug_Tool_Window.html) |
| Le note della release 3.2.0 parlano di supporto a `Nullable<T>`, correzioni di memoria e concorrenza, valutazione e stack migliorati. | [Release 3.2.0-1092](https://github.com/Samsung/netcoredbg/releases/tag/3.2.0-1092) |

## Scelte fatte, da rivedere

Chi ha chiesto il lavoro non era disponibile: queste scelte sono state fatte da sole, cercando la soluzione più
semplice, più sicura e più vicina a Rider.

| N. | Scelta | Alternativa | Motivo |
|---|---|---|---|
| 1 | Righe tradotte tra testo compilato e testo attuale; breakpoint sulle righe cambiate in attesa fino al prossimo avvio (REQ-632, REQ-633). | Mandare le righe come sono, o rifiutare i breakpoint nei file cambiati. | Il debugger lega in silenzio alla riga vecchia: senza traduzione l'app si fermerebbe sulla riga sbagliata. |
| 2 | Breakpoint spostato per sempre sulla riga legata dal debugger (REQ-634). | Spostarlo solo durante la sessione. | Più semplice e onesto: il segno mostra dove l'app si ferma davvero. |
| 3 | Riga del breakpoint eliminata: breakpoint tolto (REQ-624). | Spostarlo sulla riga vicina. | Come Rider; un breakpoint su una riga diversa da quella scelta ferma l'app dove non si vuole. |
| 4 | File non aperti cambiati da altri: breakpoint rimessi sul testo uguale entro 50 righe, altrimenti segno «!» (REQ-626). | Lasciarli sul numero di riga. | Gli agenti cambiano i file di continuo; il testo della riga è l'unico riferimento affidabile senza il testo di prima. |
| 5 | Breakpoint di file spariti conservati e ripristinati (REQ-627). | Toglierli. | Un cambio di branch non deve far perdere i breakpoint. |
| 6 | Condizioni non controllate prima e fermata con avviso se non valutabili (REQ-620, REQ-622). | Controllarle con il compilatore. | È il comportamento del debugger; Fantino non ha un compilatore e l'avviso spiega la fermata. |
| 7 | Eccezioni: di serie solo le non gestite, con la casella «Ferma su tutte le eccezioni» (REQ-671). | Elenco delle eccezioni per tipo come in Rider. | Il debugger offre solo i filtri `all` e `user-unhandled`; la casella copre il caso più comune. |
| 8 | Pannello Debug con schede «Debugger», «Breakpoint» e «Output»; «Output» è lo stesso del pannello «Avvio» (REQ-649, REQ-651). | Output solo in «Avvio», o solo in «Debug». | Come la scheda «Console» della finestra Debug di Rider, senza duplicare memoria. |
| 9 | Espressioni osservate sopra le variabili, con un campo unico (REQ-665). | Pannello «Watches» separato. | Come la vista unita di Rider; meno spazio. |
| 10 | Nomi dei metodi nello stack come li dà il debugger (REQ-654). | Ripulire i nomi generati dal compilatore. | Nessuna regola da mantenere; il file e la riga bastano a capire. Si può ripulire dopo, se dà fastidio. |
| 11 | Nessuna modifica del valore delle variabili (fuori dalla fase). | `setVariable`, che il debugger offre. | Il piano chiede di leggere variabili; resta un'aggiunta facile. |
| 12 | «Fino al cursore» con un breakpoint provvisorio (REQ-644). | Ometterlo. | Il debugger non ha un comando apposito; è uno dei comandi di Rider più usati. |
| 13 | Elementi delle liste caricati 100 alla volta (REQ-659). | Tutti insieme. | 200.000 elementi costano 2 secondi e molta memoria. |
| 14 | Un clic sul numero di riga mette un breakpoint (REQ-617). | Solo la colonna del cerchio. | Come Rider, dove la zona dei numeri di riga fa parte del margine. |
| 15 | Breakpoint, espressioni e caselle salvati per progetto nei dati di Fantino (REQ-629). | Nel repository, come in `.idea` di Rider. | Fantino non cambia il repository; come le configurazioni di avvio (REQ-350). |
| 16 | Agenti senza comandi per i breakpoint (REQ-615). | Comandi per mettere breakpoint e leggere variabili. | Il piano dice cosa possono fare gli agenti e non comprende il debugger; `output` dice solo lo stato. |
| 17 | Nessuna valutazione al passaggio del mouse (fuori dalla fase). | Valore al passaggio del mouse, come Alt+clic di Rider. | Il piano chiede espressioni valutate; Alt+F8 con il nome sotto il cursore copre lo stesso bisogno. |
| 18 | Debugger che non risponde per 30 secondi: avviso e «Ferma» (REQ-680). | Aspettare senza limite. | Una proprietà lenta dura secondi, non minuti; l'utente deve sempre poter uscire. |

## Divisione in blocchi

Ogni blocco si può usare da solo e si prova su Windows e Linux prima del successivo. Insieme ai requisiti nuovi, ogni
blocco aggiorna nei documenti delle fasi precedenti i requisiti che tocca.

| Blocco | Contenuto | Requisiti |
|---|---|---|
| 1. Fermarsi | Colonna dei breakpoint, Ctrl+F8, breakpoint che seguono il testo, salvataggio, invio al debugger prima e durante la sessione, legame e attesa, righe spostate dal debugger, testo compilato e traduzione delle righe, fermata con punto di esecuzione, «Riprendi» e «Ferma», pannello Debug con stack, thread e «Output», Razor. | REQ-610 - REQ-618, REQ-624, REQ-625, REQ-627 - REQ-640, REQ-641 (Riprendi, Ferma), REQ-648, REQ-649, REQ-651 - REQ-657, REQ-676 - REQ-679, REQ-681, REQ-684, REQ-686, REQ-687; fasi precedenti: REQ-7 (Ctrl+F8, F9, Alt+F10, Alt+5), REQ-72, REQ-92, REQ-130, REQ-318, REQ-319, REQ-326, REQ-366, REQ-388 |
| 2. Passo passo | «Passo», «Entra», «Esci», «Fino al cursore», «Pausa», async, più thread, comandi in coda, menu «Esegui». | REQ-641 - REQ-647, REQ-682, REQ-683, REQ-685; fasi precedenti: REQ-7 (F7, F8, Maiusc+F8, Alt+F9, Ctrl+Pausa), REQ-180, REQ-325 |
| 3. Variabili ed espressioni | Variabili a richiesta, liste grandi a pagine, valori lunghi, proprietà che lanciano o lente, espressioni osservate, «Valuta espressione», debugger che non risponde. | REQ-658 - REQ-670, REQ-680, REQ-688; fasi precedenti: REQ-7 (Alt+F8) |
| 4. Condizioni, eccezioni e casi difficili | Riquadro del breakpoint, condizioni e condizioni non valutabili, «Disattiva tutti i breakpoint», scheda «Breakpoint», «Ferma su tutte le eccezioni», barra dell'eccezione nel pannello Debug, breakpoint rimessi nei file cambiati da agenti, misura della memoria e prova finale su un'app reale. | REQ-619 - REQ-623, REQ-626, REQ-650, REQ-671 - REQ-675, REQ-689; fasi precedenti: REQ-7 (Ctrl+Shift+F8), REQ-13, REQ-173, REQ-299, REQ-367 - REQ-369, REQ-403, REQ-417, REQ-499, REQ-595 |

L'ordine segue l'uso: il blocco 1 serve già da solo per vedere dove passa l'app e con quale stack; la traduzione delle
righe sta nel blocco 1 perché senza di essa un breakpoint in un file appena cambiato fermerebbe l'app sulla riga
sbagliata. Il blocco 2 aggiunge il movimento, il blocco 3 la lettura dei dati, il blocco 4 i casi meno frequenti e la
prova del piano. Le parti più delicate sono la traduzione delle righe (blocco 1), da provare subito con file cambiati da
un agente durante la sessione, e la prova su Linux, da fare all'inizio del blocco 1.

## Rischi

| Rischio | Come lo gestiamo |
|---|---|
| Comportamento di `netcoredbg` su Linux non provato in questa stesura. | Prima attività del blocco 1: le stesse prove su Ubuntu con il pacchetto `netcoredbg-linux-amd64.tar.gz` della stessa release. |
| Il valutatore di `netcoredbg` non conosce lambda, cast, `?:`, `typeof`, `is`, `new` e `await`. | Errore del debugger mostrato com'è (REQ-666); la guida elenca i limiti. Si rivede a ogni nuova versione del debugger. |
| Proprietà lente che bloccano il debugger per secondi, senza annullamento. | Riga «Valutazione...», interfaccia libera, «Ferma» sempre disponibile, avviso dopo 30 secondi (REQ-662, REQ-680). |
| L'errore di una condizione arriva solo come testo inglese nell'output del debugger. | Fantino riconosce l'inizio fisso «Breakpoint error:» e la riga indicata; se non lo riconosce, la fermata resta e manca solo la barra di REQ-622. |
| Nomi dei metodi generati dal compilatore poco leggibili nello stack. | File e riga accanto; pulizia dei nomi rimandata (scelta 10). |
| Breakpoint su righe di solo markup Razor legati a una riga lontana. | Il segno si sposta e la barra di stato lo dice (REQ-634). |
| Una versione futura di `netcoredbg` cambia capacità o messaggi. | Fantino controlla le capacità di `initialize` e nasconde i comandi che mancano; le prove di questa fase diventano test automatici con un'app di prova. |

## Fuori da questa fase

Per il debug restano fuori: modifica dei valori, logpoint, conteggio dei passaggi, breakpoint su funzioni, sui dati o
dipendenti da altri, Set Next Statement, Smart Step Into, passo indietro, Edit and Continue e hot reload, aggancio a un
processo, debug di .NET Framework e a 32 bit (REQ-364, REQ-370), debug remoto, in Docker o in WSL, eccezioni scelte per
tipo, valori nel testo e al passaggio del mouse, visualizzatori di dati, viste semplificate di liste e dizionari, nomi dei
metodi ripuliti, breakpoint nel repository o importati da Rider, comandi del debugger per gli agenti, breakpoint in
JavaScript e negli altri linguaggi. Restano sempre esclusi refactoring, completamento semantico, analisi in tempo reale, designer
WinForms, database, plugin, test runner, navigazione nei sorgenti dei pacchetti NuGet.

## Registro delle modifiche

| Data | Requisiti | Cosa cambia | Perché |
|---|---|---|---|
| 2026-12-17 | REQ-610 - REQ-689 | Prima stesura dei requisiti della fase 6: breakpoint nel margine con condizioni, breakpoint che seguono il testo e i file cambiati, testo compilato, fermata, passo passo, pannello Debug con stack, thread, variabili, espressioni e output, eccezioni, casi limite e prestazioni; fatti verificati con `netcoredbg` 3.2, requisiti delle fasi precedenti che cambiano e scelte fatte da rivedere | Avvio della fase 6 del piano |
