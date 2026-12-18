namespace Sample.Data;

public partial class Order : Document, IOrder
{
    public decimal Total { get; set; } // utilizzi Total: certo App/Program.cs:4, Data/Order.Notes.cs:9, Web/Draft.cs:7, Web/Service.cs:15, Web/Service.cs:22, Web/Service.cs:25, Web/Service.cs:41, Web/Usages.cs:11, Web/Views/Summary.cshtml:4; possibile Web/Pages/Reports.razor:24
    public Customer Customer { get; set; }
    public override void Save() { }
    public void Add(int quantity) { }
    public void Add(string code) { }
    public void Add(Line line, int n = 1) { }
    public void AddAll(params string[] codes) { }
    public static Order Create() => new Order();
    public Order() : this(0) { } // vai this: certo Data/Order.cs:14
    public Order(int number) : base(number) { } // vai base: certo Data/Document.cs:9
    public Line First() => null;
    public int Count() => Number; // vai Number: certo Data/Document.cs:6
}
