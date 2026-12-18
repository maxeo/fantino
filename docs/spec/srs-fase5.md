# SRS · Fantino - Fase 5 "Navigazione nel codice"

Questo documento dice cosa deve fare Fantino alla fine della fase 5. La fase è conclusa quando, nei file C# e Razor di
un progetto .NET, Ctrl+clic porta alla dichiarazione di un nome o apre la tabella dei suoi utilizzi, si salta alla classe
madre e alle derivate, si torna indietro e avanti tra le posizioni visitate; e quando questi salti sono corretti sul
campione di casi descritto in «Correttezza», con le percentuali indicate, senza Roslyn, senza MSBuild e restando sotto i
200 MB di memoria.

I requisiti delle fasi 1, 2, 3 e 4 restano validi ([srs.md](srs.md), [srs-fase2.md](srs-fase2.md),
[srs-fase3.md](srs-fase3.md), [srs-fase4.md](srs-fase4.md)). Quelli che cambiano sono elencati in «Requisiti delle fasi
precedenti che cambiano»; il loro testo si aggiorna nel documento della fase quando il blocco che li tocca viene fatto.

Parole usate, oltre a quelle delle fasi precedenti:
- **File C#**: un file `.cs`. **File Razor**: un file `.razor` o `.cshtml`. **Codice C#**: il testo di un file C# e le
  parti C# di un file Razor (REQ-541), esclusi stringhe e commenti (REQ-520).
- **Nome**: un identificatore scritto nel codice C#, per esempio `Totale`, oppure il nome di un tag o di un attributo che
  indica un componente Razor o un suo parametro.
- **Dichiarazione**: il punto in cui un nome nasce: namespace, classe, struct, interfaccia, enum, record, delegate,
  metodo, costruttore, proprietà, campo, evento, valore di un enum, parametro, parametro di tipo, variabile locale,
  funzione locale, parametro del costruttore primario. Per un componente Razor è il suo file `.razor`.
- **Tipo**: classe, struct, interfaccia, enum, record o delegate. **Membro**: ciò che è dichiarato dentro un tipo.
- **Uso**: un punto del codice in cui compare un nome che non è la sua dichiarazione.
- **Simbolo**: ciò che una dichiarazione introduce. Un tipo `partial` scritto in più file è un solo simbolo con più
  **parti**; lo stesso vale per un metodo `partial`.
- **Indice**: i dati che Fantino ricava dai file C# e Razor del progetto per trovare dichiarazioni e usi (REQ-524).
- **Progetto .NET del file**: il progetto .NET la cui cartella contiene il file, il più interno se sono più di uno.
- **Progetti visibili** da un file: il progetto .NET del file e quelli che raggiunge con `ProjectReference`, anche
  attraverso altri progetti .NET.
- **Candidato**: una dichiarazione che può essere quella di un uso, secondo le regole di risoluzione.
- **Risultato**: l'esito della ricerca della dichiarazione di un uso. È **certo**, **possibile** o **assente** secondo
  REQ-559.
- **Simbolo esterno**: un simbolo dichiarato fuori dai file del progetto, per esempio in .NET o in un pacchetto NuGet.
- **Posizione visitata**: un file con la posizione del cursore, ricordati per tornarci (REQ-574).
- **Tabella dei risultati**: il riquadro che elenca più dichiarazioni, più utilizzi o più classi (REQ-564).

## Regole comuni

REQ-510: la navigazione vale nel codice C# dei file C# e Razor di qualsiasi progetto aperto, con o senza soluzione. Le parti dei file che non sono codice C# e i file di altri linguaggi non hanno navigazione, salvo i tag e gli attributi dei componenti Razor (REQ-543 - REQ-546).
REQ-511: Ctrl+clic su un nome, o Ctrl+B con il cursore su un nome, cerca la sua dichiarazione (REQ-560). Se il nome è già una dichiarazione, cerca i suoi utilizzi (REQ-567).
REQ-512: tenendo premuto Ctrl, il nome sotto il mouse nel codice C# e nei tag e attributi dei componenti Razor si sottolinea e il puntatore diventa una mano. Fantino non calcola nulla per mostrare la sottolineatura: la sottolineatura non dice se esiste una dichiarazione.
REQ-513: in un file di altro tipo, nelle stringhe, nei commenti, nel markup Razor che non è un componente e negli spazi, Ctrl+clic vale come un clic semplice: sposta il cursore, non aggiunge cursori e non apre nulla. Ctrl+B, Alt+F7, Ctrl+U e Ctrl+Alt+B non fanno nulla e la barra di stato dice «La navigazione vale solo per il codice C# e Razor».
REQ-514: la navigazione vale anche nei file aperti in sola lettura (REQ-102) e nell'anteprima della ricerca, ma non nel confronto, nell'anteprima Markdown e nei pannelli. Nel confronto Ctrl+clic vale come un clic semplice.
REQ-515: la navigazione usa il testo dei file come lo vede l'utente: per un file aperto in una scheda vale il testo della scheda, anche se non è ancora salvato, anche nell'anteprima della ricerca, che mostra quel testo; per gli altri file vale il contenuto su disco. I fine riga `\r\n` e `\r` valgono come `\n`, come nell'editor.
REQ-516: un salto apre il file come in REQ-81 e REQ-82, porta il cursore all'inizio del nome di arrivo, con la riga al centro dell'area se non era visibile, e seleziona il nome. L'albero si apre sul file come in REQ-48. Il nome di arrivo resta evidenziato per un secondo.
REQ-517: Fantino non apre mai sorgenti di pacchetti, di .NET o decompilati. Per un simbolo esterno o un nome senza dichiarazione nel progetto vale REQ-562.
REQ-518: la navigazione non cambia mai i file: non scrive nulla nei file del progetto, non compila e non lancia processi del .NET SDK.
REQ-519: i comandi di navigazione si usano anche quando l'indice non è pronto: in quel caso aspettano come in REQ-531.

Fuori da questa funzione: navigazione in F#, Visual Basic, JavaScript, TypeScript, CSS, XML e negli altri linguaggi; navigazione nei sorgenti dei pacchetti e di .NET, anche tramite Source Link o decompilazione; navigazione dai riferimenti nei commenti di documentazione (`<see cref>`); navigazione nel confronto.

## Cosa conta come codice

REQ-520: non sono codice C# i commenti (`//`, `/* */`, `///`) e le stringhe di ogni tipo: normali, verbatim (`@"..."`), raw (`"""..."""`), UTF-8 (`"..."u8`) e i caratteri (`'x'`). Le espressioni dentro le parentesi graffe delle stringhe interpolate (`$"Totale {ordine.Totale}"`, anche `$@` e `$"""`) sono codice C#.
REQ-521: l'argomento di `nameof(...)` è codice C# e si risolve come gli altri usi.
REQ-522: il codice dentro `#if`, `#elif` ed `#else` è sempre codice C#, in tutti i rami, perché Fantino non conosce i simboli di compilazione. Le righe delle direttive (`#if DEBUG`, `#region`, `#pragma` e le altre) non sono codice.
REQ-523: un identificatore scritto con `@` davanti, per esempio `@class`, è il nome `class`. Le parole chiave non sono nomi, salvo le parole chiave contestuali usate come nomi, per esempio una proprietà `Value` o una variabile `var record`. Una parola chiave contestuale che nessuna dichiarazione introduce è una parola chiave: Ctrl+clic e Ctrl+B danno il messaggio di REQ-513.

## Indice

