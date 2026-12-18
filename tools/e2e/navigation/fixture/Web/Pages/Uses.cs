namespace Sample.Web.Pages;

class Uses
{
    Reports reports; // vai Reports: certo Web/Pages/Reports.razor:1, Web/Pages/Reports.razor.cs:3
    void Go() => reports.Refresh(); // vai Refresh: certo Web/Pages/Reports.razor:72
}
