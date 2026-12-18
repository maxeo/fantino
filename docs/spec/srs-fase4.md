# SRS · Fantino - Fase 4 "NuGet"

Questo documento dice cosa deve fare Fantino alla fine della fase 4. La fase è conclusa quando in un progetto .NET si
vedono i pacchetti installati, quelli aggiornabili, vulnerabili o deprecati, si cerca un pacchetto anche nei feed privati
del `nuget.config` e lo si installa, aggiorna o rimuove senza aprire Rider; e quando un pacchetto interno si aggiorna in
più repository recenti con l'esito di ognuno, senza nessun commit.

I requisiti delle fasi 1, 2 e 3 restano validi ([srs.md](srs.md), [srs-fase2.md](srs-fase2.md),
[srs-fase3.md](srs-fase3.md)). Quelli che cambiano sono elencati in «Requisiti delle fasi precedenti che cambiano»; il
loro testo si aggiorna nel documento della fase quando il blocco che li tocca viene fatto.

Parole usate, oltre a quelle delle fasi precedenti:
- **Pacchetto**: un pacchetto NuGet, indicato dal nome, per esempio `Serilog`, e da una versione.
- **Versione pre-release**: una versione con un suffisso dopo il trattino, per esempio `2.0.0-beta.1`.
- **Feed**: un'origine di pacchetti elencata in un `nuget.config`: un indirizzo che segue l'API V3 di NuGet oppure una
  cartella.
- **Configurazione NuGet del progetto**: i file `nuget.config` che NuGet usa per la cartella del progetto, cioè quelli
  della cartella e delle cartelle superiori, quello dell'utente e quelli del computer, uniti con le regole di NuGet.
- **Riferimento**: un elemento `PackageReference` in un file di progetto .NET o in un `Directory.Build.props` o
  `Directory.Build.targets`, che MSBuild importa da solo.
- **Gestione centralizzata**: le versioni stanno negli elementi `PackageVersion` di un `Directory.Packages.props` con
  `ManagePackageVersionsCentrally` uguale a `true`, e i riferimenti non hanno la versione.
- **Pacchetto diretto**: un pacchetto con un riferimento che vale per il progetto .NET. **Pacchetto transitivo**: un
  pacchetto che arriva solo perché un altro pacchetto o progetto .NET ne ha bisogno.
- **Versione richiesta**: la versione scritta nei file; può essere fissa (`4.0.0`), fluttuante (`3.*`) o un intervallo
  (`[12.0.1,13.0)`). **Versione risolta**: quella scelta davvero dal restore.
- **Posto della versione**: il punto di un file in cui è scritta la versione che vale per un riferimento (REQ-470).
- **Restore**: il comando `dotnet restore` del .NET SDK, che scarica i pacchetti e scrive i risultati nella cartella
  `obj` e, se il progetto lo usa, nel `packages.lock.json`.
- **Operazione NuGet**: un restore, un'installazione, un aggiornamento, una rimozione o un controllo dei feed fatti da
  Fantino in un progetto.
- **Progetto con packages.config**: un progetto classico che elenca i suoi pacchetti in un file `packages.config`.
- **Repository recente**: un repository Git che contiene almeno uno dei progetti recenti ricordati da Fantino (REQ-482);
  una cartella recente che non è sotto Git vale come un repository a sé.
- **Pannello NuGet**: il pannello in basso descritto in REQ-444.

## Regole comuni alle operazioni NuGet

REQ-430: le funzioni di questa fase esistono solo nei progetti con .NET (fase 3). Negli altri progetti l'icona del pannello NuGet e la voce «NuGet» di «Visualizza» sono disattivate con il suggerimento «Il progetto non contiene progetti .NET».
REQ-431: per restore, elenco dei pacchetti, controllo dei feed e ricerca Fantino usa il .NET SDK installato, trovato come in REQ-311 e rispettando il `global.json` del progetto. Le funzioni NuGet richiedono il .NET SDK 8.0.200 o successivo: con un SDK più vecchio il pannello mostra solo «Le funzioni NuGet richiedono il .NET SDK 8.0.200 o successivo: il progetto usa <versione>»; se l'SDK manca vale REQ-312.
REQ-432: Fantino usa la configurazione NuGet del progetto così com'è: feed, credenziali, mappatura delle origini (`packageSourceMapping`) e gestori delle credenziali installati. Fantino non legge, non mostra e non salva password, token o chiavi, e non modifica mai un `nuget.config`.
REQ-433: in un progetto c'è al massimo un'operazione NuGet alla volta. Mentre è in corso la barra di stato mostra a destra il suo nome, un segno di attività e i secondi trascorsi, per esempio «Restore in corso... 12 s», e il pulsante «Annulla». I comandi delle altre operazioni NuGet del progetto sono disattivati con il suggerimento «È in corso un'operazione NuGet». Cambiando progetto l'operazione continua e la scheda del progetto mostra un segno di attività. L'interfaccia resta utilizzabile come in REQ-191.
REQ-434: un'operazione NuGet e un'operazione di esecuzione (fase 3) non avvengono insieme nello stesso progetto, perché scrivono entrambe nella cartella `obj`. Durante una compilazione i comandi che cambiano pacchetti e «Restore» sono disattivati con il suggerimento «È in corso una compilazione». Durante un'operazione NuGet «Compila», «Avvia» e «Avvia con debugger» sono disattivati con il suggerimento «È in corso un'operazione NuGet», e i comandi `compila` e `avvia` degli agenti rispondono con lo stesso testo (REQ-380). Un'app già avviata non impedisce le operazioni NuGet.
REQ-435: «Annulla» interrompe l'operazione e termina i processi partiti per essa; la barra di stato dice «<operazione> annullata». I file già cambiati restano come sono e vale REQ-442. Se Fantino termina in modo improvviso, i processi partiti per un'operazione NuGet terminano anche loro, come in REQ-320.
REQ-436: prima di cambiare un file, Fantino salva il testo non salvato delle schede dei file che cambierà. Se per uno di questi il salvataggio non riesce o è sospeso (REQ-96, REQ-99, REQ-101), l'operazione non cambia nessun file e il riquadro di avviso elenca i file e il motivo per ciascuno.
REQ-437: Fantino cambia i file di progetto, `Directory.Packages.props` e `Directory.Build.props` da solo, senza `dotnet add package` né `dotnet remove package`, e tocca solo il testo necessario: il valore di una versione, un elemento aggiunto o un elemento tolto con la sua riga. Codifica, BOM, fine riga, a capo finale, rientri, commenti, spazi, ordine degli elementi e righe non interessate restano come sono (REQ-95). Un elemento nuovo prende il rientro e il fine riga degli elementi vicini.
REQ-438: subito prima di scrivere, Fantino controlla che ogni file sia ancora uguale a come lo ha letto. Se un altro programma, per esempio un agente, lo ha cambiato nel frattempo, l'operazione non scrive nessun file e il riquadro di avviso dice «<file> è cambiato su disco durante l'operazione: controlla e riprova». Un file in sola lettura o che non si può scrivere ferma allo stesso modo l'operazione, con il motivo.
REQ-439: dopo un'operazione che cambia file, albero, colori, vista Modifiche e schede si aggiornano come per i cambiamenti fatti fuori da Fantino (REQ-52, REQ-98, REQ-168). Fantino non fa commit, non prepara file con `git add` e non fa altre operazioni Git.
REQ-440: dopo ogni installazione, aggiornamento o rimozione Fantino fa il restore dei progetti .NET interessati. Se accanto al file di un progetto .NET c'è `packages.lock.json`, il restore lo aggiorna anche quando il progetto usa `RestoreLockedMode`, e il file compare nella vista Modifiche.
REQ-441: se un'operazione non riesce compare il riquadro di avviso (REQ-193) con un titolo, per esempio «Installazione non riuscita», e il motivo: in italiano per i casi descritti in questo documento, riconosciuti dai codici di NuGet come `NU1101` o `NU1605` e mai dal testo, che dipende dalla lingua dell'SDK; negli altri casi il primo messaggio di errore di NuGet. «Dettagli» mostra il testo completo restituito da `dotnet`, selezionabile e copiabile.
REQ-442: se il restore dopo un cambiamento non riesce o viene annullato, il riquadro di avviso ha anche il pulsante «Ripristina i file», che riporta i file cambiati da quell'operazione esattamente com'erano prima e rifà il restore. Il pulsante è disattivato con il suggerimento «I file sono cambiati di nuovo: usa Scarta modifiche» se uno dei file non è più come Fantino lo ha scritto. Il pulsante resta finché resta il riquadro.
REQ-443: chiudendo un progetto o la finestra durante un'operazione NuGet compare la conferma «Nel progetto <nome> è in corso <operazione>» con i pulsanti «Interrompi e chiudi» e «Annulla», nello stesso punto della sequenza delle conferme di REQ-319 e insieme a esse in un'unica conferma per la finestra. Se Fantino sta scrivendo i file, la chiusura aspetta la fine della scrittura.

