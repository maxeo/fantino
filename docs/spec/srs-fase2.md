# SRS · Fantino - Fase 2 "File e Git"

Questo documento dice cosa deve fare Fantino alla fine della fase 2. La fase è conclusa quando un ciclo
modifica-commit-push si fa tutto da Fantino: creare e sistemare i file dall'albero, scegliere cosa committare, fare il
commit, ricevere e inviare i commit, cambiare branch e leggere la cronologia, senza aprire Rider né un terminale.

I requisiti della fase 1 restano validi ([srs.md](srs.md)). Quelli che cambiano sono elencati in «Requisiti della fase 1
che cambiano»; il loro testo si aggiorna in srs.md quando il blocco che li tocca viene fatto.

Segni usati:
- **(da confermare)**: proposta già applicata nel testo, in attesa di conferma (vedi «Da confermare»).

Parole usate, oltre a quelle della fase 1:
- **Repository**: il repository Git che contiene il progetto attivo.
- **Branch remoto collegato**: il branch di un remoto da cui il branch corrente riceve i commit con il pull e a cui li
  invia con il push, per esempio `origin/main` per `main`.
- **Commit da inviare** e **commit da ricevere**: i commit del branch corrente che il branch remoto collegato non ha, e
  quelli del branch remoto collegato che il branch corrente non ha, secondo l'ultimo stato del remoto noto a Git.
- **HEAD staccato**: il progetto non è su un branch ma su un commit preciso.
- **Versione preparata da un altro programma**: per un file, una versione già pronta per il commit, messa da un altro
  programma (per esempio un agente con `git add`), diversa sia dall'ultimo commit sia dal file su disco.
- **Operazione Git**: commit, fetch, pull, push, cambio o creazione di branch e scarto delle modifiche fatti da Fantino.
- **Riquadro di avviso**: riquadro che compare in basso a destra, sopra la barra di stato, per dire che un'operazione non
  è riuscita (REQ-193).
- **Scheda del confronto**: la scheda del file che mostra un confronto in sola lettura (REQ-90), una sola per progetto.

## Regole comuni alle operazioni Git

REQ-190: Fantino usa il Git installato con la sua configurazione: credenziali, hook, nome ed email, remoti. Fantino non salva mai password, chiavi o token.
REQ-191: mentre un'operazione Git è in corso l'interfaccia resta utilizzabile: si può scrivere nei file, scorrere, cercare, aprire file, usare i menu e cambiare progetto, anche se l'operazione dura minuti.
REQ-192: in un progetto c'è al massimo un'operazione Git di Fantino alla volta. Mentre è in corso la barra di stato mostra a destra il suo nome con un segno di attività, per esempio «Push in corso...», con la percentuale quando Git la comunica, e il pulsante «Annulla» quando l'operazione si può interrompere (REQ-247). I comandi delle altre operazioni Git di quel progetto sono disattivati con il suggerimento «È in corso un'operazione Git». Cambiando progetto l'operazione continua e la scheda del progetto mostra un segno di attività finché non termina.
REQ-193: l'esito di un'operazione riuscita compare nella barra di stato. Se l'operazione non riesce compare il riquadro di avviso con un titolo (per esempio «Push non riuscito»), il motivo in italiano per i casi descritti in questo documento e, negli altri casi, la prima riga del messaggio di Git, e i pulsanti «Dettagli», che apre una finestra con il testo completo restituito da Git, selezionabile e copiabile, e ×. Il riquadro resta finché non lo si chiude o non parte un'altra operazione nello stesso progetto; tornando su quel progetto è ancora visibile. I casi riconosciuti sono gli stessi qualunque sia la lingua in cui Git è configurato.
REQ-194: Fantino non apre mai un editor di testo o un terminale per far scrivere qualcosa a Git, per esempio il messaggio di un merge. Fanno eccezione solo le richieste di REQ-202 e le finestre dei gestori delle credenziali configurati in Git (REQ-205).
REQ-195: prima di un commit, un pull o un cambio di branch Fantino salva il testo non salvato delle schede del progetto. Se per un file il salvataggio non riesce o è sospeso (REQ-96, REQ-99, REQ-101), l'operazione non parte e il riquadro di avviso elenca i file e il motivo per ciascuno. Per il commit contano solo i file selezionati (REQ-213); per pull e cambio di branch tutti i file del progetto.
REQ-196: dopo ogni operazione Git, albero, colori, numeri delle righe, vista Modifiche, blame, cronologia e schede dei file si aggiornano come per i cambiamenti fatti fuori da Fantino (REQ-52, REQ-98, REQ-136, REQ-168). Una scheda con testo non salvato il cui file cambia segue REQ-99: il testo non si perde.
REQ-197: se un altro programma sta usando il repository e Git non può procedere, l'operazione non viene fatta e il riquadro di avviso dice «Un altro programma sta usando il repository Git: riprova tra qualche secondo». Fantino non toglie mai i blocchi lasciati da altri programmi.
REQ-198: se nel repository c'è un'operazione iniziata da un altro programma e non finita (merge, rebase, cherry-pick, revert o bisect), in cima alla vista Modifiche compare la barra «Nel repository è in corso un <operazione> iniziato da un altro programma: completalo o annullalo con quel programma». Commit, pull, push, cambio e creazione di branch e scarto delle modifiche sono disattivati con lo stesso suggerimento; fetch e cronologia restano disponibili. La barra sparisce da sola quando l'operazione finisce.
REQ-199: se un altro programma cambia file, branch o commit mentre è in corso un'operazione Git di Fantino, Fantino non sovrascrive quei cambiamenti: se l'operazione non può finire come previsto, si ferma e il riquadro di avviso dice cosa è stato fatto e cosa no.
REQ-200: in un progetto non sotto Git, o se Git non si trova, le scorciatoie Git di questa fase non hanno effetto, il nome del branch non compare (REQ-22) e il pannello Git e la vista Modifiche mostrano i messaggi di REQ-167. Fantino non propone di creare un repository.
REQ-201: chiudendo la finestra o un progetto mentre è in corso un fetch, il download di un pull o un push, compare la conferma «È in corso <operazione> nel progetto <nome>» con i pulsanti «Interrompi e chiudi» e «Annulla». Se è in corso un commit, la parte del pull che cambia i file o un cambio di branch, la conferma dice «Attendi la fine di <operazione>»: la chiusura avviene da sola appena l'operazione termina, oppure «Annulla» lascia tutto aperto. Le conferme per il testo non salvato (REQ-27, REQ-31) seguono queste.

Fuori da questa funzione: un terminale dentro Fantino, comandi Git scritti a mano, creazione di un repository, operazioni Git su più progetti insieme.

## Richieste di Git: password e chiavi

