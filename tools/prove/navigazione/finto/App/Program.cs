using Sistema.Dati;

var ordine = Ordine.Crea();
Stampa(ordine.Totale); // vai Stampa: certo App/Program.cs:7
Console.WriteLine(ordine); // vai ordine: certo App/Program.cs:3

void Stampa(decimal valore) => Console.WriteLine(valore);