Fuori da questa funzione: operazioni NuGet da parte degli agenti, più operazioni NuGet insieme nello stesso progetto, restore automatico all'apertura del progetto, comandi del .NET SDK scritti a mano.

## Pannello NuGet

REQ-444: nei pannelli in basso (REQ-326) si aggiunge il pannello «NuGet». La sua icona sta nella striscia del bordo sinistro, sopra «Compilazione», con il suggerimento «NuGet». Il pannello si apre anche con la voce «NuGet» del menu «Visualizza» e con «Gestisci pacchetti NuGet...» nel menu del clic destro della radice della vista Soluzione, di un progetto .NET e di un file di progetto. Non ha una scorciatoia. Esc nel pannello torna al file senza chiuderlo.
REQ-445: il pannello mostra il progetto attivo; cambiando progetto mostra quello nuovo, nello stato in cui era stato lasciato. In alto ci sono: il selettore dell'ambito, con «Tutta la soluzione» (o «Tutta la cartella») e sotto i progetti .NET in ordine alfabetico; la casella «Cerca pacchetti»; la casella da spuntare «Pre-release»; i pulsanti con icona «Ricarica», «Restore», «Feed» e «Più repository...». Aperto con il clic destro su un progetto .NET o sul suo file di progetto, l'ambito è quel progetto .NET; altrimenti resta l'ultimo scelto, all'inizio «Tutta la soluzione».
REQ-446: sotto, a sinistra c'è l'elenco dei pacchetti e a destra il dettaglio del pacchetto selezionato, divisi da un bordo che si trascina. Nell'elenco freccia su e freccia giù scelgono il pacchetto e Invio porta lo stato attivo nel dettaglio; Tab e Maiusc+Tab passano tra le caselle in alto, l'elenco e il dettaglio.
REQ-447: «Pre-release», spenta all'inizio, vale per i segni di aggiornamento, la ricerca e l'elenco delle versioni. La scelta resta per ogni progetto, anche riaprendo Fantino.

Fuori da questa funzione: finestra NuGet separata, schede «Packages», «Sources» e «Log» come in Rider, documentazione del pacchetto con Ctrl+Q.

## Pacchetti installati

REQ-448: con la casella di ricerca vuota l'elenco ha la sezione «Installati», con i pacchetti diretti dell'ambito in ordine alfabetico, e la sezione «Transitivi», chiusa all'inizio. Ogni riga mostra icona, nome e versione richiesta; se la versione risolta è diversa compare anche questa, in grigio, per esempio «3.* → 3.1.1». Se nei progetti .NET dell'ambito il pacchetto ha versioni diverse la riga dice «più versioni» e il suggerimento le elenca per progetto .NET.
REQ-449: l'elenco dei pacchetti diretti con le versioni richieste compare subito, letto dai file, senza rete né processi esterni. Versioni risolte, pacchetti transitivi e segni di REQ-450 - REQ-452 arrivano quando sono pronti; nel frattempo la riga in cima all'elenco dice «Controllo dei feed in corso...». Se i risultati del restore mancano o sono più vecchi dei file di progetto, Fantino fa prima il restore (REQ-433).
REQ-450: un pacchetto per cui i feed hanno una versione più recente di quella risolta mostra a destra «↑ <versione>» in blu; il suggerimento dice «Disponibile <versione>». Si considerano solo le versioni stabili o, con «Pre-release» spuntata, anche le pre-release. Questo vale anche per le versioni fluttuanti e gli intervalli. In cima alla sezione «Installati», se ce ne sono, compare «Aggiornabili: <N>» con il pulsante «Aggiorna tutti» (REQ-475).
REQ-451: un pacchetto con vulnerabilità note mostra un segno rosso se una è di gravità alta o critica, giallo se sono moderate o basse; il suggerimento dice «Vulnerabilità <gravità>». Il dettaglio elenca le vulnerabilità con gravità e collegamento all'avviso, che si apre nel browser predefinito come in REQ-126.
REQ-452: un pacchetto deprecato ha il nome barrato; il dettaglio dice «Deprecato: <motivi>» e, se il feed lo indica, «Alternativa: <pacchetto>», con un collegamento che cerca quel pacchetto (REQ-463).
REQ-453: la sezione «Transitivi» elenca i pacchetti transitivi dell'ambito con la versione risolta e i segni di REQ-451 e REQ-452; nel titolo compare il numero dei transitivi vulnerabili, per esempio «Transitivi (2 vulnerabili)». Il dettaglio di un transitivo dice «Arriva tramite altri pacchetti o progetti» e offre solo «Installa» (REQ-467), che aggiunge un riferimento diretto alla versione scelta, per esempio per passare a una versione senza vulnerabilità.
REQ-454: Fantino controlla versioni nuove, vulnerabilità e deprecazioni quando il pannello si apre per la prima volta in un progetto, dopo ogni operazione NuGet e con «Ricarica»; non le ricontrolla da solo a intervalli. Il risultato resta finché il progetto è aperto.
REQ-455: se la versione richiesta è una proprietà MSBuild, per esempio `$(SerilogVersion)`, la riga mostra il valore della proprietà e il suggerimento dice «Versione nella proprietà SerilogVersion (<file>)». Se Fantino non trova il valore, la riga mostra la versione risolta con la nota «versione non riconosciuta».
REQ-456: un riferimento con una condizione, per esempio solo per un framework di destinazione, ha nel dettaglio la nota «solo se <condizione>». Per un progetto .NET con più framework di destinazione il dettaglio mostra la versione risolta per ciascuno, se sono diverse.
REQ-457: i progetti con packages.config mostrano i loro pacchetti con la versione in un gruppo «packages.config (sola lettura)», senza segni di aggiornamento, vulnerabilità o deprecazione e senza comandi. Il dettaglio dice «Fantino non cambia i pacchetti dei progetti con packages.config: usa Visual Studio o passa a PackageReference».
REQ-458: senza pacchetti l'elenco dice «Nessun pacchetto installato». Se il restore non riesce, i pacchetti diretti restano visibili con le versioni richieste e in cima all'elenco compare la barra «Restore non riuscito: <motivo>» con i pulsanti «Dettagli» e «Riprova».

