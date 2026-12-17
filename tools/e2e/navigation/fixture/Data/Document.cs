namespace Sample.Data;

/// <summary>Classe madre dei documenti.</summary>
public abstract class Document
{
    public int Number { get; set; }
    public virtual void Save() { }
    private int secret;
    protected Document(int number) { Number = number; }
}
