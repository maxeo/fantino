// Risposte giuste per la prova della navigazione (REQ-581): apre una soluzione con Roslyn, compresi i file generati dai
// componenti Razor (riportati ai file .razor con le direttive #line), sceglie a caso con un seme fisso gli usi di nomi
// dichiarati nel progetto e scrive per ognuno dove il compilatore trova la dichiarazione. Con un quarto file scrive anche
// gli utilizzi di 50 simboli (REQ-584) e i tipi da cui ereditano e le derivate di 50 tipi e 50 membri (REQ-585).
// Uso: dotnet run -c Release -- <soluzione o progetto> <radice> <cases.json> [casi=500] [razor=100] [seme=5] [others.json]
using System.Text.Json;
using Microsoft.Build.Locator;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.MSBuild;

MSBuildLocator.RegisterDefaults();
await Checker.Run(args);

record Pos(string Path, int Line, int Column);
record Case(string Path, int Line, int Column, string Name, bool Razor, List<Pos> Expected);
record UsageCase(string Path, int Line, int Column, string Name, List<Pos> Expected);
// Verso l'alto (Ctrl+U) o verso il basso (Ctrl+Alt+B); ogni simbolo atteso con tutte le sue dichiarazioni.
record TreeCase(string Path, int Line, int Column, string Name, bool Down, bool Member, List<List<Pos>> Expected);
// `Files`: i file compilati, per non giudicare i risultati nei progetti che la soluzione non apre.
record Others(List<UsageCase> Usages, List<TreeCase> Hierarchy, List<string> Files);

static class Checker
{
    static string root = "";