Fuori da questa funzione: motivo per cui arriva un pacchetto transitivo (`dotnet nuget why`), riferimenti a progetti .NET e ad assembly, pacchetti degli strumenti (`dotnet tool`), riferimenti impliciti dell'SDK, controllo automatico a intervalli.

## Feed e credenziali

REQ-459: «Feed» mostra nel pannello l'elenco dei feed della configurazione NuGet del progetto, nell'ordine di NuGet, con nome, indirizzo o cartella, «disattivato» se lo è, e il `nuget.config` che lo definisce, con un collegamento che lo apre in una scheda. Non compaiono nomi utente né password. Se la mappatura delle origini è attiva, sopra l'elenco compare «Mappatura delle origini attiva». Il pulsante «‹ Pacchetti» torna all'elenco dei pacchetti.
REQ-460: ogni operazione che contatta i feed li usa tutti, salvo quelli disattivati. Se un feed non risponde gli altri si usano lo stesso e in cima all'elenco compare «Impossibile raggiungere <feed>: <motivo>»; se un feed rifiuta l'accesso compare «Accesso negato da <feed>: controlla le credenziali nel nuget.config o nel gestore delle credenziali». Un feed su una cartella si usa come gli altri; se la cartella non esiste vale «Impossibile raggiungere».
REQ-461: Fantino lancia i comandi del .NET SDK che contattano i feed in modo che i gestori delle credenziali installati possano chiedere di accedere (opzione `--interactive`). Se un gestore scrive un messaggio per l'utente, per esempio un indirizzo e un codice da inserire nel browser, compare in basso a destra la finestra «NuGet chiede di accedere» con il nome del progetto, il testo del messaggio con gli indirizzi cliccabili, il pulsante «Copia codice» se il messaggio contiene un codice e il pulsante «Annulla», che interrompe l'operazione. La finestra non blocca il resto del programma, come in REQ-203, e sparisce quando l'operazione va avanti o finisce. Se il gestore apre una sua finestra o il browser vale REQ-205.
REQ-462: un feed lento non blocca Fantino: l'operazione resta in corso finché il .NET SDK non risponde, con i secondi trascorsi nella barra di stato (REQ-433), e si può annullare in ogni momento.

Fuori da questa funzione: aggiungere, togliere, attivare o disattivare feed, salvare credenziali, modificare la mappatura delle origini, installare gestori delle credenziali, pubblicare pacchetti.

## Ricerca

REQ-463: scrivendo nella casella «Cerca pacchetti», dopo una breve pausa, al posto delle sezioni compaiono i pacchetti dei feed che corrispondono, raggruppati per feed nell'ordine di REQ-459 e, dentro ogni feed, nell'ordine dato dal feed: i primi 20 per feed, con in fondo «Altri risultati», che carica i 20 successivi. Ogni riga mostra icona, nome, ultima versione e, se il feed li fornisce, proprietari e download. I pacchetti installati nell'ambito portano «installato <versione>». Esc nella casella la svuota e torna agli installati.
REQ-464: se nessun feed ha pacchetti che corrispondono l'elenco dice «Nessun pacchetto trovato». I feed irraggiungibili o che rifiutano l'accesso seguono REQ-460. Con meno di 2 caratteri la ricerca non parte.
REQ-465: il dettaglio di un pacchetto, installato o trovato, mostra nome, descrizione, proprietari, collegamento al sito del progetto, feed, vulnerabilità e deprecazione (REQ-451, REQ-452), il selettore «Versione», l'elenco dei progetti .NET dell'ambito e i pulsanti «Installa», «Aggiorna» e «Rimuovi». Ogni riga dell'elenco dei progetti ha una casella, il nome, la versione installata o «-» e, nel suggerimento, il posto della versione (REQ-470). All'apertura del dettaglio sono selezionati tutti i progetti .NET dell'ambito.
REQ-466: il selettore «Versione» elenca le versioni del feed dalla più recente, senza pre-release se «Pre-release» è spenta. È già scelta la versione installata per un pacchetto installato con una sola versione, altrimenti l'ultima stabile. Se il pacchetto non ha versioni stabili, compaiono le pre-release anche con «Pre-release» spenta, con la nota «Solo versioni pre-release». Una versione vulnerabile o deprecata porta il segno di REQ-451 o REQ-452 se il feed lo indica.

Fuori da questa funzione: filtri per autore, tag o tipo di pacchetto, icone dei pacchetti scaricate dai feed, lettura del README e delle note di versione, licenza da accettare.

## Installare e rimuovere

