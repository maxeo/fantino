namespace Sistema.Dati;

public partial class Ordine
{
    public string Nota { get; set; }
    partial void Controlla();
    partial void Controlla() { }
    void UsaControlla() => Controlla(); // vai Controlla: certo Dati/Ordine.Note.cs:6, Dati/Ordine.Note.cs:7
    void UsaTotale() => Totale.ToString(); // vai Totale: certo Dati/Ordine.cs:5
    Valuta valuta; // vai Valuta: certo Dati/Comune.cs:4
    Prodotto prodotto; // vai Prodotto: certo Dati/Modelli/Prodotto.cs:3
}
