namespace Sample.Data;

/// <summary>Classe madre dei documenti.</summary>
public abstract class Document
{
    public int Number { get; set; }
    public virtual void Save() { }
    private int secret; // utilizzi secret: nessuno: Nessun utilizzo di secret nel progetto
    protected Document(int number) { Number = number; }
}