REQ-202: se durante un'operazione Git chiede una risposta (nome utente, password, token, passphrase di una chiave, conferma di un server non ancora conosciuto), compare in basso a destra la finestra «Git chiede una risposta» con il nome del progetto, la domanda come la scrive Git, per esempio «Password for 'https://utente@esempio.org':», una casella e i pulsanti «Invia» e «Annulla». Per password, token e passphrase i caratteri scritti sono nascosti.
REQ-203: la finestra di REQ-202 non blocca il resto del programma: si può tornare al file, lavorare e poi rispondere. Con lo stato attivo nella finestra Invio vale «Invia» ed Esc vale «Annulla».
REQ-204: «Annulla» interrompe l'operazione, che non cambia nulla, e la barra di stato dice «<operazione> annullata». Se la risposta è sbagliata e Git la rifiuta, il riquadro di avviso dice «Accesso negato da <remoto>: controlla le credenziali configurate in Git». Fantino non conserva la risposta; se Git è configurato per ricordarla, se ne occupa Git.
REQ-205: se Git apre la finestra del suo gestore delle credenziali, per esempio per un accesso dal browser, la finestra compare come quando si usa Git dalla riga di comando; intanto Fantino resta utilizzabile e l'operazione si può interrompere con «Annulla» nella barra di stato.

Fuori da questa funzione: configurare credenziali, chiavi o gestori delle credenziali da Fantino.

## Commit

REQ-206: nella vista Modifiche ogni file del progetto attivo ha una casella a sinistra dell'icona. Sopra l'elenco, nella riga del progetto, una casella «Seleziona tutti» è piena se tutti i file sono selezionati, vuota se nessuno, con un trattino se alcuni. I file della sezione «Altri progetti» non hanno caselle.
REQ-207: un file che compare nell'elenco è già selezionato, compresi i file nuovi mai aggiunti con `git add` (da confermare). Un file tolto dalla selezione resta non selezionato finché rimane nell'elenco, anche cambiando progetto; se esce dall'elenco e poi ricompare, torna selezionato. Riaprendo Fantino tutti i file sono selezionati.
REQ-208: un clic sulla casella cambia la selezione senza aprire il confronto; Spazio cambia la casella della riga attiva. Un clic su «Seleziona tutti» seleziona tutti i file se non lo erano tutti, altrimenti li toglie tutti. Con il filtro aperto (REQ-63) «Seleziona tutti» agisce solo sui file visibili.
REQ-209: in fondo alla vista Modifiche, sempre visibile anche quando l'elenco scorre, c'è l'area del commit: una riga con a sinistra «Commit su <branch>» e a destra «<N> di <M> file», con l'aggiunta «, <K> nascosti dal filtro» se ci sono file selezionati non visibili; una casella su più righe con la scritta «Messaggio del commit», che si allarga fino a 10 righe e poi scorre; il pulsante «Commit».
REQ-210: «Commit» è disattivato se nessun file è selezionato (suggerimento «Seleziona almeno un file»), se il messaggio è vuoto o fatto solo di spazi («Scrivi il messaggio del commit»), durante un'operazione Git (REQ-192) e nel caso di REQ-198. Ctrl+Invio nella casella del messaggio vale come «Commit».
REQ-211: Ctrl+K apre la colonna sulla vista Modifiche, se è chiusa o su un'altra vista, e porta il cursore nella casella del messaggio. Alt+0 fa per la vista Modifiche quello che Alt+1 fa per l'albero (REQ-74): apre la colonna sulla vista Modifiche, porta lo stato attivo nell'elenco o, se è già lì, chiude la colonna e torna al file.
REQ-212: il messaggio scritto resta, per ogni progetto, finché il commit non riesce, anche cambiando progetto e riaprendo Fantino. Dopo un commit riuscito la casella si svuota.
REQ-213: il commit contiene esattamente i file selezionati, come sono su disco nel momento in cui si preme «Commit»: modificati, nuovi anche se mai aggiunti con `git add`, eliminati (il commit ne registra la scomparsa) e rinominati (il commit registra il nuovo nome e la scomparsa del vecchio). I file non selezionati restano come erano, comprese le versioni preparate da altri programmi: non entrano nel commit e non si perdono.
REQ-214: se un file selezionato è cambiato su disco dopo l'ultimo aggiornamento dell'elenco, per esempio per mano di un agente, il commit non viene fatto, l'elenco si aggiorna e il riquadro di avviso dice «I file selezionati sono cambiati su disco: controlla le modifiche e ripeti il commit», con l'elenco dei file. Se un file cambia proprio mentre il commit è in corso, l'esito nella barra di stato aggiunge «<file> è cambiato durante il commit: controlla la cronologia».
REQ-215: un file con una versione preparata da un altro programma mostra nella sua riga un segno con il suggerimento «Un altro programma ha preparato per il commit una versione diversa da quella su disco». Il confronto (REQ-164) resta tra l'ultimo commit e il file su disco. Se tra i file selezionati ce n'è almeno uno così, prima del commit compare la conferma «Alcuni file hanno una versione preparata da un altro programma» con l'elenco dei file, il testo «Il commit conterrà i file come sono su disco; la versione preparata da un altro programma andrà persa.» e i pulsanti «Committa la versione su disco» e «Annulla».
REQ-216: durante il commit la barra di stato dice «Commit in corso...» e l'area del commit è disattivata; gli hook configurati nel repository vengono eseguiti come dalla riga di comando. A commit riuscito l'elenco si aggiorna, la casella del messaggio si svuota e la barra di stato dice «Commit <codice breve>: <N> file».
REQ-217: se un hook rifiuta il commit, il commit non viene fatto e il riquadro di avviso dice «Commit non riuscito: un controllo del repository lo ha rifiutato», con il testo scritto dall'hook in «Dettagli». Messaggio e selezione restano; i file cambiati dall'hook compaiono aggiornati nell'elenco e nelle schede.
REQ-218: se Git non ha il nome o l'email per firmare il commit, compare la finestra «Nome ed email per i commit» con il testo «Git non sa con quale nome firmare i commit. Nome ed email valgono per tutti i repository di questo computer.» (da confermare), le caselle «Nome» ed «Email», già riempite con il valore che Git ha se ne manca uno solo, e i pulsanti «Salva e fai il commit» e «Annulla». Una casella vuota mostra sotto «Scrivi il nome» o «Scrivi l'email»; un'email senza @ mostra «Email non valida»; in questi casi il pulsante è disattivato. «Annulla» non fa il commit e lascia il messaggio.
REQ-219: se il commit non riesce per qualsiasi motivo, il riquadro di avviso dice «Commit non riuscito: <motivo>» e repository e file restano come prima: nessun file viene aggiunto, tolto o preparato in Git, messaggio e selezione restano.
REQ-220: se il branch cambia mentre si prepara il commit, per esempio per mano di un altro programma, la riga «Commit su <branch>» si aggiorna e la barra di stato dice «Il branch è cambiato: ora sei su <branch>». Con HEAD staccato la riga dice «Commit senza branch» in giallo, con il suggerimento «Non sei su un branch: il commit non apparterrà a nessun branch»; il commit si può fare.
REQ-221: un file in conflitto (in rosso) non si può selezionare: la sua casella è disattivata con il suggerimento «File in conflitto».
REQ-222: in un repository senza commit il primo commit si fa nello stesso modo.

