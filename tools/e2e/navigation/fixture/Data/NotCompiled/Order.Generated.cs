// Fuori dalla compilazione: casi che il compilatore rifiuta, letti comunque da Fantino.
namespace Sample.Data;

public partial class Order
{
    void Generated() => Computed(); // vai Computed: nessuno: Nessuna dichiarazione di Computed nel progetto: può venire da .NET o da un pacchetto o essere generato durante la compilazione
    object Factory() => null;
    int Count2() => Unknown().Value; // vai Value: possibile Data/Other.cs:32, Data/Other.cs:33
    int Count3() => Factory().Value; // vai Value: nessuno: Value appartiene a object, che non è nel progetto
    object Isolated() => new Isolated.OnlyHere(); // vai OnlyHere: possibile Isolated/OnlyHere.cs:3
    int RunOne(int x) => x;
    int CallRunOne() => RunOne(); // vai RunOne: possibile Data/NotCompiled/Order.Generated.cs:11
    void CallLocal() { void LocalRun(int x) { } LocalRun(); } // vai LocalRun#2: possibile Data/NotCompiled/Order.Generated.cs:13
}
