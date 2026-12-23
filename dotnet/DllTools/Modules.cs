using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;

// The IL bytes and methods per module (the mod_* classes a type is nested in) of the crates, down to
// the given depth; the types of a module that are not modules count for it.
static class Modules
{
    public static void Run(string path, string? crate, int depth)
    {
        using var pe = new PEReader(File.OpenRead(path));
        var md = pe.GetMetadataReader();
        var stats = new Dictionary<string, (long IL, int Methods, int Types)>();
        foreach (var handle in md.TypeDefinitions)
        {
            var chain = new List<string>();
            for (var type = md.GetTypeDefinition(handle);;)
            {
                chain.Add(md.GetString(type.Name));
                var declaring = type.GetDeclaringType();
                if (declaring.IsNil) break;
                type = md.GetTypeDefinition(declaring);
            }
            chain.Reverse();
            if (!chain[0].StartsWith("crt_") || crate != null && chain[0] != crate) continue;
            var key = string.Join(".", chain.Take(1).Concat(chain.Skip(1).TakeWhile(n => n.StartsWith("mod_")).Take(depth)));
            var (il, methods, types) = stats.GetValueOrDefault(key);
            foreach (var methodHandle in md.GetTypeDefinition(handle).GetMethods())
            {
                var method = md.GetMethodDefinition(methodHandle);
                methods++;
                if (method.RelativeVirtualAddress != 0) il += pe.GetMethodBody(method.RelativeVirtualAddress).Size;
            }
            stats[key] = (il, methods, types + 1);
        }
        Console.WriteLine($"{"module",-72}{"types",7}{"methods",9}{"IL",11}");
        foreach (var (key, (il, methods, types)) in stats.OrderByDescending(kv => kv.Value.IL))
            Console.WriteLine($"{key,-72}{types,7:N0}{methods,9:N0}{il,11:N0}");
    }
}