Fuori da questa funzione: modifica dell'ultimo commit (amend), commit e push in un solo comando, commit di una parte delle righe di un file, gruppi di modifiche (changelist), modelli e cronologia dei messaggi, commit negli altri progetti della sezione «Altri progetti».

## Scartare le modifiche di un file

REQ-223: nel menu del clic destro su un file del progetto attivo nella vista Modifiche c'è «Scarta modifiche...» (Ctrl+Alt+Z); Ctrl+Alt+Z nella vista Modifiche agisce sulla riga attiva. I file della sezione «Altri progetti» non hanno questa voce.
REQ-224: «Scarta modifiche...» apre la conferma «Scartare le modifiche a <nome>?» con il testo che dice cosa si perde: per un file modificato «Il file torna com'era nell'ultimo commit: si perdono 17 righe aggiunte e 4 tolte.»; per un file nuovo «Il file non è nell'ultimo commit: viene spostato nel Cestino.»; per un file eliminato «Il file viene ripristinato com'era nell'ultimo commit.»; per un file rinominato «Il file torna a chiamarsi <vecchio nome>», seguito dalle righe perse se anche il contenuto è cambiato; per un file binario «Il file torna com'era nell'ultimo commit: la versione attuale si perde.». Si aggiungono, quando vale, «Si perde anche il testo non salvato della scheda aperta.» e «Si perde anche la versione preparata da un altro programma.». I pulsanti sono «Scarta» e «Annulla»; all'apertura lo stato attivo è su «Annulla».
REQ-225: con «Scarta» il file torna com'era nell'ultimo commit (contenuto, nome, presenza) ed esce dall'elenco; la sua scheda, se aperta, mostra il contenuto ripristinato senza la barra di REQ-99. Un file nuovo va nel Cestino come in REQ-283 e REQ-284 e la sua scheda si chiude.
REQ-226: se il file è cambiato su disco da quando la conferma è comparsa, le modifiche non vengono scartate e il riquadro di avviso dice «<file> è cambiato su disco: controlla le modifiche e riprova».
REQ-227: se lo scarto non riesce, per esempio perché il file è usato da un altro programma, il file resta com'era e il riquadro di avviso dice «Impossibile scartare le modifiche a <nome>: <motivo>».

Fuori da questa funzione: scarto di singole righe o blocchi, scarto di più file insieme, ripristino di modifiche scartate (salvo i file nuovi, che restano nel Cestino).

## Confronto affiancato

REQ-228: in alto a destra nella scheda del confronto ci sono due pulsanti con icona, «Unificato» e «Affiancato», nella stessa posizione di quelli dell'anteprima Markdown (REQ-119); quello scelto è evidenziato.
REQ-229: in modalità «Affiancato» a sinistra c'è la versione di prima e a destra quella di dopo, ciascuna con un'intestazione: «Ultimo commit» e «Su disco» per i confronti della vista Modifiche, il codice breve del commit precedente e quello del commit per i confronti della cronologia (REQ-266). Le righe corrispondenti stanno alla stessa altezza, con uno spazio vuoto di fronte alle righe aggiunte o tolte; le righe tolte sono su fondo rosso a sinistra, quelle aggiunte su fondo verde a destra, quelle cambiate colorate sui due lati. Le parti invariate sono ripiegate su entrambi i lati con la scritta «N righe invariate» e si riaprono insieme. La colorazione è quella del tipo di file.
REQ-230: scorrendo in verticale un lato si sposta anche l'altro. Entrambi i lati sono in sola lettura; il testo si seleziona e si copia (REQ-11, REQ-179).
REQ-231: per un file nuovo il lato sinistro è vuoto con la scritta «File nuovo»; per un file eliminato il lato destro è vuoto con la scritta «File eliminato»; per un file rinominato l'intestazione di sinistra porta il vecchio nome.
REQ-232: la modalità scelta vale per tutte le schede del confronto di tutti i progetti e resta riaprendo Fantino; al primo avvio è «Unificato».

Fuori da questa funzione: modifica del testo nel confronto, evidenziazione delle parole cambiate dentro una riga, confronto a tre vie, confronto tra due file qualsiasi o tra due branch, scorciatoie per passare da una differenza all'altra.

## Fetch, pull e push