    public static async Task Run(string[] args)
    {
        var (input, output) = (args[0], args[2]);
        root = Path.GetFullPath(args[1]).TrimEnd('\\', '/') + Path.DirectorySeparatorChar;
        int total = args.Length > 3 ? int.Parse(args[3]) : 500;
        int minRazor = args.Length > 4 ? int.Parse(args[4]) : 100;
        int seed = args.Length > 5 ? int.Parse(args[5]) : 5;
        using var ws = MSBuildWorkspace.Create();
        Solution solution;
        if (input.EndsWith(".slnf"))
        {
            // Filtro di soluzione: si aprono solo i progetti elencati (per esempio senza le app MAUI).
            var filter = JsonDocument.Parse(File.ReadAllText(input)).RootElement.GetProperty("solution");
            var dir = Path.GetDirectoryName(Path.GetFullPath(input))!;
            foreach (var p in filter.GetProperty("projects").EnumerateArray())
            {
                var path = Path.GetFullPath(Path.Combine(dir, p.GetString()!.Replace('\\', Path.DirectorySeparatorChar)));
                if (ws.CurrentSolution.Projects.Any(x => string.Equals(x.FilePath, path, StringComparison.OrdinalIgnoreCase))) continue;
                await ws.OpenProjectAsync(path);
            }
            solution = ws.CurrentSolution;
        }
        else
        {
            solution = input.EndsWith("proj") ? (await ws.OpenProjectAsync(input)).Solution : await ws.OpenSolutionAsync(input);
        }
        var all = new Dictionary<(string, int, int), Case>();
        // Lo stesso simbolo visto da progetti diversi è un oggetto diverso: si riconosce dalla dichiarazione.
        var uses = new Dictionary<string, (ISymbol Symbol, HashSet<Pos> Uses)>();
        var sources = new Dictionary<string, ISymbol>();
        var files = new SortedSet<string>(StringComparer.Ordinal);
        foreach (var project in solution.Projects.Where(p => p.Language == LanguageNames.CSharp))
        {
            var comp = await project.GetCompilationAsync();
            if (comp == null) continue;
            var diagnostics = comp.GetDiagnostics().Count(d => d.Severity == DiagnosticSeverity.Error);
            Console.Error.WriteLine($"{project.Name}: {comp.SyntaxTrees.Count()} file, {diagnostics} errori");
            foreach (var tree in comp.SyntaxTrees)
            {
                var razor = RazorPath(tree);
                if (razor == null && !Inside(tree.FilePath)) continue;
                files.Add(Rel(razor ?? tree.FilePath));
                var model = comp.GetSemanticModel(tree);
                var text = tree.GetText();
                foreach (var node in tree.GetRoot().DescendantNodes().OfType<SimpleNameSyntax>())
                {
                    var name = node.Identifier.ValueText;
                    if (name is "var" or "nameof" or "dynamic" or "_" or "value" or "unmanaged" or "notnull") continue;
                    var at = Place(tree, node.Identifier.Span, razor != null);
                    if (at != null && razor != null && !TextAt(at, name)) at = Nearest(at, name);
                    if (at == null || !TextAt(at, name)) continue;
                    var symbol = Resolve(model, node);
                    if (symbol == null) continue;
                    var decls = Declarations(symbol);
                    if (decls.Count == 0 || decls.Contains(at)) continue;
                    all.TryAdd((at.Path, at.Line, at.Column), new Case(at.Path, at.Line, at.Column, name, razor != null, decls));
                    // Gli usi di un costruttore valgono anche per il tipo (REQ-568).
                    foreach (var key in symbol is IMethodSymbol { MethodKind: MethodKind.Constructor } c ? new[] { symbol, c.ContainingType.OriginalDefinition } : new[] { symbol })
                    {
                        var k = Key(key);
                        if (k == "") continue;
                        if (!uses.TryGetValue(k, out var set)) uses[k] = set = (key, new HashSet<Pos>());
                        set.Uses.Add(at);
                    }
                }
                foreach (var node in tree.GetRoot().DescendantNodes().Where(n => n is BaseTypeDeclarationSyntax or MethodDeclarationSyntax or PropertyDeclarationSyntax or EventDeclarationSyntax))
                {
                    if (model.GetDeclaredSymbol(node) is { } d && Key(d.OriginalDefinition) is { Length: > 0 } k) sources.TryAdd(k, d.OriginalDefinition);
                }
            }
        }
        var ordered = all.Values.OrderBy(c => c.Path, StringComparer.Ordinal).ThenBy(c => c.Line).ThenBy(c => c.Column).ToList();
        var rng = new Random(seed);
        for (int i = ordered.Count - 1; i > 0; i--)
        {
            int j = rng.Next(i + 1);
            (ordered[i], ordered[j]) = (ordered[j], ordered[i]);
        }
        var razorCases = ordered.Where(c => c.Razor).Take(minRazor).ToList();
        var chosen = razorCases.Concat(ordered.Where(c => !razorCases.Contains(c)).Take(total - razorCases.Count)).ToList();
        Console.Error.WriteLine($"usi trovati: {ordered.Count} (Razor {ordered.Count(c => c.Razor)}), casi scelti: {chosen.Count} (Razor {chosen.Count(c => c.Razor)})");
        var json = new JsonSerializerOptions { WriteIndented = true, PropertyNamingPolicy = JsonNamingPolicy.CamelCase };
        await File.WriteAllTextAsync(output, JsonSerializer.Serialize(chosen, json));
        if (args.Length > 6)
        {
            var others = new Others(ChooseUsages(uses, rng), ChooseTree(sources, rng), files.ToList());
            Console.Error.WriteLine($"utilizzi: {others.Usages.Count} simboli, gerarchia: {others.Hierarchy.Count} casi");
            await File.WriteAllTextAsync(args[6], JsonSerializer.Serialize(others, json));
        }
    }

    /// Punto da cui si parte: la prima dichiarazione in un file .cs, o un membro di un file Razor; non la classe
    /// di un componente, che sta solo alla prima riga del file .razor.
    static Pos? Start(ISymbol s) => Declarations(s).Where(p => !(p.Line == 1 && p.Column == 1)).OrderBy(p => p.Path.EndsWith(".cs") ? 0 : 1).FirstOrDefault();

    static List<T> Shuffle<T>(IEnumerable<T> items, Random rng)
    {
        var list = items.ToList();
        for (int i = list.Count - 1; i > 0; i--)
        {
            int j = rng.Next(i + 1);
            (list[i], list[j]) = (list[j], list[i]);
        }
        return list;
    }

    /// Chiave di un simbolo: genere, nome e prima dichiarazione nel progetto.
    static string Key(ISymbol s)
    {
        var d = Declarations(s.OriginalDefinition).OrderBy(p => p.Path, StringComparer.Ordinal).ThenBy(p => p.Line).ThenBy(p => p.Column).FirstOrDefault();
        return d == null ? "" : $"{s.Kind}|{s.Name}|{d.Path}:{d.Line}:{d.Column}";
    }

