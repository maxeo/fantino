using System;

namespace Sample.Data
{
    public class Customer
    {
        public string Name { get; set; }
        public Color Color { get; set; }
        public Address Office { get; set; }
        public class Address { public string Street { get; set; } }
        Address Copy() => Office; // vai Address: certo Data/Other.cs:10
        Color Favorite() => Color.Green; // vai Green: certo Data/Other.cs:16
    }
    public record Line(string Code, int Quantity); // utilizzi Quantity: certo Web/Service.cs:42; possibile Web/Service.cs:51
    public interface IOrder { void Save(); }
    public enum Color { Red, Green }
    public static class Extensions
    {
        public static int Weigh(this Order o) => 0;
        public static int Measure(this string s) => s.Length;
        extension(Customer c)
        {
            public string Greeting => "Ciao " + c.Name; // vai Name: certo Data/Other.cs:7
        }
    }
    [AttributeUsage(AttributeTargets.All)]
    public class LegacyAttribute : Attribute { public int Level { get; set; } } // utilizzi LegacyAttribute: certo Web/Pages/Orders/OrderList.razor:7, Web/Service.cs:8, Web/Usages.cs:5, Web/Usages.cs:8
    public class Point(int x, int y)
    {
        public int Sum => x + y; // vai x: certo Data/Other.cs:28
    }
    public class Counter { public int Value; } // utilizzi Value: certo Web/Draft.cs:8, Web/Usages.cs:9; possibile Data/NotCompiled/Order.Generated.cs:8, Web/Usages.cs:10
    public class Register { public int Value; }
    public class Branches
    {
#if DEBUG
        int Level => 1;
#else
        int Level => 2;
#endif
        int Use() => Level; // vai Level: possibile Data/Other.cs:37, Data/Other.cs:39
    }
}

namespace Sample.Data.Internals
{
    class Neighbor { Customer c; } // vai Customer: certo Data/Other.cs:5
}
