using Mono.Cecil;

namespace PostProcess;

// Shortens the names of the types and members outside the given namespaces (VPAI's entry points),
// keeping the names that show in a stack trace readable:
// - types: the transpiler's prefixes (crt_, mod_, s_, v_, t_, d_, e_) go; a block of a function body
//   (`block_1_0_..`) is `b<n>`; a witness `Impl_<qualified trait>_for_<Self>` is `<Trait>_for_<Self>`,
//   with the trait from the interface it implements; the state machine of an async method
//   (`<m_F>d__3`) is the name of the method (`F`, the same string as the method's). A name taken in
//   its scope gets a number.
// - methods: the `m_` prefix goes, in every type (so that the interfaces and their implementations
//   still match by name), unless a method of the module or outside (MoveNext, ...) already has the
//   name without it: decided per name for the whole module, as an implicit implementation matches by
//   name, and `m_MoveNext` must not become `IEnumerator.MoveNext`. An explicit implementation (`Ns.t_Trait<..>.m_F`) is the bare name, with a
//   number if taken. The names of the methods outside (ToString, MoveNext, ...) have no prefix.
// - fields and generic parameters: short ids per type or method (a, b, ...). Fields of enums
//   (Enum.ToString uses them) and `value__` keep their names.
// - parameters: no name, so that most need no Param row.
// - lambdas and local functions (`<m_F>b__3_0`, `<m_F>g__G|3_0`): the name of the method they are in
//   (`F`, `F_G`), with a number if taken in the type.
// The other compiler-generated names (`<>c`, `<>c__DisplayClass3_0`, the same in many types) are kept.
//
// With flattenModules, the classes of the modules then stop nesting: a type in a module is a top-level
// type whose namespace is the path of the module (`VrcGetVpm.UnityProject`), which needs no NestedClass
// row, and a module class without members goes. The names in a stack trace read the same. A module
// with members stays a class, whose full name is also a namespace: C# cannot say that, IL can.
//
// The old names of the types, methods and fields are written to a tab-separated file (namesPath):
// `type <new full name> <old full name>`, `method <new type>::<new name> <old name>`, and the same for
// fields; for reading stack traces, and for DllTools to count by crate and module.
//
// The #Strings heap of VPAI's DLL is then under 64 KiB, which makes every index into it 2 bytes
// instead of 4 in all the metadata tables.
sealed class Rename(IReadOnlyCollection<string> keepNamespaces, string namesPath, bool flattenModules) : IPass
{
    public string Name => "rename";

    static readonly string[] TypePrefixes = ["crt_", "mod_", "s_", "v_", "t_", "d_", "e_"];

