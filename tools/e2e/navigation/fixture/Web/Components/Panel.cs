using Microsoft.AspNetCore.Components;

namespace Sample.Web.Components;

public class Panel : ComponentBase
{
    [Parameter] public string Text { get; set; }
}