REQ-524: per ogni file C# e Razor del progetto non fuori indice, l'indice contiene: le dichiarazioni con nome, tipo di dichiarazione, posizione, namespace, tipo che le contiene, numero di parametri di tipo, modificatori (`partial`, `static`, `abstract`, `virtual`, `override`, `sealed`), tipi da cui eredita come sono scritti, per i metodi numero e tipi scritti dei parametri, per le proprietà, i campi e i parametri il tipo scritto; le direttive `using` normali, `static`, alias e `global`; i nomi usati, esclusi stringhe e commenti, come insieme compatto per file: la posizione di ogni uso si ricava dal testo del file quando serve (REQ-568). I file Razor aggiungono `@using`, `@namespace`, `@inherits`, `@implements`, `@inject`, `@typeparam`, `@layout`, `@model` e i tag con gli attributi (REQ-541).
REQ-525: l'indice legge anche i file di progetto .NET: nome del progetto, `RootNamespace`, `AssemblyName`, `ProjectReference`, elementi `Using` (`<Using Include="..." />`, anche con `Alias` e `Static`) e `ImplicitUsings`; e i `Directory.Build.props` della cartella e delle cartelle superiori fino alla radice del progetto aperto. Non valuta MSBuild: le proprietà scritte con `$(...)` e le condizioni non si risolvono, e un valore sotto condizione vale come se la condizione fosse vera.
REQ-526: non entrano nell'indice i file fuori indice (REQ-45), quindi nemmeno quelli dentro `bin` e `obj`, i file generati durante la compilazione e i file ignorati da Git. I file C# e Razor fuori da ogni progetto .NET della soluzione entrano nell'indice come file senza progetto .NET (REQ-552).
REQ-527: l'indice si salva nella cartella dei dati di Fantino, una cartella per progetto aperto, mai nel repository. Un indice occupa al massimo 100 MB su disco per il progetto di riferimento. L'indice di un progetto che esce dall'elenco dei recenti (REQ-482) si cancella all'avvio successivo di Fantino.
REQ-528: la prima volta che un progetto si apre, Fantino costruisce l'indice in background, dopo che la finestra è utilizzabile (REQ-174). Durante la costruzione la barra di stato dice a destra «Indicizzazione... <n> di <N> file» e l'interfaccia resta utilizzabile come in REQ-191.
REQ-529: riaprendo un progetto con un indice salvato, Fantino aggiorna solo i file nuovi, eliminati o cambiati, riconosciuti da dimensione e data di modifica e, se queste coincidono ma l'indice lo richiede, dal contenuto. Gli altri file non si rileggono.
REQ-530: mentre il progetto è attivo, l'indice si aggiorna da solo per ogni file C#, Razor o di progetto .NET creato, cambiato, rinominato o eliminato, da Fantino o da altri programmi, con la sorveglianza già usata per l'albero (REQ-52). Un file che cambia di continuo, per esempio scritto da un agente, si rilegge al massimo due volte al secondo; l'ultima versione entra sempre nell'indice entro 1 secondo dall'ultima scrittura. I file nuovi entrano con l'elenco completo dei file del progetto, che rispetta `.gitignore` come l'albero (REQ-45); i file già nell'indice si rileggono anche per percorso.
REQ-531: se un comando di navigazione arriva mentre l'indice si costruisce o si aggiorna, la barra di stato dice «Aggiornamento dell'indice...» e il comando aspetta la fine, poi risponde. Esc, un clic altrove nel testo o un altro comando di navigazione annullano l'attesa senza fare nulla. Il testo della scheda attiva si rilegge sempre al momento del comando (REQ-515) e non fa aspettare. Un comando aspetta i file in corso di aggiornamento al massimo 1 secondo; una rilettura di tutti i file chiesta di continuo parte comunque entro 2 secondi dalla prima richiesta, e intanto file cambiati e comandi si elaborano. Resta in attesa solo l'ultimo comando: i precedenti si annullano.
REQ-532: dopo un cambio di branch, un pull o un'altra operazione che cambia molti file insieme, anche migliaia, Fantino aggiorna l'indice una volta sola, quando i cambiamenti si fermano, rileggendo i file cambiati come in REQ-529. Se la sorveglianza dei file perde eventi, Fantino ricontrolla tutti i file del progetto come in REQ-529.
REQ-533: se l'indice salvato non si legge, è rovinato o è stato scritto da una versione di Fantino con un formato diverso, Fantino lo cancella e lo ricostruisce come in REQ-528, senza chiedere nulla; la barra di stato dice «Indice ricostruito». Un indice scritto a metà, per esempio perché Fantino si è chiuso all'improvviso, vale come rovinato. Se la cartella dei dati non è scrivibile, l'indice resta solo in memoria e la barra di stato lo dice una volta.
REQ-534: si aggiorna e si tiene in memoria solo l'indice del progetto attivo (piano, capitolo 3). Cambiando progetto, l'indice del progetto lasciato si salva e si libera; tornando a un progetto si ricarica e si aggiorna per i file cambiati nel frattempo, come in REQ-529. Due progetti aperti con cartelle una dentro l'altra hanno ciascuno il proprio indice.
REQ-535: un file più grande di 10 MB (REQ-104) o con contenuto non valido per la sua codifica (REQ-102) non entra nell'indice, nemmeno con il testo della sua scheda: lo decide il file su disco; i suoi nomi non hanno dichiarazioni e Ctrl+clic in quel file dice «File troppo grande per la navigazione» o «File non leggibile per la navigazione».

Fuori da questa funzione: indice dei progetti non attivi, indice condiviso tra PC o nel repository, indice dei pacchetti NuGet e di .NET, lettura dei file in `obj`, valutazione di MSBuild.

## Regole di risoluzione

Le regole dicono quali dichiarazioni sono candidati per un uso. Fantino riconosce i nomi e la struttura del codice, non i
tipi delle espressioni: quando una regola chiede un tipo che Fantino non conosce con certezza, il risultato è possibile.

