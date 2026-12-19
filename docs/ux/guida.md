# Guida a Fantino

Fantino è un IDE leggero per progetti .NET. Serve per leggere il codice, cercare, controllare le modifiche e fare
piccole correzioni senza aprire Rider. Disposizione, colori e scorciatoie sono quelli di Rider.

In questa guida Maiusc e Shift sono lo stesso tasto.

## Installare Fantino

Ogni versione è nella pagina «Releases» del progetto su GitHub. Fantino usa il .NET SDK e Git già installati e non li
contiene; il debugger per «Avvia con debugger» (`netcoredbg`) invece è incluso in ogni pacchetto, nella cartella
`netcoredbg`, e non va installato a parte.

### Windows

- Scarica `fantino-<versione>-windows-x64-installer.exe` e aprilo. Fantino si installa solo per il tuo utente, senza
  chiedere i permessi di amministratore, con un collegamento nel menu Start.
- I pacchetti di Fantino non sono firmati: Windows può mostrare «Windows ha protetto il PC». Premi «Ulteriori
  informazioni» e poi «Esegui comunque».
- Se mancano Microsoft Edge WebView2 o Git, il programma di installazione li elenca prima di installare, li scarica
  mostrando l'avanzamento e li installa solo per il tuo utente. WebView2 serve per forza: se non si installa, Fantino
  non si installa e il programma dice perché. Git si può togliere dall'elenco; senza Git Fantino funziona, ma senza le
  funzioni Git.
- Dopo l'installazione il comando `fantino` funziona nei terminali aperti dopo, e Fantino compare in «Apri con» sui file
  `.sln` e `.slnx`, senza cambiare il programma predefinito.
- Installando una versione nuova sopra la vecchia restano progetti recenti, schede, configurazioni e impostazioni. Se
  Fantino è aperto, il programma di installazione ti chiede di chiuderlo: non lo chiude mai da solo.
- Disinstalli Fantino da Impostazioni di Windows > App. Restano Git, WebView2 e i tuoi dati di Fantino.

### Versione portatile

- `fantino-<versione>-windows-x64-portatile.zip` e `fantino-<versione>-linux-x64-portatile.tar.gz` si estraggono in una
  cartella qualsiasi. Tieni la cartella `netcoredbg` accanto all'eseguibile: senza, «Avvia con debugger» è disattivato.

### Linux

- Su Ubuntu e Debian: `sudo apt install ./fantino-<versione>-linux-x64.deb`; su Fedora e simili:
  `sudo dnf install ./fantino-<versione>-linux-x64.rpm`. Il pacchetto chiede WebKitGTK 4.1 e Git, installa il comando
  `fantino` e la voce nel menu delle applicazioni. Il debugger sta in `/usr/lib/Fantino/netcoredbg`.
- Nella release c'è anche un file `.AppImage`, che non è provato.

### Licenze

Accanto a Fantino (su Linux in `/usr/lib/Fantino`) ci sono `LICENSE`, la licenza di Fantino, e
`THIRD-PARTY-NOTICES.txt`, con le licenze di `netcoredbg` e dei componenti che contiene.

## Avviare Fantino e aprire un progetto

### Dalla finestra

- Al primo avvio i progetti recenti sono quelli aperti di recente in Rider, se Rider è installato.
- All'avvio Fantino riapre i progetti della volta precedente, ciascuno con le sue schede dei file.
- Se non c'è nessun progetto da aprire, al centro compare il pulsante «Apri...».
- Per aprire un altro progetto premi «+» accanto alle schede dei progetti, oppure il pulsante a tre linee in alto a
  sinistra («Menu»).
- «Apri...» (Ctrl+O) mostra cartelle e file. A sinistra ci sono i tuoi posti e i dischi, a destra il contenuto della
  cartella. In alto puoi scrivere o incollare un percorso, e nella casella «Filtra» parte del nome.
- Doppio clic o Invio entra in una cartella, Backspace torna a quella superiore. «Apri» apre l'elemento scelto; se non
  hai scelto nulla, la cartella mostrata. Le cartelle con una soluzione hanno la sua icona accanto al nome.
- Di una cartella si apre la soluzione, se c'è. Con più soluzioni si apre la prima in ordine alfabetico.
- Di un file che non è una soluzione si apre la sua cartella, e poi il file in una scheda.
- Se la cartella fa parte di un repository Git più grande, o ne contiene altri, Fantino chiede quale aprire.
- Su Windows, dal clic destro su un file `.sln` o `.slnx`, «Apri con» propone Fantino se lo hai installato con il
  programma di installazione.

### Da riga di comando

Il programma di installazione di Windows aggiunge il comando `fantino` al PATH. Con la versione portatile
scrivi il percorso completo dell'eseguibile, oppure aggiungi la sua cartella al PATH.

- `fantino C:\progetti\Negozio\Negozio.sln` apre quella soluzione.
- `fantino ~/progetti/Negozio` apre la cartella, o la soluzione che contiene.
- `fantino .` apre la cartella in cui ti trovi. La scheda mostra il nome vero della cartella.
- `fantino` senza percorso apre il progetto usato più di recente.
- Se il percorso non esiste, Fantino si apre lo stesso e la barra di stato dice «Il percorso ... non esiste».
- Se indichi un file che non è una soluzione, la barra di stato dice «... non è una soluzione né una cartella».
- `apri`, `cerca`, `leggi` e gli altri nomi di «Collegare un agente» sono comandi, non cartelle: per aprire una cartella
  che si chiama così scrivi `fantino ./cerca`.

### Una sola finestra

- Fantino ha sempre una sola finestra.
- Se è già aperto, un nuovo `fantino <percorso>` apre il progetto in una nuova scheda della stessa finestra e la porta
  in primo piano.
- Se il progetto ha già una scheda, Fantino attiva quella.

### I progetti recenti

- Premi «+», oppure «Menu» e poi «Progetti recenti»: l'elenco si apre subito sotto la voce.
- In cima c'è una casella di ricerca, già pronta. Scrivi una o più parole: restano i progetti che le contengono tutte,
  nel nome o nel percorso.
- Usa freccia su e freccia giù per scegliere, Invio per aprire, Esc per chiudere.
- Sotto «Progetto aperto» c'è il progetto attivo; sotto «Recenti» gli altri, dal più recente.
- L'elenco ha al massimo 15 progetti e non mostra quelli che non esistono più.

## Muoversi tra i progetti

- Ogni progetto aperto ha una scheda nella riga in alto. Fai clic su una scheda per cambiare progetto.
- La scheda attiva mostra il branch Git accanto al nome e, se ci sono, i commit da inviare («↑2») e da ricevere
  («↓3»). Un clic sul branch apre il menu del branch con le azioni Git e
  l'elenco dei branch.
- Mentre in un progetto è in corso un'operazione Git, la sua scheda mostra un segno di attività.
- Tornando su un progetto ritrovi vista, cartelle aperte, schede dei file e posizione nel testo.
- Cambiando progetto il testo delle schede si salva.
- Per chiudere un progetto usa la × della scheda, il clic con il tasto centrale o «Menu» e poi «Chiudi progetto».
  Fantino chiede conferma.
- L'ultimo progetto rimasto non si chiude.
- Con il clic destro su una scheda del progetto trovi «Copia percorso», «Mostra nella cartella» e «Chiudi le altre».
- Per uscire usa «Menu» e poi «Esci», oppure il pulsante Chiudi della finestra.

## L'albero dei file

### Soluzione, Cartelle e Modifiche

- In alto a sinistra scegli la vista: «Soluzione», «Cartelle» o «Modifiche».
- «Soluzione» mostra i progetti .NET come in Rider, con i file collegati raggruppati: per esempio `Ordini.razor.cs`
  sotto `Ordini.razor` e `appsettings.Development.json` sotto `appsettings.json`.
- Per vedere il file `.csproj` o `.slnx` fai clic destro sul progetto o sulla soluzione e scegli «Apri file di progetto»
  o «Apri file della soluzione».
- Nella vista Soluzione il file `.csproj` di un progetto non compare tra i suoi file, salvo con «Mostra tutti i file».
- «Cartelle» mostra i file come sono su disco, senza raggruppamenti.
- Un progetto aperto come cartella senza soluzione ha solo la vista Cartelle.
- Un clic su un file lo seleziona. Il doppio clic o Invio lo aprono.
- Un clic su una cartella la apre o la chiude. Su un file con file collegati la freccia apre il gruppo.

### Tastiera nell'albero

- Alt+1 porta lo stato attivo nell'albero. Premuto di nuovo dall'albero, chiude la colonna e torna al file.
- Freccia su e freccia giù cambiano riga.
- Freccia destra apre la cartella, freccia sinistra la chiude o sale alla cartella che la contiene. Inizio e Fine vanno
  alla prima e all'ultima riga.
- Esc torna al file senza chiudere la colonna.

### Creare, rinominare, spostare ed eliminare

- Fai clic destro su un file o una cartella, oppure usa Alt+Ins, Maiusc+F6, F6 e Canc sulla riga attiva.
- «Nuovo file...» e «Nuova cartella...» sono nel menu di cartelle e progetti e creano lì dentro. Con `Servizi/Ordini.cs` nasce anche la cartella
  `Servizi`.
- «Rinomina...» e «Sposta...» non cambiano il testo dei file: nomi delle classi e riferimenti restano come sono. Le
  schede aperte seguono il file e Git lo mostra come rinominato.
- Nella vista Soluzione l'operazione vale anche per i file collegati, elencati nella finestra. Per lasciarli dove sono
  togli la spunta a «Applica anche ai file collegati».
- «Elimina» sposta nel Cestino, dopo una conferma. Se il Cestino non c'è, per esempio su una cartella di rete, Fantino
  chiede se eliminare per sempre.
- Un file esistente non viene mai sostituito: la finestra dice «Esiste già...».
- Nei progetti .NET con il vecchio formato, che elenca i file uno per uno, Fantino aggiorna anche il file `.csproj`.
- Se un file `.csproj` cita ancora il vecchio nome, lo dice la barra di stato: un clic apre quella riga.