REQ-233: sulla scheda del progetto attivo, accanto al branch, compaiono «↑<N>» per i commit da inviare e «↓<N>» per quelli da ricevere; un valore zero non compare. Il suggerimento dice, per esempio, «2 commit da inviare a origin/main, 3 da ricevere». I numeri seguono l'ultimo stato del remoto noto a Git e si aggiornano dopo fetch, pull, push e commit, anche fatti da altri programmi. Un branch senza branch remoto collegato non mostra numeri.
REQ-234: un clic sul nome del branch nella scheda del progetto attivo apre sotto di esso il menu del branch con in alto le azioni «Pull» (Ctrl+T), «Push...» (Ctrl+Shift+K), «Fetch», «Commit...» (Ctrl+K, come REQ-211) e «Nuovo branch...» (REQ-256), con le scorciatoie scritte a destra, e sotto l'elenco dei branch (REQ-251). Il menu si chiude scegliendo un'azione, con Esc o con un clic fuori. Le azioni non disponibili sono disattivate con il motivo nel suggerimento.
REQ-302: nella barra dei menu di REQ-180, dopo «Visualizza», c'è il menu «Git» con le stesse azioni di REQ-234 e, separata, «Mostra cronologia» (Alt+9, REQ-260); con un progetto non sotto Git le voci sono disattivate. In «Visualizza» la voce «Modifiche» porta la scorciatoia Alt+0 e si aggiunge «Git» (Alt+9), che apre e chiude il pannello Git.
REQ-235: «Fetch» riceve da tutti i remoti i commit e i branch nuovi; i branch eliminati sul remoto spariscono dall'elenco dei branch remoti. File e branch corrente non cambiano. La barra di stato dice «Fetch completato: <N> commit da ricevere» oppure «Fetch completato: nessuna novità».
REQ-236: «Pull» (Ctrl+T) riceve i commit del branch remoto collegato e li porta nel branch corrente. Riguarda solo il branch corrente del progetto attivo.
REQ-237: «Pull» è disattivato, e Ctrl+T mostra lo stesso testo nella barra di stato, se il branch non ha un branch remoto collegato («Il branch <nome> non ha un branch remoto: fai prima un push»), con HEAD staccato («Non sei su un branch») o se il repository non ha remoti («Il repository non ha remoti»).
REQ-238: se il branch corrente non ha commit da inviare, il pull lo porta avanti fino al branch remoto. Se ha sia commit da inviare sia commit da ricevere, Fantino crea un commit di merge con il messaggio predefinito di Git, senza chiederlo e senza rebase, anche se la configurazione di Git indica il rebase (da confermare). La barra di stato dice «Pull completato: <N> commit ricevuti, <M> file cambiati» oppure «Già aggiornato».
REQ-239: le modifiche non committate restano: il pull procede se i commit ricevuti non toccano i file modificati, nuovi o eliminati in locale. Se li toccano, nessun file cambia e il riquadro di avviso dice «Pull non fatto: i commit ricevuti cambiano file che hai modificato. Fai il commit o scarta le modifiche di questi file e riprova.», con l'elenco dei file. I commit ricevuti restano scaricati e contano tra quelli da ricevere.
REQ-240: se i commit ricevuti sono in conflitto con quelli del branch corrente, Fantino annulla il merge e riporta repository e file esattamente com'erano prima del pull, senza file in rosso; il riquadro di avviso dice «Pull non fatto: i commit ricevuti sono in conflitto con i tuoi. Fantino non risolve i conflitti: usa un altro programma.», con l'elenco dei file in conflitto.
REQ-241: «Push...» (Ctrl+Shift+K) apre la finestra «Push» con la destinazione, per esempio «main → origin/main», l'elenco dei commit da inviare, ognuno con codice breve, prima riga del messaggio, autore e data, fino a 200 e poi la riga «e altri <N> commit», e i pulsanti «Push», con lo stato attivo, e «Annulla».
REQ-242: se il branch non ha un branch remoto collegato, la destinazione è un branch con lo stesso nome sul remoto `origin`, o sull'unico remoto se ce n'è uno solo, e la finestra lo dice: «nuova-funzione → origin/nuova-funzione (nuovo)»; dopo il push quel branch diventa il branch remoto collegato. Con più remoti e nessuno chiamato `origin` la finestra ha una casella per scegliere il remoto. Senza remoti «Push...» è disattivato con il suggerimento «Il repository non ha remoti».
REQ-243: se non ci sono commit da inviare la finestra non si apre e la barra di stato dice «Niente da inviare: <branch> è allineato a <remoto>/<branch>». Se ci sono anche commit da ricevere, la finestra mostra «Il branch remoto ha <N> commit che non hai: il push sarà rifiutato. Fai prima un pull.» con un pulsante «Pull», che chiude la finestra e avvia il pull.
REQ-244: il push non è mai forzato. Se il remoto lo rifiuta perché ha commit che il branch non ha, il riquadro di avviso dice «Push rifiutato: il branch remoto ha commit che non hai. Fai prima un pull.» con il pulsante «Pull». Se lo rifiuta per un altro motivo (branch protetto, controllo del server, permessi), il riquadro dice «Push rifiutato da <remoto>» con la prima riga del motivo e il resto in «Dettagli».
REQ-245: a push riuscito la barra di stato dice «Push completato: <N> commit su <remoto>/<branch>» e il segno «↑» sparisce.
REQ-246: con HEAD staccato «Push...» è disattivato con il suggerimento «Non sei su un branch».
REQ-247: durante un fetch, la parte di download di un pull e un push, «Annulla» nella barra di stato interrompe l'operazione: i file e i branch locali non cambiano e la barra di stato dice «<operazione> annullata»; per il push il riquadro di avviso aggiunge «Controlla con un fetch se il remoto ha ricevuto i commit». Mentre il pull sta cambiando i file «Annulla» è disattivato con il suggerimento «Il pull sta aggiornando i file: non si può più annullare».
REQ-248: se il remoto non si raggiunge, il riquadro di avviso dice «Impossibile raggiungere <remoto>: <motivo>»; se rifiuta l'accesso vale REQ-204.
REQ-249: fetch, pull e push riguardano solo il progetto attivo; i progetti della sezione «Altri progetti» non hanno questi comandi.

Fuori da questa funzione: push forzato, push dei tag, pull con rebase, stash, risoluzione dei conflitti, fetch automatico a intervalli, push verso un branch diverso da quello collegato, push di più branch insieme.

## Branch

REQ-250: il branch corrente è quello della scheda del progetto (REQ-22); con HEAD staccato la scheda mostra in grigio il codice breve del commit, di 7 caratteri, con il suggerimento «Non sei su un branch: commit <codice>», e un clic apre lo stesso menu di REQ-234.
REQ-251: sotto le azioni, il menu del branch ha una casella «Cerca branch», già attiva all'apertura, e due sezioni: «Locali», in ordine alfabetico con il branch corrente per primo e segnato da una spunta, ognuno con i numeri di REQ-233; «Remoti», con i branch di tutti i remoti, per esempio `origin/main`, in ordine alfabetico. Se le voci sono troppe l'elenco scorre.
REQ-252: scrivendo nella casella restano solo i branch che contengono tutte le parole scritte, senza distinguere maiuscole e minuscole, con le parti trovate evidenziate; le azioni si nascondono finché la casella non è vuota. Se nessun branch corrisponde compare «Nessun branch trovato». Freccia su e freccia giù scelgono la voce, Invio la attiva.
REQ-253: un clic, o Invio, su un branch locale diverso da quello corrente passa a quel branch: la scheda del progetto mostra il nuovo nome e la barra di stato dice «Passato a <branch>». Le modifiche non committate restano nei file quando Git lo permette; in quel caso la barra di stato aggiunge «, le modifiche non committate sono rimaste».
REQ-254: se il cambio sovrascriverebbe file modificati, nuovi o eliminati in locale, il branch non cambia, nessun file cambia e il riquadro di avviso dice «Cambio di branch non fatto: <branch> ha versioni diverse di file che hai modificato. Fai il commit o scarta le modifiche di questi file e riprova.», con l'elenco dei file.
REQ-255: un clic su un branch remoto senza un branch locale con lo stesso nome crea il branch locale, collegato a quello remoto, e ci passa; la barra di stato dice «Creato <nome> da <remoto>/<nome>». Se il branch locale con lo stesso nome esiste ed è collegato a quel branch remoto, Fantino passa a quello locale e, se ha commit da ricevere, la barra di stato aggiunge «<nome> ha <N> commit da ricevere: fai un pull». Se esiste ma non è collegato a quel branch remoto, non cambia nulla e il riquadro di avviso dice «Esiste già un branch locale <nome> non collegato a <remoto>/<nome>».
REQ-256: «Nuovo branch...» apre la finestra «Nuovo branch» con la scritta «Parte da <branch corrente o codice breve>», la casella «Nome», la casella da spuntare «Passa al nuovo branch», già spuntata, e i pulsanti «Crea» e «Annulla». Il branch parte dal commit corrente; le modifiche non committate restano nei file.
REQ-257: mentre si scrive il nome, sotto la casella compare l'errore e «Crea» è disattivato se il nome è vuoto, se non è valido per Git («Nome non valido: niente spazi né i caratteri ~ ^ : ? * [ \, non può iniziare con - né finire con . o con .lock, né contenere ..») o se esiste già un branch locale con quel nome, anche con maiuscole diverse («Esiste già il branch <nome>»).
REQ-258: passando a un branch da HEAD staccato, se ci sono commit fatti lì che non appartengono a nessun branch compare la conferma «Alcuni commit non sono su nessun branch» con l'elenco dei commit e il testo «Passando a <branch> non saranno più visibili in Fantino. Per tenerli crea prima un branch.», e i pulsanti «Crea un branch...», che apre «Nuovo branch», «Cambia comunque» e «Annulla», con lo stato attivo su «Annulla».
REQ-259: l'elenco dei branch è letto ogni volta che il menu si apre, quindi comprende i branch creati, eliminati o cambiati da altri programmi.

