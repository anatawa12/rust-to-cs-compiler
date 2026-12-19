using Mono.Cecil;

// Usage: PostProcess <assembly> [--keep-public <namespace>]...
//
// --keep-public: make every public top-level type internal except the ones in the given namespaces.
//   The runtime and the transpiled code are public so that the test projects can use them, but in VPAI's
//   single DLL they must not be visible to (or clash with) other assemblies in a Unity project.
//   Member visibility is kept, so reflection on public members still works.

var path = args.FirstOrDefault() ?? throw new ArgumentException("no assembly given");
var keepPublic = new List<string>();
for (var i = 1; i < args.Length; i++)
{
    switch (args[i])
    {
        case "--keep-public" when i + 1 < args.Length:
            keepPublic.Add(args[++i]);
            break;
        default:
            throw new ArgumentException($"unknown argument: {args[i]}");
    }
}

var hasSymbols = File.Exists(Path.ChangeExtension(path, ".pdb"));
using (var assembly = AssemblyDefinition.ReadAssembly(path, new ReaderParameters { ReadWrite = true, ReadSymbols = hasSymbols }))
{
    if (keepPublic.Count != 0)
    {
        var internalized = 0;
        foreach (var type in assembly.MainModule.Types)
        {
            if (!type.IsPublic || keepPublic.Contains(type.Namespace)) continue;
            type.IsPublic = false;
            internalized++;
        }
        Console.WriteLine($"PostProcess: {internalized} public types made internal in {Path.GetFileName(path)}");
    }

    assembly.Write(new WriterParameters { WriteSymbols = hasSymbols });
}
