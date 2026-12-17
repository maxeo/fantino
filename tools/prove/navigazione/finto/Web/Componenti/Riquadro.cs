using Microsoft.AspNetCore.Components;

namespace Sistema.Web.Componenti;

public class Riquadro : ComponentBase
{
    [Parameter] public string Testo { get; set; }
}