REQ-536: il **contesto** di un uso è uno di questi: nome semplice (`Totale`); nome dopo un punto (`ordine.Totale`, `Ordini.Calcola`, `Sistema.Ordini.Ordine`); nome in posizione di tipo, cioè dopo `new`, `:` di una dichiarazione di tipo, `typeof`, `is`, `as`, `sizeof`, `default(...)`, in una dichiarazione di variabile, campo, proprietà, parametro o valore di ritorno, in un cast, tra `<` e `>` di un generico, in un attributo; nome chiamato, seguito da `(` o da `<...>(`. Per un nome chiamato conta il numero degli argomenti; per un generico conta il numero dei parametri di tipo.
REQ-537: per un nome semplice i candidati si cercano in quest'ordine, e la ricerca si ferma al primo passo che ne trova:
1. variabili locali, funzioni locali, parametri, parametri di tipo e variabili di pattern, `foreach`, `catch`, `out var`, `using var` e delle query LINQ, visibili nel punto dell'uso, dal blocco più interno; nelle istruzioni di primo livello di `Program.cs` valgono come locali le variabili e le funzioni locali del file;
2. membri del tipo che contiene l'uso, in tutte le sue parti, poi dei tipi che lo contengono, dal più interno; per ognuno anche i membri dei tipi da cui eredita (REQ-550), salvo i membri `private` dei tipi da cui eredita;
3. parametri del costruttore primario del tipo che contiene l'uso;
4. tipi e namespace come in REQ-538;
5. membri dei tipi indicati da `using static` nel file e da quelli globali.
REQ-538: un nome in posizione di tipo, o un nome semplice che non è stato trovato ai passi 1 - 3, si cerca tra i tipi con quel nome e lo stesso numero di parametri di tipo, in quest'ordine:
1. tipi annidati nel tipo che contiene l'uso e nei tipi che lo contengono, compresi quelli ereditati;
2. tipi del namespace del file e dei namespace che lo contengono, dal più interno: in `Sistema.Ordini.Web` prima `Sistema.Ordini.Web`, poi `Sistema.Ordini`, poi `Sistema`, poi il namespace globale;
3. alias di `using` del file e alias globali;
4. tipi dei namespace indicati da `using` del file, da `global using` di qualsiasi file C# dei progetti visibili che lo dichiarano e dagli elementi `Using` del file di progetto .NET (REQ-525); nei file Razor anche da `@using` del file e dei `_Imports.razor` (REQ-542).
I namespace di `ImplicitUsings` si ricavano dall'SDK scritto nel file di progetto (`Microsoft.NET.Sdk`, `.Web`, `.Worker`, `.BlazorWebAssembly`), con l'elenco fisso dell'SDK, senza leggere i file generati: servono quando un progetto dichiara tipi o metodi di estensione in uno di quei namespace, per esempio `Microsoft.Extensions.Hosting`. Se in un passo ci sono più tipi, sono tutti candidati. Se nessun passo trova il tipo, i tipi con quel nome dei progetti visibili in namespace non importati sono candidati possibili, con la nota «namespace non importato nel file».
REQ-539: un nome dopo un punto si risolve in base a ciò che sta prima del punto:
- un namespace o un tipo noti (`Sistema.Ordini`, `Ordine.Crea`): si cerca tra i membri e i tipi annidati di quel namespace o tipo, compresi i membri ereditati;
- `this` o `base`: tra i membri del tipo che contiene l'uso, o del tipo da cui eredita;
- una variabile, un parametro, un campo o una proprietà con il tipo scritto nella dichiarazione, anche con `var` quando a destra c'è `new <Tipo>(...)`, un cast `(<Tipo>)` o `as <Tipo>`: tra i membri di quel tipo, risolto come in REQ-538, compresi quelli ereditati;
- il risultato di un metodo o di una proprietà del progetto: il tipo scritto nella sua dichiarazione (scelta 2); `var x = <espressione>` prende il tipo dell'espressione, calcolato solo quando serve;
- il risultato di un metodo generico esterno con tipi del progetto tra `<` e `>`, per esempio `servizi.GetService<Carrello>()` o `Render<Scheda>(p => p.Titolo)`: quei tipi sono un indizio, anche per il parametro senza tipo di una lambda tra gli argomenti, e i membri trovati lì sono possibili;
- in tutti gli altri casi, per esempio un elemento di una lista o un parametro di una lambda senza tipo scritto: il tipo è sconosciuto e sono candidati tutti i membri con quel nome dei tipi dei progetti visibili, come risultato possibile. Dopo un membro solo possibile anche il passo seguente è possibile. Dopo un membro di un tipo esterno il tipo resta esterno, senza nome.
Un nome dopo `?.` vale come dopo un punto. Il tipo `T?` vale come `T`; per `Task<T>`, `IEnumerable<T>` e gli altri tipi esterni Fantino non sa cosa contengono e il tipo resta sconosciuto.
REQ-540: per un nome chiamato restano candidati i metodi, i delegati e i costruttori il cui numero di parametri accetta il numero di argomenti: tenendo conto dei parametri con un valore predefinito e di `params`. Se restano più metodi con lo stesso nome nello stesso tipo, Fantino confronta i tipi degli argomenti solo quando sono letterali (`1`, `"a"`, `true`, `null`, `1.5m`), `new <Tipo>(...)` o variabili con il tipo scritto; scarta i metodi che hanno con certezza un parametro di tipo diverso; se ne restano più di uno sono tutti candidati. Se nessun metodo accetta quel numero di argomenti, sono candidati tutti e il risultato è possibile, mai certo. Un nome usato senza chiamata, per esempio passato come delegato, ha per candidati tutti i metodi con quel nome.
REQ-541: nei file Razor sono codice C#: i blocchi `@code`, `@functions` e `@{ ... }`; le espressioni `@nome`, `@(...)`, `@nome(...)`; le istruzioni `@if`, `@foreach`, `@for`, `@while`, `@switch`, `@using (...)`, `@try`, `@lock` e i loro blocchi; i valori degli attributi che iniziano con `@`, per esempio `@onclick="Salva"` o `Valore="@totale"`; il valore di un attributo di un componente il cui parametro non è di tipo `string`, se Fantino lo sa dalla dichiarazione del parametro; le direttive `@inherits`, `@implements`, `@inject`, `@typeparam`, `@layout`, `@model`, `@attribute`. Il markup e il testo non sono codice. Il riconoscimento delle parti segue la colorazione Razor (REQ-117). Nelle pagine `.cshtml` i valori di `asp-for`, `asp-items` e `for` dei tag helper sono espressioni sul modello, come `Model.<valore>`, e `@model <Tipo>` dà il tipo di `Model`.
REQ-542: il codice C# di un file `.razor` sta dentro la classe del suo componente: valgono i membri dichiarati nel file, nelle altre parti `partial` della classe (per esempio il code-behind `.razor.cs`) e nei tipi da cui eredita con `@inherits` o con la parte C#. Valgono gli `@using` del file e quelli dei file `_Imports.razor` della cartella del file e delle cartelle superiori fino alla cartella del progetto .NET. Il namespace del componente è quello di `@namespace` nel file; se manca, quello di `@namespace` nel `_Imports.razor` più vicino, seguito dalle cartelle tra quel file e il componente; se manca anche questo, `RootNamespace` del progetto .NET, o in sua mancanza il nome del progetto .NET, seguito dalle cartelle dalla cartella del progetto al componente, con i punti al posto delle barre. Un nome dichiarato con `@inject <Tipo> <Nome>` è una proprietà del componente con quel tipo.
REQ-543: un tag che inizia con una lettera maiuscola o che contiene un punto, per esempio `<Riepilogo>` o `<Comuni.Riepilogo>`, è un uso di un componente. I candidati sono i componenti con quel nome: file `.razor` con quel nome e classi C# che ereditano, direttamente o tramite altri tipi del progetto, da `ComponentBase`, `LayoutComponentBase`, `OwningComponentBase` o implementano `IComponent`. Il componente è certo se si trova nel namespace del file, in un namespace indicato da `@using` come in REQ-542, o con il nome completo; se è solo in altri namespace dei progetti visibili è possibile. I tag in minuscolo, come `<div>`, non sono componenti.
REQ-544: un attributo di un tag di componente, per esempio `Titolo="Ordini"`, `@bind-Valore="totale"` o `Valore:after="Aggiorna"`, è un uso della proprietà con quel nome del componente o dei tipi da cui eredita, con l'attributo `[Parameter]` o `[CascadingParameter]`. `@bind-Valore` è un uso di `Valore`; `ValoreChanged` si trova come ogni altro parametro. Gli attributi senza un parametro corrispondente, per esempio `class` passato a un componente che raccoglie gli attributi, non hanno dichiarazione e Ctrl+clic dice «Nessun parametro <nome> in <componente>».
REQ-545: un elemento figlio di un componente che corrisponde a un suo parametro di tipo `RenderFragment`, per esempio `<ChildContent>` o `<Intestazione>` dentro `<Scheda>`, è un uso di quel parametro, non di un componente.
REQ-546: un componente con il file `.razor` e una parte C# (`.razor.cs` o altra classe `partial` con lo stesso nome completo) è un solo simbolo con più parti; la sua dichiarazione principale è il file `.razor`, alla prima riga. Da un tag si va direttamente al file `.razor` (REQ-560).
REQ-547: un attributo C# scritto come `[Obsoleto]` ha per candidati i tipi `Obsoleto` e `ObsoletoAttribute`, cercati come in REQ-538; scritto come `[ObsoletoAttribute]` ha per candidato solo `ObsoletoAttribute`. Se esistono entrambi, sono candidati entrambi. I nomi degli argomenti con nome di un attributo (`[Range(Minimum = 1)]`) sono usi delle proprietà dell'attributo.
REQ-548: un record con parametri, per esempio `record Persona(string Nome)`, dichiara una proprietà per ogni parametro, che ha come dichiarazione il parametro. Un costruttore primario di una classe o struct dichiara solo parametri, visibili nei membri del tipo (REQ-537, passo 3).
REQ-549: un tipo `partial` è un solo simbolo, con tutte le sue parti, se le parti hanno lo stesso nome completo, lo stesso numero di parametri di tipo e stanno nello stesso progetto .NET. Lo stesso vale per un metodo `partial` con la dichiarazione e l'implementazione. Le parti dichiarate solo nei file generati (REQ-526) non si conoscono.
REQ-550: i tipi da cui eredita un tipo sono quelli scritti dopo `:` in tutte le sue parti, risolti come in REQ-538 con il contesto della dichiarazione. La classe madre è il primo, se è una classe; gli altri sono interfacce. Per un `record` vale lo stesso. Un tipo esterno, per esempio `ComponentBase`, è riconosciuto solo dal nome e non ha membri noti.
REQ-551: i metodi di estensione sono i metodi `static` con `this` sul primo parametro, dentro classi `static`, e i membri dei blocchi `extension(...)`. Sono candidati per un nome chiamato dopo un punto quando il nome non si trova tra i membri del tipo noto, o quando il tipo è sconosciuto, se il loro namespace è visibile come in REQ-538. Sono certi solo se il tipo prima del punto è noto e coincide per nome con il tipo del primo parametro o con un tipo da cui eredita; altrimenti sono possibili.
REQ-552: sono candidati i tipi e i membri dei progetti visibili. Se in essi non c'è nessun candidato, si cercano negli altri file dell'indice, anche in progetti .NET non referenziati, e i candidati trovati sono possibili con la nota «In un progetto non referenziato: <progetto>». Per i file senza progetto .NET (REQ-526) e nelle cartelle senza file di progetto sono visibili tutti i file dell'indice.
REQ-553: per un uso di un membro di un'interfaccia, di un metodo `virtual` o `abstract` o di un `override`, la dichiarazione è quella del tipo trovato con REQ-539, senza cercare le implementazioni: per esempio `servizio.Salva()` con `servizio` di tipo `IServizio` porta a `IServizio.Salva`. Le implementazioni e gli override si trovano con Ctrl+Alt+B (REQ-572). Se il tipo trovato non dichiara il membro, si cerca nei tipi da cui eredita, dal più vicino.
REQ-554: un nome dichiarato in più rami di `#if` (REQ-522) ha tutte quelle dichiarazioni come candidati, e il risultato è possibile con la nota «Dichiarato in più rami di #if».
REQ-555: in un file con `namespace X;` (file-scoped) tutto il file sta nel namespace `X`. Nei file senza namespace le dichiarazioni stanno nel namespace globale. Nelle istruzioni di primo livello il tipo che contiene l'uso è la classe `Program` e le sue altre parti `partial`.
REQ-556: un costruttore si raggiunge da `new Tipo(...)` e da `Tipo(...)` in `: base(...)` o `: this(...)`, scegliendo il costruttore come in REQ-540; se il tipo non dichiara costruttori, si va al tipo. `new(...)` senza tipo ha come tipo quello scritto a sinistra dell'assegnazione o nella dichiarazione, se c'è; altrimenti il risultato è assente con il messaggio «Tipo di new() non riconosciuto».
REQ-557: un nome che coincide con un tipo e con un membro nello stesso contesto, per esempio una proprietà `Colore` di tipo `Colore` usata come `Colore.Rosso`, ha per candidati sia il membro sia il tipo; se la parte dopo il punto si trova in uno solo dei due, vale quello. Se si trova in entrambi, vale il tipo quando il membro dopo il punto è `static`, `const`, un valore di `enum` o un tipo annidato, come fa il compilatore.
REQ-558: un nome di namespace, per esempio in `using Sistema.Ordini;` o `namespace Sistema.Ordini`, non ha dichiarazione: Ctrl+clic non fa nulla e la barra di stato dice «<nome> è un namespace».