    public string Run(ModuleDefinition module)
    {
        var types = module.GetTypes().ToList();
        var oldTypeNames = types.ToDictionary(t => t, t => t.FullName);
        var renamedMembers = new List<(IMemberDefinition Member, string OldName)>();
        bool Kept(TypeDefinition type)
        {
            while (type.DeclaringType != null) type = type.DeclaringType;
            return type.Name == "<Module>" || keepNamespaces.Contains(type.Namespace);
        }

        var reserved = ReservedMethodNames(module, types);
        // the new names of all the types first: a witness takes its name from the old name of its interface
        var typeNames = new Dictionary<TypeDefinition, string>();
        foreach (var scope in types.Where(t => !Kept(t)).GroupBy(t => t.DeclaringType is { } d ? d.FullName : "ns:" + t.Namespace))
        {
            var taken = new HashSet<string>();
            var blocks = 0;
            // the names that stay in the scope first
            var renamed = new List<(TypeDefinition Type, string Name)>();
            foreach (var type in scope)
            {
                var name = TypeName(type, reserved, ref blocks);
                if (name == type.Name) taken.Add(name);
                else renamed.Add((type, name));
            }
            foreach (var (type, name) in renamed) typeNames[type] = Unique(name, taken);
        }

        // a reference to a member of this module through a generic instance (`Result<T, E>.m_Map`) has
        // its own name: resolved before the renaming, renamed after
        var references = References(module, types);

        int types_ = 0, methods = 0, fields = 0, generics = 0, parameters = 0;
        foreach (var type in types)
        {
            var kept = Kept(type);
            var methodNames = new HashSet<string>(type.Methods.Select(m => m.Name));
            foreach (var method in type.Methods)
            {
                var name = kept ? MethodName(method, reserved) : MethodName(method, reserved) ?? CompilerMethodName(method.Name, reserved);
                if (name == null) continue;
                // an explicit implementation is called through its .override, and a lambda through
                // ldftn: any unique name does
                if (method.HasOverrides && method.Name.Contains('.') || method.Name.StartsWith('<')) name = Unique(name, methodNames);
                renamedMembers.Add((method, method.Name));
                method.Name = name;
                methodNames.Add(name);
                methods++;
            }
            if (kept) continue;

            if (!type.IsEnum)
            {
                var id = 0;
                foreach (var field in type.Fields)
                {
                    if (field.IsRuntimeSpecialName) continue;
                    renamedMembers.Add((field, field.Name));
                    field.Name = ShortId(id++);
                    fields++;
                }
            }
            generics += ShortIds(type);
            foreach (var method in type.Methods)
            {
                generics += ShortIds(method);
                foreach (var parameter in method.Parameters)
                {
                    if (parameter.Name.Length == 0) continue;
                    parameter.Name = "";
                    parameters++;
                }
            }
        }
        foreach (var (type, name) in typeNames)
        {
            type.Name = name;
            types_++;
        }

        foreach (var (reference, definition) in references) reference.Name = definition.Name;

        var removed = new HashSet<TypeDefinition>();
        var flattened = flattenModules ? FlattenModules(module, types.Where(t => !Kept(t)).ToList(), oldTypeNames, removed) : 0;
        foreach (var type in removed) oldTypeNames.Remove(type);
        types.RemoveAll(removed.Contains);

        CheckDuplicates(types);
        WriteNames(oldTypeNames, renamedMembers);
        return $"{types_} types, {methods} methods, {fields} fields, {generics} generic parameters and {parameters} parameters renamed, {flattened} types moved out of modules, {removed.Count} empty modules removed";
    }

    // `types` lists the declaring types before the nested ones
    static int FlattenModules(ModuleDefinition module, List<TypeDefinition> types, Dictionary<TypeDefinition, string> oldTypeNames, HashSet<TypeDefinition> removed)
    {
        bool IsModule(TypeDefinition type)
        {
            var old = oldTypeNames[type];
            var name = old[(old.LastIndexOfAny(['.', '/']) + 1)..];
            return type is { IsAbstract: true, IsSealed: true, HasGenericParameters: false }
                && (name.StartsWith("crt_") || name.StartsWith("mod_"));
        }

        var namespaces = new Dictionary<TypeDefinition, string>(); // the namespace that a module becomes
        var moves = new List<(TypeDefinition Type, string Namespace)>();
        foreach (var type in types.Where(t => t.DeclaringType == null && IsModule(t)))
            namespaces[type] = type.Namespace.Length == 0 ? type.Name : $"{type.Namespace}.{type.Name}";
        foreach (var type in types)
        {
            if (type.DeclaringType is not { } parent || !namespaces.TryGetValue(parent, out var ns)) continue;
            moves.Add((type, ns));
            if (IsModule(type)) namespaces[type] = $"{ns}.{type.Name}";
        }

        // the nested types saw the private members of the module
        foreach (var type in namespaces.Keys)
        {
            foreach (var method in type.Methods)
                if (method.IsPrivate && !method.IsConstructor) method.IsAssembly = true;
            foreach (var field in type.Fields)
                if (field.IsPrivate) field.IsAssembly = true;
        }
        foreach (var (type, ns) in moves)
        {
            type.DeclaringType.NestedTypes.Remove(type);
            type.Attributes = type.Attributes & ~TypeAttributes.VisibilityMask;
            type.Namespace = ns;
            module.Types.Add(type);
        }
        foreach (var type in namespaces.Keys)
        {
            if (type.HasMethods || type.HasFields || type.HasNestedTypes || type.HasProperties || type.HasEvents
                || type.HasInterfaces || type.HasCustomAttributes) continue;
            module.Types.Remove(type);
            removed.Add(type);
        }

        var names = new HashSet<string>();
        foreach (var type in module.Types)
            if (!names.Add(type.FullName)) throw new InvalidOperationException($"rename: two types {type.FullName}");
        return moves.Count;
    }