REQ-467: «Installa» è attivo se tra i progetti .NET selezionati ce n'è almeno uno senza il pacchetto. Aggiunge il pacchetto, alla versione scelta, ai progetti .NET selezionati che non lo hanno; gli altri restano come sono. Il riferimento vale per tutti i framework di destinazione del progetto .NET, senza condizioni.
REQ-468: senza gestione centralizzata il riferimento si aggiunge nel file di progetto con l'attributo `Version`: nel primo `ItemGroup` senza condizione che contiene già un `PackageReference`, in ordine alfabetico se i riferimenti lo sono già, altrimenti in fondo al gruppo; se non c'è, in un nuovo `ItemGroup` prima di `</Project>`. Con la gestione centralizzata il riferimento si aggiunge senza versione e, se il `Directory.Packages.props` non ha già il pacchetto, vi si aggiunge un `PackageVersion` con la versione scelta, con le stesse regole di posizione.
REQ-469: alla fine la barra di stato dice «<pacchetto> <versione> installato in <N> progetti». Se il restore non riesce valgono REQ-441 e REQ-442, con questi motivi: pacchetto o versione non trovati nei feed (`NU1101`, `NU1102`): «<pacchetto> <versione> non si trova nei feed del progetto»; pacchetto non adatto a un framework di destinazione (`NU1202`): «<pacchetto> <versione> non è compatibile con <framework>»; nessun feed previsto dalla mappatura delle origini (`NU1100` con la mappatura attiva): «Il nuget.config non prevede nessun feed per <pacchetto> (packageSourceMapping): aggiungilo nel nuget.config».
REQ-470: il posto della versione di un riferimento è, nell'ordine: l'attributo `VersionOverride` del riferimento, se c'è; con la gestione centralizzata, il `PackageVersion` del `Directory.Packages.props` che vale per il progetto .NET; altrimenti l'attributo `Version` o l'elemento `<Version>` del riferimento. Se il valore è una proprietà MSBuild `$(Nome)`, il posto è la definizione della proprietà, cercata nel file del riferimento, nel `Directory.Packages.props` e nei `Directory.Build.props` che valgono per il progetto .NET.
REQ-471: «Rimuovi» è attivo se tra i progetti .NET selezionati ce n'è almeno uno con il pacchetto. Apre la conferma «Rimuovere <pacchetto> da <N> progetti?» con l'elenco dei file e delle righe che si tolgono e i pulsanti «Rimuovi» e «Annulla». Si tolgono tutti i riferimenti al pacchetto dei progetti .NET selezionati, anche quelli con una condizione. Con la gestione centralizzata il `PackageVersion` resta nel `Directory.Packages.props`. Una proprietà usata per la versione resta.
REQ-472: un riferimento che sta in un `Directory.Build.props` o `Directory.Build.targets` non si toglie da un solo progetto .NET: la conferma lo segnala con «<pacchetto> è aggiunto da <file> a tutti i progetti .NET della cartella: Fantino non lo toglie», con un collegamento che apre il file alla riga; gli altri riferimenti si tolgono.
REQ-473: alla fine la barra di stato dice «<pacchetto> rimosso da <N> progetti». Se il pacchetto è ancora usato come transitivo, compare tra i transitivi.

Fuori da questa funzione: aggiunta di riferimenti con condizioni o per un solo framework di destinazione, attributi come `PrivateAssets` e `IncludeAssets`, controllo della compatibilità prima di scrivere, rimozione dei `PackageVersion` non più usati, accettazione delle licenze.

## Aggiornare e cambiare versione

REQ-474: «Aggiorna» porta alla versione scelta i progetti .NET selezionati che hanno il pacchetto, cambiando il posto della versione di ogni loro riferimento (REQ-470). Il pulsante dice «Aggiorna a <versione>» se la versione è più recente di tutte quelle installate nei progetti selezionati, «Cambia in <versione>» negli altri casi; è disattivato, con il suggerimento «Già alla versione <versione>», se tutti i progetti selezionati hanno già quella versione.
REQ-475: «Aggiorna tutti» apre la conferma «Aggiornare <N> pacchetti?» con un elenco dei pacchetti aggiornabili dell'ambito, ognuno con una casella già spuntata, la versione attuale, la nuova e le note di REQ-476, e i pulsanti «Aggiorna» e «Annulla». I pacchetti spuntati si aggiornano insieme, con un solo restore; quelli che non si possono cambiare (REQ-477) restano come sono e il riquadro di avviso li elenca.
REQ-476: se il cambiamento tocca più di quanto selezionato o cambia il modo in cui la versione è scritta, prima di scrivere compare la conferma «Cambiare la versione di <pacchetto>?» con l'elenco dei file e delle righe che cambiano, prima e dopo, e i pulsanti «Cambia» e «Annulla». Le note sono: «La versione è in <Directory.Packages.props>: cambia per tutti i <N> progetti .NET che la usano», con l'elenco; «La proprietà <nome> vale anche per <pacchetti>»; «Il riferimento è in <file>: vale per tutti i progetti .NET della cartella»; «La versione <richiesta> diventa la versione fissa <versione>» per le versioni fluttuanti e gli intervalli; «<pacchetto> ha <N> riferimenti con condizioni diverse: cambiano tutti». Negli altri casi non c'è conferma.
REQ-477: Fantino non cambia la versione di un riferimento, e lo dice nel riquadro di avviso con un collegamento che apre il file alla riga, quando la proprietà della versione non si trova, è definita in più punti o sotto una condizione («La versione di <pacchetto> è nella proprietà <nome>, che Fantino non sa dove cambiare: modificala a mano»), quando la versione contiene altre espressioni di MSBuild («Versione di <pacchetto> non riconosciuta») o quando il riferimento sta in un file importato diverso da quelli di REQ-470 («Il riferimento a <pacchetto> sta in un file che Fantino non cambia»). Gli altri riferimenti si aggiornano.
REQ-478: una condizione su un riferimento o sul suo `ItemGroup` non cambia mai: cambia solo la versione.
REQ-479: se il restore dopo un cambiamento non riesce valgono REQ-441 e REQ-442, con questi motivi in più: versione più vecchia di quella chiesta da un altro pacchetto o progetto .NET (`NU1605`): «<pacchetto> passerebbe a una versione più vecchia di quella richiesta altrove»; versioni incompatibili tra loro (`NU1107`, `NU1608`): «Versioni in conflitto per <pacchetto>». Il riquadro mostra anche le catene di dipendenze scritte da NuGet, per esempio `App -> Lib -> Serilog (>= 4.0.0)`.
REQ-480: alla fine la barra di stato dice «<pacchetto> aggiornato a <versione> in <N> progetti», o «<N> pacchetti aggiornati» con «Aggiorna tutti».
REQ-481: «Restore» fa il restore della soluzione o, in una cartella senza soluzione, dei progetti .NET della cartella, senza cambiare file di progetto. La barra di stato dice «Restore completato in <durata>»; se non riesce vale REQ-441.

Fuori da questa funzione: pinning dei pacchetti transitivi con la gestione centralizzata, aggiornamento limitato alla versione minore o alla correzione, passaggio alla gestione centralizzata, conversione da packages.config, risoluzione automatica dei conflitti.

## Aggiornamento su più repository

