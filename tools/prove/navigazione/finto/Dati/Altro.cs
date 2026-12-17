using System;

namespace Sistema.Dati
{
    public class Cliente
    {
        public string Nome { get; set; }
        public Colore Colore { get; set; }
        public Indirizzo Sede { get; set; }
        public class Indirizzo { public string Via { get; set; } }
        Indirizzo Copia() => Sede; // vai Indirizzo: certo Dati/Altro.cs:10
        Colore Primo() => Colore.Verde; // vai Verde: certo Dati/Altro.cs:16
    }
    public record Riga(string Codice, int Quantita);
    public interface IOrdine { void Salva(); }
    public enum Colore { Rosso, Verde }
    public static class Estensioni
    {
        public static int Pesa(this Ordine o) => 0;
        public static int Lunghezza(this string s) => s.Length;
        extension(Cliente c)
        {
            public string Saluto => "Ciao " + c.Nome; // vai Nome: certo Dati/Altro.cs:7
        }
    }
    [AttributeUsage(AttributeTargets.All)]
    public class ObsoletoAttribute : Attribute { public int Livello { get; set; } }
    public class Punto(int x, int y)
    {
        public int Somma => x + y; // vai x: certo Dati/Altro.cs:28
    }
    public class Contatore { public int Valore; }
    public class Registro { public int Valore; }
    public class Rami
    {
#if DEBUG
        int Livello => 1;
#else
        int Livello => 2;
#endif
        int Usa() => Livello; // vai Livello: possibile Dati/Altro.cs:37, Dati/Altro.cs:39
    }
}

namespace Sistema.Dati.Interni
{
    class Vicino { Cliente c; } // vai Cliente: certo Dati/Altro.cs:5
}