Fuori da questa funzione: eliminare, rinominare, unire (merge) e confrontare branch, creare un branch da un commit della cronologia, tag, worktree, cambio di branch che mette da parte le modifiche (stash).

## Cronologia

REQ-260: il pannello Git sta nella parte bassa della finestra, sotto l'area dei file e sopra la barra di stato. Si apre con Alt+9, con l'icona «Git» in fondo alla striscia del bordo sinistro (suggerimento «Git (Alt+9)», evidenziata quando il pannello è aperto) e con «Mostra cronologia» (REQ-268). Alt+9 con il pannello chiuso lo apre e porta lo stato attivo nell'elenco dei commit; con il pannello aperto e lo stato attivo altrove porta lo stato attivo nel pannello; con lo stato attivo già nel pannello lo chiude e torna al file. Esc nel pannello torna al file senza chiuderlo.
REQ-261: il bordo superiore del pannello si trascina per cambiarne l'altezza; il pannello non scende sotto i 120 pixel e l'area dei file sotto i 150; un doppio clic sul bordo riporta l'altezza iniziale di 300 pixel. Altezza e stato aperto o chiuso sono gli stessi per tutti i progetti e restano riaprendo Fantino.
REQ-262: a sinistra nel pannello c'è l'elenco dei commit del progetto attivo, a destra il dettaglio del commit selezionato, divisi da un bordo che si trascina. Sopra l'elenco ci sono la casella «Cerca nei commit», la scelta tra «Branch corrente» e «Tutti i branch» e, se l'elenco è ristretto a un file, l'etichetta «File: <percorso>» con un pulsante ×. All'apertura vale «Branch corrente».
REQ-263: ogni riga dell'elenco mostra la prima riga del messaggio, le etichette dei branch locali, dei branch remoti e dei tag che puntano a quel commit, ciascun tipo con un colore diverso, l'autore, la data e l'ora (gg/mm/aaaa hh:mm) e il codice breve. I commit sono in ordine dal più recente, merge compresi.
REQ-264: scrivendo nella casella di ricerca, dopo una breve pausa restano solo i commit il cui messaggio, autore, email o codice contengono tutte le parole scritte, senza distinguere maiuscole e minuscole, con le parti trovate evidenziate; i risultati compaiono man mano che vengono trovati. Se nessun commit corrisponde compare «Nessun commit trovato». Esc nella casella la svuota.
REQ-265: selezionando un commit, con un clic o con le frecce, il dettaglio mostra il messaggio completo, il codice completo con il pulsante «Copia codice», autore con email, data e ora, i codici dei commit precedenti, che con un clic selezionano quel commit nell'elenco, e l'elenco dei file cambiati con lo stesso aspetto della vista Modifiche (icona, nome, cartella, righe aggiunte e tolte, colori; per i rinominati il suggerimento mostra vecchio e nuovo percorso). Per un commit di merge i file sono quelli cambiati rispetto al primo commit precedente, con la nota «Modifiche rispetto al primo genitore».
REQ-266: un clic su un file del dettaglio apre nella scheda del confronto le differenze introdotte da quel commit nel file, nella modalità scelta (REQ-232); la scheda ha il nome «<file> (<codice breve>)» e la barra di stato dice «Differenze nel commit <codice breve>». Per un file binario vale REQ-165. Il clic destro su un file del dettaglio apre un menu con «Confronta con il file attuale», che confronta la versione del commit con il file su disco, «Apri il file», che apre il file attuale in una scheda, e «Mostra cronologia» (REQ-268); le prime due sono disattivate se il file non esiste più su disco.
REQ-267: il clic destro su un commit dell'elenco apre un menu con «Copia codice» e «Copia messaggio».
REQ-268: «Mostra cronologia» compare nel menu del clic destro dei file e delle cartelle nell'albero, delle schede dei file e dei file del progetto attivo nella vista Modifiche. Apre il pannello Git con l'elenco ristretto ai commit che hanno cambiato quel file o quella cartella, seguendo i cambi di nome di un file: le righe precedenti a un cambio di nome mostrano «(come <vecchio percorso>)». In questa vista, selezionando un commit si apre subito anche il confronto del file in quel commit (REQ-266). Il pulsante × dell'etichetta torna alla cronologia completa.
REQ-269: per un file nuovo, non ancora in Git, o ignorato da Git «Mostra cronologia» è disattivata con la scritta «(file non in Git)»; per una cartella senza file in Git con «(cartella non in Git)».
REQ-270: l'elenco si aggiorna da solo dopo commit, fetch, pull, push e cambi di branch fatti in Fantino o fuori, mantenendo il commit selezionato e la posizione di scorrimento; i commit nuovi compaiono in cima. Se il commit selezionato non fa più parte dell'elenco, il dettaglio si svuota.
REQ-271: nel pannello si lavora anche da tastiera: freccia su e freccia giù scelgono il commit; Tab e Maiusc+Tab passano tra casella di ricerca, elenco dei commit ed elenco dei file del dettaglio; nell'elenco dei file Invio apre il confronto.
REQ-272: in un repository senza commit l'elenco dice «Nessun commit»; mentre i primi commit si leggono dice «Caricamento...».

Fuori da questa funzione: grafo dei branch, filtri per autore, data o percorso diversi da quello di REQ-268, ricerca nel contenuto delle modifiche, operazioni sui commit (checkout, revert, cherry-pick, reset, tag, nuovo branch da un commit), confronto tra due commit qualsiasi, cronologia di una parte delle righe di un file.

## File e cartelle dall'albero