REQ-482: Fantino ricorda fino a 50 progetti recenti, dal più recente; la prima importazione da Rider (REQ-20) ne prende fino a 50. Il menu dei progetti, la ricerca dei recenti e la sezione «Progetti recenti» della vista Modifiche continuano a usare i primi 15 (REQ-19, REQ-169). L'indice di navigazione di un progetto uscito dai recenti è cancellato all'avvio successivo (REQ-527 della fase 5).
REQ-483: «Più repository...» nel pannello, o «Aggiorna in più repository...» nel menu del clic destro di un pacchetto installato, mostra nel pannello la vista «Aggiorna in più repository», con il pulsante «‹ Pacchetti» per tornare. In alto ci sono la casella «Pacchetto», già riempita se si arriva da un pacchetto, che mentre si scrive propone i nomi dei pacchetti usati nei repository recenti; il selettore «Versione» come in REQ-466; «Pre-release».
REQ-484: scelto il pacchetto, Fantino legge i repository recenti e mostra man mano, con l'avanzamento «Letti <n> di <N> repository», una riga per ogni repository che usa il pacchetto, nell'ordine dei recenti: casella, nome, percorso, branch, versione attuale con i file in cui è scritta nel suggerimento, stato (REQ-486). In fondo compare «<N> repository recenti non usano <pacchetto>». Le cartelle che non esistono più non compaiono. La lettura usa solo i file e Git: niente rete, niente processi del .NET SDK, nessuna modifica.
REQ-485: in ogni repository Fantino cerca i riferimenti nei file di progetto sotto le cartelle dei progetti recenti che contiene, esclusi gli elementi fuori indice, e nei `Directory.Packages.props`, `Directory.Build.props` e `Directory.Build.targets` di quelle cartelle e delle cartelle superiori fino alla radice del repository; le versioni si trovano come in REQ-470. Più progetti recenti nello stesso repository formano una riga sola.
REQ-486: ogni riga ha uno stato, che decide se è già selezionata:
- «Da aggiornare»: selezionata.
- «File di progetto modificati»: non selezionata; il suggerimento elenca i file. Contano i file di progetto, `Directory.Packages.props`, `Directory.Build.props`, `Directory.Build.targets`, `packages.lock.json`, `nuget.config` e `global.json` con modifiche non committate o con testo non salvato in Fantino.
- «Non sotto Git»: non selezionata, con il suggerimento «Senza Git le modifiche non si possono controllare né scartare».
- «Versione più recente (<versione>)», se il repository ha già una versione più recente di quella scelta: non selezionata.
- «Versione fluttuante» o «Intervallo di versioni»: non selezionata.
- «Già a <versione>», «Solo packages.config», «Versione non riconosciuta» (REQ-477), «Nel repository è in corso un <operazione>» (REQ-198), «Operazione in corso in Fantino» (REQ-433, REQ-434): non selezionabile, con il motivo nel suggerimento.
Le righe non selezionate ma selezionabili si possono selezionare a mano.
REQ-487: sopra l'elenco c'è la casella «Seleziona tutti», che agisce sulle sole righe selezionabili come in REQ-208. Sotto l'elenco ci sono «<N> repository selezionati» e il pulsante «Aggiorna», disattivato senza righe selezionate.
REQ-488: «Aggiorna» apre la conferma «Aggiornare <pacchetto> a <versione> in <N> repository?» con il testo «Fantino cambia i file e fa il restore. Non fa commit: le modifiche restano da controllare in ogni repository.», l'elenco dei repository e i pulsanti «Aggiorna» e «Annulla».
REQ-489: i repository si aggiornano uno alla volta, nell'ordine dell'elenco. Per ognuno Fantino rilegge lo stato Git e i file e, se nel frattempo la riga ha preso uno stato non selezionabile o ha file di progetto modificati che prima non aveva, la salta. Poi cambia i file con le regole di REQ-436 - REQ-438 e REQ-470 - REQ-478, senza conferme per riga, e fa il restore dei progetti recenti del repository con il .NET SDK che vale per loro (REQ-431). Fantino non cambia branch, non fa pull né commit e non crea branch.
REQ-490: durante l'aggiornamento la riga in corso mostra un segno di attività e la barra di stato dice «Aggiornamento di <pacchetto>: repository <n> di <N>», con «Annulla». «Annulla» interrompe il repository in corso, che prende l'esito «Annullato» con i file come sono, e lascia «Non fatto» ai successivi. Si può tornare a lavorare, cambiare progetto e tornare alla vista, che mostra lo stato aggiornato. In tutto Fantino c'è un solo aggiornamento su più repository alla volta.
REQ-491: alla fine di ogni repository la riga mostra l'esito con un'icona e un colore: «Aggiornato: <N> file, restore riuscito» in verde; «Aggiornato, restore non riuscito: <motivo>» in giallo, con il pulsante «Ripristina i file» che vale come in REQ-442; «Non aggiornato: <motivo>» in rosso, per esempio per un file cambiato durante l'operazione o una proprietà che Fantino non sa cambiare; «Saltato: <motivo>»; «Annullato»; «Non fatto».
REQ-492: un clic su una riga con esito apre sotto di essa l'elenco dei file cambiati; un clic su un file apre il confronto come per gli altri progetti (REQ-91, REQ-170). Il clic destro su una riga apre un menu con «Apri il progetto», che passa a quel progetto aprendolo se serve, e «Copia percorso».
REQ-493: alla fine la barra di stato dice «<pacchetto> aggiornato in <a> repository su <N>», con «, <b> con errori» se ce ne sono. Il pulsante «Copia esito» copia un testo con una riga per repository: nome, percorso, versione prima e dopo, esito. L'esito resta finché non si sceglie un altro pacchetto o non si chiude Fantino.
REQ-494: se un repository chiede di accedere a un feed vale REQ-461: l'aggiornamento aspetta la risposta dell'utente o «Annulla».

Fuori da questa funzione: commit, push, pull e creazione di branch nei repository aggiornati; compilazione e test dopo l'aggiornamento; repository diversi dai recenti; aggiornamento di più pacchetti insieme; più repository in parallelo; annullamento di tutto l'aggiornamento con un comando solo.

## Prestazioni

Le misure si fanno sul progetto di riferimento della fase 1 e, per i repository, con 50 progetti recenti.

REQ-495: il pannello NuGet mostra i pacchetti diretti del progetto di riferimento entro 0,5 secondi dall'apertura (REQ-449).
REQ-496: durante restore, controllo dei feed, ricerca e aggiornamento su più repository, digitazione, scorrimento dell'albero e del testo e cambio di progetto rispondono come senza.
REQ-497: con nuget.org raggiungibile, i primi risultati della ricerca compaiono entro 3 secondi dalla fine della digitazione.
REQ-498: con 50 repository recenti, la cache del disco già calda e nessuna rete, l'elenco di REQ-484 è completo entro 5 secondi.
REQ-499: dopo le attività di REQ-417 e in più il pannello NuGet aperto sul progetto di riferimento con i transitivi visibili, tre ricerche, un'installazione, un «Aggiorna tutti» e un aggiornamento su 20 repository, la memoria di Fantino misurata come in REQ-173 resta sotto i 200 MB, con l'obiettivo dei 150 MB. Nella misura non si contano i processi del .NET SDK.