## Risultati: certo, possibile, assente

REQ-559: il risultato di un uso è:
- **certo** quando, applicate le regole, resta un solo simbolo, anche con più parti, trovato con tipi noti a ogni passo e nei progetti visibili;
- **possibile** quando restano più simboli, oppure quando si è passati da un tipo sconosciuto (REQ-539), da metodi di estensione non certi (REQ-551), da progetti non referenziati (REQ-552), da rami di `#if` (REQ-554), da componenti fuori dai namespace visibili (REQ-543) o da overload non distinti (REQ-540);
- **assente** quando non c'è nessun candidato.
REQ-560: con un risultato certo di un solo simbolo Fantino salta subito alla dichiarazione. Per un simbolo con più parti si apre la tabella dei risultati con le parti, salvo per i componenti Razor da un tag (REQ-546). Con un solo candidato possibile Fantino salta subito e la barra di stato dice «Risultato possibile: <motivo>». Con più candidati possibili si apre la tabella dei risultati.
REQ-561: nella tabella dei risultati i candidati sono in quest'ordine: prima i certi, poi i possibili; dentro ogni gruppo prima quelli dello stesso file, poi dello stesso progetto .NET, poi dei progetti visibili, poi degli altri; a parità, prima quelli che rispettano più condizioni di REQ-540 e poi per percorso e riga. Le parti di un tipo `partial` hanno prima la parte non generata da un designer: il file `.razor`, poi il file senza suffisso, poi `.razor.cs`, poi `.Designer.cs`.
REQ-562: con un risultato assente il cursore non si sposta e la barra di stato dice «Nessuna dichiarazione di <nome> nel progetto: può venire da .NET o da un pacchetto». Se il nome è dopo un punto su un tipo esterno noto per nome (REQ-550), il messaggio è «<nome> appartiene a <tipo>, che non è nel progetto». Se il nome è in un file con un'altra dichiarazione `partial` dello stesso tipo e potrebbe venire da un generatore di codice, il messaggio aggiunge «o essere generato durante la compilazione».
REQ-563: una variabile locale, un parametro o un parametro di tipo hanno sempre un risultato certo, nello stesso file, perché si trovano con il passo 1 di REQ-537.

## Tabella dei risultati

REQ-564: la tabella dei risultati compare sotto il nome da cui parte, sopra il testo, e ha un titolo, per esempio «Dichiarazioni di Salva», «Utilizzi di Salva: 12 + 3 possibili», «Classi derivate da Documento». Ogni riga mostra l'icona del tipo di dichiarazione o dell'uso, il nome del file, il numero di riga, il testo della riga con il nome evidenziato e, in grigio, il progetto .NET e il tipo che contiene il nome. I candidati possibili stanno in un gruppo «Possibili» in fondo, con il motivo nel suggerimento.
REQ-565: freccia su e freccia giù scelgono la riga, la prima è già scelta; Invio o un clic saltano alla riga scelta come in REQ-516 e chiudono la tabella. Esc o un clic fuori la chiudono senza saltare. Scrivendo con la tabella aperta restano solo le righe che contengono il testo nel nome del file o nel testo della riga.
REQ-566: la tabella mostra fino a 500 righe; oltre, l'ultima riga dice «Altri <N> risultati: restringi scrivendo» e la scrittura filtra anche quelli non mostrati.

Fuori da questa funzione: finestra «Risultati» fissa come in Rider, raggruppamenti per tipo di uso, anteprima del file nella tabella.

## Utilizzi

REQ-567: Ctrl+clic o Ctrl+B sulla dichiarazione di un simbolo, oppure Alt+F7 o Ctrl+Alt+F7 su una dichiarazione o su un uso, cercano gli utilizzi del simbolo in tutti i file dell'indice. Su un uso Alt+F7 cerca prima la dichiarazione come in REQ-560; se il risultato non è certo, apre la tabella delle dichiarazioni e la ricerca parte da quella scelta.
REQ-568: gli utilizzi sono gli usi con lo stesso nome il cui risultato contiene il simbolo: quelli con risultato certo sono utilizzi, quelli con risultato possibile sono utilizzi possibili; quelli con risultato certo di un altro simbolo non compaiono. Per un tipo valgono anche i costruttori, gli usi nei tag dei componenti, in `nameof` e negli attributi; per una proprietà con `[Parameter]` anche gli attributi dei tag (REQ-544); per un simbolo con più parti gli utilizzi di tutte le parti. Le dichiarazioni del simbolo, comprese le altre parti, non sono utilizzi.
REQ-569: con un solo utilizzo certo e nessun utilizzo possibile Fantino salta subito a quell'utilizzo. Con più utilizzi apre la tabella dei risultati con il titolo «Utilizzi di <nome>: <N>», con «+ <M> possibili» se ce ne sono, ordinati per progetto .NET, percorso e riga. Senza utilizzi la barra di stato dice «Nessun utilizzo di <nome> nel progetto».
REQ-570: mentre gli utilizzi si cercano, la tabella è già aperta con la scritta «Ricerca...» e le righe compaiono man mano; Esc ferma la ricerca. Gli utilizzi si cercano anche nei file aperti con testo non salvato, come in REQ-515.

Fuori da questa funzione: utilizzi di variabili e metodi nei file non C# e non Razor, nei commenti e nelle stringhe; separazione tra letture e scritture; utilizzi negli altri progetti recenti; evidenziazione degli utilizzi nel file aperto.

## Classe madre e derivate

REQ-571: Ctrl+U su un tipo, o su un uso di un tipo, porta ai tipi da cui eredita (REQ-550) che sono nel progetto; su un membro con `override`, o che implementa un membro di un'interfaccia da cui il suo tipo eredita, porta al membro che sovrascrive o implementa, cercato per nome e numero di parametri. Con un solo risultato salta subito, con più apre la tabella «Tipi da cui eredita <nome>» o «Membri base di <nome>». Se i tipi da cui eredita sono tutti esterni, la barra di stato dice «<nome> eredita solo da tipi fuori dal progetto: <tipi>»; se non eredita da nulla, «<nome> non ha tipi da cui eredita»; per un membro senza membri base nel progetto, «<nome> non sovrascrive né implementa membri del progetto». Un `override` sovrascrive il membro della classe più vicina che lo dichiara e implementa solo le interfacce scritte sul suo tipo; un membro implementa quello dell'interfaccia più vicina che lo dichiara, non le implementazioni esplicite scritte nelle interfacce; in un'interfaccia solo un'implementazione esplicita implementa un'altra interfaccia. Tra più membri con lo stesso nome e numero di parametri vale quello con gli stessi tipi scritti; se non si distinguono sono tutti possibili.
REQ-572: Ctrl+Alt+B su un tipo porta ai tipi del progetto che ne ereditano, direttamente o attraverso altri tipi; su un membro `virtual`, `abstract` o di un'interfaccia porta ai membri con `override` o che lo implementano, nei tipi derivati, cercati per nome e numero di parametri. Con un solo risultato salta subito, con più apre la tabella «Derivate di <nome>», con i tipi diretti prima di quelli indiretti. Senza risultati la barra di stato dice «Nessuna classe derivata da <nome> nel progetto», o per un membro «Nessun override o implementazione di <nome> nel progetto».
REQ-573: in Razor, `@inherits <Tipo>` vale come la classe madre del componente e `@implements <Interfaccia>` come un'interfaccia; un componente `.razor` con `@inherits` compare tra le derivate di quel tipo. Un tipo da cui eredita risolto in modo possibile, per esempio con lo stesso nome in due namespace, dà risultati possibili, nel gruppo «Possibili».

