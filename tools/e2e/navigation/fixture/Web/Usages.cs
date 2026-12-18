using Sample.Data;

namespace Sample.Web;

[LegacyAttribute] // utilizzi LegacyAttribute: certo Web/Pages/Orders/OrderList.razor:7, Web/Service.cs:8, Web/Usages.cs:5, Web/Usages.cs:8
public class UsageSamples
{
    [Legacy] int marked; // utilizzi Legacy: certo Web/Pages/Orders/OrderList.razor:7, Web/Service.cs:8, Web/Usages.cs:5, Web/Usages.cs:8
    int Read(Counter c, Register r) => c.Value + r.Value; // utilizzi Value: certo Web/Draft.cs:8, Web/Usages.cs:9; possibile Data/NotCompiled/Order.Generated.cs:8, Web/Usages.cs:10
    int Guess(List<Counter> all) => all[0].Value; // utilizzi Value: scelta possibile Web/Components/Card.razor:10, Data/Other.cs:32, Data/Other.cs:33
    decimal Sum(Order o) => o.Total + marked; // utilizzi Total: certo App/Program.cs:4, Data/Order.Notes.cs:9, Web/Draft.cs:7, Web/Service.cs:15, Web/Service.cs:22, Web/Service.cs:25, Web/Service.cs:41, Web/Usages.cs:11, Web/Views/Summary.cshtml:4; possibile Web/Pages/Reports.razor:24
    int Level() => new Branches().GetHashCode(); // utilizzi Branches: certo Web/Usages.cs:12
}

public class Ticket
{
    public Ticket(int n) { } // utilizzi Ticket: certo Web/Usages.cs:18
    Ticket Copy() => new Ticket(1);
}

public class Chain
{
    Chain Add<T, U>() => this;
    void Use() { var c = new Chain().Add<Order, Ticket>(), d = c; } // vai Ticket: certo Web/Usages.cs:15
}

public class Lists
{
    static int First => 1;
    List<int> All() => new List<int>([First, 2]); // vai First: certo Web/Usages.cs:29
}
