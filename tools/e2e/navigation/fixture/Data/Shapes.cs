namespace Sample.Data;

public interface IShape { double Surface(); } // madre IShape: nessuno: IShape non ha tipi da cui eredita
public abstract class Shape : IShape // derivate Shape: certo Data/Shapes.cs:10, Data/Shapes.cs:20, Data/Shapes.cs:16
{
    public abstract double Surface(); // madre Surface: certo Data/Shapes.cs:3
    public virtual string Describe() => "forma"; // derivate Describe: certo Data/Shapes.cs:12
    public double Radius() => 1; // madre Radius: nessuno: Radius non sovrascrive né implementa membri del progetto
}
public class Circle : Shape // madre Circle: certo Data/Shapes.cs:4
{
    public override string Describe() => "cerchio"; // madre Describe: certo Data/Shapes.cs:7
    public override double Surface() => 3; // derivate Surface: certo Data/Shapes.cs:18
    double Twice() => Radius() * 2; // derivate Radius: nessuno: Nessun override o implementazione di Radius nel progetto
}
public class Ring : Circle // derivate Ring: nessuno: Nessuna classe derivata da Ring nel progetto
{
    public override double Surface() => 2; // madre Surface: certo Data/Shapes.cs:13
}
public sealed class Square : Shape, IComparable<Square> // madre Square: certo Data/Shapes.cs:4
{
    public override double Surface() => 4;
    public int CompareTo(Square other) => 0;
    void Use() { var s = new Square(); s.Surface(); } // derivate s: nessuno: Classe madre e derivate valgono per i tipi e i loro membri
}
public class Fault : System.Exception { } // madre Fault: nessuno: Fault eredita solo da tipi fuori dal progetto: System.Exception
public class Holder { Shape shape; } // madre Shape: certo Data/Shapes.cs:3
public class Clock { Circle circle; } // derivate Circle: certo Data/Shapes.cs:16
