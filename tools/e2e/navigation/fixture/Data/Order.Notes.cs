namespace Sample.Data;

public partial class Order // utilizzi Order: certo App/Program.cs:3, Data/Order.cs:12, Data/Order.cs:12, Data/Other.cs:19, Web/Draft.cs:7, Web/Pages/Fragments.razor:11, Web/Pages/Fragments.razor:25, Web/Pages/Fragments.razor:34, Web/Pages/Fragments.razor:35, Web/Pages/Reports.razor:23, Web/Pages/Reports.razor:26, Web/Pages/Reports.razor:27, Web/Pages/Reports.razor:69, Web/Service.cs:11, Web/Service.cs:11, Web/Service.cs:14, Web/Service.cs:25, Web/Service.cs:37, Web/Service.cs:41, Web/Service.cs:49, Web/Usages.cs:11, Web/Usages.cs:24, Web/Views/Summary.cshtml:3
{
    public string Note { get; set; }
    partial void Check();
    partial void Check() { }
    void UseCheck() => Check(); // vai Check: certo Data/Order.Notes.cs:6, Data/Order.Notes.cs:7
    void UseTotal() => Total.ToString(); // vai Total: certo Data/Order.cs:5
    Currency currency; // vai Currency: certo Data/Shared.cs:4
    Product product; // vai Product: certo Data/Models/Product.cs:3
}
