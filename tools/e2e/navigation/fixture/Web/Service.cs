using Sample.Data;
using static Sample.Shared.Helpers;
using Alias = Sample.Data.Customer;
using Sample.Data.Internals;

namespace Sample.Web;

[Legacy(Level = 2)] // vai Legacy: certo Data/Other.cs:27
public class Service
{
    private Order order = new Order(3); // vai Order#2: certo Data/Order.cs:14
    public void Run(Line line, object something)
    {
        var o = new Order(); // vai Order: certo Data/Order.cs:13
        o.Total = 1; // vai Total: certo Data/Order.cs:5
        var @class = 2; // vai var: nessuno: La navigazione vale solo per il codice C# e Razor
        var k = @class + 1; // vai class: certo Web/Service.cs:16
        var c = (Customer)something; // vai Customer: certo Data/Other.cs:5
        var name = c.Name; // vai Name: certo Data/Other.cs:7
        var asCustomer = something as Customer;
        var street = asCustomer.Office.Street; // vai Street: certo Data/Other.cs:10
        var s = $"Total {o.Total} e {line.Code}"; // vai Code: certo Data/Other.cs:14
        var t = "o.Total nella stringa"; // vai Total: nessuno: La navigazione vale solo per il codice C# e Razor
        // o.Total nel commento
        var n = nameof(Order.Total); // vai Total: certo Data/Order.cs:5
        o.Add(1); // vai Add: certo Data/Order.cs:8
        o.Add("a"); // vai Add: certo Data/Order.cs:9
        o.Add(line); // vai Add: certo Data/Order.cs:10
        o.Add(line, 2); // vai line: certo Web/Service.cs:12
        o.AddAll("a", "b", "c"); // vai AddAll: certo Data/Order.cs:11
        var d = Twice(2); // vai Twice: certo Data/Shared.cs:3
        var p = o.Weigh(); // vai Weigh: certo Data/Other.cs:19
        var l = "x".Measure(); // vai Measure: possibile Data/Other.cs:20
        var greeting = c.Greeting; // vai Greeting: certo Data/Other.cs:23
        Alias a = null; // vai Alias: certo Data/Other.cs:5
        var color = Color.Red; // vai Red: certo Data/Other.cs:16
        var first = Order.Create().First().Code; // vai Code: certo Data/Other.cs:14
        var text = something.ToString().Trim(); // vai Trim: nessuno: Nessuna dichiarazione di Trim nel progetto: può venire da .NET o da un pacchetto
        var external = order.GetHashCode(); // vai GetHashCode: nessuno: Nessuna dichiarazione di GetHashCode nel progetto: può venire da .NET o da un pacchetto
        var text2 = Console.Out; // vai Out: nessuno: Out appartiene a Console, che non è nel progetto
        var created = new Order { Total = 2 }; // vai Total: certo Data/Order.cs:5
        var quantity = new Line("a", 1).Quantity; // vai Quantity: certo Data/Other.cs:14
        order.Save(); // vai Save: certo Data/Order.cs:7
        IOrder io = o;
        io.Save(); // vai Save: certo Data/Other.cs:15
        var note = o?.Note; // vai Note: certo Data/Order.Notes.cs:5
        var nested = new Customer.Address(); // vai Address: certo Data/Other.cs:10
        Compute(total: 2); // vai total: certo Web/Service.cs:56
        Order blank = new(); // vai new: certo Data/Order.cs:13
        var point = new Point(1, 2); // vai Point: certo Data/Other.cs:28
        foreach (var r in GetLines()) { var q = r.Quantity; } // vai Quantity: possibile Data/Other.cs:14
        var number = o.Number; // vai Number: certo Data/Document.cs:6
        if (something is Customer cc) { var x = cc.Name; } // vai cc#2: certo Web/Service.cs:53
        var e = typeof(Document); // vai Document: certo Data/Document.cs:4
    }
    void Compute(int total) { }
    System.Collections.Generic.List<Line> GetLines() => null;
}