    static List<UsageCase> ChooseUsages(Dictionary<string, (ISymbol Symbol, HashSet<Pos> Uses)> uses, Random rng)
    {
        var kinds = new[] { SymbolKind.NamedType, SymbolKind.Method, SymbolKind.Property, SymbolKind.Field, SymbolKind.Event };
        // Un costruttore primario sta nella stessa posizione del tipo: da lì si cercano gli utilizzi del tipo.
        bool primary(ISymbol s) => s is IMethodSymbol { MethodKind: MethodKind.Constructor } c && Start(c) == Start(c.ContainingType);
        var cands = uses.Where(u => kinds.Contains(u.Value.Symbol.Kind) && Start(u.Value.Symbol) != null && !primary(u.Value.Symbol)).OrderBy(u => u.Key, StringComparer.Ordinal);
        return Shuffle(cands, rng).Take(50).Select(u =>
        {
            var at = Start(u.Value.Symbol)!;
            var list = u.Value.Uses.OrderBy(p => p.Path, StringComparer.Ordinal).ThenBy(p => p.Line).ThenBy(p => p.Column).ToList();
            return new UsageCase(at.Path, at.Line, at.Column, u.Value.Symbol.Name, list);
        }).ToList();
    }

    /// 50 tipi e 50 membri con almeno un tipo da cui ereditano o una derivata nel progetto; per ognuno i due versi.
    /// Le derivate sono i tipi che hanno il tipo tra le classi madri o tra tutte le interfacce, a qualsiasi livello.
    static List<TreeCase> ChooseTree(Dictionary<string, ISymbol> sources, Random rng)
    {
        var types = sources.Values.OfType<INamedTypeSymbol>().ToList();
        static IEnumerable<INamedTypeSymbol> Ancestors(INamedTypeSymbol t)
        {
            for (var b = t.BaseType; b != null; b = b.BaseType) yield return b;
            foreach (var i in t.AllInterfaces) yield return i;
        }
        var derivedOf = new Dictionary<string, List<INamedTypeSymbol>>();
        var added = new HashSet<(string, string)>();
        foreach (var t in types)
        {
            var kt = Key(t);
            foreach (var a in Ancestors(t))
            {
                var k = Key(a);
                if (k == "" || !added.Add((k, kt))) continue;
                if (!derivedOf.TryGetValue(k, out var l)) derivedOf[k] = l = new List<INamedTypeSymbol>();
                l.Add(t);
            }
        }
        List<INamedTypeSymbol> Derived(INamedTypeSymbol t) => derivedOf.TryGetValue(Key(t), out var l) ? l : new();
        var outList = new List<TreeCase>();
        int ntypes = 0, nmembers = 0;
        foreach (var s in Shuffle(sources.OrderBy(x => x.Key, StringComparer.Ordinal).Select(x => x.Value), rng))
        {
            if (Start(s) == null) continue;
            bool member = s is not INamedTypeSymbol;
            if (member ? nmembers >= 50 : ntypes >= 50) continue;
            var up = new List<ISymbol>();
            var down = new List<ISymbol>();
            if (s is INamedTypeSymbol t)
            {
                if (t.BaseType != null) up.Add(t.BaseType);
                up.AddRange(t.Interfaces);
                down.AddRange(Derived(t));
            }
            else if (s.ContainingType is { } owner)
            {
                if (s is IMethodSymbol { OverriddenMethod: { } om }) up.Add(om);
                if (s is IPropertySymbol { OverriddenProperty: { } op }) up.Add(op);
                if (s is IEventSymbol { OverriddenEvent: { } oe }) up.Add(oe);
                foreach (var i in owner.AllInterfaces)
                    foreach (var m in i.GetMembers(s.Name))
                        if (owner.FindImplementationForInterfaceMember(m) is { } impl && Key(impl) == Key(s)) up.Add(m);
                foreach (var d in Derived(owner))
                {
                    if (owner.TypeKind == TypeKind.Interface)
                    {
                        foreach (var i in d.AllInterfaces.Where(i => Key(i) == Key(owner)))
                            foreach (var m in i.GetMembers(s.Name).Where(m => Key(m) == Key(s)))
                                if (d.FindImplementationForInterfaceMember(m) is { } impl && SymbolEqualityComparer.Default.Equals(impl.ContainingType.OriginalDefinition, d.OriginalDefinition)) down.Add(impl);
                    }
                    else
                    {
                        foreach (var m in d.GetMembers(s.Name))
                        {
                            for (ISymbol? o = Overridden(m); o != null; o = Overridden(o))
                                if (Key(o) == Key(s)) { down.Add(m); break; }
                        }
                    }
                }
            }
            var upPos = up.Select(x => Declarations(x.OriginalDefinition)).Where(d => d.Count > 0).ToList();
            var downPos = down.Select(x => Declarations(x.OriginalDefinition)).Where(d => d.Count > 0).ToList();
            if (upPos.Count == 0 && downPos.Count == 0) continue;
            var at = Start(s)!;
            outList.Add(new TreeCase(at.Path, at.Line, at.Column, s.Name, false, member, upPos));
            outList.Add(new TreeCase(at.Path, at.Line, at.Column, s.Name, true, member, downPos));
            if (member) nmembers++; else ntypes++;
            if (ntypes >= 50 && nmembers >= 50) break;
        }
        return outList;
    }

