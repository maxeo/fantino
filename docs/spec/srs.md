# SRS · Fantino - Fase 1 "Leggere, cercare e scrivere"

Questo documento dice cosa deve fare Fantino alla fine della fase 1. La fase è conclusa quando si può consultare e
ritoccare un progetto .NET reale senza aprire Rider: leggere i file, cercare, controllare le modifiche fatte da altri o
da un agente, correggere e salvare un file, vedere chi ha scritto una riga.

Rispetto al piano, entrano nella fase 1 anche la scrittura nei file, l'anteprima dei file Markdown e il blame, che il
piano metteva nella fase 2. Il resto di Git resta nella fase 2.

Segni usati:
- **(già nel prototipo)**: il prototipo della fase 0 si comporta già così.
- **(da confermare)**: obiettivo ancora da verificare.

Parole usate:
- **Progetto**: una soluzione `.sln` o `.slnx`, oppure una cartella, aperta in Fantino. Ha una scheda nella riga in alto.
- **Progetto .NET**: uno dei progetti elencati dentro una soluzione (per esempio `Officina.Web`).
- **Scheda del progetto**: una delle schede nella riga in alto della finestra, una per progetto aperto.
- **Scheda del file**: una delle schede sopra il contenuto del file, una per file aperto nel progetto attivo.
- **Fuori indice**: file e cartelle nascosti, ignorati da Git, oppure dentro `bin`, `obj`, `node_modules` e `.git`.
  Nella vista Soluzione sono fuori indice anche i file che non appartengono a nessun progetto .NET.
- **Testo non salvato**: testo cambiato in una scheda del file e non ancora scritto su disco. Con il salvataggio
  automatico (REQ-94) dura pochi secondi; resta solo se il salvataggio non riesce (REQ-96) o è sospeso (REQ-99, REQ-101).

## Finestra e aspetto

REQ-1: tutti i progetti aperti stanno in un'unica finestra; il cambio di progetto avviene dentro quella finestra. (già nel prototipo)
REQ-2: la finestra non ha la barra del titolo del sistema. I pulsanti Riduci a icona, Ingrandisci e Chiudi stanno a destra nella stessa riga delle schede dei progetti; trascinando le parti vuote di quella riga si sposta la finestra. (già nel prototipo)
REQ-3: con la finestra ingrandita il pulsante Ingrandisci diventa Ripristina, con il disegno e il suggerimento «Ripristina». (già nel prototipo)
REQ-4: la disposizione è quella di Rider: in alto la riga delle schede dei progetti, a sinistra la colonna dell'albero, al centro la riga delle schede dei file e sotto il contenuto del file, in basso la barra di stato. La striscia dei pannelli sul bordo sinistro è descritta in REQ-72.
REQ-5: i colori dell'interfaccia e del codice sono quelli del tema Darcula Solid di Rider. (già nel prototipo)
REQ-6: tutti i testi visibili sono in italiano: pulsanti, suggerimenti, menu, messaggi, finestre di conferma, pannello di ricerca e sostituzione nel file.
REQ-7: le scorciatoie da tastiera sono quelle di Rider per le stesse azioni. Ctrl+Shift+F apre la ricerca nei file e Ctrl+F la ricerca nel file aperto. Le altre seguono lo schema predefinito di Rider: Ctrl+Shift+N ricerca dei file per nome, Ctrl+S salva subito, Ctrl+Z annulla, Ctrl+Shift+Z ripeti, Ctrl+R sostituisci nel file, Ctrl+F4 chiudi la scheda del file, Alt+1 colonna di sinistra (REQ-74). Come nei browser, anche Ctrl+W chiude la scheda del file e Ctrl+Shift+T riapre l'ultima chiusa (REQ-185). Una combinazione che in Rider ha un significato diverso non fa altro in Fantino: per esempio Ctrl+Shift+K (Push), Ctrl+D e Ctrl+G non hanno effetto finché la funzione non c'è.
REQ-8: il programma funziona su Windows e su Linux con le stesse funzioni e lo stesso aspetto; icone e simboli compaiono uguali sui due sistemi, senza caratteri mancanti o sostituiti da quadratini.
REQ-9: la barra di stato mostra a sinistra il percorso del file della scheda attiva (progetto › cartelle › file) e a destra i messaggi del programma, per esempio «3412 file, pronto in 640 ms» o gli errori. (già nel prototipo)
REQ-184: l'icona del programma, mostrata dal sistema per l'eseguibile, è quella di Fantino dentro un riquadro bianco con gli angoli arrotondati, leggibile su sfondo chiaro e scuro. L'icona della finestra aperta resta senza riquadro e segue il tema del sistema.

Fuori da questa funzione: Mac (in una fase successiva), scorciatoie personalizzabili, altri temi.

## Menu del clic destro

REQ-10: il menu del motore web (con voci come Back, Forward, Reload) non compare mai, in nessun punto della finestra.
REQ-11: il clic destro sul testo di un file apre un menu con «Taglia» (Ctrl+X), «Copia» (Ctrl+C), «Incolla» (Ctrl+V) e «Seleziona tutto» (Ctrl+A), con la scorciatoia scritta a destra di ogni voce. «Taglia» e «Copia» sono disattivate se non c'è testo selezionato; «Taglia» e «Incolla» sono disattivate dove il testo non si può modificare (file in sola lettura, confronto, anteprima della ricerca, anteprima Markdown).
REQ-12: lo stesso menu di REQ-11 compare con il clic destro nelle caselle di testo: ricerca nei progetti recenti, ricerca nei file, filtro sui tipi di file, ricerca dei file per nome, filtro dell'albero, ricerca e sostituzione nel file.
REQ-13: il clic destro sui numeri di riga di un file apre un menu con la voce «Mostra blame», che diventa «Nascondi blame» quando il blame è visibile (vedi Blame).
REQ-176: il clic destro su un file, una cartella, un progetto .NET o la radice nell'albero, e su una riga di file nella vista Modifiche, apre un menu con «Copia percorso», che copia il percorso completo dell'elemento, e «Mostra nella cartella», che apre il gestore dei file del sistema sulla cartella che contiene l'elemento. Su un progetto .NET la prima voce è «Apri file di progetto» e sulla radice della vista Soluzione «Apri file della soluzione»: aprono in una scheda il file di testo che descrive il progetto o la soluzione. Per la radice della vista Soluzione il percorso è quello del file della soluzione. Per un file eliminato, «Mostra nella cartella» è disattivata. Le cartelle di soluzione, che non esistono su disco, non hanno menu.
REQ-177: il clic destro su una scheda del file apre un menu con «Copia percorso», «Mostra nella cartella», «Chiudi» e «Chiudi le altre». «Chiudi» vale come in REQ-84; «Chiudi le altre» chiude tutte le altre schede del file del progetto, con le stesse regole, ed è disattivata se c'è una sola scheda.
REQ-178: il clic destro su una scheda del progetto apre un menu con «Copia percorso» (file della soluzione o cartella), «Mostra nella cartella» e «Chiudi le altre». «Chiudi le altre» chiude tutte le altre schede dei progetti con le regole di REQ-26 e REQ-27, ma con una sola conferma, «Chiudere gli altri <N> progetti?» con l'elenco dei nomi (per uno solo vale quella di REQ-26), ed è disattivata se c'è una sola scheda.
REQ-14: nelle altre zone della finestra (riga dei pulsanti, barra di stato, aree vuote) il clic destro non mostra nessun menu.

## Progetti e schede dei progetti