REQ-273: nel menu del clic destro dell'albero (REQ-176) compaiono, prima delle voci della fase 1: «Nuovo file...» e «Nuova cartella...»; poi, separate, «Rinomina...» (Maiusc+F6), «Sposta...» (F6) ed «Elimina» (Canc); poi «Mostra cronologia» (REQ-268). Alt+Ins sulla riga attiva apre un menu con «Nuovo file...» e «Nuova cartella...». Sulla radice e, nella vista Soluzione, sui progetti .NET compaiono solo «Nuovo file...» e «Nuova cartella...», e le scorciatoie di rinomina, spostamento ed eliminazione non hanno effetto.
REQ-274: il file o la cartella nuovi nascono nella cartella selezionata, nella cartella del file selezionato, nella cartella del progetto .NET selezionato o, sulla radice, nella cartella della soluzione o del progetto.
REQ-275: «Nuovo file...» apre la finestra «Nuovo file» con la scritta «in <percorso della cartella>», la casella «Nome» con il cursore dentro e i pulsanti «Crea» e «Annulla»; Invio vale «Crea», Esc «Annulla». Un nome con `/` crea anche le cartelle intermedie, per esempio `Servizi/Ordini.cs`.
REQ-276: il file creato è vuoto, in UTF-8 senza BOM, e gli a capo scritti sono CRLF su Windows e LF su Linux. Si apre in una scheda con il cursore nel testo, l'albero lo evidenzia (REQ-48) ed è verde nell'albero e nella vista Modifiche (REQ-51). Se il file è fuori indice, per esempio perché ignorato da Git, la barra di stato dice «<nome> è fuori indice» e vale REQ-49.
REQ-277: «Nuova cartella...» apre la finestra «Nuova cartella», uguale a quella di REQ-275 con il pulsante «Crea». La cartella creata viene selezionata nell'albero. Una cartella vuota non compare nella vista Modifiche, perché Git conosce solo i file.
REQ-278: mentre si scrive un nome, nelle finestre di creazione, rinomina e spostamento, sotto la casella compare l'errore e il pulsante è disattivato se il nome è vuoto («Scrivi un nome»), se è «.» o «..», se contiene uno dei caratteri < > : " | ? * \ o caratteri di controllo («Il nome non può contenere < > : " | ? * \»), se finisce con uno spazio o un punto («Il nome non può finire con uno spazio o un punto»), se è un nome riservato da Windows come CON, PRN, AUX, NUL, COM1 o LPT1, anche con un'estensione («<nome> è un nome riservato di Windows»), o se nella cartella esiste già un elemento con quel nome, senza distinguere maiuscole e minuscole («Esiste già <nome> in questa cartella»). Le regole sono le stesse su Windows e su Linux, così il progetto resta utilizzabile su entrambi.
REQ-279: «Rinomina...» apre la finestra «Rinomina» con la casella «Nome» che contiene il nome attuale, già selezionato fino all'ultima estensione esclusa (per una cartella, tutto), e i pulsanti «Rinomina», disattivato finché il nome non cambia, e «Annulla». Nel nome `/` non è ammesso: «Per cambiare cartella usa Sposta».
REQ-280: si può cambiare solo una maiuscola o una minuscola del nome, per esempio da `ordini.cs` a `Ordini.cs`, su Windows e su Linux; il file compare nella vista Modifiche come rinominato e il commit registra il nuovo nome.
REQ-281: un file già in Git rinominato o spostato da Fantino, da solo o dentro una cartella, compare nella vista Modifiche come un'unica riga di file rinominato con vecchio e nuovo percorso, non come un file eliminato e uno nuovo.
REQ-282: «Sposta...» apre la finestra «Sposta <nome>» con la casella «Nella cartella», che contiene il percorso della cartella attuale rispetto al progetto. Mentre si scrive compaiono sotto le cartelle esistenti che corrispondono, da scegliere con le frecce e Invio. Se la cartella non esiste sotto la casella compare «La cartella verrà creata». Il pulsante «Sposta» è disattivato, con l'errore sotto la casella, se la cartella è fuori dal progetto («La cartella deve essere dentro il progetto»), se è la cartella stessa o una sua sottocartella («Una cartella non si può spostare dentro sé stessa»), se è quella attuale («È già in questa cartella») o se contiene già un elemento con lo stesso nome (REQ-278).
REQ-283: «Elimina» apre la conferma «Spostare <nome> nel Cestino?»; per una cartella «Spostare la cartella <nome> e i suoi <N> file nel Cestino?». Se uno dei file ha testo che non si può salvare (REQ-96, REQ-99, REQ-101), la conferma aggiunge «Il testo non salvato di <file> si perde.». I pulsanti sono «Sposta nel Cestino» e «Annulla».
REQ-284: prima di spostarli nel Cestino Fantino salva il testo non salvato dei file, così il Cestino contiene l'ultima versione. Le schede dei file eliminati si chiudono senza il messaggio di REQ-100 e la barra di stato dice «<nome> spostato nel Cestino». I file che erano in Git compaiono nella vista Modifiche come eliminati.
REQ-285: se il Cestino non è disponibile per quel percorso, per esempio in una cartella di rete o su un sistema senza Cestino, compare la conferma «Il Cestino non è disponibile per <nome>: eliminarlo definitivamente?» con il testo «Non si potrà recuperare.» e i pulsanti «Elimina definitivamente» e «Annulla», con lo stato attivo su «Annulla».
REQ-286: nella vista Soluzione, rinominando, spostando o eliminando un file con file collegati (REQ-46), la finestra elenca i file collegati con il loro nuovo nome o percorso e ha la casella «Applica anche ai file collegati», già spuntata. Rinominando, i file collegati il cui nome comincia con quello del file principale prendono il nuovo nome: `Ordini.razor` diventato `Clienti.razor` porta `Ordini.razor.cs` e `Ordini.razor.css` a `Clienti.razor.cs` e `Clienti.razor.css`; `Scheda.cs` diventato `Modulo.cs` porta `Scheda.Designer.cs`, `Scheda.resx` e `Scheda.it.resx` a `Modulo.Designer.cs`, `Modulo.resx` e `Modulo.it.resx`. Se uno dei nuovi nomi esiste già, l'errore lo nomina. Nella vista Cartelle l'operazione riguarda solo l'elemento scelto.
REQ-287: rinomina e spostamento non cambiano il contenuto di nessun file di codice: nomi delle classi, namespace e riferimenti restano come sono. Per i file C# e Razor la finestra lo dice in grigio: «Il contenuto dei file non cambia: nomi di classi e riferimenti restano come sono.».
REQ-288: le schede dei file rinominati o spostati, anche dentro una cartella, restano aperte e seguono il file: nome, suggerimento e barra di stato mostrano il nuovo percorso; restano testo non salvato, posizione nel testo, cronologia di annulla e ripeti, blame e modalità dell'anteprima Markdown. Se il salvataggio di una scheda era sospeso (REQ-99, REQ-101), resta sospeso con il nuovo percorso.
REQ-289: creazione, rinomina e spostamento non sostituiscono mai un file o una cartella esistente, nemmeno se compare su disco un istante prima, per esempio per mano di un agente: l'operazione non viene fatta e la finestra mostra «Esiste già <nome>».
REQ-290: se un'operazione non riesce, per esempio perché un file è usato da un altro programma o mancano i permessi, nelle finestre di creazione, rinomina e spostamento l'errore compare sotto la casella («Impossibile rinominare: il file è usato da un altro programma») e la finestra resta aperta; per l'eliminazione compare il riquadro di avviso «Impossibile spostare <nome> nel Cestino: <motivo>». Se una parte di una cartella è stata spostata e una parte no, il riquadro elenca gli elementi rimasti al loro posto.
REQ-291: dopo l'operazione l'albero mostra subito il risultato senza chiudere le cartelle aperte, seleziona l'elemento creato, rinominato o spostato e lo porta in vista (REQ-48); dopo un'eliminazione seleziona l'elemento che lo seguiva o, se non c'è, quello prima o la cartella che lo conteneva.
REQ-292: in un progetto .NET il cui file di progetto elenca i propri file (formato precedente allo stile SDK), Fantino aggiorna il file di progetto come farebbe Rider (da confermare): un file creato viene aggiunto, i file `.cs` da compilare, i `.resx` come risorse, gli altri come file del progetto senza compilazione, con `.Designer.cs` e `.resx` legati al loro file principale; rinominando o spostando, i percorsi vengono aggiornati; eliminando, le voci vengono tolte. Il file di progetto conserva codifica, fine riga e impaginazione (REQ-95); cambiano solo le righe di quelle voci, e il file compare modificato nella vista Modifiche.
REQ-293: se il file di progetto di REQ-292 non si può aggiornare (testo non salvato nella sua scheda, sola lettura, contenuto non leggibile), l'operazione sui file avviene lo stesso e il riquadro di avviso dice «Il file di progetto <nome> non è stato aggiornato: <motivo>. <file> non farà parte della compilazione finché non lo aggiungi al progetto.».
REQ-294: in un progetto .NET in stile SDK, che comprende da solo i file della sua cartella, il file di progetto non viene cambiato. Se però cita per nome un file rinominato, spostato o eliminato, la barra di stato dice «Il file di progetto <nome> cita ancora <vecchio percorso>»; un clic sul messaggio apre il file di progetto a quella riga.
REQ-295: nella vista Cartelle si possono rinominare, spostare ed eliminare anche un file di progetto, una cartella di progetto o un file di soluzione; la finestra avvisa «La soluzione non viene aggiornata: il progetto .NET potrebbe sparire dalla vista Soluzione.».
REQ-296: le operazioni valgono allo stesso modo per gli elementi fuori indice mostrati con «Mostra tutti i file».