### Mostra tutti i file

- Il pulsante con l'occhio, «Mostra tutti i file», mostra anche i file normalmente nascosti: file nascosti, ignorati da
  Git, dentro `bin`, `obj`, `node_modules` e `.git`. Nella vista Soluzione mostra anche i file fuori dai progetti .NET.
- Questi file hanno un colore attenuato. Le loro cartelle portano la nota «fuori indice».
- Si aprono e si modificano come gli altri.

### Filtro e altri pulsanti

- «Filtra» apre la casella «Filtra per nome». Scrivendo restano solo i file il cui nome contiene il testo.
- Se nessun file corrisponde compare «Nessun file contiene "..."».
- Esc, la × o un nuovo clic su «Filtra» chiudono il filtro. L'albero torna com'era.
- «Vai al file aperto» mostra nell'albero il file della scheda attiva.
- «Espandi tutto» apre tutte le cartelle, tranne quelle fuori indice. «Comprimi tutto» le chiude.
- Puoi anche fare clic sul percorso del file nella barra di stato, in basso a sinistra, per vederlo nell'albero.

### Colori e righe cambiate

- Blu: file modificato o rinominato.
- Verde: file nuovo, anche se non è ancora in `git add`.
- Rosso: file in conflitto. Un file nuovo non è mai rosso.
- A destra di ogni file cambiato compaiono le righe aggiunte e tolte, per esempio «+17 -0». Per un file binario compare
  «binario».
- Una cartella o un progetto chiuso mostra la somma delle righe cambiate al suo interno. Aperto, non mostra numeri.
- Colori e numeri si riferiscono al file salvato su disco e si aggiornano da soli, anche dopo un commit o un cambio di
  branch fatti fuori da Fantino.

### La colonna di sinistra

- Trascina il bordo della colonna per allargarla o stringerla, fino quasi a farla sparire. Un doppio clic sul bordo la
  riporta alla larghezza iniziale.
- Sul bordo sinistro della finestra ci sono le icone «Progetto» e «Modifiche». Un clic sull'icona evidenziata chiude
  la colonna, un altro clic la riapre.
- Con la colonna chiusa il totale delle modifiche compare in basso a destra. Un clic lo apre nella vista Modifiche.

## Aprire e modificare i file

### Le schede dei file

- Ogni file aperto ha una scheda. Aprire un file già aperto attiva la sua scheda.
- Due file con lo stesso nome mostrano in grigio la cartella che li distingue.
- Chiudi una scheda con la ×, con il tasto centrale, con Ctrl+W o con Ctrl+F4.
- Ctrl+Shift+T riapre l'ultima scheda chiusa, nello stesso punto del file. Premilo ancora per riaprire quelle prima.
- Con il clic destro su una scheda trovi «Copia percorso», «Mostra nella cartella», «Chiudi», «Chiudi le altre» e
  «Chiudi tutte».
- Se le schede non entrano nella riga, scorri con la rotella oppure usa «⌄» a destra per vedere tutti i file aperti.
- Un lucchetto accanto al nome indica un file in sola lettura. Passa il mouse sul lucchetto per vedere il motivo.
- Un file più grande di 10 MB chiede conferma prima di aprirsi e si apre in sola lettura.
- Un file binario, o che non si riesce a leggere, si apre in una scheda con le sue informazioni al posto del testo:
  dimensione, date, tipo e, secondo il tipo, versione e icona di un programma, l'immagine, i dati di un certificato o
  il contenuto di un archivio. Da lì puoi aprirlo con il suo programma o mostrarlo nella cartella. Nella vista Modifiche
  un clic su un file binario mostra affiancate le informazioni dell'ultimo commit e del file su disco.

### Il salvataggio automatico

- Non devi salvare: il testo si salva da solo dopo 2 secondi senza digitare.
- Si salva anche quando cambi scheda o progetto, quando passi a un'altra finestra e quando chiudi.
- Ctrl+S salva subito tutto. La barra di stato dice «Salvato» o «Salvati N file».
- Il file mantiene codifica, fine riga e a capo finale.
- Ctrl+Z annulla, Ctrl+Shift+Z ripete. La cronologia resta finché la scheda è aperta, anche dopo il salvataggio.

### Più cursori e selezione a rettangolo

- Alt e trascinamento: selezioni un rettangolo, con un cursore per ogni riga.
- Alt+Maiusc+frecce: fai la stessa selezione da tastiera.
- Alt+Maiusc+clic: aggiungi un cursore.
- Digitazione, frecce, Canc, Backspace, Taglia, Copia e Incolla agiscono su tutti i cursori.
- Se incolli tante righe quanti sono i cursori, ogni cursore riceve la sua riga.
- Esc o un clic normale lasciano un solo cursore. Ctrl+Z annulla la modifica su tutti i cursori insieme.
- La selezione a rettangolo funziona anche nel confronto, per copiare.

### Aiuti mentre scrivi

- Tab indenta, Maiusc+Tab toglie un livello, anche su più righe selezionate. Fantino usa i tab o gli spazi che il file
  ha già. Invio mantiene l'indentazione e ne aggiunge una dopo una parentesi rimasta aperta.
- Le parentesi si chiudono da sole e, nel codice, anche le virgolette. Con del testo selezionato lo racchiudono.
- Con il cursore accanto a una parentesi, questa e la sua corrispondente sono evidenziate. Se è rossa, la
  corrispondente manca.
- Dopo due lettere compare l'elenco delle parole chiave del linguaggio: frecce per scegliere, Invio o Tab per inserire,
  Esc per chiudere. Ctrl+Spazio lo apre prima. L'elenco non propone nomi di classi o metodi del progetto.
- Ctrl+/ commenta le righe o toglie il commento. Ctrl+Shift+/ fa lo stesso con il commento a blocco; sulla tastiera
  italiana usa il tasto «/» del tastierino numerico.
- Con il cursore su una parola, le altre uguali nel file sono evidenziate.

### Cerca e sostituisci nel file

- Ctrl+F apre la ricerca in cima al file. Ctrl+R apre anche la riga «Sostituisci con».
- Se hai selezionato del testo su una riga, la ricerca parte da quello.
- Le opzioni sono Cc (maiuscole/minuscole), W (parola intera) e .* (espressione regolare).
- Invio va al successivo, Maiusc+Invio al precedente.
- «Seleziona tutti» mette un cursore su ogni corrispondenza.
- «Sostituisci» cambia la corrispondenza attuale, «Sostituisci tutto» tutte. Un solo Ctrl+Z annulla «Sostituisci tutto».
- La casella diventa rossa se non c'è nessuna corrispondenza o se l'espressione regolare non è valida. Passa il mouse
  sulla casella per leggere il motivo.
- Esc chiude il pannello.

### Vai alla dichiarazione in C# e Razor

Tieni premuto Ctrl e passa il puntatore su un nome per vederlo sottolineato. Usa Ctrl+clic oppure posiziona il cursore sul nome e premi Ctrl+B. Puoi usare anche il menu «Vai» dopo «Visualizza» e «Vai alla dichiarazione» nel menu del clic destro. Funziona nei file C# e Razor (`.razor` e `.cshtml`), anche nelle schede in sola lettura e nell'anteprima della ricerca. Le modifiche ancora da salvare partecipano alla ricerca.

Fantino apre il file e seleziona il nome della dichiarazione. Se rimane un solo candidato possibile, la barra di stato spiega il dubbio. Quando ci sono più candidati o parti di una dichiarazione, puoi filtrarli scrivendo, scegliere con le frecce e saltare con Invio o un clic. Esc chiude la tabella. Se la dichiarazione manca, leggi il motivo nella barra di stato.

Nei file Razor funzionano le parti di codice C#: i blocchi `@code` e `@{ ... }`, le espressioni come `@Titolo` o `@(totale + 1)`, `@if`, `@foreach` e le altre istruzioni, i valori come `@onclick="Salva"` e le direttive come `@inject` o `@inherits`. Funzionano anche i componenti:
- Ctrl+clic sul nome di un tag, per esempio `<Scheda>`, apre il file `.razor` del componente alla prima riga, anche se ha un file `.razor.cs`. Un tag in minuscolo, come `<div>`, non è un componente;
- Ctrl+clic su un attributo, per esempio `Titolo="..."`, `@bind-Valore="..."` o `@bind-Valore:after="..."`, porta al parametro del componente; se il componente non ha quel parametro, la barra di stato lo dice;
- un elemento dentro un componente che corrisponde a un suo parametro `RenderFragment`, per esempio `<Intestazione>` dentro `<Scheda>`, porta a quel parametro;
- da un uso C# del componente, per esempio `Scheda scheda;`, la tabella mostra le sue parti: prima il file `.razor`, poi il `.razor.cs`.

Il valore di un attributo scritto senza `@` è codice solo se il parametro del componente non è di tipo `string`; per un testo come `Titolo="Ordini"` la barra di stato dice che la navigazione vale solo per il codice. Nelle pagine `.cshtml` il valore di `asp-for` porta alla proprietà del tipo indicato da `@model`. Il markup e il testo non hanno navigazione: lì Ctrl+clic sposta solo il cursore.

Finché l'indice del progetto si costruisce o si aggiorna, il comando resta in attesa. Premi Esc o fai un altro clic nel testo per annullarlo.

### Trovare gli utilizzi

Per vedere dove si usa un nome, fai Ctrl+clic o premi Ctrl+B sulla sua dichiarazione, oppure premi Alt+F7 o Ctrl+Alt+F7 sulla dichiarazione o su un uso. Puoi usare anche «Vai > Trova utilizzi» e «Trova utilizzi» nel menu del clic destro. Fantino cerca in tutti i file C# e Razor del progetto, anche nel testo della scheda che stai scrivendo e non hai ancora salvato.

