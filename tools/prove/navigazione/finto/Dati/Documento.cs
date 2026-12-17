namespace Sistema.Dati;

/// <summary>Classe madre dei documenti.</summary>
public abstract class Documento
{
    public int Numero { get; set; }
    public virtual void Salva() { }
    private int segreto;
    protected Documento(int numero) { Numero = numero; }
}
