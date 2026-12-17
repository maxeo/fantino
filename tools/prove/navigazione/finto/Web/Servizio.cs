using Sistema.Dati;
using static Sistema.Comune.Aiuti;
using Alias = Sistema.Dati.Cliente;
using Sistema.Dati.Interni;

namespace Sistema.Web;

[Obsoleto(Livello = 2)] // vai Obsoleto: certo Dati/Altro.cs:27
public class Servizio
{
    private Ordine ordine = new Ordine(3); // vai Ordine#2: certo Dati/Ordine.cs:14
    public void Esegui(Riga riga, object qualcosa)
    {
        var o = new Ordine(); // vai Ordine: certo Dati/Ordine.cs:13
        o.Totale = 1; // vai Totale: certo Dati/Ordine.cs:5
        var @class = 2;
        var k = @class + 1; // vai class: certo Web/Servizio.cs:16
        var c = (Cliente)qualcosa; // vai Cliente: certo Dati/Altro.cs:5
        var nome = c.Nome; // vai Nome: certo Dati/Altro.cs:7
        var come = qualcosa as Cliente;
        var via = come.Sede.Via; // vai Via: certo Dati/Altro.cs:10
        var s = $"Totale {o.Totale} e {riga.Codice}"; // vai Codice: certo Dati/Altro.cs:14
        var t = "o.Totale nella stringa"; // vai Totale: nessuno: La navigazione vale solo per il codice C# e Razor
        // o.Totale nel commento
        var n = nameof(Ordine.Totale); // vai Totale: certo Dati/Ordine.cs:5
        o.Aggiungi(1); // vai Aggiungi: certo Dati/Ordine.cs:8
        o.Aggiungi("a"); // vai Aggiungi: certo Dati/Ordine.cs:9
        o.Aggiungi(riga); // vai Aggiungi: certo Dati/Ordine.cs:10
        o.Aggiungi(riga, 2); // vai riga: certo Web/Servizio.cs:12
        o.Elenca("a", "b", "c"); // vai Elenca: certo Dati/Ordine.cs:11
        var d = Doppio(2); // vai Doppio: certo Dati/Comune.cs:3
        var p = o.Pesa(); // vai Pesa: certo Dati/Altro.cs:19
        var l = "x".Lunghezza(); // vai Lunghezza: possibile Dati/Altro.cs:20
        var saluto = c.Saluto; // vai Saluto: certo Dati/Altro.cs:23
        Alias a = null; // vai Alias: certo Dati/Altro.cs:5
        var colore = Colore.Rosso; // vai Rosso: certo Dati/Altro.cs:16
        var prima = Ordine.Crea().Prima().Codice; // vai Codice: certo Dati/Altro.cs:14
        var testo = qualcosa.ToString().Trim(); // vai Trim: nessuno: Nessuna dichiarazione di Trim nel progetto: può venire da .NET o da un pacchetto
        var esterno = ordine.GetHashCode(); // vai GetHashCode: nessuno: Nessuna dichiarazione di GetHashCode nel progetto: può venire da .NET o da un pacchetto
        var testo2 = Console.Out; // vai Out: nessuno: Out appartiene a Console, che non è nel progetto
        var nuovo = new Ordine { Totale = 2 }; // vai Totale: certo Dati/Ordine.cs:5
        var quantita = new Riga("a", 1).Quantita; // vai Quantita: certo Dati/Altro.cs:14
        ordine.Salva(); // vai Salva: certo Dati/Ordine.cs:7
        IOrdine io = o;
        io.Salva(); // vai Salva: certo Dati/Altro.cs:15
        var nota = o?.Nota; // vai Nota: certo Dati/Ordine.Note.cs:5
        var annidato = new Cliente.Indirizzo(); // vai Indirizzo: certo Dati/Altro.cs:10
        Calcola(totale: 2); // vai totale: certo Web/Servizio.cs:56
        Ordine vuoto = new(); // vai new: certo Dati/Ordine.cs:13
        var punto = new Punto(1, 2); // vai Punto: certo Dati/Altro.cs:28
        foreach (var r in Elenco()) { var q = r.Quantita; } // vai Quantita: possibile Dati/Altro.cs:14
        var numero = o.Numero; // vai Numero: certo Dati/Documento.cs:6
        if (qualcosa is Cliente cc) { var x = cc.Nome; } // vai cc#2: certo Web/Servizio.cs:53
        var e = typeof(Documento); // vai Documento: certo Dati/Documento.cs:4
    }
    void Calcola(int totale) { }
    System.Collections.Generic.List<Riga> Elenco() => null;
}