    static List<(MemberReference, IMemberDefinition)> References(ModuleDefinition module, List<TypeDefinition> types)
    {
        var references = new List<(MemberReference, IMemberDefinition)>();
        var seen = new HashSet<MemberReference>();
        void Add(MemberReference reference)
        {
            if (reference is GenericInstanceMethod instance) reference = instance.ElementMethod;
            if (reference is IMemberDefinition || !seen.Add(reference)) return;
            var declaring = reference.DeclaringType?.GetElementType();
            if (declaring is not TypeDefinition && declaring?.Scope != module) return;
            IMemberDefinition? definition = reference switch
            {
                MethodReference method => method.Resolve(),
                FieldReference field => field.Resolve(),
                _ => null,
            };
            if (definition != null) references.Add((reference, definition));
        }
        foreach (var type in types)
        {
            foreach (var method in type.Methods)
            {
                foreach (var overridden in method.Overrides) Add(overridden);
                if (!method.HasBody) continue;
                foreach (var instruction in method.Body.Instructions)
                    if (instruction.Operand is MemberReference reference and (MethodReference or FieldReference)) Add(reference);
            }
        }
        return references;
    }

    void WriteNames(Dictionary<TypeDefinition, string> oldTypeNames, List<(IMemberDefinition Member, string OldName)> members)
    {
        var lines = new List<string>();
        foreach (var (type, old) in oldTypeNames)
            if (type.FullName != old) lines.Add($"type\t{type.FullName}\t{old}");
        foreach (var (member, old) in members)
            lines.Add($"{(member is MethodDefinition ? "method" : "field")}\t{member.DeclaringType.FullName}::{member.Name}\t{old}");
        lines.Sort(StringComparer.Ordinal);
        File.WriteAllLines(namesPath, lines);
    }

    internal static string TypeName(TypeDefinition type, HashSet<string> reserved, ref int blocks)
    {
        var name = type.Name;
        var tick = name.IndexOf('`');
        // a type that Monomorphize made non-generic keeps the arity in its name until here
        var arity = tick < 0 || !type.HasGenericParameters ? "" : name[tick..];
        var bare = tick < 0 ? name : name[..tick];
        if (arity.Length == 0) name = bare;
        if (name.StartsWith('<'))
        {
            // the state machine of an async method
            var close = bare.IndexOf('>');
            return close > 1 && bare[(close + 1)..].StartsWith("d__") ? BareMethodName(bare[1..close], reserved) + arity : name;
        }
        if (bare.StartsWith("block_")) return $"b{blocks++}{arity}";
        if (bare.StartsWith("Impl_"))
        {
            var self = bare.LastIndexOf("_for_", StringComparison.Ordinal);
            var trait = type.Interfaces.Select(i => i.InterfaceType.GetElementType().Name).FirstOrDefault(n => n.StartsWith("t_"));
            if (self < 0 || trait == null) return name;
            var traitTick = trait.IndexOf('`');
            trait = traitTick < 0 ? trait[2..] : trait[2..traitTick];
            return $"{trait}{bare[self..]}{arity}";
        }
        foreach (var prefix in TypePrefixes)
        {
            if (bare.StartsWith(prefix) && bare.Length > prefix.Length) return bare[prefix.Length..].Replace("_mod_", "_").Replace("_s_", "_") + arity;
        }
        return name;
    }

    // null to keep the name
    static string? MethodName(MethodDefinition method, HashSet<string> reserved)
    {
        var name = method.Name;
        // private: does not implement anything by name
        if (method.HasOverrides && name.Contains('.'))
        {
            var last = name[(name.LastIndexOf('.') + 1)..];
            return last.StartsWith("m_") ? last[2..] : last;
        }
        if (!name.StartsWith("m_") || name.Length <= 2 || method.IsRuntimeSpecialName) return null;
        return reserved.Contains(name[2..]) ? null : name[2..];
    }

