namespace Sample.Data;

public interface IShape { double Surface(); } // madre IShape: nessuno: IShape non ha tipi da cui eredita
public abstract class Shape : IShape // derivate Shape: certo Data/Shapes.cs:10:14, Data/Shapes.cs:20:21, Data/Shapes.cs:16:14
{
    public abstract double Surface(); // madre Surface: certo Data/Shapes.cs:3:34
    public virtual string Describe() => "forma"; // derivate Describe: certo Data/Shapes.cs:12:28
    public double Radius() => 1; // madre Radius: nessuno: Radius non sovrascrive né implementa membri del progetto
}
public class Circle : Shape // madre Circle: certo Data/Shapes.cs:4:23
{
    public override string Describe() => "cerchio"; // madre Describe: certo Data/Shapes.cs:7:27
    public override double Surface() => 3; // derivate Surface: certo Data/Shapes.cs:18:28
    double Twice() => Radius() * 2; // derivate Radius: nessuno: Nessun override o implementazione di Radius nel progetto
}
public class Ring : Circle // derivate Ring: nessuno: Nessuna classe derivata da Ring nel progetto
{
    public override double Surface() => 2; // madre Surface: certo Data/Shapes.cs:13:28
}
public sealed class Square : Shape, IComparable<Square> // madre Square: certo Data/Shapes.cs:4:23
{
    public override double Surface() => 4;
    public int CompareTo(Square other) => 0;
    void Use() { var s = new Square(); s.Surface(); } // derivate s: nessuno: Classe madre e derivate valgono per i tipi e i loro membri
}
public class Fault : System.Exception { } // madre Fault: nessuno: Fault eredita solo da tipi fuori dal progetto: System.Exception
public class Holder { Shape shape; } // madre Shape: certo Data/Shapes.cs:3:18
public class Clock { Circle circle; } // derivate Circle: certo Data/Shapes.cs:16:14
public class Tile { } public class Brick : Tile { } public class Slab : Tile { } // derivate Tile: certo Data/Shapes.cs:29:36, Data/Shapes.cs:29:66
public interface IPaint { void Draw(); } public interface IPrint { void Draw(); }
public class Sheet : IPaint, IPrint { void IPaint.Draw() { } void IPrint.Draw() { } } // madre Draw: certo Data/Shapes.cs:30:32
public class Shell { public class Core { } } public class Shell<T> { public class Core { } }
public class Pod : Shell<int>.Core { } // madre Pod: certo Data/Shapes.cs:32:83
public abstract class Tool { public virtual void Use(int n) { } public virtual void Use(string s) { } } // derivate Use: nessuno: Nessun override o implementazione di Use nel progetto
public class Hammer : Tool { public override void Use(string s) { } }