Fuori da questa funzione: icone nel margine per i membri sovrascritti e implementati, gerarchia dei tipi in una finestra, «Go to Implementation» separato da «Derivate».

## Posizioni visitate

REQ-574: Fantino ricorda le posizioni visitate di ogni progetto. Si ricorda la posizione da cui si parte, e poi quella di arrivo, a ogni salto di questa fase, a ogni apertura o cambio di file da qualsiasi punto (albero, schede, ricerca nei file, ricerca per nome, elenco degli errori, comandi degli agenti, tappe) e a ogni spostamento del cursore di più di 20 righe con un comando, per esempio Ctrl+Fine. Due posizioni consecutive nello stesso file a meno di 20 righe valgono come una sola.
REQ-575: Ctrl+Alt+freccia sinistra torna alla posizione precedente e Ctrl+Alt+freccia destra va alla successiva; anche i tasti «Indietro» e «Avanti» del mouse. Una nuova posizione dopo essere tornati indietro cancella quelle successive. All'inizio o alla fine dell'elenco il comando non fa nulla.
REQ-576: mentre si scrive, una posizione ricordata resta attaccata al suo testo come le evidenziazioni di REQ-388. Se il file è stato chiuso o cambiato fuori da Fantino, la riga resta quella ricordata, o l'ultima del file. Se il file non esiste più, la posizione si salta e la barra di stato dice «<file> non esiste più».
REQ-577: l'elenco contiene al massimo 100 posizioni per progetto, togliendo le più vecchie. Resta cambiando progetto e si dimentica chiudendo il progetto o Fantino.

Fuori da questa funzione: elenco delle posizioni recenti in una finestra (Ctrl+Shift+E di Rider), posizioni ricordate tra un avvio e l'altro, posizioni in più progetti.

## Comandi, menu e scorciatoie

REQ-578: nella barra dei menu di REQ-180, dopo «Visualizza», c'è il menu «Vai» con «Dichiarazione o utilizzi» (Ctrl+B), «Trova utilizzi» (Alt+F7), «Classe madre» (Ctrl+U), «Classi derivate» (Ctrl+Alt+B) e, separate, «Indietro» (Ctrl+Alt+freccia sinistra) e «Avanti» (Ctrl+Alt+freccia destra). Le prime quattro sono disattivate fuori dal codice C# e Razor; «Indietro» e «Avanti» sono disattivate all'inizio e alla fine dell'elenco.
REQ-579: nel menu del clic destro sul testo di un file C# o Razor (REQ-11), sopra «Taglia» e separate da una riga, ci sono «Vai alla dichiarazione» (Ctrl+B), «Trova utilizzi» (Alt+F7), «Classe madre» (Ctrl+U) e «Classi derivate» (Ctrl+Alt+B), che agiscono sul nome sotto il mouse. Il clic destro sposta il cursore sul nome se non c'è una selezione.
REQ-580: le scorciatoie di questa fase seguono lo schema predefinito di Rider. Su alcuni desktop Linux Ctrl+Alt+freccia sinistra e destra spostano tra le aree di lavoro; la guida lo dice, come per REQ-395, e restano il menu «Vai» e i tasti del mouse.

Fuori da questa funzione: comandi di navigazione per gli agenti, «Go to Symbol» e «Go to Type» per nome (Ctrl+Alt+Maiusc+N e Ctrl+N di Rider), Ctrl+clic con il tasto centrale del mouse.

## Correttezza

La correttezza si misura con uno strumento di prova, `tools/e2e/navigation`, che non fa parte di Fantino: confronta i
risultati di Fantino con quelli di un compilatore C# completo (Roslyn), usato solo dallo strumento per sapere la risposta
giusta. I casi si scelgono a caso tra gli usi di nomi dichiarati nel progetto, con un seme fisso, così la misura si ripete
uguale.

