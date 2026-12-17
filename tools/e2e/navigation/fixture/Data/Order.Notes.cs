namespace Sample.Data;

public partial class Order
{
    public string Note { get; set; }
    partial void Check();
    partial void Check() { }
    void UseCheck() => Check(); // vai Check: certo Data/Order.Notes.cs:6, Data/Order.Notes.cs:7
    void UseTotal() => Total.ToString(); // vai Total: certo Data/Order.cs:5
    Currency currency; // vai Currency: certo Data/Shared.cs:4
    Product product; // vai Product: certo Data/Models/Product.cs:3
}