- Con un solo utilizzo, Fantino apre subito il file su quell'utilizzo.
- Con più utilizzi si apre la tabella «Utilizzi di <nome>», con il numero degli utilizzi. Quelli di cui Fantino non è sicuro, per esempio su una variabile di tipo sconosciuto, stanno in fondo nel gruppo «Possibili» e il titolo dice quanti sono, per esempio «Utilizzi di Totale: 12 + 3 possibili». Passa il mouse su una riga possibile per leggere il motivo.
- Se il nome non è usato da nessuna parte, la barra di stato dice «Nessun utilizzo di <nome> nel progetto».

La tabella funziona come quella delle dichiarazioni: scrivi per filtrare, scegli con le frecce, salta con Invio o un clic. Valgono anche gli usi in un tag di componente, come `<Scheda>`, e negli attributi dei parametri, come `Titolo="..."`, nei file Razor. Per un attributo come `[Obsoleto]` valgono anche gli usi scritti `[ObsoletoAttribute]`.

Se la ricerca dura più di un momento, la tabella si apre subito con la scritta «Ricerca...» e le righe compaiono mentre arrivano. Premi Esc per fermare la ricerca: la tabella resta aperta con le righe trovate fino a quel momento e la scritta «Ricerca fermata: risultati parziali». Premi di nuovo Esc per chiuderla. Un clic fuori dalla tabella o un altro comando di navigazione chiude la tabella e ferma la ricerca.

Se premi Alt+F7 su un uso con più dichiarazioni possibili, Fantino mostra prima la tabella delle dichiarazioni: scegli quella giusta e la ricerca degli utilizzi parte da lì.

Su Linux il desktop può riservarsi Ctrl+Alt+F7, per esempio per passare a un altro terminale del sistema, e allora il tasto non arriva a Fantino. In quel caso usa Alt+F7, il menu «Vai» o il clic destro.

### Classe madre e classi derivate

Posiziona il cursore su un tipo o su un membro e premi Ctrl+U per andare a ciò da cui eredita, oppure Ctrl+Alt+B per andare alle classi che ne ereditano. Trovi gli stessi comandi in «Vai > Classe madre» e «Vai > Classi derivate» e nel menu del clic destro, dove agiscono sul nome sotto il mouse. Funzionano anche su un uso del tipo, per esempio `Ordine ordine;`.

- Su un tipo, Ctrl+U porta alla classe madre e alle interfacce scritte dopo `:`, se sono nel progetto. Ctrl+Alt+B porta ai tipi del progetto che ne ereditano, anche attraverso altri tipi.
- Su un membro con `override`, o che implementa un membro di un'interfaccia, Ctrl+U porta al membro sovrascritto o implementato. Su un membro `virtual`, `abstract` o di un'interfaccia, Ctrl+Alt+B porta agli override e alle implementazioni.
- Con un solo risultato Fantino apre subito il file. Con più risultati si apre una tabella, per esempio «Tipi da cui eredita Ordine», «Membri base di Salva» o «Derivate di Documento», con le derivate dirette prima delle indirette. Funziona come la tabella delle dichiarazioni.
- Se Fantino non è sicuro di quale tipo sia scritto, per esempio perché lo stesso nome esiste in due namespace importati, i risultati stanno nel gruppo «Possibili».
- Se non c'è niente da mostrare, la barra di stato lo dice, per esempio «Documento eredita solo da tipi fuori dal progetto: ComponentBase» o «Nessuna classe derivata da Ordine nel progetto».

Nei file Razor `@inherits` vale come classe madre del componente e `@implements` come un'interfaccia: Ctrl+U sul tag di un componente, per esempio `<Scheda>`, mostra da cosa eredita, e Ctrl+Alt+B su una classe porta anche ai componenti `.razor` che la indicano con `@inherits`.

Su Linux il desktop può riservarsi Ctrl+Alt+B. In quel caso usa il menu «Vai» o il clic destro.

### Tornare alle posizioni visitate

Usa «Vai > Indietro» e «Vai > Avanti», i due tasti laterali del mouse oppure Ctrl+Alt+freccia sinistra e destra. Le posizioni si conservano separatamente per ogni progetto aperto. Su alcuni desktop Linux le combinazioni con Ctrl+Alt+frecce cambiano area di lavoro. In quel caso usa il menu o il mouse.

## Quando qualcosa cambia fuori da Fantino

Fantino non sovrascrive mai da solo un file scritto da un altro programma o da un agente.

### Il file cambia su disco

- Se la scheda non ha testo da salvare, il contenuto si aggiorna da solo. Il cursore resta sulla stessa riga.
- Se la scheda ha testo non ancora salvato, il salvataggio si ferma. In cima compare «Il file è cambiato su disco».
- Scegli «Ricarica dal disco» per prendere la versione su disco e perdere il tuo testo.
- Scegli «Salva il mio testo» per scrivere il tuo testo al posto della versione su disco.
- Finché non scegli, il file non si salva, nemmeno con Ctrl+S. La scheda mostra un «!» rosso.

### Il file non si salva

- Succede per esempio con il disco pieno, senza permessi o con il file bloccato da un altro programma.
- In cima compare una barra rossa «Salvataggio non riuscito: ...» con il pulsante «Riprova».
- Il testo resta nella scheda e Fantino continua a riprovare. Quando riesce, la barra e il «!» spariscono.

### Il file viene eliminato

- Se la scheda non ha testo da salvare, si chiude. La barra di stato dice «... è stato eliminato».
- Se la scheda ha testo non salvato, resta aperta con il nome barrato e il «!». In cima compare «Il file è stato
  eliminato dal disco».
- Premi «Ricrea il file» per salvarlo di nuovo con il testo della scheda. Fantino non lo ricrea mai da solo.

### Chiudere con testo non salvato

- Se chiudi una scheda, un progetto o la finestra e qualcosa non si può salvare, compare una conferma con l'elenco dei
  file e il motivo.
- «Chiudi senza salvare» chiude e perde quel testo. «Annulla» lascia tutto aperto.

### Sparisce tutto il progetto

- Se la cartella del progetto è stata spostata o cancellata, al clic sulla sua scheda la scheda sparisce. La barra di
  stato dice «... non esiste più».
- Se però avevi testo non salvato in quel progetto, la scheda resta. Al clic vedi l'albero vuoto e solo le schede con
  il testo non salvato.
- Seleziona il testo e copialo dove ti serve. Si perde solo se chiudi la scheda e confermi con «Chiudi senza salvare».
- Se la cartella torna al suo posto, fai di nuovo clic sulla scheda: il progetto si riapre e il testo c'è ancora.

## Cercare nei file

