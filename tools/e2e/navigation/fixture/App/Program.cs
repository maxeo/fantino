using Sample.Data;

var order = Order.Create();
Print(order.Total); // vai Print: certo App/Program.cs:7
Console.WriteLine(order); // vai order: certo App/Program.cs:3

void Print(decimal value) => Console.WriteLine(value);
