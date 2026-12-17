namespace Sample.Data;

public partial class Order : Document, IOrder
{
    public decimal Total { get; set; }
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