- Premi Ctrl+Shift+F o il pulsante «Cerca nei file» in alto.
- Se hai selezionato del testo, anche su più righe, la ricerca parte subito con quel testo.
- La ricerca parte da sola mentre scrivi, da 2 caratteri in su.
- Maiusc+Invio va a capo nella casella, per cercare blocchi su più righe.
- Nella seconda casella scrivi i tipi di file, per esempio `*.cs, *.razor`. Vuota vuol dire tutti i file.
- Scegli dove cercare: «Soluzione» (tutto il progetto), «Progetto» (il progetto .NET dell'elemento selezionato
  nell'albero o del file aperto) o «Cartella» (la cartella mostrata accanto ai pulsanti).
- «Includi file fuori indice» cerca anche nei file normalmente esclusi, come `bin` e `obj`.
- La riga sopra i risultati dice quanti sono, per esempio «128 risultati in 45 ms». Ne mostra al massimo 500.
- Freccia su e freccia giù scorrono i risultati. Con un testo su più righe usa Alt+frecce.
- Il risultato selezionato compare nell'anteprima in basso.
- Invio o doppio clic aprono il file alla riga trovata.
- La ricerca guarda i file salvati su disco. Esc la chiude.

## Cercare un file per nome

- Premi Ctrl+Shift+N. In alto compare la casella «Cerca un file per nome».
- Scrivi una parte del nome, senza badare a maiuscole e minuscole.
- Puoi scrivere anche le iniziali delle parole: «go» o «GO» trovano `GestioneOrdini.cs`.
- Puoi scrivere più lettere per parola: «gesord» trova lo stesso file.
- Prima compaiono i nomi che iniziano con il testo, poi quelli che lo contengono, poi quelli trovati per iniziali.
- Freccia su e freccia giù scelgono, Invio o doppio clic aprono.
- Esc o un clic fuori chiudono senza aprire nulla.
- Se non trova nulla compare «Nessun file trovato».
- Non trova i file fuori indice, come quelli in `bin` e `obj`.

## Anteprima Markdown

- Un file `.md` si apre con testo e anteprima affiancati.
- In alto a destra scegli «Solo testo», «Testo e anteprima» o «Solo anteprima».
- L'anteprima segue il testo mentre scrivi.
- Un clic su un collegamento a un file del progetto lo apre in una scheda. Un collegamento a un sito si apre nel
  browser del sistema.
- Le immagini del progetto si vedono. Le immagini da Internet non si scaricano: al loro posto vedi il testo alternativo
  e l'indirizzo.
- Nell'anteprima puoi selezionare e copiare, ma non modificare.

## Vedere le modifiche e il confronto

- Apri la vista «Modifiche», anche con Alt+0. Premuto di nuovo dall'elenco, Alt+0 chiude la colonna e torna al file.
- Il pulsante mostra sempre il numero di file cambiati e le righe aggiunte e tolte, per
  esempio «5 +16 -431».
- L'elenco mostra i file cambiati rispetto all'ultimo commit: blu i modificati e i rinominati, verde i nuovi, grigio
  barrato gli eliminati, rosso quelli in conflitto.
- I file sono raggruppati per cartella. Ogni cartella mostra quanti file cambiati contiene e la somma delle righe. Un clic
  la apre o la chiude; da tastiera usa le frecce destra e sinistra o Invio.
- Per tornare all'elenco unico premi «Raggruppa per cartella» nella barra in alto. La scelta vale per tutti i progetti e
  resta riaprendo Fantino.
- «Espandi tutto» e «Comprimi tutto» aprono e chiudono tutte le cartelle.
- Un clic su un file apre il confronto nella scheda «(modifiche)».
- Il confronto è in un unico testo: righe tolte su fondo rosso, righe aggiunte su fondo verde. Le parti uguali sono
  ripiegate in «N righe invariate» e si possono riaprire.
- I due pulsanti in alto a destra scelgono tra «Unificato», un unico testo, e «Affiancato»: a sinistra l'ultimo commit,
  a destra il file su disco. I due lati scorrono insieme. La scelta vale per tutti i confronti e resta riaprendo
  Fantino.
- Il confronto è in sola lettura. Aprendone un altro si riusa la stessa scheda.
- Sotto le tue modifiche ci sono due sezioni: «Altri progetti», con i progetti aperti nelle altre schede, e «Progetti
  recenti», con i recenti non aperti. Mostrano solo i progetti con modifiche. Un clic su un progetto apre l'elenco dei
  suoi file, «Apri» passa a quel progetto.
- Un clic sull'intestazione apre o chiude la sezione. «Progetti recenti» all'inizio è chiusa: finché resta chiusa
  Fantino non legge i recenti, così la vista resta leggera.
- Se il progetto non ha modifiche, la vista dice «Nessuna modifica nel progetto corrente».

### Scartare le modifiche di un file

- Fai clic destro sul file e scegli «Scarta modifiche...», oppure premi Ctrl+Alt+Z sulla riga attiva.
- La conferma dice cosa si perde. Con «Scarta» il file torna com'era nell'ultimo commit, anche se era stato eliminato o
  rinominato.
- Un file nuovo va nel Cestino. Le altre modifiche scartate non si possono recuperare.
- Se il file cambia su disco mentre la conferma è aperta, Fantino non lo tocca e te lo dice.

## Commit, pull, push e branch

### Scegliere i file e fare il commit

- Nella vista Modifiche ogni file del progetto ha una casella: i file con la casella piena entrano nel commit. All'inizio
  sono tutti scelti, anche i file nuovi.
- Un clic sulla casella toglie o rimette il file senza aprire il confronto. Da tastiera usa Spazio sulla riga attiva.
- La casella di una cartella sceglie o toglie tutti i suoi file; con un trattino ne è scelta solo una parte.
- La casella nella riga del progetto sceglie o toglie tutti i file. Con il filtro aperto vale solo per i file visibili.
- In fondo alla vista c'è l'area del commit: «Commit su main» e quanti file hai scelto, per esempio «4 di 5 file».
- Scrivi il messaggio e premi «Commit» o Ctrl+Invio. Ctrl+K porta il cursore nel messaggio da qualsiasi punto.
- Prima del commit Fantino salva i file scelti. Il commit contiene i file scelti come sono su disco, e solo quelli.
- Ogni progetto ha il suo messaggio, che resta anche cambiando progetto e si svuota quando il commit riesce.
- L'esito compare nella barra di stato, per esempio «Commit 3f2a1bc: 4 file».
- Un file in conflitto non si può scegliere: completa o annulla il merge con il programma che lo ha iniziato.
- «Commit senza branch» in giallo vuol dire che non sei su un branch: il commit non apparterrà a nessun branch.

### File preparati da un altro programma

- Un pallino giallo accanto al file vuol dire che un altro programma, per esempio il terminale con `git add`, ha
  preparato per il commit una versione diversa da quella su disco.
- Il commit usa sempre la versione su disco: se tra i file scelti ce n'è uno così, Fantino lo chiede prima con
  «Committa la versione su disco».
- I file che non scegli restano come li ha preparati l'altro programma.

### Fetch e pull

- «Fetch», nel menu del branch e nel menu «Git», scarica le novità da tutti i remoti e aggiorna il numero ↓ accanto al
  branch. I tuoi file non cambiano.
- «Pull» (Ctrl+T) scarica i commit del branch remoto collegato e li porta nel tuo branch. Prima salva i file aperti.
- Se anche tu hai commit da inviare, Fantino unisce le due parti con un commit di merge. Non usa mai il rebase, anche se
  Git è configurato per farlo.
- Le modifiche che non hai ancora committato restano. Se i commit ricevuti toccano proprio quei file, il pull non si fa,
  nessun file cambia e il riquadro elenca i file.
- Se i commit ricevuti sono in conflitto con i tuoi, il pull non si fa e tutto resta com'era: Fantino non risolve i
  conflitti.
- «Annulla» nella barra di stato ferma il download. Mentre il pull aggiorna i file non si può più annullare.

### Push

- Premi Ctrl+Shift+K, oppure fai clic sul branch nella scheda e scegli «Push...». La stessa voce è nel menu «Git».
- La finestra «Push» mostra dove vanno i commit, per esempio «main → origin/main», e i commit da inviare. Premi
  «Push» o Invio.
- Un branch nuovo va su un branch con lo stesso nome nel remoto, segnato «(nuovo)», che poi diventa il suo branch
  remoto collegato.
- Il push non è mai forzato.
- Durante il push la barra di stato mostra «Push in corso...» e «Annulla». Intanto puoi lavorare e cambiare progetto.
- Se passi a un altro progetto, la barra di stato indica a quale progetto si riferisce l'esito dell'operazione,
  per esempio «Officina - Commit 3f2a1bc: 4 file».

### Branch

- Fai clic sul nome del branch nella scheda del progetto. Sotto le azioni ci sono i branch locali, con quello corrente
  segnato da una spunta, e quelli remoti. Scrivi in «Cerca branch» per filtrarli, anche con più parole.
- Un clic, o Invio, su un branch locale passa a quel branch. Prima Fantino salva i file aperti.
- Le modifiche non committate restano nei file. Se il cambio ne sovrascriverebbe una, il branch non cambia e il riquadro
  elenca i file.
- Un clic su un branch remoto crea il branch locale collegato e ci passa; se c'è già, passa a quello.
- «Nuovo branch...» crea un branch dal commit in cui ti trovi. Togli la spunta da «Passa al nuovo branch» per restare
  dove sei.
- Se al posto del nome c'è un codice, per esempio `3f2a1bc`, non sei su un branch. Se lì hai fatto dei commit, prima di
  cambiare branch Fantino li elenca: «Crea un branch...» li conserva, «Cambia comunque» li lascia senza nome.
- Fantino non rinomina e non elimina i branch.

### Password e domande di Git

- Se Git chiede nome utente, password, token o passphrase, in basso a destra compare «Git chiede una risposta» con il
  progetto e la domanda di Git. Password, token e passphrase non si vedono mentre li scrivi.
- Invio invia la risposta, Esc annulla l'operazione. Puoi tornare al file e rispondere dopo.
- Fantino non conserva la risposta. Se vuoi che Git la ricordi, configura un gestore delle credenziali in Git, per
  esempio Git Credential Manager: la sua finestra compare come quando usi Git dal terminale.

### Operazioni in corso ed errori

- In un progetto c'è una sola operazione Git di Fantino alla volta.
- Chiudendo la finestra o il progetto durante un commit, Fantino aspetta la fine e poi chiude. Durante un
  push, un fetch o il download di un pull puoi scegliere «Interrompi e chiudi».
- Se un'operazione non riesce, in basso a destra compare un riquadro con il motivo. «Dettagli» mostra il testo completo
  di Git, che puoi selezionare e copiare. La × chiude il riquadro.

## Cronologia

- Premi Alt+9 o l'icona «Git» in fondo alla striscia di sinistra: in basso si apre il pannello Git. Alt+9 dal pannello lo
  chiude, Esc torna al file senza chiuderlo.
- A sinistra ci sono i commit del branch, dal più recente, con branch, tag, autore e data. «Tutti i branch» mostra anche
  quelli degli altri branch.
- Scegli un commit con un clic o con le frecce: a destra vedi messaggio, codice, autore e file cambiati. Il codice di un
  commit precedente porta a quel commit.
- Un clic su un file mostra le differenze introdotte da quel commit, nella scheda del confronto.
- Con il clic destro su un file del commit puoi confrontarlo con il file attuale, aprirlo o vederne la cronologia. Con il
  clic destro su un commit copi il codice o il messaggio.
- «Cerca nei commit» trova le parole in messaggio, autore, email e codice. Esc svuota la casella.
- Trascina il bordo in alto per cambiare l'altezza, quello in mezzo per la larghezza del dettaglio. Un doppio clic sul
  bordo in alto torna all'altezza iniziale.
- L'elenco si aggiorna da solo dopo commit, pull, push e cambi di branch, anche fatti con altri programmi.

### La storia di un file o di una cartella

- Fai clic destro sul file o sulla cartella nell'albero, sulla scheda o nella vista Modifiche e scegli «Mostra
  cronologia».
- Restano solo i commit che lo hanno cambiato. Scegliendone uno si apre subito il confronto di quel file.
- Se il file aveva un altro nome, i commit di allora mostrano «(come <vecchio percorso>)».
- Per più file o cartelle insieme sceglili nell'albero con Ctrl+clic, o con Maiusc+clic per un intervallo, poi clic
  destro e «Mostra cronologia di ... elementi».
- La × accanto a «File: ...» torna alla cronologia completa.

### La storia di alcune righe

- Seleziona le righe nel file, fai clic destro e scegli «Mostra cronologia della selezione».
- Restano solo i commit che hanno cambiato quelle righe, anche se il file aveva un altro nome. Scegliendone uno il
  confronto si apre proprio lì.
- Vale per il branch corrente. Le righe mai committate non hanno una cronologia.

## Blame: chi ha scritto una riga

- Fai clic con il tasto destro sui numeri di riga e scegli «Mostra blame».
- A sinistra compaiono data e autore dell'ultimo commit di ogni riga. Lo sfondo è più intenso per i commit più recenti.
- Passa il mouse su un'annotazione per vedere codice del commit, autore, data, ora e messaggio.
- Fai clic su un'annotazione per vedere i file cambiati in quel commit. Un clic su un file mostra il confronto con la
  versione precedente.
- Le righe non ancora committate non hanno annotazione.
- «Nascondi blame» toglie la colonna.
- La voce è disattivata per un file non in Git («(file non in Git)») e per un progetto senza Git («(progetto non sotto
  Git)»).

## Compilare

Nei progetti con .NET, cioè le soluzioni e le cartelle con un file `.csproj`, `.fsproj` o `.vbproj`, in alto a destra
c'è la barra di esecuzione con «Compila» (il martello) e «Ferma» (il quadrato rosso). Gli stessi comandi sono nel menu
«Esegui». Negli altri progetti la barra non c'è e le voci sono disattivate.

- **Ctrl+F9** compila la soluzione nella configurazione Debug. In una cartella senza soluzione compila il progetto .NET
  della configurazione scelta (vedi «Avviare»).
- Prima di compilare Fantino salva il testo non salvato delle schede del progetto. Se un file non si può salvare, la
  compilazione non parte e un riquadro in basso a destra elenca i file con il motivo.
- Durante la compilazione la barra di stato dice «Compilazione in corso...» con i secondi, e la scheda del progetto ha
  il segno di attività. Puoi continuare a scrivere, cercare e cambiare progetto: la compilazione va avanti.
- Alla fine la barra di stato dice com'è andata, con il numero di errori e avvisi. Se non riesce si apre il pannello
  «Compilazione», senza toglierti dal punto in cui stai scrivendo.
- **Ctrl+F2** o «Ferma» interrompe la compilazione e i programmi partiti per essa. Se lo premi mentre Fantino salva i
  file, i file si salvano ma la compilazione non parte.
- Due soluzioni nella stessa cartella sono due progetti: ciascuna ha la sua compilazione, il suo segno sulla scheda e il
  suo pannello.
- Fantino usa il .NET SDK installato, cercato a ogni compilazione: se lo installi con Fantino aperto, funziona subito.
  Se manca, il riquadro lo dice e «Scarica .NET SDK» apre la pagina per scaricarlo. Se il `global.json` chiede una
  versione che non c'è, il riquadro dice quale; «Dettagli» mostra il testo di `dotnet`.
- Su Windows le soluzioni con progetti nel vecchio formato, quello precedente allo stile SDK, si compilano con MSBuild
  di Visual Studio o di Build Tools for Visual Studio, se è installato.

### Il pannello Compilazione

Si apre con l'icona «Compilazione» in fondo alla striscia di sinistra, sopra quella di Git, o con «Visualizza >
Compilazione». In basso si vede un pannello alla volta: aprendo il pannello Git la Compilazione lascia il posto, e
viceversa. L'altezza è la stessa per tutti e due. Esc torna al file senza chiudere il pannello.

- A sinistra c'è l'elenco «Errori e avvisi», nell'ordine in cui la compilazione li scrive e ciascuno una volta sola. Ogni
  riga ha il messaggio, il codice, il file con riga e colonna e il progetto; il suggerimento mostra il percorso completo.
  «Errori» e «Avvisi» mostrano o nascondono quel tipo di righe.
- Un clic su una riga apre il file nel punto dell'errore e lascia il cursore nell'elenco: con le frecce passi alle altre
  righe. Invio apre il file e ti porta nel testo.
- A destra c'è l'output completo. La prima riga dice cosa si compila, con quale versione del .NET SDK e a che ora. I
  percorsi con la riga, come `Program.cs(12,5)`, e gli indirizzi web sono collegamenti: sottolineati al passaggio del
  mouse, si aprono con un clic.
- Nell'output puoi selezionare e copiare il testo; Ctrl+F cerca. Il clic destro offre «Copia», «Seleziona tutto» e
  «Pulisci», che svuota l'output mostrato e lascia l'elenco.
- Se scorri più in alto, l'output resta fermo e compare «Vai in fondo». Fantino tiene le ultime 50.000 righe; la prima
  riga dice quante se ne sono tolte. Una riga di oltre 10.000 caratteri si divide in più righe, che finiscono con «…».
- Ogni progetto ha la sua compilazione: cambiando progetto il pannello mostra quella del progetto attivo, che resta fino
  alla compilazione successiva.
- Chiudendo un progetto o la finestra con una compilazione in corso, Fantino chiede se fermarla.

## Avviare

Nella barra di esecuzione, prima di «Compila», c'è il selettore con il nome della configurazione da avviare; dopo ci
sono «Avvia» (il triangolo verde) e «Avvia con debugger» (l'insetto verde).

### Le configurazioni

- Fantino crea da solo una configurazione per ogni progetto .NET che produce un programma (non le librerie e non i
  progetti di test), con il nome del progetto. Se il progetto ha `Properties/launchSettings.json`, crea invece una
  configurazione per ogni profilo di tipo `Project`, per esempio «Officina.Web: https». Gli altri profili, come IIS
  Express, non compaiono.
- Dal profilo prende argomenti, cartella di lavoro, variabili d'ambiente, `applicationUrl` (come variabile
  `ASPNETCORE_URLS`) e l'apertura del browser. Se cambi il file, anche fuori da Fantino, le configurazioni si
  aggiornano; se il file non è valido, la barra di stato lo dice e resta la configurazione con il nome del progetto.
- Un clic sul selettore apre l'elenco: scegli la configurazione da avviare. Fantino la ricorda per ogni progetto, anche
  riaprendolo.
- «Modifica configurazioni...», in fondo all'elenco o nel menu «Esegui», apre la finestra delle configurazioni. «Dai
  progetti» sono quelle create da Fantino: si leggono ma non si cambiano, e il collegamento apre il file da cui
  vengono. «Duplica» ne fa una copia modificabile in «Mie configurazioni»; «Nuova» ne crea una vuota.
- Per le tue configurazioni scegli progetto, framework (se il progetto ne ha più di uno), argomenti (tra virgolette
  quelli con spazi, come nella riga di comando di Windows: `"C:\cartella\\"` per un percorso che finisce con la barra
  inversa), cartella di lavoro (vuota per la cartella del progetto) e variabili d'ambiente. Con «Chiedi a ogni
  avvio» il valore non si salva: Fantino lo chiede ogni volta, prima di compilare, e lo dimentica subito dopo.
- Le tue configurazioni stanno nei dati di Fantino, non nel repository.

### Avvia e Ferma

- **Maiusc+F10** o «Avvia» compila il progetto della configurazione e i progetti da cui dipende, poi avvia il programma
  e apre il pannello «Avvio». Se la compilazione non riesce, il programma non parte.
- **Alt+Maiusc+F10** apre l'elenco delle configurazioni: scegli con le frecce, Invio avvia.
- Mentre l'app è avviata la scheda del progetto ha un triangolo verde, anche se passi a un altro progetto.
- **Ctrl+F2** o «Ferma» chiude subito l'app e i programmi che ha avviato. Fantino non chiude mai programmi avviati fuori
  da Fantino. Se Fantino si chiude all'improvviso, si chiudono anche le app che ha avviato.
- Se l'app termina da sola, i programmi che ha avviato e che restano aperti non si chiudono, nemmeno quando chiudi
  Fantino, come negli altri IDE.
- Se l'app non si ferma entro 5 secondi, il riquadro di avviso lo dice e il progetto non si chiude: riprova con «Ferma».
- Con l'app avviata, «Avvia» chiede se fermarla e riavviarla; «Compila» chiede se fermarla per compilare.
- Per le app web con «Apri il browser» Fantino apre il browser quando l'app scrive «Now listening on:».
- L'app non riceve testo dalla tastiera: chi legge dalla console trova subito la fine. Le app per console non aprono una
  finestra nera; le app con finestre mostrano le loro.
- Su Linux le app per Windows Forms, WPF o .NET Framework non si avviano: «Avvia» è disattivato e il suggerimento dice
  perché. Su Windows le app .NET Framework si avviano direttamente.

### Il pannello Avvio

Si apre con **Alt+4**, con l'icona «Avvio» nella striscia di sinistra o con «Visualizza > Avvio». La prima riga dice la
configurazione, l'ora e il PID; seguono le righe dell'app, quelle dell'uscita degli errori in rosso. Alla fine compare
«Processo terminato con codice <n>» o «Processo fermato». Collegamenti, ricerca, «Pulisci» e «Vai in fondo» funzionano
come nel pannello Compilazione. Ogni avvio svuota il pannello.

### Avvia con debugger

- **Maiusc+F9** o «Avvia con debugger» fa come «Avvia», ma l'app parte sotto il debugger incluso in Fantino
  (`netcoredbg`): nel programma `Debugger.IsAttached` vale `true` fin dall'inizio. **Alt+Maiusc+F9** apre l'elenco delle
  configurazioni: Invio avvia con il debugger.
- La prima riga del pannello finisce con «con debugger» e la scheda del progetto ha un insetto verde.
- I messaggi che l'app scrive per il debugger, per esempio con `Debug.WriteLine`, compaiono in grigio.
- Se nell'app c'è un'eccezione che nessuno gestisce, l'app si ferma, Fantino viene in primo piano e in cima al pannello
  «Avvio» compare una barra rossa con il tipo e il messaggio dell'eccezione e l'elenco delle chiamate, con i file del
  progetto come collegamenti. Nell'output c'è il testo completo, con le eccezioni interne.
  - «Apri riga» apre la prima chiamata in un file del progetto, con la riga in rosso finché non sposti il cursore.
  - «Continua» lascia proseguire l'app, che di solito termina come farebbe senza debugger. Con il debugger incluso il
    codice d'uscita in quel caso è 0.
  - «Ferma» chiude l'app e il debugger, come Ctrl+F2.
- `Debugger.Break()` ferma l'app nello stesso modo: la barra dice «L'app è ferma nel debugger: Debugger.Break()», con
  «Continua» e «Ferma». Le eccezioni che l'app gestisce da sola non la fermano.
- Non ci sono ancora breakpoint, passo passo né variabili.
- Con il debugger chi legge dalla console aspetta, invece di trovare subito la fine come con «Avvia».
- «Avvia con debugger» è disattivato, e il suggerimento dice perché, per le app .NET Framework (usa «Avvia»), per le app
  a 32 bit (`PlatformTarget` `x86`) e se il debugger manca, per esempio in una versione di sviluppo di Fantino o se hai
  spostato l'eseguibile della versione portatile senza la cartella `netcoredbg`: in quel caso reinstalla Fantino.
- Se il debugger si chiude mentre l'app è avviata, Fantino ferma l'app e il riquadro di avviso dice «Avvio con debugger
  non riuscito» con il motivo.

## Pacchetti NuGet

Nei progetti con .NET il pannello «NuGet» mostra i pacchetti usati, quelli da aggiornare, vulnerabili o deprecati.
Si apre con l'icona «NuGet» nella striscia di sinistra, sopra «Compilazione», con «Visualizza > NuGet» o con «Gestisci
pacchetti NuGet...» nel menu del clic destro della soluzione, di un progetto .NET o di un file `.csproj`. Negli altri
progetti l'icona e la voce sono disattivate. Esc torna al file senza chiudere il pannello.

Per ora il pannello serve a vedere: installare, aggiornare e rimuovere pacchetti, la ricerca e «Più repository...»
arriveranno dopo. Fantino usa il .NET SDK installato, dalla versione 8.0.200, e la configurazione NuGet del progetto così
com'è: feed, credenziali e gestori delle credenziali. Non legge password e non modifica mai un `nuget.config`.

### L'elenco dei pacchetti

- In alto scegli l'ambito: «Tutta la soluzione» (o «Tutta la cartella») oppure un solo progetto .NET. Aperto dal clic
  destro su un progetto, l'ambito è quel progetto.
- I pacchetti diretti compaiono subito, letti dai file, con la versione scritta. Se la versione è in una proprietà,
  come `$(SerilogVersion)`, la riga mostra il valore e il suggerimento dice dove è definita. Se nei progetti il
  pacchetto ha versioni diverse, la riga dice «più versioni» e il suggerimento le elenca.
- Poi Fantino controlla i feed: la riga in cima dice «Controllo dei feed in corso...» e la barra di stato mostra i
  secondi e «Annulla». Se i pacchetti non sono ancora stati scaricati, prima fa il restore. Al termine compaiono:
  - la versione risolta, in grigio, quando è diversa da quella scritta, per esempio «1.* → 1.0.0»;
  - «↑ <versione>» in blu se il feed ha una versione più recente, e in cima «Aggiornabili: <N>»;
  - un segno rosso o giallo per le vulnerabilità, secondo la gravità;
  - il nome barrato per i pacchetti deprecati.
- «Transitivi», chiusa all'inizio, elenca i pacchetti che arrivano tramite altri pacchetti; il titolo dice quanti sono
  vulnerabili. Un pacchetto diretto in un progetto e transitivo in un altro resta tra gli installati, con i segni di
  tutti e due; il dettaglio dice in quale progetto arriva tramite altri.
- Se `dotnet` non riesce a leggere un solo progetto, in cima all'elenco compaiono il nome del progetto e il motivo; gli
  altri progetti si vedono lo stesso.
- Il .NET SDK 10.0.1xx non elenca i pacchetti di un progetto che ha un framework di piattaforma (per esempio
  `net10.0-windows` o `net10.0-browser`) e riferimenti con condizioni su `TargetFramework`: Fantino lo dice in cima
  all'elenco. Con il .NET SDK 10.0.300 o successivo funziona; i pacchetti diretti letti dai file si vedono comunque.
- I progetti con `packages.config` hanno un gruppo a parte, in sola lettura.
- Con le frecce scegli il pacchetto; a destra il dettaglio mostra, per ogni progetto, la versione, i framework, le
  condizioni («solo se ...»), le vulnerabilità con il collegamento all'avviso e il motivo della deprecazione con
  l'alternativa.
- «Pre-release» fa considerare anche le versioni pre-release negli aggiornamenti; la scelta resta per ogni progetto.
  Senza «Pre-release», se hai installato una pre-release e il .NET SDK propone solo una pre-release più recente, il
  dettaglio lo dice, perché in quel caso il .NET SDK non indica la versione stabile più recente.
- Il controllo dei feed si fa all'apertura del pannello e con «Ricarica», mai da solo a intervalli; se apri il pannello
  durante una compilazione, parte quando la compilazione finisce. «Restore» fa il restore della soluzione o dei progetti
  della cartella.

### Feed e accesso

- «Feed» mostra i feed nell'ordine di NuGet, con l'indirizzo o la cartella, «disattivato» se lo è e il `nuget.config`
  che lo definisce: un clic lo apre. «‹ Pacchetti» torna all'elenco. Utente, password e token scritti nell'indirizzo
  non si mostrano mai, neanche nei messaggi. Su Linux una cartella scritta con le barre inverse, come `..\feed`, non
  vale: NuGet non la riconosce, e Fantino la segnala come cartella che non esiste.
- Se un feed non risponde o rifiuta l'accesso, gli altri si usano lo stesso e in cima all'elenco compare il motivo.
- Se un gestore delle credenziali chiede di accedere, per esempio con un codice da scrivere nel browser, in basso a
  destra compare «NuGet chiede di accedere» con il messaggio, gli indirizzi cliccabili e «Copia codice». Gli indirizzi
  restano apribili, senza utente, password e parametri che sembrano segreti. Il resto di Fantino resta utilizzabile;
  «Annulla» interrompe l'operazione.

### Operazioni in corso

- In un progetto c'è un'operazione NuGet alla volta, e mai insieme a una compilazione, anche quella che fa «Avvia»:
  durante una delle due i comandi dell'altra sono disattivati. Un'app già avviata non impedisce le operazioni NuGet.
  Cambiando progetto l'operazione continua e la scheda del progetto mostra il segno di attività.
- «Annulla» nella barra di stato interrompe l'operazione e i processi partiti per essa.
- Chiudendo un progetto o la finestra durante un'operazione NuGet, Fantino chiede se interromperla.
- Se il restore non riesce, i pacchetti restano visibili e in cima compare «Restore non riuscito» con «Dettagli», che
  mostra il testo di `dotnet`, e «Riprova».

## Collegare un agente

Un agente, per esempio un assistente di programmazione, può usare Fantino per mostrarti il codice: aprire un file a una
riga, evidenziare delle righe con una nota, mostrare differenze e modifiche proposte, accompagnarti in un percorso a
tappe, cercare nel progetto e leggere ciò che hai aperto. Può anche compilare e avviare i progetti che hai aperto e
leggere i pannelli «Compilazione» e «Avvio». Gli agenti non modificano file, non cambiano il testo delle schede, non
fanno commit e non fermano né chiudono nulla.

### Come si collega

- «File > Collega un agente...» mostra il comando da dare all'agente, con il percorso completo di Fantino e `mcp`, e un
  esempio di configurazione MCP in JSON. «Copia» copia l'uno o l'altra negli appunti.
- Con la configurazione MCP l'agente avvia `fantino mcp` e trova gli strumenti `apri`, `evidenzia`, `diff`, `cerca`,
  `stato`, `leggi`, `percorso`, `compila`, `avvia` e `output`, con descrizioni in italiano.
- Gli stessi comandi funzionano dalla riga di comando, per esempio `fantino apri src/Ordini.cs:42`. `fantino --help`
  li elenca, `fantino <comando> --help` spiega i parametri, `fantino --versione` scrive la versione. Con `--json` la
  risposta è un oggetto JSON con gli stessi dati.
- Il codice di uscita è 0 se il comando è riuscito, 1 se non è riuscito (per esempio un file che non esiste), 2 se
  Fantino non è raggiungibile o il comando non è valido.

### Sicurezza

- I comandi arrivano solo dal canale che Fantino usa già per avere una sola finestra: una named pipe su Windows, un
  socket su Linux, accessibili solo al tuo utente su questo computer. Fantino non apre porte di rete e nessuna pagina
  web può dare comandi.
- Prima di mandare un comando, `fantino` controlla che il canale sia di un Fantino del tuo utente; se non lo è dice «Il
  canale di Fantino è occupato da un programma di un altro utente» e non manda nulla.
- Gli agenti vedono solo i file dei progetti: un percorso che, attraverso un collegamento o una junction, porta fuori
  dal progetto viene rifiutato con «... porta fuori dal progetto».
- Ogni comando ricevuto si vede nella barra di stato, per esempio «Agente: aperto Ordini.cs:42».

### I comandi

- `apri <file>[:<riga>[:<colonna>]]`: attiva il progetto del file, aprendolo se serve, apre il file con la riga al
  centro e porta Fantino in primo piano. Un file che non esiste o binario non si apre e la risposta dice perché.
- `evidenzia <file> <riga>[-<riga fine>] [--nota <testo>]`: come `apri`, e colora le righe. Con `--nota` sopra la
  prima riga compare un riquadro «Agente» con la nota e una ×. L'evidenziazione segue le righe mentre scrivi e sparisce
  con Esc nel testo, con la × o quando l'agente evidenzia altro nello stesso progetto.
- `diff <file>`: apre il confronto con l'ultimo commit. Con `--rif <commit o branch>` il confronto è con quella versione
  e la scheda si chiama, per esempio, «Ordini.cs (main)».
- `diff <file> --proposta <file con il testo>` (o `-` per lo standard input): confronta il file su disco con il testo
  proposto dall'agente. La scheda si chiama «Ordini.cs (proposta)», in cima dice «Modifica proposta da un agente: il file
  non è stato cambiato» ed è in sola lettura: per applicare la proposta la scrivi tu, o la applica l'agente per conto
  suo.
- I confronti chiesti da un agente sono tutti in sola lettura: per modificare il file aprilo nella sua scheda.
- `cerca <testo>` con `--regex`, `--maiuscole`, `--parola`, `--filtro <modelli>` e `--fuori-indice`: cerca nel progetto
  della cartella da cui parte il comando (o di `--cartella`) e risponde con file, riga, colonna e testo, fino a 2000
  risultati. Senza `--mostra` in Fantino cambia solo la barra di stato; con `--mostra` si apre anche la ricerca nei file.
- `stato`: progetto attivo e branch, file della scheda attiva e se ha testo non salvato, cursore, selezioni, schede
  aperte e percorso a tappe.
- `leggi <file> [--da <riga>] [--a <riga>]`: il testo come lo vedi tu, anche non salvato, con l'indicazione «testo non
  salvato». Un file oltre 10 MB si legge solo indicando le righe, e ogni lettura restituisce al massimo 8 MB di testo:
  oltre, la risposta chiede un intervallo più piccolo.
- Se Fantino è chiuso, `apri`, `evidenzia`, `diff`, `percorso` e `cerca --mostra` lo aprono; gli altri rispondono
  «Fantino non è aperto». Se Fantino aspetta una tua risposta in una conferma, i comandi che mostrano qualcosa
  rispondono subito «Fantino sta aspettando una risposta dell'utente» e non cambiano nulla; `stato`, `leggi` e `cerca`
  rispondono lo stesso.
- I comandi valgono per i file dei progetti aperti o recenti. Il progetto di un file è quello che lo contiene, il più
  interno se sono uno dentro l'altro.

### Compilare e avviare

`compila`, `avvia` e `output` valgono solo per i progetti aperti nelle schede di Fantino e non cambiano il progetto
attivo. Il progetto è quello che contiene il percorso indicato o, senza percorso, la cartella da cui parte il comando;
per un progetto solo recente la risposta è «<progetto> non è aperto in Fantino».

- `compila [<percorso>]`: compila come «Compila», salvando prima i file. Nel pannello «Compilazione» la prima riga
  finisce con «chiesta da un agente» e nella barra di stato compare «Agente: compilazione avviata». Il comando aspetta
  la fine e risponde con l'esito, la durata, tutti gli errori e i primi 200 avvisi, ciascuno come lo scrive MSBuild
  (file, riga, colonna, codice, messaggio e progetto .NET). Con errori il codice di uscita è 1.
- `avvia [<percorso>] [--configurazione <nome>] [--debugger]`: compila e avvia la configurazione indicata o quella
  scelta nel progetto, come «Avvia» o «Avvia con debugger». Risponde appena l'app è partita, con il suo PID, oppure con
  gli errori della compilazione; non aspetta la fine dell'app. Se la configurazione non esiste, la risposta elenca
  quelle disponibili.
- Se la configurazione ha valori da chiedere a ogni avvio, Fantino viene in primo piano e ti mostra la finestra «Valori
  per ...»: i valori li scrivi tu, l'agente non li vede e non può darli. Con «Annulla» l'agente riceve «Avvio annullato
  dall'utente».
- Un'app già aperta non viene mai fermata: se è aperta l'app del progetto, o un programma della cartella di output dei
  progetti da compilare aperto fuori da Fantino, `compila` e `avvia` non fanno nulla e rispondono, per esempio,
  «Officina.exe è aperto (PID 4242): chiudilo e riprova». Fantino non ti chiede nulla: chiudi tu l'app, se vuoi.
- `output [<percorso>] [--compilazione] [--righe <N>]`: le ultime righe del pannello «Avvio», o con `--compilazione` di
  «Compilazione», 200 se non indichi il numero e al massimo 5000, con lo stato: in corso con il PID, ferma nel debugger
  o per un'eccezione non gestita (con il testo dell'eccezione), terminata con il codice, fermata, non avviata; per la
  compilazione in corso, riuscita, non riuscita o fermata. Non cambia nulla, salvo la barra di stato.