REQ-15: un pulsante «+» nella riga in alto, subito dopo le schede dei progetti, apre il menu dei progetti con, nell'ordine: «Apri soluzione...», «Apri cartella...», la sezione «Progetto aperto» e la sezione «Recenti», dal più recente.
REQ-180: all'inizio della riga in alto, prima delle schede dei progetti, c'è un pulsante con l'icona a tre linee e il suggerimento «Menu». Premendolo, come in Rider, le schede dei progetti e il pulsante «+» lasciano il posto a una barra con i menu «File», «Modifica», «Cerca» e «Visualizza» e la voce «Progetti recenti», e si apre «File»; passando il mouse su un altro nome si apre quel menu. Da tastiera le frecce sinistra e destra cambiano menu, su e giù scelgono la voce, Invio la esegue. Scegliendo una voce, con Esc o con un clic fuori il menu si chiude, le schede tornano al loro posto e lo stato attivo torna dov'era. Le scorciatoie sono scritte a destra delle voci; una voce che in quel momento non si può usare è disattivata, per esempio «Chiudi progetto» con un solo progetto. Voci: File con «Apri soluzione...» (REQ-16), «Apri cartella...» (REQ-17), «Chiudi scheda» (Ctrl+W, REQ-84), «Riapri scheda chiusa» (Ctrl+Shift+T, REQ-185), «Chiudi progetto» (REQ-26 e REQ-27) ed «Esci» (REQ-31); Modifica con «Annulla», «Ripeti», «Taglia», «Copia», «Incolla» e «Seleziona tutto», che agiscono sul file aperto; Cerca con «Cerca nei file» (Ctrl+Shift+F), «Cerca un file per nome» (Ctrl+Shift+N), «Cerca nel file aperto» (Ctrl+F) e «Sostituisci nel file aperto» (Ctrl+R); Visualizza con «Albero dei file» (Alt+1), «Modifiche» e «Mostra blame» o «Nascondi blame» (REQ-13). «Progetti recenti» non ha voci: al suo posto, sotto il nome, si apre subito l'elenco dei recenti con la ricerca (REQ-19, REQ-181), senza «Apri soluzione...» e «Apri cartella...»; lì su e giù scelgono il progetto, e sinistra e destra cambiano menu solo con la casella vuota.
REQ-16: «Apri soluzione...» apre la finestra di scelta del sistema, che mostra solo i file `.sln` e `.slnx`. Scelto un file, il progetto si apre e diventa la scheda attiva. Annullando la scelta non cambia nulla. (già nel prototipo)
REQ-17: «Apri cartella...» apre la finestra di scelta di una cartella. Se la cartella contiene una soluzione si apre quella, nella vista Soluzione; altrimenti si apre la cartella, nella vista Cartelle. Annullando la scelta non cambia nulla. (già nel prototipo)
REQ-18: se la cartella scelta contiene più soluzioni, si apre la prima in ordine alfabetico.
REQ-19: ogni voce dei recenti mostra le iniziali del nome su un colore che resta sempre lo stesso per quel nome, il nome e il percorso completo; un clic apre il progetto. L'elenco ha al massimo 15 voci e non mostra i progetti il cui percorso non esiste più. (già nel prototipo)
REQ-181: in cima all'elenco dei progetti recenti, aperto dal pulsante «+» (REQ-15) o dalla voce «Progetti recenti» (REQ-180), c'è una casella di ricerca, già attiva all'apertura. Digitando restano solo i progetti che contengono tutte le parole scritte nel nome o nel percorso, senza distinguere maiuscole e minuscole; se non ce ne sono compare «Nessun progetto trovato». Freccia su e freccia giù scelgono la voce, la prima è già scelta, Invio la apre ed Esc chiude l'elenco. Riaprendo l'elenco la casella è vuota.
REQ-20: al primo avvio, se l'elenco dei recenti non esiste ancora, Fantino lo riempie con le soluzioni e le cartelle aperte di recente in Rider, nello stesso ordine. Se Rider non è installato l'elenco parte vuoto. (già nel prototipo)
REQ-21: ogni progetto aperto ha una scheda nella riga in alto, con le iniziali colorate e il nome; il suggerimento mostra il percorso completo. Aprire un progetto che ha già una scheda attiva quella scheda, senza crearne un'altra. (già nel prototipo)
REQ-22: solo la scheda attiva mostra il branch corrente accanto al nome. Se il progetto non è sotto Git o non è su un branch, la scheda mostra solo il nome. (già nel prototipo)
REQ-23: un clic su un'altra scheda cambia progetto. Tornando su una scheda si ritrovano com'erano la vista (Soluzione, Cartelle o Modifiche), lo stato di «Mostra tutti i file», le cartelle aperte, l'elemento selezionato e la posizione di scorrimento dell'albero. (già nel prototipo)
REQ-24: tornando su una scheda si ritrovano anche le schede dei file di quel progetto, la scheda attiva, la posizione nel testo di ciascuna e il testo che non si è potuto salvare (REQ-96, REQ-99, REQ-101). Il resto del testo viene salvato al cambio di progetto (REQ-94).
REQ-25: tornando su una scheda, albero, colori, modifiche e file delle schede corrispondono allo stato attuale su disco, anche se sono cambiati mentre la scheda non era attiva; per le schede con testo non salvato vale REQ-99. (già nel prototipo, per albero, colori e modifiche)
REQ-26: una scheda del progetto si chiude con il suo pulsante ×, con un clic del tasto centrale o con «Chiudi le altre» (REQ-178). Chiudendo la scheda attiva si passa a quella alla sua destra o, se non c'è, a quella alla sua sinistra. L'ultima scheda rimasta non ha il pulsante × e non si chiude. Prima di chiudere, in tutti questi casi e con «Chiudi progetto» (REQ-180), compare la conferma «Chiudere il progetto <nome>?» con i pulsanti «Chiudi» e «Annulla»; se il progetto ha testo che non si può salvare compare solo la conferma di REQ-27.
REQ-27: chiudendo un progetto il suo testo non salvato viene salvato. Se per uno o più file il salvataggio non riesce o è sospeso, compare una finestra di conferma «Il progetto <nome> ha file non salvati» con l'elenco dei file e il motivo per ciascuno, e i pulsanti «Chiudi senza salvare», che chiude perdendo quel testo, e «Annulla», che lascia il progetto aperto.
REQ-28: riaprendo Fantino ricompaiono le schede dei progetti aperti la volta precedente. (già nel prototipo)
REQ-29: riaprendo Fantino ricompaiono anche, per ogni progetto, le schede dei file aperte la volta precedente e la scheda attiva.
REQ-30: se il progetto di una scheda è stato spostato o cancellato, al clic sulla scheda questa sparisce, la barra di stato dice «<percorso> non esiste più» e resta attivo il progetto di prima. (già nel prototipo) Se però una scheda dei file di quel progetto ha testo non salvato (REQ-96, REQ-99, REQ-101), la scheda del progetto resta: al clic il progetto diventa attivo con l'albero vuoto e le sole schede con testo non salvato, la barra di stato dice «<percorso> non esiste più» e il testo si può leggere, selezionare e copiare. Il testo si perde solo chiudendo la scheda del file o del progetto, con la conferma già prevista per il testo non salvato. Se il percorso torna a esistere, al clic successivo il progetto si apre normalmente e il testo non salvato c'è ancora.

Fuori da questa funzione: riordino delle schede dei progetti trascinandole, finestre separate. Pull e push arriveranno nella fase 2, visibili solo per il progetto aperto.

## Chiusura della finestra

REQ-31: chiudendo la finestra (pulsante Chiudi o scorciatoia del sistema) il testo non salvato di tutti i progetti viene salvato. Se per uno o più file il salvataggio non riesce o è sospeso, compare una finestra di conferma con l'elenco dei file, raggruppati per progetto, il motivo per ciascuno e i pulsanti «Chiudi senza salvare» e «Annulla»; «Annulla» lascia Fantino aperto.
REQ-32: se tutto il testo è salvato la finestra si chiude subito, senza conferme. (già nel prototipo)

## Apertura da riga di comando

