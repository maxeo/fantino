using Microsoft.AspNetCore.Components;

namespace Sample.Web.Components;

public interface IThing { void Touch(); }

public class BaseInput : ComponentBase
{
    [Parameter] public string Label { get; set; }
    [CascadingParameter] public string Theme { get; set; }
    protected void Reset() { }
}

public class FancyPanel : Panel
{
    [Parameter] public int Size { get; set; }
}

// Il nome comincia come `RenderFragment` ma è un altro tipo (REQ-545).
public class RenderFragmentNote { }
