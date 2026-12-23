using Mono.Cecil;

namespace PostProcess;

// The names of the methods of the types outside the module in the hierarchy of a type: a virtual
// method of the type with one of these names may be called through a slot outside (by the runtime
// or the BCL: object.ToString, IEnumerator.MoveNext, IAsyncStateMachine.MoveNext, ...).
sealed class ExternalSlots(ModuleDefinition module)
{
    // null if a type in the hierarchy cannot be resolved
    readonly Dictionary<TypeDefinition, HashSet<string>?> _externalNames = [];

    // the types whose hierarchy could not be resolved
    public int Unresolved => _externalNames.Values.Count(names => names == null);

    // the name of an explicit implementation (`System.IDisposable.Dispose`) is the part after the last dot
    public static string SlotName(string name)
    {
        var dot = name.LastIndexOf('.');
        return dot <= 0 ? name : name[(dot + 1)..];
    }

    public HashSet<string>? Names(TypeDefinition type)
    {
        if (_externalNames.TryGetValue(type, out var cached)) return cached;
        var names = new HashSet<string>();
        _externalNames[type] = names; // a cycle cannot happen in a valid hierarchy, but do not loop on one
        var ok = true;

        void Supertype(TypeReference? reference)
        {
            if (reference == null || !ok) return;
            TypeDefinition? definition;
            try { definition = reference.Resolve(); }
            catch (AssemblyResolutionException) { definition = null; }
            if (definition == null)
            {
                ok = false;
                return;
            }
            if (definition.Module == module)
            {
                if (Names(definition) is { } inner) names.UnionWith(inner);
                else ok = false;
                return;
            }
            // outside: all the methods of it and its supertypes
            for (var external = definition; external != null && ok;)
            {
                foreach (var method in external.Methods) names.Add(SlotName(method.Name));
                foreach (var iface in external.Interfaces) Supertype(iface.InterfaceType);
                try { external = external.BaseType?.Resolve(); }
                catch (AssemblyResolutionException) { ok = false; }
            }
        }

        Supertype(type.BaseType);
        foreach (var iface in type.Interfaces) Supertype(iface.InterfaceType);
        return _externalNames[type] = ok ? names : null;
    }
}