REQ-33: lanciando `fantino <percorso>` con il percorso di una soluzione `.sln` o `.slnx` o di una cartella, Fantino si apre con quel progetto nella scheda attiva e lo mette in cima ai recenti. Una cartella che contiene una soluzione si apre come in REQ-17. (già nel prototipo)
REQ-34: un percorso relativo, per esempio `fantino .`, vale rispetto alla cartella da cui si lancia il comando; la scheda e i recenti mostrano il nome vero della cartella, non «.».
REQ-35: lanciando `fantino` senza percorso si apre il progetto usato più di recente tra quelli che esistono ancora. (già nel prototipo)
REQ-36: se non c'è nessun percorso e nessun recente esistente, Fantino si apre senza progetto: l'albero è vuoto e al centro della finestra compaiono i pulsanti «Apri soluzione...» e «Apri cartella...».
REQ-37: se il percorso non esiste, Fantino si apre lo stesso, la barra di stato dice «Il percorso <percorso> non esiste» e si comporta come se il percorso non fosse stato indicato (REQ-35 o REQ-36).
REQ-38: se il percorso è un file diverso da una soluzione, la barra di stato dice «<percorso> non è una soluzione né una cartella» e si prosegue come in REQ-37.
REQ-39: se Fantino è già aperto, un nuovo lancio non apre una seconda finestra: il progetto indicato si apre in una scheda della finestra esistente (o ne attiva la scheda, se c'è già) e la finestra viene portata in primo piano. Senza percorso, la finestra esistente torna solo in primo piano.

Fuori da questa funzione: aprire da riga di comando un file a una riga precisa e gli altri comandi per gli agenti (fase 3).

## Albero dei file: viste Soluzione e Cartelle

REQ-40: in alto nel pannello di sinistra ci sono i pulsanti Soluzione, Cartelle e Modifiche; quello della vista attiva è evidenziato. (già nel prototipo)
REQ-41: la vista Soluzione mostra come radice il nome della soluzione con il numero di progetti («12 progetti»); sotto, le cartelle di soluzione con il numero di progetti che contengono e i progetti .NET, in ordine alfabetico. Ogni progetto .NET si apre sul contenuto della sua cartella. Valgono sia `.sln` sia `.slnx`. (già nel prototipo)
REQ-42: per un progetto aperto come cartella senza soluzione il pulsante Soluzione è disattivato e il progetto si apre nella vista Cartelle. (già nel prototipo)
REQ-43: la vista Cartelle mostra la cartella del progetto con le sottocartelle e i file come sono su disco. (già nel prototipo)
REQ-44: in entrambe le viste compaiono prima le cartelle e poi i file, in ordine alfabetico senza distinguere maiuscole e minuscole. Un clic su una cartella la apre o la chiude; per i file vale REQ-81. (già nel prototipo)
REQ-45: senza «Mostra tutti i file» l'albero non mostra gli elementi fuori indice, compresi i file e le cartelle nascosti.
REQ-183: nella vista Soluzione, senza «Mostra tutti i file», il file di progetto (`.csproj`, `.fsproj`, `.vbproj` e simili) di un progetto .NET non compare tra i suoi file, nemmeno con il filtro; con il pulsante attivo compare. Se lo si apre da un altro punto mentre è nascosto, si apre ma nell'albero non viene evidenziato nulla, come in REQ-49. Nella vista Cartelle e nella vista Modifiche si vede sempre. La sua icona è diversa da quella dei file C# e da quella del progetto .NET.
REQ-46: nella vista Soluzione i file collegati sono raggruppati sotto il file principale come in Rider: `.razor.cs`, `.razor.css`, `.razor.js` sotto il `.razor` (lo stesso per `.cshtml` e `.xaml`); `.Designer.cs` sotto il `.cs` o il `.resx` omonimo; il `.resx` sotto il `.cs` o il `.razor` omonimo; le traduzioni come `Form.it.resx` sotto `Form.resx`; `.min.js` e `.min.css` sotto il file non ridotto; `.map` sotto il suo file; `appsettings.Development.json` sotto `appsettings.json`. Sul file principale la freccia apre e chiude il gruppo, mentre il nome si seleziona e si apre come ogni file (REQ-81). Nella vista Cartelle i file non sono raggruppati. (già nel prototipo, tranne l'apertura con il doppio clic)
REQ-47: ogni riga ha un'icona: cartella, soluzione, progetto .NET e tipo di file (C#, Razor, progetto, JSON, XML, HTML, CSS, JavaScript, TypeScript, Markdown, testo, immagini, programmi, librerie, chiavi e certificati, archivi, documenti, fogli, audio, video, caratteri, database, impostazioni, file di Git e altri), con il disegno di un foglio vuoto per i tipi non riconosciuti. (già nel prototipo)
REQ-48: aprendo un file da qualsiasi punto (albero, scheda del file, ricerca nei file, ricerca per nome, barra di stato, collegamento in un'anteprima Markdown), nelle viste Soluzione e Cartelle l'albero apre le cartelle che portano al file (comprese cartella di soluzione, progetto .NET e file principale dei collegati), lo evidenzia e, se non è visibile, lo porta al centro del pannello. Nella vista Modifiche questo avviene quando si torna a un'altra vista. (già nel prototipo, tranne schede e collegamenti)
REQ-49: se nella vista Soluzione si apre un file che non appartiene a nessun progetto .NET e «Mostra tutti i file» è spento, il file si apre ma nell'albero non viene evidenziato nulla.
REQ-50: un clic sul percorso nella barra di stato riporta in vista nell'albero il file aperto; se si è nella vista Modifiche si passa alla vista Soluzione, o alla vista Cartelle per un progetto senza soluzione. (già nel prototipo)
REQ-51: i colori di Git nell'albero sono sempre attivi: blu i file modificati e rinominati, verde i file nuovi, compresi quelli non ancora aggiunti con `git add`, che non sono mai rossi. Il rosso indica solo un file in conflitto. In un progetto senza Git non c'è nessun colore. I colori riguardano il contenuto salvato su disco e cambiano dopo ogni salvataggio. (già nel prototipo)
REQ-182: nelle viste Soluzione e Cartelle ogni file cambiato rispetto all'ultimo commit mostra, allineate a destra nella sua riga, le righe aggiunte in verde e quelle tolte in rosso, per esempio «+17 -0», con lo stesso aspetto e gli stessi numeri della vista Modifiche (REQ-162); per i file binari compare «binario». I numeri si aggiornano insieme ai colori (REQ-51, REQ-52). Cartelle e progetti .NET chiusi nell'albero mostrano allo stesso modo la somma delle righe dei file cambiati che contengono, a qualsiasi livello e visibili o no nell'albero; quando sono aperti non mostrano numeri, perché si vedono già sui file. Un file principale chiuso con file collegati cambiati mostra la somma dei propri numeri e dei loro. File eliminati e file binari non entrano nella somma. Gli elementi senza righe cambiate non mostrano numeri. Se la colonna è stretta si accorcia il nome del file, non i numeri.
REQ-52: l'albero e i suoi colori si aggiornano da soli quando un file o una cartella viene creato, modificato, rinominato o eliminato su disco, anche fuori da Fantino (per esempio da un agente), e dopo un commit, un `git add` o un cambio di branch fatti altrove, senza chiudere le cartelle aperte e senza cambiare la posizione di scorrimento. (già nel prototipo)

Fuori da questa funzione: creare, rinominare, spostare ed eliminare file e cartelle dall'albero (fase 2); trascinamento dei file.

## Mostra tutti i file

REQ-53: il pulsante con l'occhio, a destra dei pulsanti delle viste, ha il suggerimento «Mostra tutti i file»; quando è attivo resta evidenziato. Nella vista Modifiche non compare. (già nel prototipo)
REQ-54: nella vista Soluzione, con il pulsante attivo, sotto la radice compaiono anche le cartelle e i file della cartella della soluzione che non appartengono a nessun progetto .NET, e dentro ogni progetto .NET compaiono i file e le cartelle fuori indice. Nella vista Cartelle, con il pulsante attivo, compaiono anche i file e le cartelle fuori indice. (già nel prototipo)
REQ-55: gli elementi fuori indice hanno un colore attenuato e le cartelle fuori indice portano la nota «fuori indice». Si aprono, si leggono e si modificano come gli altri file; il contenuto di una cartella fuori indice è quello presente su disco nel momento in cui la si apre. (già nel prototipo, tranne la modifica)
REQ-56: se una cartella non si può leggere, per esempio per mancanza di permessi, aprendola compare al suo interno una riga con il motivo dell'errore. (già nel prototipo)

## Barra sopra l'albero

REQ-57: la riga in alto nella colonna di sinistra ha a sinistra i pulsanti delle viste (Soluzione, Cartelle, Modifiche) e a destra, nell'ordine, pulsanti con sola icona: «Mostra tutti i file» (occhio), «Filtra», «Vai al file aperto», «Espandi tutto» e «Comprimi tutto». Ogni pulsante mostra il suo nome al passaggio del mouse; «Mostra tutti i file» e «Filtra» restano evidenziati finché sono attivi.
REQ-58: nelle viste Soluzione e Cartelle compaiono tutti i pulsanti di REQ-57. Nella vista Modifiche compaiono solo «Filtra», «Espandi tutto» e «Comprimi tutto»; questi ultimi due aprono e chiudono gli elenchi dei file degli altri progetti.
REQ-59: se la colonna è troppo stretta per una sola riga, i pulsanti con icona passano su una seconda riga, allineati a destra; i pulsanti delle viste e il totale delle modifiche restano sempre interi e leggibili.
REQ-60: «Comprimi tutto» chiude tutti i nodi aperti della vista corrente e lascia visibile solo il primo livello sotto la radice. L'elemento selezionato resta selezionato, anche se non è più visibile.
REQ-61: «Espandi tutto» apre tutte le cartelle, le cartelle di soluzione, i progetti .NET e i gruppi di file collegati della vista corrente, ma non le cartelle fuori indice.
REQ-62: «Filtra» apre, sotto la riga dei pulsanti e sopra l'albero, un campo di testo con il cursore già dentro, la scritta «Filtra per nome» e un pulsante × a destra.
REQ-63: scrivendo nel campo del filtro, nell'albero restano solo i file il cui nome contiene il testo, senza distinguere maiuscole e minuscole, e le cartelle, cartelle di soluzione e progetti .NET che li contengono, tutti aperti; la parte del nome trovata è evidenziata. Il filtro considera i file dell'indice, non quelli fuori indice. Nella vista Modifiche filtra allo stesso modo i file del progetto e quelli degli altri progetti. Con il campo vuoto la vista è completa.
REQ-64: se nessun file corrisponde, al posto dell'albero compare la scritta «Nessun file contiene "<testo>"».
REQ-65: Esc nel campo, il pulsante × o un nuovo clic su «Filtra» chiudono il campo e riportano l'albero com'era prima del filtro: cartelle aperte, elemento selezionato, posizione di scorrimento. Se intanto si è aperto un file dall'albero filtrato, l'albero si apre poi su quel file come in REQ-48. Cambiando vista il filtro resta con lo stesso testo; cambiando progetto si chiude.
REQ-66: «Vai al file aperto» mostra nell'albero il file della scheda attiva come in REQ-48, anche dopo che si sono chiuse cartelle o si è fatto scorrere l'albero altrove. Senza una scheda del file attiva il pulsante è disattivato.

## Colonna di sinistra

REQ-67: il bordo tra la colonna di sinistra e l'area dei file si trascina con il mouse per allargare o stringere la colonna. Passando sul bordo il cursore diventa una doppia freccia orizzontale e il bordo si evidenzia in grigio; durante il trascinamento albero, pulsanti e file si adattano subito alla nuova larghezza.
REQ-68: la colonna non scende sotto i 5 pixel e l'area dei file sotto i 300 pixel; trascinando oltre, il bordo si ferma al limite. Sotto i 200 pixel il contenuto della colonna resta com'è e la parte che non ci sta non si vede. La larghezza iniziale della colonna è di 390 pixel.
REQ-69: rimpicciolendo la finestra si stringe prima l'area dei file, fino al suo minimo, e poi la colonna, fino al suo minimo; ingrandendo di nuovo la finestra la colonna torna alla larghezza scelta.
REQ-70: la larghezza della colonna è la stessa per tutti i progetti e resta anche riaprendo Fantino.
REQ-71: un doppio clic sul bordo riporta la colonna alla larghezza iniziale.
REQ-72: lungo il bordo sinistro della finestra, sotto la riga delle schede dei progetti, c'è una striscia sottile con due icone in alto, «Progetto» e «Modifiche»; il suggerimento mostra il nome e, se c'è, la scorciatoia: «Progetto (Alt+1)» e «Modifiche». L'icona che corrisponde alla vista aperta nella colonna è evidenziata.
REQ-73: un clic su «Progetto» apre la colonna sull'ultima vista usata tra Soluzione e Cartelle; un clic su «Modifiche» la apre sulla vista Modifiche. Un clic sull'icona evidenziata chiude la colonna e l'area dei file occupa tutto lo spazio; riaprendola, la colonna torna con la larghezza di prima. I pulsanti Soluzione, Cartelle e Modifiche restano nella colonna come oggi.
REQ-74: Alt+1 con la colonna chiusa la apre sull'ultima vista usata tra Soluzione e Cartelle e porta lo stato attivo nell'albero; con la colonna aperta e lo stato attivo altrove porta lo stato attivo nell'albero; con lo stato attivo già nell'albero chiude la colonna e torna al file della scheda attiva.
REQ-75: con la colonna chiusa il totale delle modifiche resta visibile nella barra di stato, a destra, con lo stesso aspetto che ha sul pulsante Modifiche («5 +16 -431»); un clic sul totale apre la colonna sulla vista Modifiche.
REQ-76: con la colonna chiusa, aprendo un file la colonna resta chiusa; riaprendola, il file della scheda attiva è evidenziato come in REQ-48. Lo stato aperto o chiuso della colonna è lo stesso per tutti i progetti e resta riaprendo Fantino.
REQ-77: nell'albero e nella vista Modifiche si lavora anche da tastiera: la riga attiva è segnata da un bordo; freccia su e freccia giù spostano la riga attiva; freccia destra apre la cartella chiusa o va al primo elemento di quella aperta; freccia sinistra chiude la cartella aperta o va alla cartella che contiene la riga; Invio su un file lo apre in una scheda e porta lo stato attivo nel file, su una cartella la apre o la chiude; nella vista Modifiche Invio apre il confronto. Esc riporta lo stato attivo nel file della scheda attiva senza chiudere la colonna.
REQ-78: Tab e Maiusc+Tab spostano lo stato attivo tra i pulsanti della barra, il campo del filtro e l'albero; Spazio o Invio su un pulsante lo attivano.

## Schede dei file

REQ-79: i file aperti del progetto attivo stanno in schede, in una riga sopra il contenuto del file, a destra del pannello dell'albero e sotto la riga delle schede dei progetti. Ogni scheda mostra l'icona del tipo di file, il nome e il pulsante ×; il suggerimento mostra il percorso completo dentro il progetto.
REQ-80: la scheda attiva ha lo sfondo più chiaro e una linea blu in basso, come la scheda del progetto attivo; il suo file è quello mostrato sotto e quello indicato nella barra di stato.
REQ-81: ogni file si apre in una scheda; non ci sono schede provvisorie. Nell'albero un clic su un file lo seleziona soltanto; il doppio clic o Invio lo aprono. Nei risultati della ricerca nei file e della ricerca per nome vale lo stesso (REQ-146, REQ-147, REQ-159). Fanno eccezione i file della vista Modifiche, che si aprono con un clic nella scheda del confronto (REQ-90), e i collegamenti dell'anteprima Markdown (REQ-125).
REQ-82: aprire un file che ha già una scheda attiva quella scheda, senza crearne un'altra.
REQ-83: un clic su una scheda mostra il suo file, nella stessa posizione del testo in cui era stato lasciato, e l'albero lo evidenzia come in REQ-48.
REQ-84: una scheda del file si chiude con il pulsante ×, con un clic del tasto centrale, con la scorciatoia di REQ-7 o con «Chiudi» del suo menu (REQ-177). Chiudendo la scheda attiva si passa a quella alla sua destra o, se non c'è, a quella alla sua sinistra. Chiusa l'ultima scheda, l'area del file resta vuota e la barra di stato non mostra nessun percorso.
REQ-185: Ctrl+Shift+T riapre l'ultima scheda del file chiusa nel progetto attivo, nello stesso posto della riga, con il cursore e lo scorrimento di prima; premendo ancora si riaprono quelle chiuse prima. Vale per le schede chiuse da chi usa il programma, fino alla chiusura del progetto o di Fantino; la scheda «(modifiche)» e quelle già riaperte si saltano. Se il file non esiste più la barra di stato lo dice; se non c'è niente da riaprire dice «Nessuna scheda da riaprire».
REQ-85: chiudendo una scheda il suo testo non salvato viene salvato. Se il salvataggio non riesce o è sospeso, compare una finestra di conferma «<nome del file> non è stato salvato: <motivo>» con i pulsanti «Chiudi senza salvare», che chiude perdendo quel testo, e «Annulla», che lascia la scheda aperta.
REQ-86: una scheda il cui testo non si è potuto salvare (REQ-96) o il cui salvataggio è sospeso (REQ-99, REQ-101) mostra un segno di avviso rosso «!» accanto al nome; il suggerimento della scheda ne dice il motivo. Il segno sparisce quando il testo è salvato o ricaricato dal disco. Non c'è nessun altro segno per il testo non ancora salvato.
REQ-87: quando le schede non entrano nella riga, si restringono fino a una larghezza minima con il nome troncato; oltre, la riga scorre con la rotella del mouse e a destra compare un pulsante «⌄» che elenca tutti i file aperti e attiva quello scelto. La scheda attiva è sempre visibile.
REQ-88: se due schede aperte hanno lo stesso nome di file, accanto al nome compare in grigio la cartella che le distingue, per esempio `Index.razor  Pages/Ordini` e `Index.razor  Pages/Clienti`.
REQ-89: le schede dei file appartengono al progetto: cambiando progetto si vedono quelle del nuovo progetto e, tornando, quelle di prima (REQ-24).
REQ-90: il confronto di un file aperto dalla vista Modifiche si apre in una scheda con il nome del file seguito da «(modifiche)», distinta dalla scheda del file stesso; il confronto è in sola lettura. Aprendo un altro confronto dalla vista Modifiche si riusa la stessa scheda, che prende il nome del nuovo file: c'è al massimo una scheda «(modifiche)» per progetto.
REQ-91: il confronto di un file di un altro progetto (REQ-170) si apre nella scheda «(modifiche)» del progetto attivo; il suggerimento della scheda mostra il nome dell'altro progetto e il percorso.

Fuori da questa funzione: schede trascinabili o affiancate, divisione dell'area in più editor, schede fissate.

## Lettura e scrittura dei file

REQ-92: un file aperto si vede con i numeri di riga, la riga del cursore evidenziata e la possibilità di ripiegare e riaprire i blocchi di codice. (già nel prototipo)
REQ-93: il testo si può modificare digitando, incollando e cancellando, con le comuni scorciatoie di movimento e selezione.
REQ-179: trascinando con Alt premuto nel testo di un file si seleziona un rettangolo su più righe, con un cursore per ogni riga; Alt+Maiusc+frecce fa la stessa selezione da tastiera, a partire dal cursore o dal rettangolo già selezionato; Alt+Maiusc+clic aggiunge un altro cursore. La selezione a rettangolo vale anche nel confronto, per copiare. Frecce, Home, Fine e le stesse con Maiusc, digitazione, Canc, Backspace, Taglia, Copia e Incolla agiscono su tutti i cursori insieme: per esempio freccia sinistra li sposta tutti di un carattere. Incollando tante righe quanti sono i cursori, ogni cursore riceve la sua riga; altrimenti tutti ricevono l'intero testo. Esc o un clic normale lasciano un solo cursore; Ctrl+Z annulla la modifica di tutti i cursori in una volta.
REQ-94: il testo modificato si salva da solo, come in Rider: dopo 2 secondi senza digitare, al cambio di scheda del file o di progetto, quando la finestra perde lo stato attivo e alla chiusura di scheda, progetto o finestra. Ctrl+S salva subito tutti i file con testo non salvato e la barra di stato dice «Salvato» o «Salvati N file». Non ci sono conferme di salvataggio, salvo nei casi di REQ-27, REQ-31 e REQ-85.
REQ-95: salvando, il file conserva la codifica che aveva (UTF-8 con o senza BOM, o un'altra codifica), il tipo di fine riga (CRLF o LF) e la presenza o assenza dell'a capo finale; le righe nuove usano lo stesso fine riga del file. Un file non modificato non viene mai riscritto. In un file con fine riga misti, ogni riga non toccata conserva il suo e le righe nuove usano quello più frequente nel file.
REQ-96: se il salvataggio non riesce (per esempio disco pieno, permessi mancanti, file bloccato da un altro programma, cartella eliminata), in cima al contenuto della scheda compare una barra rossa «Salvataggio non riuscito: <motivo>» con il pulsante «Riprova», e la scheda porta il segno di REQ-86. Il testo resta nella scheda; il salvataggio automatico continua a riprovare nei momenti di REQ-94 e, quando riesce, la barra e il segno spariscono.
REQ-97: Ctrl+Z annulla l'ultima modifica e Ctrl+Shift+Z la ripete (REQ-7). Ogni scheda ha la sua cronologia, che resta anche dopo il salvataggio, automatico compreso, e finché la scheda è aperta; il testo annullato o ripetuto si salva come ogni altra modifica. «Sostituisci tutto» si annulla con un solo Ctrl+Z.
REQ-98: se il file di una scheda cambia su disco fuori da Fantino e la scheda non ha testo non salvato, il contenuto si aggiorna da solo mantenendo la riga del cursore e la posizione di scorrimento. (già nel prototipo)
REQ-99: se il file cambia su disco mentre la scheda ha testo non salvato, il salvataggio automatico di quel file si sospende e in cima al contenuto della scheda compare una barra «Il file è cambiato su disco» con i pulsanti «Ricarica dal disco», che sostituisce il testo della scheda con la versione su disco, e «Salva il mio testo», che scrive il testo della scheda al posto della versione su disco. Finché non si sceglie, il file non viene salvato, nemmeno con Ctrl+S, e la scheda porta il segno di REQ-86. Prima di ogni salvataggio, automatico o con Ctrl+S, Fantino controlla che il file su disco non sia cambiato da quando la scheda lo ha letto o salvato l'ultima volta; se è cambiato vale questo requisito. Fantino non sovrascrive mai da solo una versione scritta da un altro programma o da un agente.
REQ-100: se il file di una scheda senza testo non salvato viene eliminato su disco, la scheda si chiude, il file sparisce dall'albero e la barra di stato dice «<file> è stato eliminato».
REQ-101: se il file di una scheda con testo non salvato viene eliminato su disco, la scheda resta aperta con il nome barrato e il segno di REQ-86, e in cima al contenuto compare la barra «Il file è stato eliminato dal disco» con il pulsante «Ricrea il file», che lo salva con il testo della scheda. Il file non viene mai ricreato da solo, né dal salvataggio automatico né con Ctrl+S.
REQ-102: un file in sola lettura su disco si apre come gli altri ma non si può modificare: la scheda mostra un lucchetto accanto al nome, digitando il testo non cambia e la barra di stato dice «File in sola lettura». Non c'è un comando per renderlo scrivibile. Si apre in sola lettura anche un file con contenuto non valido per la sua codifica, perché salvarlo lo rovinerebbe: in questo caso il suggerimento del lucchetto e la barra di stato ne dicono il motivo.
REQ-103: un file binario non si apre: non compare nessuna scheda, la barra di stato dice «<file>: file binario» e resta visibile la scheda attiva di prima. (già nel prototipo)
REQ-104: un file più grande di 10 MB non si apre subito: una finestra di conferma avvisa che il file è molto grande e chiede se aprirlo comunque; aperto, è in sola lettura.
REQ-105: i file con fine riga CRLF o LF e quelli in UTF-8 con o senza BOM si vedono allo stesso modo, senza caratteri in più. (già nel prototipo)
REQ-106: i file salvati in una codifica diversa da UTF-8, per esempio Windows-1252, mostrano correttamente le lettere accentate.
REQ-107: se un file non si può leggere, per esempio perché bloccato o senza permessi, non si apre nessuna scheda e la barra di stato mostra il percorso e il motivo. (già nel prototipo)
REQ-108: i comandi di scrittura (salva subito, annulla, ripeti, sostituisci) si usano con le scorciatoie di REQ-7 o, tranne salva subito, dai menu di REQ-180; la finestra non ha altri pulsanti fissi per questi comandi. Restano i pulsanti del pannello di sostituzione (REQ-110) e quelli delle barre di avviso (REQ-96, REQ-99, REQ-101).

Fuori da questa funzione: completamento automatico, errori in tempo reale, formattazione automatica, salto alla definizione e agli utilizzi (fase 5), creare, rinominare, spostare ed eliminare file (fase 2).

## Ricerca e sostituzione nel file

REQ-109: Ctrl+F apre in cima al contenuto della scheda il pannello di ricerca nel file, con la casella del testo, le opzioni Maiuscole/minuscole, Parola intera ed Espressione regolare e i comandi «Precedente», «Successivo» e «Seleziona tutti»; le corrispondenze sono evidenziate nel testo. Esc chiude il pannello. I testi sono in italiano (REQ-6).
REQ-110: Ctrl+R apre lo stesso pannello con una seconda riga: la casella «Sostituisci con» e i comandi «Sostituisci» e «Sostituisci tutto». In un file che non si può modificare la seconda riga non compare.
REQ-111: se il testo selezionato è su una sola riga, aprendo il pannello la casella di ricerca si riempie con quel testo.
REQ-112: se non ci sono corrispondenze la casella di ricerca si colora di rosso e «Sostituisci» e «Sostituisci tutto» non fanno nulla; se l'espressione regolare non è valida, la casella si colora di rosso e il suggerimento ne spiega il motivo.

## Colorazione

REQ-113: sono colorati C#, Razor (`.razor` e `.cshtml`), i file di progetto e XML (`.csproj`, `.props`, `.targets`, `.config`, `.resx`, `.xaml`, `.svg`, `.xml`), JSON, HTML, CSS, JavaScript (`.js`, `.mjs`, `.cjs`), PowerShell e YAML. Gli altri tipi di file si vedono come testo senza colori. (già nel prototipo)
REQ-114: sono colorati anche TypeScript, con la sua sintassi e non come JavaScript, e Python.
REQ-115: nel Markdown (`.md`) sono colorati titoli, grassetto, corsivo, elenchi, citazioni, collegamenti, immagini, tabelle e codice in linea. Nei blocchi di codice delimitati da ``` il codice è colorato secondo il linguaggio indicato dopo i tre apici (per esempio `csharp`, `cs`, `razor`, `json`, `xml`, `html`, `css`, `js`, `ts`, `powershell`, `python`, `yaml`, `sh`); con un linguaggio non riconosciuto o senza linguaggio, il blocco ha un unico colore distinto dal testo.
REQ-116: nel C# i colori dei nomi sono quelli di Rider: parole chiave e tipi in arancio, metodi in giallo, campi che iniziano con `_` in viola, stringhe in verde, commenti in grigio corsivo. (già nel prototipo)
REQ-117: nei file Razor markup, attributi, direttive `@` e blocchi di C# annidati hanno ciascuno i propri colori, anche quando il markup sta dentro il C# e viceversa. (già nel prototipo)
REQ-118: la colorazione segue il testo mentre si scrive.

## Anteprima Markdown

REQ-119: un file Markdown si può vedere anche formattato. In alto a destra nell'area del file ci sono tre pulsanti con icona: «Solo testo», «Testo e anteprima» (affiancati, testo a sinistra e anteprima a destra) e «Solo anteprima»; quello scelto è evidenziato.
REQ-120: un file Markdown si apre nella modalità «Testo e anteprima»; la modalità scelta resta per quella scheda finché è aperta.
REQ-121: l'anteprima si aggiorna mentre si scrive, mostrando anche il testo non ancora salvato.
REQ-122: l'anteprima mostra titoli, paragrafi, grassetto, corsivo, barrato, elenchi puntati e numerati, liste di controllo, tabelle, citazioni, righe orizzontali, codice in linea, blocchi di codice colorati come in REQ-115, collegamenti e immagini, con i colori del tema scuro.
REQ-123: le immagini con un percorso relativo al documento o al progetto sono mostrate nell'anteprima. Se l'immagine non esiste, al suo posto compare un riquadro con il testo alternativo e la scritta «Immagine non trovata: <percorso>».
REQ-124: le immagini da Internet non vengono scaricate: al loro posto compare un riquadro con il testo alternativo e l'indirizzo.
REQ-125: un clic su un collegamento a un file del progetto lo apre in una scheda e l'albero lo evidenzia (REQ-48); se il file non esiste, la barra di stato dice «File non trovato: <percorso>». Un clic su un collegamento a un titolo dello stesso documento (`#sezione`) porta l'anteprima a quel titolo.
REQ-126: un clic su un collegamento a un sito apre il sito nel browser predefinito del sistema, mai dentro Fantino; il suggerimento sul collegamento mostra l'indirizzo.
REQ-127: l'HTML scritto dentro il documento è mostrato formattato, ma non esegue mai nulla: script, moduli, riquadri incorporati e comandi legati a eventi vengono ignorati e non viene caricato nulla da Internet.
REQ-128: con un documento vuoto l'anteprima mostra la scritta «Documento vuoto».
REQ-129: nell'anteprima si può selezionare e copiare il testo (REQ-11), ma non modificarlo.

## Blame

REQ-130: con «Mostra blame» (REQ-13) compare a sinistra dei numeri di riga una colonna che per ogni riga mostra la data (gg/mm/aaaa) e l'autore dell'ultimo commit che l'ha cambiata. Lo sfondo della colonna è più intenso per i commit più recenti e più tenue per quelli più vecchi, con gradazioni intermedie. «Nascondi blame» toglie la colonna.
REQ-131: passando il mouse su un'annotazione compare un riquadro con il codice breve del commit, l'autore, la data e l'ora e il messaggio completo del commit.
REQ-132: un clic su un'annotazione apre, in una finestra sopra il programma, l'elenco dei file cambiati in quel commit, con lo stesso aspetto della vista Modifiche; un clic su un file ne apre il confronto con la versione precedente al commit.
REQ-133: le righe non ancora committate, comprese quelle appena scritte, salvate o no, hanno l'annotazione vuota e il suggerimento «Modifica non ancora committata». Mentre si scrive, le annotazioni restano attaccate alle loro righe.
REQ-134: per un file nuovo, non ancora in Git, o ignorato da Git la voce «Mostra blame» è disattivata con la scritta «(file non in Git)»; in un progetto non sotto Git, o se Git non si trova, è disattivata con la scritta «(progetto non sotto Git)».
REQ-135: mentre il blame si prepara, per esempio in un file molto lungo, la colonna mostra «Caricamento...» e il file resta leggibile e modificabile; se il blame non riesce, la colonna sparisce e la barra di stato mostra il motivo.
REQ-136: il blame vale per la singola scheda: cambiando scheda o progetto e tornando, la colonna è ancora visibile; le altre schede non la mostrano finché non la si chiede; chiudendo la scheda il blame si dimentica. Dopo un salvataggio, un commit o un cambio di branch la colonna si aggiorna da sola. Il blame non è disponibile nel confronto né nell'anteprima Markdown.

Fuori da questa funzione: cronologia del file e del repository, branch, commit, pull, push (fase 2).

## Ricerca nei file

REQ-137: Ctrl+Shift+F, o il pulsante «Cerca nei file» nella riga in alto, apre la finestra di ricerca sopra il programma, con la casella del testo, il filtro sui tipi di file, le opzioni Maiuscole/minuscole, Parola intera ed Espressione regolare, l'elenco dei risultati e l'anteprima. Esc la chiude. (già nel prototipo)
REQ-138: se nella scheda attiva c'è del testo selezionato, anche su più righe, la ricerca si apre con quel testo e parte subito. Senza selezione la casella ripropone l'ultimo testo cercato nel progetto, già selezionato. (già nel prototipo)
REQ-139: nella casella Maiusc+Invio va a capo; la casella si allarga fino a 6 righe, poi scorre. (già nel prototipo)
REQ-140: un testo su più righe trova i blocchi corrispondenti qualunque sia la fine riga del file (CRLF o LF) e del testo cercato. (già nel prototipo)
REQ-141: la ricerca parte da sola dopo una breve pausa nella digitazione e i risultati compaiono man mano che vengono trovati. Con meno di 2 caratteri non parte e l'elenco resta vuoto. (già nel prototipo)
REQ-142: sotto la casella, una seconda riga contiene tre pulsanti alternativi per l'ambito, «Soluzione», «Progetto» e «Cartella», e a destra la casella da spuntare «Includi file fuori indice».
REQ-143: l'ambito Soluzione cerca in tutto il progetto; Progetto nel progetto .NET che contiene l'elemento selezionato nell'albero o, se nell'albero non è selezionato nulla, il file della scheda attiva; Cartella nella cartella dell'elemento selezionato nell'albero o, se non è selezionato nulla, del file della scheda attiva, il cui percorso è scritto accanto ai pulsanti. Per un progetto senza soluzione il pulsante Progetto è disattivato; se non c'è un elemento selezionato né una scheda attiva, Progetto e Cartella sono disattivati. All'apertura l'ambito è Soluzione.
REQ-144: normalmente la ricerca esclude gli elementi fuori indice; con «Includi file fuori indice», spenta all'inizio, li comprende. I file che non appartengono a nessun progetto .NET si cercano sempre, qui e nella ricerca per nome (REQ-158): sono fuori indice solo per la vista Soluzione.
REQ-145: ogni risultato mostra la prima riga del testo trovato, con la parte cercata evidenziata, anche con le espressioni regolari, le maiuscole e la parola intera, il nome del file e il numero di riga; il suggerimento mostra il percorso completo. (già nel prototipo)
REQ-146: un clic su un risultato lo seleziona; le frecce su e giù scorrono i risultati e, se il testo cercato è su più righe, si usano Alt+frecce. Il risultato selezionato si vede nell'anteprima colorata, con tutte le righe del blocco evidenziate. (già nel prototipo)
REQ-147: Invio o doppio clic su un risultato chiudono la ricerca e aprono il file in una scheda (REQ-81) alla riga trovata, con il blocco evidenziato; l'albero si apre sul file come in REQ-48. (già nel prototipo, senza schede)
REQ-148: sotto la casella una riga indica quanti risultati ci sono e in quanto tempo, per esempio «128 risultati in 45 ms». Oltre 500 risultati l'elenco mostra i primi 500 e la riga lo dice; la ricerca si ferma a 2.000 risultati e la riga mostra «2000+». (già nel prototipo)
REQ-149: se non c'è nessun risultato la riga indica 0 risultati, l'elenco è vuoto e l'anteprima è vuota.
REQ-150: se l'espressione regolare non è valida, la riga mostra l'errore e non ci sono risultati; se il testo corrisponde a qualsiasi riga, la riga dice «la ricerca corrisponde a qualsiasi riga». (già nel prototipo)
REQ-151: il filtro sui tipi di file accetta uno o più modelli separati da virgola o punto e virgola, per esempio `*.cs, *.razor`; vuoto vuol dire tutti i file. Un modello non valido mostra l'errore nella riga dei risultati. (già nel prototipo)
REQ-152: i file binari sono sempre esclusi dai risultati. (già nel prototipo)
REQ-153: la ricerca guarda il contenuto salvato su disco; il testo non ancora salvato non compare nei risultati.
REQ-154: la ricerca riguarda solo il progetto attivo. Cambiando progetto la finestra di ricerca si chiude e il testo cercato viene dimenticato. (già nel prototipo)
REQ-155: se il file di un risultato è stato eliminato o non si può leggere, l'anteprima mostra il motivo e, aprendolo, la barra di stato mostra l'errore. (già nel prototipo)

Fuori da questa funzione: sostituzione nei file, cronologia delle ricerche, ricerca in più progetti insieme.

## Ricerca dei file per nome

REQ-156: la scorciatoia di REQ-7 apre in alto al centro della finestra, sopra il contenuto, una casella con il suggerimento «Cerca un file per nome» e sotto l'elenco dei risultati; nella finestra non c'è un pulsante per aprirla.
REQ-157: digitando, compaiono i file del progetto attivo il cui nome contiene il testo digitato, senza distinguere maiuscole e minuscole. Ogni risultato mostra icona, nome, con la parte trovata evidenziata, e cartella in grigio. Il testo digitato vale anche come iniziali delle parole del nome, in ordine e a partire da una parola qualsiasi: «GP» o «gp» trova `GestionePresenze.cs`, «gespre» trova lo stesso file (ogni parola può essere scritta per più di una lettera). Una parola comincia con una maiuscola, con una cifra dopo una lettera o dopo `.`, `-`, `_` e spazio. Nell'elenco vengono prima i nomi che iniziano con il testo, poi quelli che lo contengono, poi quelli trovati per iniziali; nei risultati per iniziali sono evidenziate le lettere corrispondenti.
REQ-158: la ricerca per nome esclude gli elementi fuori indice, quindi anche i file ignorati da Git e quelli dentro `bin` e `obj`.
REQ-159: un clic su un risultato lo seleziona e le frecce su e giù scorrono i risultati; Invio o doppio clic aprono il file in una scheda (REQ-81) e l'albero si apre sul file come in REQ-48. Esc, o un clic fuori dalla casella, chiude senza aprire nulla.
REQ-160: se nessun file corrisponde, sotto la casella compare «Nessun file trovato».

## Modifiche

REQ-161: il pulsante Modifiche sta in alto a sinistra accanto a Soluzione e Cartelle e mostra sempre, da qualunque vista (e a colonna chiusa nella barra di stato, REQ-75), il numero dei file cambiati e il totale delle righe aggiunte, in verde, e tolte, in rosso, per esempio «5 +16 -431». Se non ci sono modifiche o il progetto non è sotto Git, il pulsante non mostra numeri. I numeri riguardano il contenuto salvato su disco. (già nel prototipo)
REQ-162: la vista Modifiche elenca solo i file cambiati rispetto all'ultimo commit, aggiunti con `git add` o no: modificati, nuovi, eliminati e rinominati, in ordine di percorso. Ogni riga mostra icona, nome, cartella e righe aggiunte e tolte («+5 -4»); per i file binari, al posto dei numeri, «binario». Il suggerimento indica il tipo di modifica e il percorso; per i rinominati, il vecchio e il nuovo percorso. (già nel prototipo)
REQ-163: i colori dell'elenco sono: blu i modificati e i rinominati, verde i nuovi, anche se non ancora aggiunti con `git add` (mai rossi), grigio barrato gli eliminati, rosso solo quelli in conflitto. (già nel prototipo)
REQ-164: un clic su un file apre il confronto con l'ultimo commit (REQ-90) in un unico testo: righe tolte su fondo rosso, righe aggiunte su fondo verde, parti invariate ripiegate con la scritta «N righe invariate», che si possono riaprire. Per un file nuovo tutto il testo risulta aggiunto, per un file eliminato tutto tolto, per un file rinominato il confronto è con il vecchio nome. La barra di stato dice «Differenze rispetto all'ultimo commit». (già nel prototipo, senza schede)
REQ-165: un clic su un file binario non apre il confronto e la barra di stato dice che il file è binario. (già nel prototipo)
REQ-166: se il progetto non ha modifiche, la vista dice «Nessuna modifica nel progetto corrente». (già nel prototipo)
REQ-167: se il progetto non è sotto Git, la vista dice «Il progetto non è sotto Git»; se Git non è installato o non si trova, dice «Git non è installato o non si trova».
REQ-168: elenco, totali, colori e confronti aperti si aggiornano da soli dopo ogni salvataggio, automatico compreso, quando i file cambiano fuori da Fantino e dopo un commit, un `git add` o un cambio di branch fatti altrove. (già nel prototipo, tranne il salvataggio)
REQ-169: sotto le modifiche del progetto attivo, la sezione «Altri progetti» elenca i progetti recenti che hanno modifiche, ciascuno con nome, branch e totale delle righe aggiunte e tolte. I recenti senza modifiche, senza Git o che non esistono più non compaiono; se nessuno ha modifiche la sezione non compare. (già nel prototipo)
REQ-170: un clic su un altro progetto apre o chiude l'elenco dei suoi file cambiati senza cambiare progetto; un clic su uno di quei file apre il confronto come in REQ-91 e il percorso nella barra di stato comincia con il nome di quel progetto. Il pulsante «Apri» sulla riga del progetto passa a quel progetto. (già nel prototipo, senza schede)
REQ-171: lo stato degli altri progetti viene letto quando si apre la vista Modifiche, al massimo una volta ogni 30 secondi; gli altri progetti non vengono sorvegliati in continuazione. (già nel prototipo)
REQ-172: tornando sulla vista Modifiche, il file selezionato resta evidenziato e l'elenco resta nella stessa posizione di scorrimento. (già nel prototipo)

Fuori da questa funzione: confronto affiancato, scelta dei file da committare, commit, fetch, pull, push, branch, cronologia, annullamento delle modifiche Git (fase 2).

## Prestazioni

Le misure si fanno sul progetto di riferimento del piano: circa 3.400 file e 560 mila righe tra C# e Razor.

REQ-173: dopo aver aperto il progetto, sfogliato l'albero, aperto alcuni file in schede e fatto alcune ricerche, su Windows la memoria di Fantino, sommando tutti i suoi processi compresi quelli dell'interfaccia, misurata nella colonna «Memoria» di Gestione attività (memoria privata, senza le parti condivise con altri programmi), è sotto i 200 MB, limite da rispettare; l'obiettivo a cui puntare è stare sotto i 150 MB. Su Linux la memoria si misura nello stesso modo e se ne riporta il valore; gli stessi valori di 200 e 150 MB valgono come obiettivi da verificare (da confermare).
REQ-174: dal lancio alla finestra utilizzabile passano meno di 2 secondi, escluso il primo avvio dopo l'installazione. (già nel prototipo)
REQ-175: i primi risultati della ricerca nei file compaiono entro 0,5 secondi dalla fine della digitazione. (già nel prototipo)

## Fuori da questa fase

Operazioni Git diverse dal blame: confronto affiancato, commit, fetch, pull, push, branch, cronologia (fase 2); creare, rinominare, spostare ed eliminare file dall'albero (fase 2); build, avvio, debugger attaccato, comandi per gli agenti e installer (fase 3); NuGet (fase 4); navigazione nel codice: definizione, utilizzi, classi madri e derivate (fase 5); breakpoint (fase 6). Restano sempre esclusi refactoring, completamento, analisi in tempo reale, designer WinForms, database, plugin, test runner, navigazione nei sorgenti dei pacchetti NuGet.

## Registro delle modifiche

| Data | Requisiti | Cosa cambia | Perché |
|---|---|---|---|
| 2026-12-16 | REQ-1 - REQ-175 | Prima stesura dei requisiti della fase 1, con scrittura, schede dei file, anteprima Markdown e blame anticipati dalla fase 2, menu del clic destro, barra sopra l'albero e colonna di sinistra ridimensionabile e richiudibile | Avvio della fase 1 del piano e richieste dell'utente durante la stesura |
| 2026-12-16 | Cambiati REQ-4, 7, 14, 24, 25, 26, 27, 31, 32, 44, 46, 51, 77, 81, 84, 85, 86, 90, 91, 94, 96, 97, 98, 99, 100, 101, 102, 108, 121, 125, 133, 146, 153, 159, 161, 168, 173; aggiunti REQ-176, 177, 178; confermate le ipotesi di tutti gli altri | Apertura dei file con doppio clic o Invio, senza schede provvisorie; un'unica scheda «(modifiche)» per progetto; salvataggio automatico come in Rider, con sospensione quando il file cambia o viene eliminato su disco e conferme solo per il testo non salvato; menu del clic destro per albero, Modifiche e schede; memoria privata su Windows sotto il limite di 200 MB, con obiettivo 150 MB, da verificare su Linux; tolti i «(da confermare)» accettati | Risposte dell'utente all'SRS approvato |
| 2026-12-16 | Aggiunto REQ-179 | Selezione a rettangolo e più cursori con Alt | Richiesta dell'utente durante il blocco 1 |
| 2026-12-16 | Aggiunto REQ-180 | Pulsante menu in alto a sinistra | Richiesta dell'utente; senza «Salva tutto», perché il salvataggio è automatico |
| 2026-12-16 | Aggiunto REQ-181 | Ricerca nei progetti recenti | Richiesta dell'utente |
| 2026-12-16 | Aggiunto REQ-182 | Righe aggiunte e tolte accanto ai file nell'albero | Richiesta dell'utente durante il blocco 2 |
| 2026-12-16 | Aggiunto REQ-183 | File di progetto nascosto nella vista Soluzione senza «Mostra tutti i file», con un'icona propria | Richiesta dell'utente durante il blocco 2 |
| 2026-12-16 | Cambiato REQ-179 | Selezione a rettangolo anche da tastiera e nel confronto | Richiesta dell'utente; Alt+Maiusc+su e giù duplicavano la riga |
| 2026-12-16 | Cambiati REQ-30, REQ-145, REQ-157, REQ-182; aggiunto REQ-184 | Testo non salvato di un progetto cancellato dal disco sempre recuperabile; evidenziazione dei risultati anche con le espressioni regolari; ricerca dei file per iniziali; totale delle righe sulle cartelle chiuse; icona del programma con riquadro bianco | Chiusura della fase 1, scelte affidate dall'utente a chi sviluppa |
| 2026-12-16 | Cambiati REQ-7, 12, 15, 72, 74, 102, 108, 113, 143, 144 | Tolte le contraddizioni tra requisiti; scorciatoie con un altro significato in Rider senza effetto; motivo della sola lettura visibile; colori anche per `.mjs` e `.cjs` | Verifica finale della fase 1 |
| 2026-12-16 | Cambiati REQ-7, REQ-26, REQ-47, REQ-108, REQ-176, REQ-178, REQ-180; aggiunto REQ-185 | Ctrl+W chiude la scheda del file, Ctrl+Shift+T riapre l'ultima chiusa; conferma prima di chiudere un progetto; il pulsante menu apre una barra di menu come in Rider, con i comandi di Fantino; apertura del file di progetto e di soluzione dal clic destro; icone disegnate per i file che non sono codice | Richiesta dell'utente dopo aver provato la fase 1 |
| 2026-12-16 | Cambiati REQ-67, REQ-68, REQ-180 | Bordo della colonna evidenziato in grigio e colonna fino a 5 pixel; «Progetti recenti» come voce a sé della barra di menu | Richiesta dell'utente dopo aver provato la fase 1 |