Fuori da questa funzione: trascinamento dei file, copia e incolla di file e cartelle, duplicazione, operazioni su più elementi selezionati insieme, modelli di file come classe C# o componente Razor (vedi «Da confermare»), aggiornamento di namespace, classi e riferimenti, rinomina di progetti .NET e soluzioni con aggiornamento dei riferimenti, annullamento delle operazioni sui file con Ctrl+Z.

## Prestazioni

Le misure si fanno sul progetto di riferimento della fase 1 e, per la cronologia, su un repository con almeno 100.000 commit (da confermare).

REQ-297: durante un'operazione Git che dura più di 30 secondi, per esempio un hook lento o un push su una rete lenta, digitazione, scorrimento dell'albero e del testo e cambio di progetto rispondono come senza l'operazione in corso.
REQ-298: sul repository da 100.000 commit le prime righe della cronologia compaiono entro 1 secondo dall'apertura del pannello; lo scorrimento con la rotella è continuo; trascinando la barra di scorrimento fino in fondo, gli ultimi commit compaiono entro 2 secondi; i primi risultati della ricerca compaiono entro 1 secondo dalla fine della digitazione; le prime righe della cronologia di un file compaiono entro 2 secondi.
REQ-299: dopo le attività di REQ-173 e in più un commit, un pull, un push e la cronologia del repository da 100.000 commit scorsa fino in fondo, la memoria misurata come in REQ-173 resta sotto i 200 MB, con l'obiettivo dei 150 MB.
REQ-300: con 5.000 file cambiati nella vista Modifiche, per esempio una cartella di file nuovi creata da un agente, l'elenco scorre senza scatti, «Seleziona tutti» si aggiorna entro 0,5 secondi e il commit di tutti i file non blocca l'interfaccia.
REQ-301: con 2.000 branch il menu del branch si apre entro 0,5 secondi e la ricerca segue la digitazione senza ritardi visibili.

## Requisiti della fase 1 che cambiano

| Requisito | Cosa cambia |
|---|---|
| REQ-4 | La disposizione comprende il pannello Git in basso, sotto l'area dei file e sopra la barra di stato (REQ-260). |
| REQ-7 | Nuove scorciatoie di Rider: Ctrl+K (REQ-211), Ctrl+Invio nel messaggio (REQ-210), Ctrl+Shift+K (REQ-241), Ctrl+T (REQ-236), Alt+0 (REQ-211), Alt+9 (REQ-260), Ctrl+Alt+Z nella vista Modifiche (REQ-223), Alt+Ins, Maiusc+F6, F6 e Canc nell'albero (REQ-273). Ctrl+Shift+K esce dagli esempi di scorciatoie senza effetto. Maiusc+F6 e F6 nel testo di un file restano senza effetto, perché in Rider lì sono refactoring. |
| REQ-22 | Accanto al branch compaiono i commit da inviare e da ricevere (REQ-233); con HEAD staccato compare il codice breve del commit (REQ-250); un clic sul branch apre il menu del branch (REQ-234). |
| REQ-27, REQ-31, REQ-32 | Con un'operazione Git in corso la chiusura del progetto o della finestra passa prima dalla conferma di REQ-201. |
| REQ-180 | La barra dei menu ha il menu «Git» e in «Visualizza» le voci «Modifiche» (Alt+0) e «Git» (Alt+9) (REQ-302). |
| REQ-72 | Il suggerimento dell'icona Modifiche diventa «Modifiche (Alt+0)»; in fondo alla striscia si aggiunge l'icona «Git (Alt+9)» (REQ-260). |
| REQ-77 | Nella vista Modifiche Spazio cambia la casella della riga attiva (REQ-208); nell'albero valgono Alt+Ins, Maiusc+F6, F6 e Canc (REQ-273). |
| REQ-90 | La scheda del confronto mostra anche le differenze di un commit della cronologia, con il nome «<file> (<codice breve>)» (REQ-266); resta una sola scheda del confronto per progetto. In alto a destra ha i pulsanti «Unificato» e «Affiancato» (REQ-228). |
| REQ-162 | Ogni file del progetto attivo ha la casella per il commit (REQ-206) e, se serve, il segno della versione preparata da un altro programma (REQ-215); in fondo alla vista c'è l'area del commit (REQ-209). |
| REQ-164 | Vale per la modalità «Unificato»; per «Affiancato» valgono REQ-229 - REQ-231. |
| REQ-176 | Il menu dell'albero ha le voci di REQ-273 e «Mostra cronologia»; il menu dei file del progetto attivo nella vista Modifiche ha «Scarta modifiche...» (REQ-223) e «Mostra cronologia» (REQ-268). |
| REQ-177 | Il menu della scheda del file ha «Mostra cronologia» (REQ-268). |

