// Fuori dalla compilazione: casi che il compilatore rifiuta, letti comunque da Fantino.
namespace Sistema.Dati;

public partial class Ordine
{
    void Generato() => Calcolato(); // vai Calcolato: nessuno: Nessuna dichiarazione di Calcolato nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione
    object Fabbrica() => null;
    int Conta2() => Sconosciuto().Valore; // vai Valore: possibile Dati/Altro.cs:32, Dati/Altro.cs:33
    int Conta3() => Fabbrica().Valore; // vai Valore: nessuno: Valore appartiene a object, che non è nel progetto
    object Isolato() => new Isolato.SoloQui(); // vai SoloQui: possibile Isolato/SoloQui.cs:3
}