    // a method of the transpiled code without `m_`, unless reserved; `.ctor` and `.cctor` without the dot
    static string BareMethodName(string name, HashSet<string> reserved)
    {
        if (name.StartsWith('.')) return name[1..];
        return name.StartsWith("m_") && name.Length > 2 && !reserved.Contains(name[2..]) ? name[2..] : name;
    }

    // `<m_F>b__3_0` (a lambda) is `F`, `<m_F>g__G|3_0` (a local function) `F_G`; null to keep the name
    static string? CompilerMethodName(string name, HashSet<string> reserved)
    {
        if (!name.StartsWith('<')) return null;
        var close = name.IndexOf('>');
        if (close <= 1) return null;
        var outer = BareMethodName(name[1..close], reserved);
        var rest = name[(close + 1)..];
        if (rest.StartsWith("b__")) return outer;
        if (rest.StartsWith("g__"))
        {
            var bar = rest.IndexOf('|');
            return bar > 3 ? $"{outer}_{rest[3..bar]}" : null;
        }
        return null;
    }

    // the names of the methods that are not `m_` ones: of the module, the ones it calls outside, and
    // those of the supertypes outside
    static HashSet<string> ReservedMethodNames(ModuleDefinition module, List<TypeDefinition> types)
    {
        var names = new HashSet<string>();
        foreach (var type in types)
            foreach (var method in type.Methods)
                if (!method.Name.StartsWith("m_")) names.Add(method.Name);
        // The references the code holds, not `module.GetMemberReferences()`: that reads the ones of
        // the file again, and reading a signature adds the generic parameters it names back to a
        // type or method that Monomorphize made non-generic.
        foreach (var type in types)
        foreach (var method in type.Methods)
        {
            foreach (var overridden in method.Overrides) names.Add(overridden.Name);
            if (!method.HasBody) continue;
            foreach (var instruction in method.Body.Instructions)
                if (instruction.Operand is MemberReference reference and (MethodReference or FieldReference) and not IMemberDefinition) names.Add(reference.Name);
        }
        var visited = new HashSet<string>();
        void Outside(TypeReference? reference)
        {
            if (reference == null || reference.Module == module && reference.Scope == module || !visited.Add(reference.GetElementType().FullName)) return;
            TypeDefinition? definition;
            try { definition = reference.Resolve(); }
            catch (AssemblyResolutionException) { return; } // its methods are among the references, if called
            if (definition == null || definition.Module == module) return;
            foreach (var method in definition.Methods) names.Add(method.Name);
            Outside(definition.BaseType);
            foreach (var iface in definition.Interfaces) Outside(iface.InterfaceType);
        }
        foreach (var type in types)
        {
            Outside(type.BaseType);
            foreach (var iface in type.Interfaces) Outside(iface.InterfaceType);
        }
        return names;
    }

    static int ShortIds(IGenericParameterProvider provider)
    {
        if (!provider.HasGenericParameters) return 0;
        for (var i = 0; i < provider.GenericParameters.Count; i++) provider.GenericParameters[i].Name = ShortId(i);
        return provider.GenericParameters.Count;
    }

    static string Unique(string name, HashSet<string> taken)
    {
        var tick = name.IndexOf('`');
        var (bare, arity) = tick < 0 ? (name, "") : (name[..tick], name[tick..]);
        var unique = name;
        for (var i = 2; !taken.Add(unique); i++) unique = $"{bare}{i}{arity}";
        return unique;
    }

    // a, b, ..., z, ba, bb, ...
    static string ShortId(int index)
    {
        var id = "";
        do
        {
            id = (char)('a' + index % 26) + id;
            index /= 26;
        } while (index != 0);
        return id;
    }

    // Two methods with the same name and signature in a type (a name that loses its `m_` prefix and
    // meets one without it) would be ambiguous: stop the build instead.
    static void CheckDuplicates(IEnumerable<TypeDefinition> types)
    {
        foreach (var type in types)
        {
            var seen = new HashSet<string>();
            foreach (var method in type.Methods)
            {
                // the generic arity is part of the signature (FullName does not show it)
                if (!seen.Add($"{method.FullName}`{method.GenericParameters.Count}"))
                    throw new InvalidOperationException($"rename: two methods {method.FullName} in {type.FullName}");
            }
        }
    }
}
