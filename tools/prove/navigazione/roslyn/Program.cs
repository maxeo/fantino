// Risposte giuste per la prova della navigazione (REQ-581): apre una soluzione con Roslyn, compresi i file generati dai
// componenti Razor (riportati ai file .razor con le direttive #line), sceglie a caso con un seme fisso gli usi di nomi
// dichiarati nel progetto e scrive per ognuno dove il compilatore trova la dichiarazione.
// Uso: dotnet run -c Release -- <soluzione o progetto> <radice> <casi.json> [casi=500] [razor=100] [seme=5]
using System.Text.Json;
using Microsoft.Build.Locator;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.MSBuild;

MSBuildLocator.RegisterDefaults();
await Prova.Run(args);

record Pos(string Path, int Line, int Column);
record Case(string Path, int Line, int Column, string Name, bool Razor, List<Pos> Expected);

static class Prova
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
                var model = comp.GetSemanticModel(tree);
                var text = tree.GetText();
                foreach (var node in tree.GetRoot().DescendantNodes().OfType<SimpleNameSyntax>())
                {
                    var name = node.Identifier.ValueText;
                    if (name is "var" or "nameof" or "dynamic" or "_" or "value" or "unmanaged" or "notnull") continue;
                    var at = Place(tree, node.Identifier.Span, razor != null);
                    if (at == null || !TextAt(at, name)) continue;
                    var symbol = Resolve(model, node);
                    if (symbol == null) continue;
                    var decls = Declarations(symbol);
                    if (decls.Count == 0 || decls.Contains(at)) continue;
                    all.TryAdd((at.Path, at.Line, at.Column), new Case(at.Path, at.Line, at.Column, name, razor != null, decls));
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
        await File.WriteAllTextAsync(output, JsonSerializer.Serialize(chosen, new JsonSerializerOptions { WriteIndented = true, PropertyNamingPolicy = JsonNamingPolicy.CamelCase }));
    }

    static bool Inside(string path) =>
        path.StartsWith(root, StringComparison.OrdinalIgnoreCase) && !path.Contains($"{Path.DirectorySeparatorChar}obj{Path.DirectorySeparatorChar}") && !path.Contains($"{Path.DirectorySeparatorChar}bin{Path.DirectorySeparatorChar}");

    static string Rel(string path) => Path.GetFullPath(path)[root.Length..].Replace('\\', '/');

    /// File .razor o .cshtml da cui nasce un file generato, letto da `#pragma checksum`.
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