- Puoi sempre fermare tu con «Ferma» una compilazione o un'app avviate da un agente: l'agente riceve «Fermato
  dall'utente». Se è l'agente a interrompere la richiesta, la compilazione o l'avvio continuano in Fantino.
- Se è in corso una compilazione o un'operazione NuGet nel progetto, o Fantino aspetta una tua risposta in una
  conferma, `compila` e `avvia` rispondono subito con il motivo, per esempio «È in corso una compilazione nel progetto
  Officina». Mentre una compilazione chiesta da un agente è in corso, gli altri comandi degli agenti funzionano.

### Il percorso a tappe

L'agente può prepararti una visita guidata del codice: `fantino percorso giro.json`, con un file come questo.

```json
{ "titolo": "Come si calcola il totale",
  "tappe": [
    { "file": "src/Ordini.cs", "riga": 40, "fine": 52, "nota": "Qui parte il calcolo." },
    { "file": "src/Sconti.cs", "riga": 12, "nota": "Lo sconto si applica prima dell'IVA." } ] }
```

- Sotto le schede dei file compare la barra «Percorso: <titolo>» con «Tappa 1 di 2», i pulsanti «Indietro»
  (Ctrl+Alt+freccia su), «Avanti» (Ctrl+Alt+freccia giù), «Elenco» e ×, e sotto la nota della tappa.