    static ISymbol? Overridden(ISymbol m) => m switch
    {
        IMethodSymbol x => x.OverriddenMethod,
        IPropertySymbol x => x.OverriddenProperty,
        IEventSymbol x => x.OverriddenEvent,
        _ => null,
    };

    static bool Inside(string path) =>
        path.StartsWith(root, StringComparison.OrdinalIgnoreCase) && !path.Contains($"{Path.DirectorySeparatorChar}obj{Path.DirectorySeparatorChar}") && !path.Contains($"{Path.DirectorySeparatorChar}bin{Path.DirectorySeparatorChar}");

    static string Rel(string path) => Path.GetFullPath(path)[root.Length..].Replace('\\', '/');

    /// File .razor o .cshtml da cui nasce un file generato, letto da `#pragma checksum`. Dall'SDK .NET 11 i membri dei
    /// blocchi `@code` stanno in un file `<Nome>_razor.decl.g.cs` senza `#pragma checksum`: lì vale il primo `#line`
    /// che non porta a `_Imports.razor` o `_ViewImports.cshtml`.
    static string? RazorPath(SyntaxTree tree)
    {
        if (!tree.FilePath.Contains("RazorSourceGenerator") && !tree.FilePath.EndsWith(".g.cs")) return null;
        foreach (var line in tree.GetText().Lines.Take(12))
        {
            var s = line.ToString();
            if (!s.StartsWith("#pragma checksum \"")) continue;
            var path = s.Split('"')[1];
            return Inside(path) ? path : null;
        }
        if (!tree.FilePath.EndsWith(".decl.g.cs")) return null;
        foreach (var line in tree.GetText().Lines)
        {
            var s = line.ToString();
            if (!s.StartsWith("#line (") || s.Split('"') is not [_, var path, ..]) continue;
            var name = Path.GetFileName(path);
            if (name.Equals("_Imports.razor", StringComparison.OrdinalIgnoreCase) || name.Equals("_ViewImports.cshtml", StringComparison.OrdinalIgnoreCase)) continue;
            return Inside(path) ? path : null;
        }
        return null;
    }

    /// Posizione con riga e colonna da 1 (colonna in caratteri UTF-16), riportata al file .razor se generata.
    static Pos? Place(SyntaxTree tree, Microsoft.CodeAnalysis.Text.TextSpan span, bool generated)
    {
        var mapped = tree.GetMappedLineSpan(span);
        if (generated && !mapped.HasMappedPath) return null;
        var path = generated ? mapped.Path : tree.FilePath;
        if (!Inside(path)) return null;
        var p = generated ? mapped.StartLinePosition : tree.GetLineSpan(span).StartLinePosition;
        return new Pos(Rel(path), p.Line + 1, p.Character + 1);
    }

    static readonly Dictionary<string, string[]> lines = new();

