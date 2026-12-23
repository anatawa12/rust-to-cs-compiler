using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;

// The IL bytes and methods per module (see Naming) of the crates, down to the given depth; the types
// of a module that are not modules count for it.
static class Modules
{
    public static void Run(string path, string? crate, int depth)
    {
        using var pe = new PEReader(File.OpenRead(path));
        var md = pe.GetMetadataReader();
        var stats = new Dictionary<string, (long IL, int Methods, int Types)>();
        foreach (var handle in md.TypeDefinitions)
        {
            if (Naming.ModuleOf(md, handle, depth) is not { } key || crate != null && !key.StartsWith(crate + ".") && key != crate) continue;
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