- A ogni tappa il file si apre alla riga e le righe della tappa sono evidenziate. «Elenco» mostra tutte le tappe con la
  prima riga della nota: un clic o Invio porta lì.
- Se il file di una tappa non c'è più, la barra dice «File non trovato» e puoi andare avanti. Le righe sono quelle
  indicate dall'agente: se il file è cambiato nel frattempo, la tappa può non corrispondere più.
- Il percorso resta mentre lavori e cambi progetto; si chiude con la ×, con un nuovo percorso nello stesso progetto o
  chiudendo il progetto.

## Impostazioni e aggiornamenti

«File > Impostazioni...» (**Ctrl+Alt+S**, come in Rider) apre la finestra «Impostazioni». A sinistra ci sono le sezioni,
per ora solo «Aggiornamenti». Ogni scelta vale subito, per tutti i progetti, e resta anche dopo un aggiornamento. Esc o
«Chiudi» chiudono la finestra.

### La sezione Aggiornamenti

- Mostra la versione installata e quando Fantino ha controllato l'ultima volta. «Cerca ora» controlla subito e scrive
  accanto l'esito: «Fantino è aggiornato», la versione nuova o «Impossibile controllare» con il motivo.
- «Controlla gli aggiornamenti»: «Ogni 24 ore» (all'inizio), «A ogni avvio», «Ogni settimana» o «Solo a mano». Con
  «Solo a mano» Fantino non si collega mai a Internet da solo.
- «Canale»: «Stabile» propone solo le versioni senza suffisso, «Alpha» anche le alpha. All'inizio vale il canale della
  versione installata. Una versione stabile più recente si propone anche nel canale «Alpha».
- «Quando c'è una versione nuova»: «Avvisa e chiedi» (all'inizio), «Scarica e chiedi prima di installare» o «Scarica e
  installa alla chiusura di Fantino». Nella versione portatile e su Linux la scelta è disattivata: Fantino ti avvisa e
  apre la pagina della release, l'aggiornamento lo installi tu.