## Requisiti delle fasi precedenti che cambiano

| Requisito | Cosa cambia |
|---|---|
| REQ-4, REQ-326 | I pannelli in basso comprendono «NuGet» (REQ-444); nella striscia del bordo sinistro la sua icona sta sopra «Compilazione». |
| REQ-19, REQ-20 | Fantino ricorda fino a 50 progetti recenti e ne importa da Rider fino a 50; l'elenco ne mostra sempre al massimo 15 (REQ-482). |
| REQ-72, REQ-260 | In fondo alla striscia si aggiunge l'icona «NuGet» (REQ-444). |
| REQ-176 | Sulla radice della vista Soluzione, su un progetto .NET e su un file di progetto il menu ha «Gestisci pacchetti NuGet...» (REQ-444). |
| REQ-180, REQ-302, REQ-325 | «Visualizza» ha la voce «NuGet» (REQ-444). |
| REQ-21, REQ-22, REQ-318 | La scheda del progetto mostra il segno di attività anche durante un'operazione NuGet (REQ-433). |
| REQ-26, REQ-27, REQ-31, REQ-32, REQ-319 | Con un'operazione NuGet in corso la chiusura passa dalla conferma di REQ-443. |
| REQ-315, REQ-399, REQ-401 | Compilazione e avvio sono disattivati durante un'operazione NuGet nello stesso progetto, anche per gli agenti (REQ-434). |
| REQ-173, REQ-299, REQ-417 | La misura della memoria comprende anche le attività di REQ-499, senza contare i processi del .NET SDK. |

## Fatti verificati

Prove locali del 16/12/2026 su Windows, in una cartella temporanea, con un `nuget.config` che conteneva solo nuget.org,
una cartella e un indirizzo irraggiungibile su localhost, con .NET SDK 9.0.321 e 11.0.101.

