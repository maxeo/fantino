// Due tipi con lo stesso nome in due namespace importati: il compilatore rifiuta la base ambigua (REQ-573).
namespace Sample.Data.Left { public class Twin { } }
namespace Sample.Data.Right { public class Twin { } }
namespace Sample.Data.Pair
{
    using Sample.Data.Left;
    using Sample.Data.Right;
    public class Duo : Twin { } // madre Duo: possibile Data/NotCompiled/Twins.cs:2:43, Data/NotCompiled/Twins.cs:3:44
}