    /// Controllo: nel file la posizione deve contenere davvero il nome.
    static bool TextAt(Pos at, string name)
    {
        if (!lines.TryGetValue(at.Path, out var l))
        {
            l = File.ReadAllText(root + at.Path).Replace("\r\n", "\n").Split('\n');
            lines[at.Path] = l;
        }
        if (at.Line > l.Length) return false;
        var line = l[at.Line - 1];
        var col = at.Column - 1;
        if (col < line.Length && line[col] == '@') col++;
        return col + name.Length <= line.Length && line.Substring(col, name.Length) == name;
    }

    /// Nei file Razor la colonna mappata con `#line` a volte non cade sul nome: si prende il nome intero più vicino
    /// sulla stessa riga.
    static Pos? Nearest(Pos at, string name)
    {
        if (!lines.TryGetValue(at.Path, out var l) || at.Line > l.Length) return null;
        var line = l[at.Line - 1];
        Pos? best = null;
        for (int i = line.IndexOf(name, StringComparison.Ordinal); i >= 0; i = line.IndexOf(name, i + 1, StringComparison.Ordinal))
        {
            bool start = i == 0 || !(char.IsLetterOrDigit(line[i - 1]) || line[i - 1] == '_');
            bool end = i + name.Length == line.Length || !(char.IsLetterOrDigit(line[i + name.Length]) || line[i + name.Length] == '_');
            if (start && end && (best == null || Math.Abs(i + 1 - at.Column) < Math.Abs(best.Column - at.Column))) best = at with { Column = i + 1 };
        }
        return best;
    }

    static ISymbol? Resolve(SemanticModel model, SimpleNameSyntax node)
    {
        var info = model.GetSymbolInfo(node);
        var s = info.Symbol ?? (info.CandidateSymbols.Length == 1 ? info.CandidateSymbols[0] : null);
        // `new Tipo(...)`: il costruttore, se è scritto (REQ-556).
        SyntaxNode top = node;
        while (top.Parent is QualifiedNameSyntax q && q.Right == top) top = q;
        if (top.Parent is ObjectCreationExpressionSyntax oc && oc.Type == top && model.GetSymbolInfo(oc).Symbol is IMethodSymbol ctor && !ctor.IsImplicitlyDeclared)
            s = ctor;
        if (top.Parent is AttributeSyntax && s is IMethodSymbol { MethodKind: MethodKind.Constructor } ac) s = ac.ContainingType;
        if (s is IAliasSymbol alias) s = alias.Target;
        // I nomi degli elementi di tupla, come `(int Totale, string Nome)`, non sono dichiarazioni per l'SRS (REQ-524):
        // non diventano casi né per le dichiarazioni né per gli utilizzi.
        if (s is IFieldSymbol { ContainingType.IsTupleType: true }) return null;
        if (s is IMethodSymbol m)
        {
            if (m.ReducedFrom != null) m = m.ReducedFrom;
            if (m.MethodKind == MethodKind.Constructor && m.IsImplicitlyDeclared) return m.ContainingType.OriginalDefinition;
            s = m;
        }
        if (s == null || s is INamespaceSymbol || s is IDiscardSymbol || s is ILabelSymbol) return null;
        return s.OriginalDefinition;
    }

    static List<Pos> Declarations(ISymbol s)
    {
        var out_ = new List<Pos>();
        if (s is IMethodSymbol { PartialImplementationPart: { } impl }) out_.AddRange(Declarations(impl));
        foreach (var loc in s.Locations.Where(l => l.IsInSource))
        {
            var tree = loc.SourceTree!;
            var razor = RazorPath(tree);
            if (razor != null)
            {
                // La classe di un componente: il file .razor, alla prima riga (REQ-546).
                var mapped = loc.GetMappedLineSpan();
                if (s is INamedTypeSymbol && (!mapped.HasMappedPath || !Inside(mapped.Path))) { out_.Add(new Pos(Rel(razor), 1, 1)); continue; }
                if (!mapped.HasMappedPath || !Inside(mapped.Path)) continue;
                out_.Add(new Pos(Rel(mapped.Path), mapped.StartLinePosition.Line + 1, mapped.StartLinePosition.Character + 1));
            }
            else if (Inside(tree.FilePath))
            {
                var p = loc.GetLineSpan().StartLinePosition;
                out_.Add(new Pos(Rel(tree.FilePath), p.Line + 1, p.Character + 1));
            }
        }
        return out_.Distinct().ToList();
    }
}