| Fatto | Fonte |
|---|---|
| `dotnet add package` riscrive il file: con la gestione centralizzata `Directory.Packages.props` passa da tabulazioni a spazi, da LF a CRLF e perde l'a capo finale; una versione `$(Proprietà)` viene sostituita da un numero e la proprietà resta inutilizzata; con un `VersionOverride` aggiunge un `PackageVersion` e lascia invariata la versione che vale davvero; un riferimento su più righe diventa una riga sola. Per questo Fantino cambia i file da solo (REQ-437). | Prova locale, SDK 11.0.101 |
| `dotnet list package --format json` funziona con gli SDK 9 e 11; con l'SDK 9 richiede un restore già fatto (altrimenti un `problems` con livello `error`), dall'SDK 10 esiste anche `dotnet package list`, che fa il restore da solo e ha `--no-restore`. Con l'SDK 9 `dotnet package list` non esiste. | Prova locale; [dotnet package list](https://learn.microsoft.com/dotnet/core/tools/dotnet-package-list), [dotnet list package](https://learn.microsoft.com/dotnet/core/tools/dotnet-list-package) |
| `--outdated`, `--vulnerable` e `--deprecated` non si combinano: servono tre comandi. Il JSON ha `requestedVersion`, `resolvedVersion`, `latestVersion`, `vulnerabilities` con `severity` e `advisoryurl`, `deprecationReasons` e `alternativePackage`. Per una versione fluttuante o un intervallo `latestVersion` indica anche le versioni fuori dall'intervallo. Ogni comando dura circa 2 secondi su una soluzione piccola. | Prova locale |
| `dotnet package search` esiste dal .NET SDK 8.0.2xx (NuGet 6.9); `--format json` dà `version: 2`, `problems` e `searchResult` per feed con `sourceName`. Con `--exact-match` elenca tutte le versioni (campo `version`), con `--verbosity detailed` aggiunge descrizione e sito. Funziona anche con un feed su cartella. Un feed irraggiungibile compare con `problemType: Error` e gli altri feed rispondono; il codice di uscita resta 0; il testo dei problemi è nella lingua dell'SDK. La ricerca ignora la mappatura delle origini. Una ricerca dura circa 1,5 secondi. | Prova locale; [dotnet package search](https://learn.microsoft.com/dotnet/core/tools/dotnet-package-search); [NuGet 6.10](https://learn.microsoft.com/nuget/release-notes/nuget-6.10) per gli errori noti del formato JSON |
| Il downgrade `NU1605` è un errore per impostazione predefinita e il restore esce con codice 1; il messaggio contiene le catene `M -> L -> Serilog (>= 4.0.0)`. | Prova locale |
| Con `RestoreLockedMode`, dopo un cambio di versione il restore fallisce con `NU1004`; `dotnet restore --force-evaluate` aggiorna `packages.lock.json` ed esce con 0. | Prova locale |
| Con la mappatura delle origini attiva, un pacchetto senza feed previsto e non già in cache dà `NU1100`; un pacchetto già nella cartella globale dei pacchetti si risolve senza errori. | Prova locale |
| Con un feed irraggiungibile il restore non era finito dopo più di 4 minuti ed è stato interrotto: serve «Annulla» (REQ-462). | Prova locale |
| La CLI `dotnet` non è interattiva per impostazione predefinita; con `--interactive` i gestori delle credenziali usano l'accesso con codice dal browser (device flow) e scrivono le istruzioni nell'output. Ricerca ed elenco dei pacchetti hanno anch'essi `--interactive`. | [Plugin di autenticazione multipiattaforma](https://learn.microsoft.com/nuget/reference/extensibility/nuget-cross-platform-authentication-plugin); help dei comandi |
| Le password cifrate nel `nuget.config` valgono solo su Windows e per lo stesso utente; esistono `ClearTextPassword` e la variabile `NuGetPackageSourceCredentials_<nome>`. Fantino non ne ha bisogno perché lascia le credenziali al .NET SDK. | [nuget.config](https://learn.microsoft.com/nuget/reference/nuget-config-file), [Feed con autenticazione](https://learn.microsoft.com/nuget/consume-packages/consuming-packages-authenticated-feeds) |
| L'API V3 parte dall'indice del servizio; ricerca, metadati, contenuto e vulnerabilità sono risorse distinte (`SearchQueryService`, `RegistrationsBaseUrl`, `PackageBaseAddress`, `VulnerabilityInfo`), alcune facoltative. Fantino non la usa direttamente. | [Panoramica API V3](https://learn.microsoft.com/nuget/api/overview) |
| Rider gestisce la gestione centralizzata scrivendo i `PackageVersion` in `Directory.Packages.props`; la finestra NuGet di Rider non ha una scorciatoia predefinita. | [Rider e Central Package Management](https://blog.jetbrains.com/dotnet/2022/11/07/nuget-central-package-management-comes-to-jetbrains-rider/), [Finestra NuGet di Rider](https://www.jetbrains.com/help/rider/Reference_Windows_NuGet.html) |

## Scelte fatte, da rivedere

Chi ha chiesto il lavoro non era disponibile: queste scelte sono state fatte da sole, cercando la soluzione più
semplice, più sicura e più vicina a Rider.

| N. | Scelta | Alternativa | Motivo |
|---|---|---|---|
| 1 | Restore, elenco, controllo dei feed e ricerca con i comandi del .NET SDK (REQ-431). | Parlare con l'API V3 dei feed da Rust. | Credenziali, password cifrate, gestori delle credenziali, mappatura e feed su cartella li gestisce già NuGet; Fantino non tocca mai segreti. Costa circa 1,5-2 secondi per comando. |
| 2 | Fantino cambia i file da solo, toccando solo il testo necessario (REQ-437). | `dotnet add package` e `dotnet remove package`. | Le prove mostrano che il comando cambia impaginazione e fine riga, sostituisce le proprietà e sbaglia con `VersionOverride`. Rider fa lo stesso: modifica i file con la sua logica. |
| 3 | Funzioni NuGet dal .NET SDK 8.0.200 (REQ-431). | Supportare anche SDK più vecchi senza la ricerca. | `dotnet package search` nasce lì; gli SDK precedenti non hanno più supporto. |
| 4 | Pannello in basso senza scorciatoia (REQ-444). | Finestra separata o scheda; una scorciatoia propria. | Come la finestra NuGet di Rider, che sta tra le finestre degli strumenti e non ha scorciatoia predefinita; usa lo spazio dei pannelli della fase 3. |
| 5 | Nessuna conferma per installare o aggiornare nei casi semplici; conferma quando il cambiamento tocca altri progetti, proprietà condivise o il modo di scrivere la versione (REQ-476). | Conferma sempre, o mai. | Come Rider nei casi semplici; nei casi difficili l'utente deve sapere che cambia più di quanto ha scelto. |
| 6 | Dopo un restore non riuscito i file restano cambiati, con «Ripristina i file» (REQ-442). | Ripristino automatico, o controllo di compatibilità prima di scrivere. | Il restore può fallire per motivi che non dipendono dal cambiamento; l'utente vede l'errore e decide con un clic. |
| 7 | Una proprietà MSBuild si cambia dove è definita, se il posto è uno solo e senza condizioni; altrimenti Fantino si ferma (REQ-470, REQ-477). | Sostituire `$(Proprietà)` con un numero, come `dotnet add package`. | La proprietà è una scelta di chi ha scritto il progetto, spesso condivisa da più pacchetti; la conferma lo mostra. |
| 8 | Versione fluttuante o intervallo sostituiti dalla versione fissa scelta, con conferma (REQ-476). | Lasciarli e non aggiornare. | Chi sceglie una versione nel pannello vuole quella; la conferma lo dice. Nel lavoro su più repository queste righe non sono selezionate. |
| 9 | Con la gestione centralizzata, la rimozione lascia il `PackageVersion` (REQ-471). | Toglierlo se nessun progetto lo usa più. | Lo stesso `Directory.Packages.props` può valere per progetti fuori dalla soluzione aperta; come `dotnet remove package`. |
| 10 | Riferimenti in `Directory.Build.props` aggiornabili ma non rimovibili da un solo progetto (REQ-472). | Aggiungere una rimozione condizionata nel progetto. | Più semplice e senza sorprese per gli altri progetti. |
| 11 | Progetti con packages.config in sola lettura (REQ-457). | Gestirli come Rider, cambiando anche i `HintPath` del file di progetto. | I comandi del .NET SDK non li supportano e la modifica completa è delicata; sono progetti vecchi. |
| 12 | `packages.lock.json` aggiornato anche con `RestoreLockedMode`, usando `--force-evaluate` (REQ-440). | Lasciare l'errore `NU1004`. | Senza aggiornare il file la modifica non si compila in modalità bloccata; il file compare nelle modifiche da controllare. |
| 13 | Restore dopo ogni cambiamento, nessuna compilazione (REQ-440, REQ-489). | Compilare dopo l'aggiornamento. | Il restore dice se i pacchetti si trovano e sono compatibili; la compilazione di decine di repository sarebbe lunga e la fa l'utente quando vuole. |
| 14 | Controllo dei feed all'apertura del pannello e con «Ricarica», mai a intervalli (REQ-454). | Controllo periodico in background. | Leggerezza: niente rete e processi quando non servono. |
| 15 | Fantino ricorda 50 progetti recenti, ne mostra 15 (REQ-482). | Cartelle radice da esaminare, o solo i 15 recenti. | Il piano chiede i repository recenti e decine di repository; «Progetti recenti» resta sui 15 per non leggere Git di 50 repository ogni 30 secondi. |
| 16 | Repository con file di progetto modificati, non sotto Git, con versioni fluttuanti o già più recenti: non selezionati ma selezionabili a mano (REQ-486). | Escluderli del tutto. | Il piano chiede di segnalarli e non selezionarli; la decisione finale resta all'utente. |
| 17 | Repository aggiornati uno alla volta (REQ-489). | Più restore in parallelo. | Meno memoria e CPU, esiti più leggibili, nessuna concorrenza sulla cartella globale dei pacchetti e sui gestori delle credenziali. |
| 18 | Aggiornamento su più repository dentro il pannello NuGet, non in una finestra che blocca (REQ-483, REQ-490). | Finestra separata. | Si può continuare a lavorare durante un aggiornamento che dura minuti. |
| 19 | Gli agenti non fanno operazioni NuGet (fuori dalla fase). | Comandi `pacchetti` e `aggiorna-pacchetto`. | Il piano dice che gli agenti non modificano file; un comando di sola lettura si può aggiungere dopo. |
| 20 | Fantino non modifica mai `nuget.config` (REQ-432, REQ-469). | Aggiungere feed o mappature come Rider. | Il piano chiede di prendere feed e credenziali dal `nuget.config` esistente; nessun rischio di scrivere segreti. |
| 21 | Operazioni NuGet e compilazione non insieme nello stesso progetto (REQ-434). | Permetterle insieme. | Scrivono entrambe in `obj` e i file di progetto: insieme danno errori casuali. |

## Divisione in blocchi

Ogni blocco si può usare da solo e si prova su Windows e Linux prima del successivo. Insieme ai requisiti nuovi, ogni
blocco aggiorna nei documenti delle fasi precedenti i requisiti che tocca.

| Blocco | Contenuto | Requisiti |
|---|---|---|
| 1. Vedere i pacchetti | Regole comuni per leggere e fare il restore, pannello NuGet, installati, aggiornabili, vulnerabili, deprecati, transitivi, proprietà e condizioni mostrate, packages.config, feed, richiesta di accesso dei gestori delle credenziali, «Restore». | REQ-430 - REQ-435, REQ-441, REQ-443 - REQ-462, REQ-481, REQ-495, REQ-496; fasi precedenti: REQ-4, REQ-21, REQ-22, REQ-26, REQ-27, REQ-31, REQ-32, REQ-72, REQ-176, REQ-180, REQ-260, REQ-302, REQ-315, REQ-318, REQ-319, REQ-325, REQ-326, REQ-399, REQ-401 |
| 2. Cercare, installare e rimuovere | Ricerca, dettaglio con versioni e progetti, installazione con e senza gestione centralizzata, rimozione, modifica dei file che conserva l'impaginazione, controllo dei file cambiati da altri, «Ripristina i file», `packages.lock.json`. | REQ-436 - REQ-440, REQ-442, REQ-463 - REQ-473, REQ-497 |
| 3. Aggiornare | Posto della versione, proprietà, versioni fluttuanti e intervalli, condizioni, `Directory.Build.props`, conferme, «Aggiorna tutti», conflitti e downgrade. | REQ-474 - REQ-480 |
| 4. Più repository | 50 recenti, lettura dei repository, stati e selezione, aggiornamento uno alla volta, esiti, confronto dei file, misura della memoria. | REQ-482 - REQ-494, REQ-498, REQ-499; fasi precedenti: REQ-19, REQ-20, REQ-173, REQ-299, REQ-417 |

L'ordine segue le dipendenze: il blocco 1 serve già da solo per vedere pacchetti vulnerabili e aggiornabili senza
cambiare nulla; il blocco 2 introduce la modifica dei file, che il blocco 3 estende ai casi difficili; il blocco 4 usa
le regole dei blocchi 2 e 3 su più repository e chiude la fase con la prova del piano. Le parti più delicate sono la
modifica dei file che conserva l'impaginazione (blocco 2), da provare subito su file con tabulazioni, CRLF, BOM e
riferimenti su più righe, e la finestra di REQ-461, da provare con un gestore delle credenziali reale prima del blocco 4.

## Fuori da questa fase

Navigazione nel codice (fase 5); breakpoint, passo passo, stack e variabili (fase 6). Per NuGet restano fuori: operazioni
NuGet da parte degli agenti, modifica di `nuget.config`, feed, credenziali e mappatura delle origini, pubblicazione e
creazione di pacchetti, `dotnet tool`, riferimenti con condizioni aggiunti da Fantino, `PrivateAssets` e attributi
simili, conversione da packages.config e verso la gestione centralizzata, pinning dei transitivi, motivo dei transitivi,
README, note di versione e licenze dei pacchetti, controllo periodico dei feed; nell'aggiornamento su più repository
restano fuori commit, push, pull, branch, compilazione e test, repository diversi dai recenti, più pacchetti o più
repository insieme. Restano sempre esclusi refactoring, completamento semantico, analisi in tempo reale, designer WinForms,
database, plugin, test runner, navigazione nei sorgenti dei pacchetti NuGet.

## Registro delle modifiche

| Data | Requisiti | Cosa cambia | Perché |
|---|---|---|---|
| 2026-12-18 | REQ-432, REQ-434, REQ-441, REQ-447, REQ-451, REQ-454, REQ-455, REQ-460, REQ-461 | Correzioni del blocco 1 dopo la revisione e la prova su Ubuntu. Letture scelte: una cartella di un feed scritta con le barre inverse vale anche su Linux, rispetto al suo `nuget.config`; utente, password e la parte dopo `?` degli indirizzi dei feed non si mostrano, neanche nei messaggi e nei «Dettagli»; un messaggio di un gestore delle credenziali su più righe si riconosce perché le righe arrivano insieme (entro 300 ms dalla precedente); compilazione e operazione NuGet prendono una sola prenotazione per progetto; l'errore di un solo progetto .NET si mostra in cima all'elenco con il nome del progetto, e un comando non riuscito senza errori che lo spieghino è un errore; un pacchetto diretto in un progetto e transitivo in un altro resta tra gli installati, con i segni e la nota «In questo progetto arriva tramite altri pacchetti o progetti»; con «Pre-release» spenta un aggiornamento pre-release non si mostra, anche se la versione risolta è una pre-release; un controllo che trova una compilazione in corso parte alla sua fine; una proprietà o un `PackageVersion` la cui ultima definizione ha una condizione dà «versione non riconosciuta», `Update` cambia la versione dei riferimenti già letti (con una condizione la versione non è riconosciuta), `Remove` li toglie (con una condizione la riga ha «solo se !(<condizione>)»). | Revisione del blocco 1. |
| 2026-12-18 | REQ-430 - REQ-435, REQ-441, REQ-443 - REQ-462, REQ-481, REQ-495, REQ-496 | Fatto il blocco 1 «Vedere i pacchetti». Letture scelte: la casella «Cerca pacchetti» e «Più repository...» ci sono ma sono disattivate fino ai blocchi 2 e 4; «Aggiorna tutti», «Installa», «Aggiorna» e «Rimuovi» non compaiono ancora; «Alternativa» è un testo, senza collegamento alla ricerca; il messaggio di REQ-435 concorda con il nome dell'operazione («Restore annullato», «Controllo dei feed annullato»); il controllo dei feed è un'operazione NuGet (REQ-433) e i tre controlli (aggiornamenti, vulnerabilità, deprecazioni) si fanno uno dopo l'altro; il restore usa `--ignore-failed-sources` e i feed che non rispondono al restore si escludono dai controlli successivi, per cui in quel caso un feed che rifiuta l'accesso compare come «Impossibile raggiungere» (il .NET SDK non distingue i due casi negli avvisi); la cartella di un feed che non esiste la controlla Fantino; il messaggio di un gestore delle credenziali si riconosce dal prefisso `[CredentialProvider]` che NuGet scrive; un `nuget.config` fuori dal progetto non si apre e la barra di stato dice «Il file è fuori dal progetto»; la conferma unica alla chiusura usa «Interrompi e chiudi» se c'è anche un'operazione NuGet. REQ-495 è misurato sul progetto di prova (26 ms), non su quello di riferimento. | Fase 4, blocco 1. |
| 2026-12-18 | REQ-482 | Collegata la rimozione dell'indice di navigazione all'elenco dei recenti. | Gestione dell'indice della fase 5. |
| 2026-12-17 | REQ-430 - REQ-499 | Prima stesura dei requisiti della fase 4: pannello NuGet, pacchetti installati, aggiornabili, vulnerabili e deprecati, feed e credenziali, ricerca, installazione, rimozione, aggiornamento con i casi difficili, aggiornamento su più repository; fatti verificati, requisiti delle fasi precedenti che cambiano e scelte fatte da rivedere | Avvio della fase 4 del piano |