## Da confermare

Le proposte sono già nel testo; basta un sì per tenerle.

1. **File nuovi selezionati per il commit** (REQ-207). Proposta: sì, come tutti gli altri file, perché per chi usa
   Fantino un file nuovo è una modifica come le altre. In alternativa, come in Rider, i file mai aggiunti con `git add`
   partono non selezionati.
2. **Pull con commit da entrambe le parti** (REQ-238). Proposta: commit di merge automatico con il messaggio di Git,
   ignorando l'eventuale impostazione di Git per il rebase, e annullamento completo in caso di conflitto (REQ-240). In
   alternativa il pull si ferma e dice «Il branch e quello remoto hanno commit diversi», lasciando la scelta a un altro
   programma.
3. **Progetti .NET che elencano i propri file** (REQ-292, REQ-293). Proposta: Fantino aggiorna il file di progetto
   quando crea, rinomina, sposta o elimina un file, come Rider. In alternativa non lo tocca e mostra sempre l'avviso
   di REQ-293.
4. **Nome ed email di Git** (REQ-218). Proposta: valgono per tutti i repository del computer, come la configurazione
   globale di Git. In alternativa valgono solo per il repository del progetto.
5. **Nuovo file C# con classe e namespace**. Non è nel testo. Se lo si vuole, basta aggiungere questo requisito alla
   sezione «File e cartelle dall'albero»: «Nel menu del clic destro dell'albero e in quello di Alt+Ins, dopo «Nuovo
   file...», c'è «Nuova classe C#...», che apre la finestra «Nuova classe C#» con la casella «Nome». Il file `<Nome>.cs`
   contiene il namespace formato dal namespace radice del progetto .NET (o dal suo nome) seguito dalle cartelle, nella
   forma con il punto e virgola, e una classe pubblica `<Nome>` vuota; il fine riga è quello di REQ-276. Il nome deve
   essere un identificatore C# valido, altrimenti sotto la casella compare «Nome di classe non valido».». Proposta:
   rimandarlo, perché è il primo passo verso i modelli di file, che la fase non prevede.
6. **Repository per le misure della cronologia** (REQ-298, REQ-299). Proposta: un repository pubblico con almeno
   100.000 commit, sempre lo stesso, scelto da chi sviluppa e indicato nei risultati delle misure.

## Divisione in blocchi

Ogni blocco si può usare da solo e si prova su Windows e Linux prima del successivo. Insieme ai requisiti nuovi, ogni
blocco aggiorna in srs.md i requisiti della fase 1 che tocca.

| Blocco | Contenuto | Requisiti |
|---|---|---|
| 1. Commit e push | Regole comuni, richieste di password e chiavi, caselle e commit nella vista Modifiche, numeri ↑ e ↓, menu del branch con le sole azioni, push. Chiude il ciclo modifica-commit-push. | REQ-190 - REQ-222, REQ-233, REQ-234 e REQ-302 (senza «Pull», «Fetch», l'elenco dei branch e la cronologia), REQ-241 - REQ-249 (per il push), REQ-297, REQ-300; fase 1: REQ-7 (Ctrl+K, Ctrl+Invio, Ctrl+Shift+K, Alt+0), REQ-22, REQ-27, REQ-31, REQ-32, REQ-72 (Alt+0), REQ-77 (Spazio), REQ-162, REQ-180 |
| 2. Fetch e pull | Fetch, pull con merge, modifiche locali e conflitti, annullamento. | REQ-235 - REQ-240, REQ-247, REQ-248; fase 1: REQ-7 (Ctrl+T) |
| 3. Branch | Elenco, ricerca, cambio, creazione, HEAD staccato, branch solo remoti. | REQ-250 - REQ-259, REQ-301 |
| 4. Scarto e confronto affiancato | Scartare le modifiche di un file, modalità «Affiancato». | REQ-223 - REQ-232; fase 1: REQ-7 (Ctrl+Alt+Z), REQ-90 (pulsanti), REQ-164, REQ-176 (vista Modifiche) |
| 5. File dall'albero | Creare, rinominare, spostare, eliminare, file collegati, file di progetto. | REQ-273 - REQ-296; fase 1: REQ-7 e REQ-77 (Alt+Ins, Maiusc+F6, F6, Canc), REQ-176 (albero) |
| 6. Cronologia | Pannello Git, cronologia del repository e del file, dettaglio, confronto, ricerca. | REQ-260 - REQ-272, REQ-298, REQ-299, REQ-302 (cronologia e «Git» in «Visualizza»); fase 1: REQ-4, REQ-7 (Alt+9), REQ-72 (icona Git), REQ-90 (nome della scheda), REQ-176 e REQ-177 («Mostra cronologia») |

Il blocco 1 è possibile per primo: il commit e il push si fanno con il Git installato senza bisogno degli altri blocchi;
la parte più delicata è la finestra di REQ-202, che va fatta subito perché senza di essa un push che chiede la password
non finirebbe mai.

## Fuori da questa fase

Build, avvio, debugger attaccato, comandi per gli agenti e installer (fase 3); NuGet (fase 4); navigazione nel codice
(fase 5); breakpoint (fase 6). Per Git restano fuori: stash, rebase, risoluzione dei conflitti, push forzato, amend,
commit di parti di file, tag, eliminazione, rinomina e unione di branch, grafo dei branch, operazioni sui commit della
cronologia, creazione di un repository, configurazione di credenziali e remoti. Per i file restano fuori: trascinamento,
copia e incolla, operazioni su più elementi insieme, modelli di file, aggiornamento del codice dopo una rinomina.
Restano sempre esclusi refactoring, completamento, analisi in tempo reale, designer WinForms, database, plugin, test
runner, navigazione nei sorgenti dei pacchetti NuGet.

## Registro delle modifiche

| Data | Requisiti | Cosa cambia | Perché |
|---|---|---|---|
| 2026-12-16 | REQ-190 - REQ-302 | Prima stesura dei requisiti della fase 2: file dall'albero, commit, scarto delle modifiche, confronto affiancato, fetch, pull, push, branch, cronologia; elenco dei requisiti della fase 1 che cambiano | Avvio della fase 2 del piano |
