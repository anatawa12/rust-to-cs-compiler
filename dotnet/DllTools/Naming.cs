using System.Reflection.Metadata;

// The crate and the modules of a type, by the transpiler's names (`crt_Core`, `mod_Option`). For a DLL
// that PostProcess renamed, the old names come from <dll>.names.tsv next to it (Load).
static class Naming
{
    static Dictionary<string, string> _oldTypeNames = [];

    public static void Load(string dllPath)
    {
        var names = Path.ChangeExtension(dllPath, ".names.tsv");
        if (!File.Exists(names)) return;
        _oldTypeNames = File.ReadLines(names)
            .Select(line => line.Split('\t'))
            .Where(parts => parts is ["type", _, _])
            .ToDictionary(parts => parts[1], parts => parts[2]);
        Console.Error.WriteLine($"(the old names of {_oldTypeNames.Count} types from {Path.GetFileName(names)})");
    }

    // the namespace and the names from the top-level type to the type itself, as the transpiler named them
    static (string Namespace, string[] Names) OldNames(MetadataReader md, TypeDefinitionHandle handle)
    {
        var names = new List<string>();
        var type = md.GetTypeDefinition(handle);
        while (true)
        {
            names.Insert(0, md.GetString(type.Name));
            var declaring = type.GetDeclaringType();
            if (declaring.IsNil) break;
            type = md.GetTypeDefinition(declaring);
        }
        var ns = md.GetString(type.Namespace);
        var fullName = (ns == "" ? "" : ns + ".") + string.Join("/", names);
        if (!_oldTypeNames.TryGetValue(fullName, out var old)) return (ns, names.ToArray());
        var parts = old.Split('/');
        var dot = parts[0].LastIndexOf('.');
        parts[0] = parts[0][(dot + 1)..];
        return (dot < 0 ? "" : old[..dot], parts);
    }

    public static string CrateOf(MetadataReader md, TypeDefinitionHandle handle)
    {
        var (ns, names) = OldNames(md, handle);
        // the classes of the extension methods (`crt_SerdeJson_mod_Map_s_Map_Ext`) count for their crates
        if (names[0].StartsWith("crt_")) return names[0][4..].Split("_mod_")[0].Split("_s_")[0];
        if (ns == "VrcGetVpm") return "VrcGetVpm (hand-written types)";
        if (ns.StartsWith("r2CsRuntime")) return "r2CsRuntime (hand-written)";
        return ns == "" ? "<global>" : ns;
    }

    // `Crate.module.module`, down to the depth; null for a type that is not in a crate
    public static string? ModuleOf(MetadataReader md, TypeDefinitionHandle handle, int depth)
    {
        var (_, names) = OldNames(md, handle);
        if (!names[0].StartsWith("crt_") || names[0].EndsWith("_Ext")) return null;
        var modules = names.Skip(1).TakeWhile(n => n.StartsWith("mod_")).Select(n => n[4..]).Take(depth);
        return string.Join(".", modules.Prepend(names[0][4..]));
    }
}
