namespace Sistema.Dati;

public partial class Ordine : Documento, IOrdine
{
    public decimal Totale { get; set; }
    public Cliente Cliente { get; set; }
    public override void Salva() { }
    public void Aggiungi(int quantita) { }
    public void Aggiungi(string codice) { }
    public void Aggiungi(Riga riga, int n = 1) { }
    public void Elenca(params string[] codici) { }
    public static Ordine Crea() => new Ordine();
    public Ordine() : this(0) { } // vai this: certo Dati/Ordine.cs:14
    public Ordine(int numero) : base(numero) { } // vai base: certo Dati/Documento.cs:9
    public Riga Prima() => null;
    public int Conta() => Numero; // vai Numero: certo Dati/Documento.cs:6
}