- «File > Cerca aggiornamenti» controlla subito e scrive l'esito nella barra di stato.

### Quando c'è una versione nuova

- Il controllo avviene in secondo piano, qualche secondo dopo l'apertura, e chiede a GitHub solo l'elenco delle
  versioni. Senza connessione non dice nulla e riprova più tardi. È l'unico collegamento a Internet di Fantino.
- Se c'è una versione nuova compare un'icona blu a destra nella riga in alto, prima dei pulsanti della finestra, con il
  suggerimento «Fantino <versione> disponibile». Nient'altro interrompe il lavoro. Con «Scarica e chiedi» l'icona compare
  a download finito; con «Scarica e installa alla chiusura» dice «Fantino <versione> si installerà alla chiusura».
- Un clic sull'icona apre un riquadro con versione, data e note della release:
  - «Installa e riavvia» scarica il programma di installazione mostrando l'avanzamento, ne controlla la firma, poi chiude
    Fantino con le stesse domande del pulsante Chiudi (file non salvati, compilazioni e app in corso), installa e riapre
    Fantino con i progetti e le schede di prima. Se rispondi «Annulla» a una domanda non cambia nulla.
  - «Più tardi» nasconde l'icona fino alla prossima apertura di Fantino.
  - «Salta questa versione» non la propone più. «Cerca ora» e «Cerca aggiornamenti» la mostrano lo stesso.
  - Nella versione portatile e su Linux al posto di «Installa e riavvia» c'è «Apri la pagina della release».
- Se il download o il controllo della firma non riescono, il riquadro dice «Aggiornamento non riuscito» con il motivo e
  non cambia nulla. Fantino installa solo programmi firmati con la chiave dei suoi autori.
- Durante l'aggiornamento Git non si installa, anche se manca: per installarlo usa il programma di installazione a mano.

## Aiuto e versione

- Nel menu «Aiuto» trovi la guida, le novità di ogni versione e la pagina per segnalare un problema, che si aprono nel
  browser.
- «Informazioni su Fantino» mostra la versione installata, il commit da cui è compilata, il sistema e la WebView.
  «Copia informazioni» le copia negli appunti: incollale quando segnali un problema.

## Scorciatoie

Il pulsante a tre linee in alto a sinistra («Menu») apre i menu «File», «Modifica», «Cerca», «Visualizza», «Vai», «Git» ed «Esegui», con
i comandi e la loro scorciatoia. Passa il mouse da un nome all'altro per cambiare menu.