REQ-581: il campione è fatto di tre parti:
- **progetto finto**: una soluzione nel repository di Fantino, `tools/e2e/navigation/fixture`, con almeno un caso per ogni regola di REQ-520 - REQ-558 e per ogni messaggio di REQ-562, con il risultato atteso scritto accanto al caso in un commento (`// vai <nome>: <atteso>` in C#, `@* vai <nome>: <atteso> *@` in Razor); i casi che il compilatore rifiuta, per esempio un progetto non referenziato, stanno in cartelle `NotCompiled` escluse dalla compilazione;
- **progetti pubblici**: [dotnet/eShop](https://github.com/dotnet/eShop) per una soluzione con più progetti .NET, `ProjectReference` e Blazor, e [MudBlazor](https://github.com/MudBlazor/MudBlazor) per componenti Razor, generici, parametri e code-behind, fissati a un commit scritto nello strumento;
- **progetto di riferimento** della fase 1, misurato sul PC di chi sviluppa, senza pubblicare nomi o codice.
Per i progetti pubblici e per quello di riferimento i casi sono 500 usi per progetto, di cui almeno 100 in file Razor quando il progetto ne ha.
REQ-582: un caso di dichiarazione è **giusto** se il risultato è certo e coincide con quello del compilatore, oppure è possibile, contiene quello del compilatore e ha al massimo 5 candidati. È **sbagliato** se il risultato è certo e diverso, o se non contiene quello del compilatore. È **mancato** se è assente mentre il compilatore trova una dichiarazione nel progetto.
REQ-583: gli obiettivi sono, per ogni progetto del campione: casi giusti almeno il 95%; casi sbagliati con risultato certo al massimo l'1%; casi mancati al massimo il 3%. Nel progetto finto tutti i casi danno il risultato atteso.
REQ-584: per gli utilizzi si scelgono 50 simboli per progetto. Gli utilizzi certi e possibili insieme comprendono almeno il 98% degli utilizzi trovati dal compilatore; tra gli utilizzi certi, almeno il 99% sono anche utilizzi per il compilatore.
REQ-585: per Ctrl+U e Ctrl+Alt+B si scelgono 50 tipi e 50 membri per progetto: i risultati certi coincidono con quelli del compilatore almeno nel 95% dei casi, e nessun risultato giusto manca dall'insieme di certi e possibili in più del 2% dei casi.
REQ-586: lo strumento scrive un rapporto con le percentuali e l'elenco dei casi sbagliati e mancati, con file, riga, nome, risultato di Fantino e del compilatore. Il rapporto dei progetti pubblici si conserva nel repository a ogni blocco, in `tools/e2e/navigation/reports`; quello del progetto di riferimento contiene solo le percentuali. Gli utilizzi nei tag dei componenti, che il compilatore non riporta al file `.razor`, e i risultati nei file che la soluzione non compila non entrano nel conto di REQ-584 e REQ-585.

## Prestazioni

Le misure si fanno sul progetto di riferimento della fase 1, circa 3.400 file e 560 mila righe tra C# e Razor, sul PC
delle misure della fase 0, con la cache del disco calda salvo dove indicato.

REQ-587: la prima costruzione dell'indice (REQ-528) dura meno di 20 secondi, con l'obiettivo di 10, e durante la costruzione digitazione, scorrimento e cambio di progetto rispondono come senza.
REQ-588: riaprendo il progetto con l'indice salvato e nessun file cambiato, la navigazione è pronta entro 1 secondo dall'apertura; il tempo di avvio di REQ-174 non cambia.
REQ-589: salvando un file, l'indice è aggiornato entro 0,2 secondi.
REQ-590: Ctrl+clic su un uso porta alla dichiarazione, o apre la tabella, entro 0,3 secondi nel 95% dei casi del campione e mai oltre 1 secondo.
REQ-591: per un simbolo con al massimo 1.000 usi con lo stesso nome la tabella degli utilizzi è completa entro 1 secondo; per nomi più comuni, per esempio `Id`, le prime righe compaiono entro 0,5 secondi e la ricerca completa non blocca l'interfaccia.
REQ-592: dopo un cambio di branch che cambia 3.000 file, l'indice è aggiornato entro 10 secondi dalla fine del cambio e l'interfaccia resta utilizzabile.
REQ-593: con un agente che riscrive un file ogni 100 millisecondi per un minuto, digitazione e scorrimento rispondono come senza e il consumo della CPU di Fantino resta sotto il 25% di un core.
REQ-594: tornando su un progetto, la navigazione è pronta entro 1 secondo, più il tempo per rileggere i file cambiati nel frattempo.
REQ-595: dopo le attività di REQ-499 e in più l'indice del progetto di riferimento costruito, 50 salti alla dichiarazione, 10 ricerche di utilizzi, 10 di classi madri e derivate e un cambio di branch con 3.000 file, con due progetti aperti, la memoria di Fantino misurata come in REQ-173 resta sotto i 200 MB, con l'obiettivo dei 150 MB.

## Requisiti delle fasi precedenti che cambiano

| Requisito | Cosa cambia |
|---|---|
| REQ-7 | Nuove scorciatoie di Rider: Ctrl+B e Ctrl+clic (REQ-511), Alt+F7 e Ctrl+Alt+F7 (REQ-567), Ctrl+U (REQ-571), Ctrl+Alt+B (REQ-572), Ctrl+Alt+freccia sinistra e destra (REQ-575). |
| REQ-11 | Nei file C# e Razor il menu del clic destro sul testo ha in cima i comandi di navigazione (REQ-579). |
| REQ-48 | Aprono il file con l'albero sul file anche i salti di questa fase e le posizioni visitate (REQ-516, REQ-575). |
| REQ-179 | Ctrl+clic non aggiunge cursori in nessun file (REQ-513); restano Alt+Maiusc+clic e le selezioni a rettangolo. |
| REQ-180, REQ-302, REQ-325 | La barra dei menu ha il menu «Vai» dopo «Visualizza» (REQ-578). |
| REQ-174 | L'indice si carica e si costruisce dopo che la finestra è utilizzabile; il tempo di avvio non cambia (REQ-528, REQ-588). |
| REQ-482 | Uscendo dai recenti un progetto perde anche il suo indice (REQ-527). |
| REQ-173, REQ-299, REQ-417, REQ-499 | La misura della memoria comprende anche le attività di REQ-595. |

## Fatti verificati

Prove locali del 17/12/2026 su Windows, in una cartella temporanea, con .NET SDK 10.0.204 e un'app Blazor Server creata
con `dotnet new blazor`.

| Fatto | Fonte |
|---|---|
| Il compilatore Razor scrive le classi dei componenti solo in memoria; con `EmitCompilerGeneratedFiles` li scrive in `obj/<configurazione>/<framework>/generated/Microsoft.CodeAnalysis.Razor.Compiler/Microsoft.NET.Sdk.Razor.SourceGenerators.RazorSourceGenerator/<cartelle>/<Nome>_razor.g.cs`, con direttive `#line` che puntano al file `.razor`. Per questo Fantino non può contare sui file generati e ricava i componenti dai file `.razor` (REQ-541 - REQ-546). | Prova locale |
| Un tag `<Figlio>` diventa `OpenComponent<global::Web.Components.Pages.Figlio>`: il compilatore Razor risolve il tag con il nome completo del componente. | Prova locale |
| `@namespace Spazio.Prova` in un `_Imports.razor` dà ai componenti della stessa cartella il namespace `Spazio.Prova` e a quelli di una sottocartella `Dentro` il namespace `Spazio.Prova.Dentro`. Senza `@namespace` il namespace è quello del progetto seguito dalle cartelle. | Prova locale; [Componenti Razor, nome e namespace](https://learn.microsoft.com/aspnet/core/blazor/components/) |
| Gli `@using` di `_Imports.razor` valgono per i file `.razor` della cartella e delle sottocartelle, non per i file `.cs`. | [Componenti Razor](https://learn.microsoft.com/aspnet/core/blazor/components/) |
| Con `ImplicitUsings` l'SDK scrive `obj/<configurazione>/<framework>/<progetto>.GlobalUsings.g.cs` con soli namespace di .NET, per esempio `System.Linq` e `Microsoft.AspNetCore.Builder`. | Prova locale |
| Scorciatoie di Rider: Ctrl+B e Ctrl+clic «Go to Declaration», con una tabella se i risultati sono più di uno; Alt+F7 «Find Usages», che salta subito se l'utilizzo è uno solo; Ctrl+Alt+F7 «Show Usages»; Ctrl+U «Go to Base Symbols»; Ctrl+Alt+B «Go to Derived Symbols»; Ctrl+Alt+freccia sinistra e destra «Back» e «Forward». | [Go to Declaration](https://www.jetbrains.com/help/rider/Navigation_and_Search__Go_to_Declaration.html), [Find Usages](https://www.jetbrains.com/help/rider/Navigation_and_Search__Finding_Usages__Finding_Usages_of_a_Symbol.html), [Go to Usage](https://www.jetbrains.com/help/rider/Navigation_and_Search__Go_to_Usage.html), [Go to Base](https://www.jetbrains.com/help/rider/Navigation_and_Search__Go_to_Base.html), [Go to Inheritor](https://www.jetbrains.com/help/rider/Navigation_and_Search__Go_to_Inheritor.html), [Posizioni recenti](https://www.jetbrains.com/help/rider/Navigation_and_Search__Navigating_to_Recent_Locations.html) |
| La colorazione C# attuale usa la modalità a flusso di CodeMirror (`StreamLanguage` con `clike`), senza albero sintattico; Ctrl+clic oggi non aggiunge cursori (`clickAddsSelectionRange` solo con Alt+Maiusc). Il riconoscimento di stringhe e commenti per la navigazione va fatto in Rust, nell'indice. | Codice: `ui/src/editor/csharp.ts`, `ui/src/editor/setup.ts` |
| eShop e MudBlazor sono pubblici con licenza MIT e scritti in C#. | API di GitHub, 17/12/2026 |

## Scelte fatte, da rivedere

Chi ha chiesto il lavoro non era disponibile: queste scelte sono state fatte da sole, cercando la soluzione più
semplice, più sicura e più vicina a Rider.

| N. | Scelta | Alternativa | Motivo |
|---|---|---|---|
| 1 | Indice scritto in Rust che riconosce nomi e struttura, con regole di risoluzione esplicite e risultati «possibili» (REQ-536 - REQ-559). | Roslyn acceso a richiesta, o un server LSP. | Il piano lo chiede; Roslyn e MSBuild costano centinaia di MB e secondi di avvio. Roslyn resta l'alternativa se le misure di REQ-583 non bastano. |
| 2 | Tipo delle espressioni dedotto da dichiarazioni scritte, `new`, cast, `as`, tipo scritto dei metodi e delle proprietà del progetto e `var` (REQ-539). Rivista: la prima stesura escludeva il tipo restituito. | Solo dichiarazioni scritte, `new`, cast e `as`. | Con la sola prima regola il campione eShop dava troppi «possibili» e mancati sulle catene `a.B().C`; il tipo scritto nella dichiarazione è sicuro quanto quello di una variabile. |
| 3 | Overload distinti solo con numero di argomenti e tipi evidenti (REQ-540). | Risoluzione completa degli overload. | Richiede i tipi di tutte le espressioni e le conversioni di C#. |
| 4 | Tutto il codice di `#if` vale, in tutti i rami (REQ-522, REQ-554). | Leggere `DefineConstants` dal file di progetto. | Senza MSBuild i simboli non sono certi; meglio un «possibile» che un salto mancato. |
| 5 | Nessun file di `obj`, compresi i file generati (REQ-526). | Leggere `obj/**/generated` quando c'è. | Il piano lo esclude; i file ci sono solo con `EmitCompilerGeneratedFiles`; i componenti Razor si ricavano dai `.razor`. |
| 6 | Componente da un tag: si va subito al file `.razor`, anche se ha un code-behind (REQ-546, REQ-560). | Tabella con tutte le parti. | È ciò che si cerca quasi sempre; il code-behind è sotto il `.razor` nell'albero (REQ-46). |
| 7 | Un solo candidato possibile: salto subito, con la nota nella barra di stato (REQ-560). | Tabella anche per un solo candidato. | Come Rider, che salta quando il risultato è uno; la nota avvisa. |
| 8 | Utilizzi in una tabella sopra il testo, anche con Alt+F7 (REQ-564 - REQ-569). | Pannello fisso «Risultati» come la finestra Find di Rider. | Meno interfaccia; con Ctrl+Alt+freccia sinistra si torna alla dichiarazione e si riapre la tabella. Il pannello si aggiunge se serve. |
| 9 | Ctrl+B e Ctrl+clic sulla dichiarazione aprono gli utilizzi (REQ-511). | Non fare nulla sulla dichiarazione. | Lo chiede il piano ed è il comportamento di Rider. |
| 10 | Implementazioni e derivate con un solo comando, Ctrl+Alt+B (REQ-572). | Anche «Go to Implementation» di Rider (Ctrl+N, K). | Un comando in meno; le implementazioni concrete sono tra le derivate. |
| 11 | Indice del solo progetto attivo in memoria; gli altri salvati su disco (REQ-534). | Tenere in memoria gli indici di tutti i progetti aperti. | Limite di 200 MB; il piano dice che solo il progetto aperto è indicizzato e sorvegliato. |
| 12 | Indice ricostruito senza chiedere se rovinato o di un altro formato (REQ-533). | Chiedere all'utente o migrare il formato. | L'indice si ricava dai file; ricostruirlo è sicuro e dura pochi secondi. |
| 13 | Posizioni visitate dimenticate alla chiusura del progetto (REQ-577). | Salvarle tra un avvio e l'altro, come Rider. | Come per le schede chiuse di REQ-185; meno dati da salvare. |
| 14 | Correttezza misurata contro Roslyn in uno strumento di prova separato (REQ-581 - REQ-586). | Casi scritti a mano. | Centinaia di casi su progetti reali senza sbagliare la risposta attesa; Roslyn non entra nel programma. |
| 15 | Campione pubblico eShop e MudBlazor, più il progetto di riferimento con le sole percentuali pubbliche (REQ-581, REQ-586). | Solo progetti finti. | Il piano chiede casi reali; i progetti pubblici permettono di ripetere la misura a chiunque. |
| 16 | Tag Razor risolti con `@using` Razor e namespace del componente; fuori da questi il risultato è possibile, non assente (REQ-543). | Risultato assente. | Un componente con lo stesso nome altrove è quasi sempre quello giusto; il «possibile» avvisa. |
| 17 | Elementi figli che corrispondono a parametri `RenderFragment` sono parametri, non componenti (REQ-545). | Trattarli come tag di componenti. | È la regola del compilatore Razor per i contenuti con nome, ed evita salti sbagliati su `<ChildContent>`. |
| 18 | Menu «Vai» dopo «Visualizza» (REQ-578). | Voci nel menu «Cerca». | Come il menu «Navigate» di Rider, che sta dopo «View». |
| 19 | Ctrl+clic senza effetti speciali nei file di altri linguaggi, nemmeno un cursore in più (REQ-513). | Cercare la parola nel progetto. | Il piano chiede che non faccia nulla di sbagliato; la ricerca nei file resta con Ctrl+Shift+F. |

## Divisione in blocchi

Ogni blocco si può usare da solo e si prova su Windows e Linux prima del successivo. Insieme ai requisiti nuovi, ogni
blocco aggiorna nei documenti delle fasi precedenti i requisiti che tocca.

| Blocco | Contenuto | Requisiti |
|---|---|---|
| 1. Indice e strumento di prova | Lettura dei file C#, Razor e di progetto, stringhe e commenti, salvataggio fuori dal repository, aggiornamento per file, cambi di branch, agenti che scrivono, indice rovinato, due progetti; strumento `tools/e2e/navigation` e progetto finto con i soli casi dell'indice; misure di tempo e memoria dell'indice. | REQ-520 - REQ-535, REQ-581, REQ-586 - REQ-589, REQ-592 - REQ-594; fasi precedenti: REQ-174, REQ-482 |
| 2. Dichiarazione in C# | Ctrl+clic e Ctrl+B, sottolineatura, regole di risoluzione C#, risultati certi, possibili e assenti, tabella dei risultati, menu «Vai» e clic destro per la sola dichiarazione, posizioni visitate. | REQ-510 - REQ-519, REQ-536 - REQ-540, REQ-547 - REQ-566, REQ-574 - REQ-580 (per la dichiarazione), REQ-582, REQ-583 (casi C#), REQ-590; fasi precedenti: REQ-7, REQ-11, REQ-48, REQ-179, REQ-180, REQ-302, REQ-325 |
| 3. Razor | Parti C# dei file Razor, `_Imports.razor`, namespace dei componenti, tag, parametri, `@bind`, `RenderFragment`, code-behind e partial. | REQ-541 - REQ-546, REQ-583 (casi Razor) |
| 4. Utilizzi | Ricerca degli utilizzi certi e possibili, tabella progressiva, Alt+F7 e Ctrl+Alt+F7. | REQ-567 - REQ-570, REQ-584, REQ-591 |
| 5. Classe madre e derivate | Ctrl+U e Ctrl+Alt+B su tipi e membri, `@inherits` e `@implements`, misura finale della correttezza e della memoria. | REQ-571 - REQ-573, REQ-585, REQ-595; fasi precedenti: REQ-173, REQ-299, REQ-417, REQ-499 |

L'ordine segue le dipendenze: tutto usa l'indice, e lo strumento di prova nasce con il blocco 1 per misurare ogni blocco
successivo. Il blocco 2 è già utile da solo per il C#; il blocco 3 estende le stesse regole a Razor; gli utilizzi
richiedono la risoluzione di molti usi e vengono dopo; classe madre e derivate usano gli stessi dati e chiudono la fase
con la misura completa. Le parti più delicate sono la memoria dell'indice (blocco 1), da misurare subito sul progetto di
riferimento, e la deduzione dei tipi dopo il punto (blocco 2), da cui dipende la quota di risultati «possibili».

## Rischi

| Rischio | Come lo gestiamo |
|---|---|
| Troppi risultati «possibili» per i membri chiamati su espressioni di tipo sconosciuto, per esempio `servizio.Ordini.First().Salva()`. | Il campione di REQ-583 lo misura dal blocco 2. Se non basta si aggiunge la deduzione del tipo di ritorno dei membri del progetto (scelta 2), poi si valuta Roslyn a richiesta (piano, capitolo 6). |
| Memoria dell'indice oltre il limite con nomi molto comuni. | Indice dei nomi usati salvato su disco in forma compatta e letto a pezzi; misura dal blocco 1 (REQ-595). |
| Codice generato da librerie (per esempio proprietà create da un generatore) che non si trova. | Messaggio chiaro di REQ-562; nessun salto sbagliato. |
| Parti C# dei file Razor riconosciute male in casi rari. | Stesse regole della colorazione Razor, già provata su 31.487 tag nella fase 0; i casi del campione Razor lo misurano. |
| Ctrl+Alt+frecce occupate dal desktop Linux. | Menu «Vai» e tasti del mouse (REQ-580). |

## Fuori da questa fase

Breakpoint, passo passo, stack e variabili (fase 6). Per la navigazione restano fuori: Roslyn, MSBuild, completamento,
analisi e errori in tempo reale, refactoring e rinomina; navigazione in F#, Visual Basic e negli altri linguaggi;
sorgenti dei pacchetti, di .NET, Source Link e decompilazione; `<see cref>` nei commenti; «Go to Symbol», «Go to Type»,
«Go to Implementation» separato, gerarchia dei tipi, icone nel margine; finestra fissa dei risultati, evidenziazione degli
utilizzi nel file, letture e scritture distinte; utilizzi negli altri progetti recenti; elenco delle posizioni recenti e
posizioni salvate tra un avvio e l'altro; comandi di navigazione per gli agenti; lettura dei file generati in `obj`.
Restano sempre esclusi refactoring, completamento, analisi in tempo reale, designer WinForms, database, plugin, test
runner, navigazione nei sorgenti dei pacchetti NuGet.

## Registro delle modifiche

| Data | Requisiti | Cosa cambia | Perché |
|---|---|---|---|
| 2026-12-18 | REQ-536, REQ-547, REQ-565, REQ-566, REQ-570, REQ-584, REQ-586, REQ-591 | Revisione del blocco 4. La ricerca degli utilizzi controlla l'annullamento anche dentro un file, ogni 64 occorrenze e dopo la lettura del file, e trova il token di un punto senza scorrere tutto il file: in un file con 100.000 occorrenze si ferma entro 50 ms. Una risposta arrivata dopo Esc o dopo un altro comando non fa mai saltare. La tabella accumula le righe senza ricopiarle, ridisegna al più una volta per fotogramma e conserva la riga scelta con le frecce anche oltre le prime 500. REQ-536: le virgole degli argomenti di tipo di una chiamata (`Aggiungi<A, B>()`) non separano dichiarazioni. REQ-547: `F([a, b])` è un'espressione di raccolta, non un attributo. REQ-586: lo strumento Roslyn legge anche i file `<Nome>_razor.decl.g.cs`, dove l'SDK .NET 11 mette i membri di `@code`; prima nessun uso in quei blocchi entrava nel campione. | Revisione indipendente. Rapporti pubblici rifatti con l'SDK .NET 11: utilizzi certi giusti al 100% in eShop e MudBlazor; trovati tra certi e possibili 99,5% in eShop e 93,6% in MudBlazor, sotto il 98%. Restano in MudBlazor: un tag di componente con `OnClick="(_) => ..."` dentro un blocco `@if` che si chiude al `>` di `=>` (regola della seconda revisione del blocco 3, qui sopra) e fa perdere i membri di `@code` del file, 11 usi; nomi degli elementi di tupla, che l'SRS non conta tra le dichiarazioni, 5 usi; valori senza `@` di parametri generici di componenti (REQ-541), 2 usi; un alias `extern` in un `using` alias, 1 uso. Le dichiarazioni di MudBlazor sono al 94,8% di casi giusti, sotto il 95% di REQ-583. |
| 2026-12-18 | REQ-511, REQ-547, REQ-564 - REQ-570, REQ-578, REQ-579, REQ-584, REQ-591 | Blocco 4. Ctrl+clic e Ctrl+B su una dichiarazione, Alt+F7 e Ctrl+Alt+F7 cercano gli utilizzi; «Trova utilizzi» (Alt+F7) è nel menu «Vai» e nel menu del clic destro. La ricerca gira nel thread della navigazione, manda le righe a pacchetti ogni 50 ms e si ferma dopo il file in corso con Esc, con un altro comando di navigazione o cambiando progetto: un Ctrl+clic non aspetta la fine della ricerca. Gli utilizzi si cercano con il nome della dichiarazione, non con quello scritto nel punto di partenza: Alt+F7 su `[Obsoleto]` trova anche `[ObsoletoAttribute]`. Il progetto finto ha 24 casi in più, 23 di utilizzi (certi, possibili, Razor, testo non salvato con i file `*.unsaved`). | Letture scelte: la tabella si apre con «Ricerca...» se la ricerca dura più di 100 ms, così un solo utilizzo salta subito senza far lampeggiare la tabella; Esc durante la ricerca la ferma e lascia la tabella con le righe trovate e «Ricerca fermata: risultati parziali», un secondo Esc la chiude (REQ-565); un clic fuori chiude la tabella e ferma la ricerca; Ctrl+Alt+F7 fa come Alt+F7 (scelta 8); da un uso con risultato non certo la tabella delle dichiarazioni si apre anche con un solo candidato (REQ-567); il tag di chiusura di un componente (`</Scheda>`) è un utilizzo come quello di apertura; il testo non salvato è quello delle schede non ancora scritte dal salvataggio automatico (REQ-94), di solito la scheda attiva. Le righe arrivano ordinate come in REQ-569 anche durante la ricerca. |
| 2026-12-18 | REQ-541, REQ-544, REQ-538 | Seconda revisione del blocco 3. Il valore di un attributo tra virgolette finisce alla virgoletta che lo chiude, saltando le stringhe C# delle espressioni `@(...)`, `@nome(...)`, `@await nome(...)` e i commenti `@* *@`; senza chiusura finisce alla fine della riga o al primo `>` fuori da stringhe e commenti, e le espressioni dentro il valore non vanno oltre. Il valore di un parametro `string` (anche `System.String`, `global::System.String` e `?`) non dichiara variabili. Anche cliccando sulla parte destra di un alias gli alias del file non valgono. Un blocco saltato oltre i 256 livelli non si chiude con le graffe di stringhe, caratteri e commenti. | Revisione indipendente: la fine del valore si cercava più volte, con letture esponenziali in casi costruiti. Lettura scelta: un `>` fuori da espressioni, stringhe e commenti, prima della virgoletta, chiude il tag, quindi `Titolo="a > b"` finisce al `>`; è la regola che rende la lettura lineare, e in Razor quel `>` si scrive raramente. |
| 2026-12-18 | REQ-541 - REQ-545, REQ-512 | Revisione del blocco 3. Nei valori degli attributi `@@` e `@*` non sono codice, mentre `@Formato("x", n)` e `@bind:culture="@cultura"` sì; `ID@(n)` è codice e `test@@n` no; `asp-for` e simili valgono solo nelle pagine `.cshtml`; `<` dentro parentesi o dopo una `)` in un blocco di codice è un confronto; `@class` nel codice è un identificatore; il valore di un parametro `string` non è codice anche dopo un punto; un tag qualificato è certo solo se il namespace si raggiunge dal namespace del file o dagli `@using`; `RenderFragment` si riconosce dal nome semplice del tipo; la parte destra di un alias non vede gli alias nemmeno come prima parte di un nome qualificato. Il motore non cade su un file scritto a metà, e oltre 256 livelli di blocchi annidati salta il blocco fino alla sua chiusura: il contenuto non è codice. | Revisione indipendente: casi che chiudevano Fantino (panic e pila esaurita) o davano risultati sbagliati. I 256 livelli ricorrono ancora e occupano circa 1 KB ciascuno in release: si provano sulla pila da 2 MiB dei thread che leggono i file; tag annidati e alias lunghi non ricorrono più e si provano su 64 KB. |
| 2026-12-18 | REQ-510 - REQ-519, REQ-541 - REQ-546, REQ-558, REQ-562, REQ-583 | Ctrl+clic, Ctrl+B, sottolineatura, menu «Vai» e clic destro valgono nei file `.razor` e `.cshtml`: sono nomi le parti C#, i tag dei componenti, i loro attributi (anche `@bind-Valore` e `Valore:after`) e gli elementi `RenderFragment`. Il progetto finto ha 66 casi in più, Razor e C#. REQ-562: la classe di un file Razor, `partial` senza che sia scritto, aggiunge «o essere generato durante la compilazione» solo se ha un'altra parte, per esempio il `.razor.cs`. REQ-558: ogni parte di `using A.B.C;` e di `@using A.B.C` è un namespace, anche dopo un punto e fuori dal progetto, e un `@using` alias non toglie il riconoscimento ai `@using` che lo seguono. La parte destra di un alias non vede gli alias del file: `using EventArgs = EventArgs;` mandava la ricerca in ricorsione infinita. | Blocco 3. Letture scelte: per la sottolineatura il valore senza `@` di un attributo di componente è un nome anche se il parametro poi risulta `string`, perché la sottolineatura non consulta l'indice (REQ-512) e la risposta la dà Ctrl+clic; un tag con il nome completo, per esempio `<Sample.Web.Badge>`, si sottolinea per intero; i valori degli attributi di componenti esterni al progetto non sono codice, perché il tipo del parametro non si conosce (REQ-541). |
| 2026-12-18 | REQ-510 - REQ-540, REQ-547 - REQ-566, REQ-574 - REQ-580, REQ-582, REQ-583, REQ-586 - REQ-590, REQ-592 - REQ-594 | Collegato l'indice al progetto attivo, ai salvataggi e alla sorveglianza. Aggiunti la dichiarazione in C#, la tabella e le posizioni visitate. REQ-523: una parola chiave contestuale senza dichiarazione dà il messaggio di REQ-513 invece di «Nessuna dichiarazione di var». | Blocchi 1 e 2. Dopo la revisione: REQ-515 fine riga come `\n` e anteprima con il testo della scheda; REQ-531 attese limitate e solo l'ultimo comando; REQ-540 nessun overload o funzione locale compatibile dà un risultato possibile; REQ-532 oltre 200 file in attesa si rileggono tutti entro 2 secondi; REQ-535 l'esclusione la decide il file su disco anche per il testo di una scheda; REQ-561 i suffissi contano solo tra le parti di un tipo. Fino al blocco 4 Ctrl+clic su una dichiarazione dice «Il cursore è già sulla dichiarazione di <nome>»; nei menu ci sono solo le voci della dichiarazione e delle posizioni visitate. |
| 2026-12-17 | REQ-524, REQ-530, REQ-538, REQ-539, REQ-541, REQ-557, REQ-571, REQ-572, REQ-581, REQ-586, scelta 2 | Nomi usati come insieme compatto per file; file nuovi con l'elenco completo; namespace di `ImplicitUsings` dall'SDK e namespace non importati come possibili; tipo restituito dei membri del progetto, `var`, indizi dai generici esterni; tag helper delle pagine `.cshtml`; regola del compilatore per `Colore.Rosso`; regole e messaggi di classe madre e derivate per i membri; progetto finto in `tools/e2e/navigation/fixture`; rapporti in `tools/e2e/navigation/reports` | Motore della navigazione: scelte più semplici o necessarie emerse scrivendo il codice e misurando eShop e MudBlazor |
| 2026-12-17 | REQ-510 - REQ-595 | Prima stesura dei requisiti della fase 5: indice leggero, regole di risoluzione per C# e Razor, risultati certi, possibili e assenti, tabella dei risultati, utilizzi, classe madre e derivate, posizioni visitate, misura della correttezza e delle prestazioni; fatti verificati, requisiti delle fasi precedenti che cambiano e scelte fatte da rivedere | Avvio della fase 5 del piano |
