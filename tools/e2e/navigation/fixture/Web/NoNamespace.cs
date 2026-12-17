// Nessun namespace: il namespace globale.
class GlobalType { Sample.Data.Customer c; } // vai Customer: certo Data/Other.cs:5
class UseGlobalType { GlobalType g; } // vai GlobalType: certo Web/NoNamespace.cs:2