| Tasti | Cosa fanno |
|---|---|
| Ctrl+Shift+F | Cerca nei file |
| Ctrl+O | Apri un progetto, una cartella o un file |
| Ctrl+Shift+O | Progetti recenti |
| Ctrl+Shift+N | Cerca un file per nome |
| Ctrl+Alt+S | Impostazioni |
| Ctrl+clic, Ctrl+B | Vai alla dichiarazione del nome, nei file C# e Razor; sulla dichiarazione, trova gli utilizzi |
| Alt+F7, Ctrl+Alt+F7 | Trova gli utilizzi del nome, nei file C# e Razor |
| Ctrl+U | Vai alla classe madre o al membro sovrascritto, nei file C# e Razor |
| Ctrl+Alt+B | Vai alle classi derivate o agli override, nei file C# e Razor |
| Ctrl+Alt+freccia sinistra e destra | Torna alla posizione visitata precedente o vai alla successiva |
| Ctrl+F | Cerca nel file |
| Ctrl+R | Cerca e sostituisci nel file |
| Ctrl+S | Salva subito tutti i file |
| Ctrl+Z | Annulla |
| Ctrl+Shift+Z | Ripeti |
| Tab, Maiusc+Tab | Aggiungi o togli un livello di indentazione |
| Ctrl+D | Duplica la riga o la selezione |
| Ctrl+Y | Elimina la riga |
| Ctrl+Shift+freccia su e giù | Sposta la riga |
| Ctrl+/, Ctrl+Shift+/ | Commento di riga e a blocco |
| Ctrl+Spazio | Elenco delle parole chiave |
| Ctrl+W, Ctrl+F4 | Chiudi la scheda del file |
| Ctrl+Shift+T | Riapri l'ultima scheda del file chiusa |
| Alt+1 | Apri l'albero o torna al file |
| Alt+0 | Apri la vista Modifiche o torna al file |
| Alt+9 | Apri la cronologia o torna al file |
| Alt+Ins | Su una cartella dell'albero, nuovo file o nuova cartella |
| Maiusc+F6, F6, Canc | Nell'albero, rinomina, sposta ed elimina |
| Spazio | Nella vista Modifiche, scegli o togli il file o la cartella per il commit |
| Ctrl+K | Scrivi il messaggio del commit |
| Ctrl+Invio | Nel messaggio, fai il commit |
| Ctrl+Alt+Z | Nella vista Modifiche, scarta le modifiche del file |
| Ctrl+T | Pull |
| Ctrl+Shift+K | Push |
| Ctrl+F9 | Compila |
| Ctrl+F2 | Ferma la compilazione o l'app avviata |
| Maiusc+F10 | Avvia la configurazione scelta |
| Alt+Maiusc+F10 | Scegli la configurazione e avviala |
| Maiusc+F9 | Avvia la configurazione scelta con il debugger |
| Alt+Maiusc+F9 | Scegli la configurazione e avviala con il debugger |
| Alt+4 | Apri il pannello Avvio o torna al file |
| Ctrl+Alt+freccia su e giù | Con un percorso a tappe, tappa precedente e successiva |
| Alt+trascinamento | Selezione a rettangolo |
| Alt+Maiusc+frecce | Selezione a rettangolo da tastiera |
| Alt+Maiusc+clic | Aggiungi un cursore |
| Esc | Lascia un solo cursore, chiude pannelli e ricerche |
| Ctrl+X, Ctrl+C, Ctrl+V, Ctrl+A | Taglia, Copia, Incolla, Seleziona tutto |
| Invio, Maiusc+Invio | Corrispondenza successiva e precedente nel file |
| Alt+frecce | Risultati della ricerca nei file con testo su più righe |
| Clic con il tasto centrale | Chiudi la scheda del file o del progetto |

Ctrl+G non fa nulla: in Rider ha una funzione che Fantino non ha ancora.

## Cosa Fantino non fa ancora

- Trascinare, copiare e incollare file nell'albero, o lavorare su più file insieme.
- Rinominare ed eliminare i branch, annullare un commit, il grafico dei branch.
- Risolvere i conflitti di un merge.
- Scartare solo alcune righe di un file, o più file insieme.
- Sostituire testo in più file insieme.
- Breakpoint, passo passo, stack delle chiamate e variabili nel debugger.
- Cercare, installare, aggiornare e rimuovere pacchetti NuGet, anche su più repository.
- Trovare la classe madre e le derivate, completamento oltre le parole chiave, errori mentre scrivi, formattazione automatica.
- Trascinare o affiancare le schede.
- Cambiare scorciatoie o tema.
- Compilare e avviare da un agente.
- Funzionare su Mac.

## Problemi frequenti

### Dopo «Installa e riavvia» Fantino si è riaperto senza aggiornarsi

Il programma di installazione aspetta fino a 30 secondi che Fantino sia chiuso. Se l'eseguibile è ancora in uso, per
esempio da `fantino mcp` di un agente collegato, non installa nulla e riapre Fantino com'era. Chiudi l'agente, o la
sessione che lo usa, e riprova. Il registro dell'ultimo tentativo è `installazione.log` nella cartella
dei dati di Fantino (`%LOCALAPPDATA%\net.maxeo.fantino`).

### «Compilazione non riuscita: alcuni file di output sono usati da un altro programma»

Il programma che stai compilando è aperto, per esempio avviato da un terminale o da un altro IDE: Windows non lascia
sostituire i suoi file. Il riquadro dice quale programma, con il suo PID. Fantino non lo chiude: chiudilo tu e compila di
nuovo.

### Su Linux con XFCE Ctrl+F4 cambia area di lavoro

XFCE usa Ctrl+F4 per le aree di lavoro. Per chiudere la scheda usa Ctrl+W.

### Su Linux Ctrl+Alt+freccia su e giù cambiano area di lavoro

Alcuni desktop usano Ctrl+Alt+freccia su e giù per cambiare area di lavoro, e Fantino non li riceve. Per il percorso a
tappe usa «Avanti» e «Indietro» nella barra, oppure togli la scorciatoia nelle impostazioni della tastiera del desktop.

### Su Windows la risposta di `fantino` compare dopo il prompt

`fantino` è un programma a finestre: in un terminale aperto a mano PowerShell e il Prompt dei comandi non aspettano che
finisca, quindi la risposta può comparire dopo il prompt e il codice di uscita non si legge. Gli agenti leggono l'uscita
del comando e non hanno questo problema. A mano aggiungi `| more`, per esempio `fantino stato | more`.

### Su Linux con XFCE Alt+trascinamento sposta la finestra

XFCE usa Alt+trascinamento per spostare le finestre. Per la selezione a rettangolo usa Alt+Maiusc+frecce.
Alt+Maiusc+clic per aggiungere un cursore funziona.

### Su Linux «Mostra nella cartella» non evidenzia il file

Su Linux si apre la cartella che contiene il file, ma il file non viene selezionato. Su Windows sì.

### Il file non si modifica

Guarda se la scheda ha il lucchetto. Il file può essere in sola lettura su disco, più grande di 10 MB o con caratteri non
validi per la sua codifica. Anche il confronto «(modifiche)» è in sola lettura.

### La ricerca nei file non trova il testo appena scritto

La ricerca guarda i file salvati. Premi Ctrl+S e cerca di nuovo.

### Un'espressione regolare funziona con Ctrl+F ma non con Ctrl+Shift+F

La ricerca nei file non accetta la ricerca in avanti o all'indietro, come `(?=...)`, né i riferimenti all'indietro, come
`\1`. La riga sopra i risultati dice il motivo.

### La ricerca per nome non trova un file

Non cerca nei file fuori indice, come `bin`, `obj` e i file ignorati da Git. Usa l'albero con «Mostra tutti i file».

### Un file aperto non è evidenziato nell'albero

Nella vista Soluzione i file fuori dai progetti .NET e il file `.csproj` si vedono solo con «Mostra tutti i file».
Accendilo oppure passa alla vista Cartelle.

### La scheda ha un «!» rosso

Il testo della scheda non è salvato. Passa il mouse sulla scheda per leggere il motivo e usa i pulsanti della barra in
cima al file.

### «Git non sa con quale nome firmare i commit»

- Al primo commit su un computer nuovo Fantino chiede nome ed email. Valgono per tutti i repository del computer, come
  `git config --global`.

### «Un altro programma sta usando il repository Git»

- Il terminale, Rider o un agente stanno usando Git. Riprova tra qualche secondo.
- Se il messaggio resta e nessun programma sta usando Git, è rimasto il file `.git/index.lock`. Fantino non lo
  cancella: eliminalo tu solo se sei sicuro che nessuno lo stia usando.

### «Un controllo del repository lo ha rifiutato»

- Un hook del repository, per esempio `pre-commit`, ha fermato il commit. «Dettagli» mostra il suo messaggio.
- File, messaggio e scelta dei file restano come prima: correggi e premi di nuovo «Commit».

### «I file selezionati sono cambiati su disco»

- Un altro programma, per esempio un agente, ha cambiato un file dopo l'ultimo aggiornamento dell'elenco. Il commit
  non è stato fatto: controlla le modifiche e riprova.

### «Impossibile scartare le modifiche»

- Il riquadro dice il motivo, per esempio «file bloccato da un altro programma». Il file è rimasto com'era: chiudi il
  programma che lo usa e riprova.

### «Il file di progetto non è stato aggiornato»

- Il riquadro dice il motivo, per esempio testo non salvato nella scheda del file `.csproj`. I file sono a posto, ma il
  progetto non li conosce: salva il file `.csproj` e aggiungi o togli a mano le righe indicate.

### «Push rifiutato»

- «Il branch remoto ha commit che non hai»: qualcun altro ha fatto push prima di te. Premi «Pull» nel
  riquadro, poi ripeti il push.
- «Push rifiutato da origin»: il server non accetta il push, per esempio perché il branch è protetto. «Dettagli»
  mostra il messaggio del server.

### «Pull non fatto»

- «I commit ricevuti cambiano file che hai modificato»: fai il commit di quei file, poi ripeti il pull.
- «I commit ricevuti sono in conflitto con i tuoi»: le stesse righe sono cambiate da tutte e due le parti. Fai il merge
  con un altro programma, per esempio Rider o il terminale.
- «Per unire i commit ricevuti con i tuoi serve Git 2.38 o successivo»: aggiorna Git.

### «Cambio di branch non fatto»

- «Ha versioni diverse di file che hai modificato»: fai il commit di quei file, poi riprova.
- «Esiste già un branch locale non collegato»: c'è un tuo branch con lo stesso nome di quello remoto, ma è un altro.
- «È già aperto in un'altra cartella»: il branch è in uso in un'altra cartella di lavoro creata con `git worktree`.

### «Il branch remoto non esiste più»

- Qualcuno ha eliminato sul remoto il branch collegato al tuo. Un push lo crea di nuovo.

### «Accesso negato» o «Impossibile raggiungere»

- «Accesso negato»: nome utente, password o token non sono validi. Controlla le credenziali configurate in Git.
- «Impossibile raggiungere»: il remoto non risponde. Controlla la rete e l'indirizzo del remoto.
- Se il push resta fermo, premi «Annulla» nella barra di stato e poi controlla con un fetch se il remoto ha ricevuto i
  commit.
