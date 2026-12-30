using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Replaces the bodies of the methods that no instantiation reached by `ldnull; throw`, and drops the
// constraints of their generic parameters (static constructors are removed instead). TreeShake, which runs after this, then removes the methods
// and types that only these bodies used; the stubs that implement a kept interface method or override
// a kept base method stay (a type must implement every method of the interfaces it declares).
//
// TreeShake keeps the method of every witness struct that fills a reached interface method, but a
// witness reaches only the call sites it is a type argument of: the `Visitor` of a struct that is
// read only from JSON is called with `visit_map` and `visit_seq`, though serde-value's deserializer
// calls the other `visit_*` of the visitors it is given. So this follows the generic instantiations
// from the roots (the methods of the types in the given namespaces, the module type, and the members
// with an attribute of Unity), with the generic arguments substituted:
// - a call (`call`, `newobj`, `ldftn`) reaches the instantiation of the callee;
// - `constrained. T callvirt M` with T of this module reaches the method of T that implements M
//   (`default(W).m_F(..)`); with T a generic parameter (of a generic root), M is called through its
//   slot;
// - any other `callvirt` (and `ldvirtftn`) calls M through its slot: the implementations of M in the
//   types created so far and later;
// - a type is created when an instruction or a local names it (`newobj`, `initobj`, `box`, `newarr`,
//   a generic argument, ..), with its fields and generic arguments; its static constructor, and its
//   virtual methods that the runtime or the BCL may call (see ExternalSlots, and the methods with the
//   name of a method outside that this module calls virtually) are reached.
//
// The implementations are found by name (and the numbers of parameters and generic parameters), in
// the type and its base types, so overloads are all kept. Nothing is changed when an instantiation
// nests deeper than MaxDepth.
//
// The constraints are dropped (but on the methods that may be overridden) because an implementation may have weaker constraints than the
// method it implements (ECMA-335 II.9.9; CoreCLR rejects stronger ones, Mono checks neither). C#
// cannot write this: an implementation repeats the constraints of the interface method.
sealed class StubUnreached(IReadOnlyCollection<string> rootNamespaces) : IPass
{
    public string Name => "stub-unreached";

    const int MaxDepth = 16;

    ModuleDefinition _module = null!;
    ExternalSlots _external = null!;

    readonly HashSet<string> _instantiations = [];
    readonly Queue<(MethodDefinition Method, IList<TypeReference> TypeArguments, IList<TypeReference> MethodArguments)> _queue = new();
    readonly HashSet<MethodDefinition> _reached = [];

    readonly List<TypeReference> _created = [];
    readonly HashSet<string> _createdNames = [];

    // methods of this module called through their slot, with the generic arguments of the call
    readonly List<(MethodDefinition Slot, IList<TypeReference> MethodArguments)> _slots = [];
    readonly HashSet<string> _slotNames = [];

    // the names of the methods outside this module that are called virtually
    readonly HashSet<string> _externalCalls = [];

    bool _tooDeep;

    // For Monomorphize: the instantiations of the generic types of this module that the reached
    // code mentions (by the full name of the instance), and the generic arguments the generic
    // methods are reached with. With a generic parameter in them where a root is generic.
    internal readonly Dictionary<TypeDefinition, Dictionary<string, IList<TypeReference>>> TypeInstances = [];
    internal readonly Dictionary<MethodDefinition, Dictionary<string, IList<TypeReference>>> MethodInstances = [];
    internal bool Complete => !_tooDeep && _module != null;
    internal int ReachedCount => _reached.Count;
    internal bool Reached(MethodDefinition method) => _reached.Contains(method);

    void Mention(TypeReference? type)
    {
        switch (type)
        {
            case null or GenericParameter:
                return;
            case GenericInstanceType instance:
            {
                foreach (var argument in instance.GenericArguments) Mention(argument);
                if (Resolve(instance.ElementType) is not { } definition || definition.Module != _module) return;
                if (!TypeInstances.TryGetValue(definition, out var instances)) TypeInstances[definition] = instances = [];
                if (!instances.TryAdd(instance.FullName, instance.GenericArguments) || Depth(instance) > MaxDepth) return;
                var arguments = instance.GenericArguments;
                foreach (var field in definition.Fields) Mention(Substitute(field.FieldType, arguments, None));
                if (definition.BaseType != null) Mention(Substitute(definition.BaseType, arguments, None));
                foreach (var implemented in definition.Interfaces) Mention(Substitute(implemented.InterfaceType, arguments, None));
                return;
            }
            case TypeSpecification specification:
                Mention(specification.ElementType);
                return;
        }
    }

    static readonly IList<TypeReference> None = [];

    // Run again after code was removed (DeadCode) finds the reached methods anew
    void Reset()
    {
        _instantiations.Clear();
        _queue.Clear();
        _reached.Clear();
        _created.Clear();
        _createdNames.Clear();
        _slots.Clear();
        _slotNames.Clear();
        _externalCalls.Clear();
        _equalityTypes.Clear();
        _tooDeep = false;
        TypeInstances.Clear();
        MethodInstances.Clear();
    }

    public string Run(ModuleDefinition module)
    {
        Reset();
        _module = module;
        _external = new ExternalSlots(module);
        foreach (var type in module.GetTypes())
        {
            if (type.Name == "<Module>" || rootNamespaces.Contains(TopLevel(type).Namespace) || HasUnityAttribute(type))
            {
                CreateType(Open(type));
                foreach (var method in type.Methods) Reach(method, OpenArguments(type), OpenArguments(method));
            }
            else
            {
                foreach (var method in type.Methods.Where(HasUnityAttribute)) Reach(method, OpenArguments(type), OpenArguments(method));
            }
        }
        // SyncStateMachines adds calls of it: it stays, and generic (Monomorphize sees that it is used
        // with a type parameter)
        if (SyncStateMachines.FindReady(module) is { } ready) Reach(ready, OpenArguments(ready.DeclaringType), OpenArguments(ready));
        while (_queue.Count != 0 && !_tooDeep)
        {
            var (method, typeArguments, methodArguments) = _queue.Dequeue();
            Process(method, typeArguments, methodArguments);
        }
        if (_tooDeep) return $"nothing changed: an instantiation nests deeper than {MaxDepth}";
        return Stub();
    }

    static TypeDefinition TopLevel(TypeDefinition type)
    {
        while (type.DeclaringType != null) type = type.DeclaringType;
        return type;
    }

    static bool HasUnityAttribute(ICustomAttributeProvider provider) =>
        provider.CustomAttributes.Any(a => a.AttributeType.Scope.Name.StartsWith("UnityE"));

    static IList<TypeReference> OpenArguments(IGenericParameterProvider provider) =>
        provider.HasGenericParameters ? provider.GenericParameters.Cast<TypeReference>().ToList() : None;

    static TypeReference Open(TypeDefinition type)
    {
        if (!type.HasGenericParameters) return type;
        var instance = new GenericInstanceType(type);
        foreach (var parameter in type.GenericParameters) instance.GenericArguments.Add(parameter);
        return instance;
    }

    TypeDefinition? Resolve(TypeReference type)
    {
        if (type is GenericParameter) return null;
        try { return type.Resolve(); }
        catch (AssemblyResolutionException) { return null; }
    }

    MethodDefinition? Resolve(MethodReference method)
    {
        try { return method.Resolve(); }
        catch (AssemblyResolutionException) { return null; }
    }

    static int Depth(TypeReference type) => type switch
    {
        GenericInstanceType instance => 1 + instance.GenericArguments.Select(Depth).DefaultIfEmpty(0).Max(),
        TypeSpecification specification => Depth(specification.ElementType),
        _ => 0,
    };

    static IList<TypeReference> ArgumentsOf(TypeReference type) =>
        type is GenericInstanceType instance ? instance.GenericArguments : None;

    // replaces the generic parameters of the method being processed by its arguments
    internal static TypeReference Substitute(TypeReference type, IList<TypeReference> typeArguments, IList<TypeReference> methodArguments)
    {
        switch (type)
        {
            case GenericParameter parameter:
                var arguments = parameter.Type == GenericParameterType.Type ? typeArguments : methodArguments;
                return parameter.Position < arguments.Count ? arguments[parameter.Position] : type;
            case GenericInstanceType instance:
            {
                var result = new GenericInstanceType(instance.ElementType);
                foreach (var argument in instance.GenericArguments) result.GenericArguments.Add(Substitute(argument, typeArguments, methodArguments));
                return result;
            }
            case ArrayType array: return new ArrayType(Substitute(array.ElementType, typeArguments, methodArguments), array.Rank);
            case ByReferenceType byReference: return new ByReferenceType(Substitute(byReference.ElementType, typeArguments, methodArguments));
            case PointerType pointer: return new PointerType(Substitute(pointer.ElementType, typeArguments, methodArguments));
            case PinnedType pinned: return Substitute(pinned.ElementType, typeArguments, methodArguments);
            case IModifierType modified: return Substitute(modified.ElementType, typeArguments, methodArguments);
            default: return type;
        }
    }

    internal static string Key(IList<TypeReference> types) => string.Join(",", types.Select(t => t.FullName));

    void Reach(MethodDefinition method, IList<TypeReference> typeArguments, IList<TypeReference> methodArguments)
    {
        if (method.Module != _module) return;
        _reached.Add(method);
        if (!method.HasBody) return;
        if (typeArguments.Concat(methodArguments).Select(Depth).DefaultIfEmpty(0).Max() > MaxDepth)
        {
            _tooDeep = true;
            return;
        }
        if (!_instantiations.Add($"{method.FullName}<{Key(typeArguments)}|{Key(methodArguments)}>")) return;
        _queue.Enqueue((method, typeArguments, methodArguments));
        if (method.HasGenericParameters)
        {
            if (!MethodInstances.TryGetValue(method, out var instances)) MethodInstances[method] = instances = [];
            instances.TryAdd(Key(methodArguments), methodArguments);
        }
        if (typeArguments.Count != 0)
        {
            var instance = new GenericInstanceType(method.DeclaringType);
            foreach (var argument in typeArguments) instance.GenericArguments.Add(argument);
            Mention(instance);
        }
    }

    void CreateType(TypeReference type)
    {
        switch (type)
        {
            case GenericParameter:
                return;
            case GenericInstanceType instance:
                foreach (var argument in instance.GenericArguments) CreateType(argument);
                break;
            case TypeSpecification specification:
                CreateType(specification.ElementType);
                return;
        }
        if (Resolve(type) is not { } definition || definition.Module != _module) return;
        if (Depth(type) > MaxDepth)
        {
            _tooDeep = true;
            return;
        }
        if (!_createdNames.Add(type.FullName)) return;
        _created.Add(type);
        var typeArguments = ArgumentsOf(type);
        foreach (var field in definition.Fields) CreateType(Substitute(field.FieldType, typeArguments, None));
        if (definition.Methods.FirstOrDefault(m => m.IsConstructor && m.IsStatic) is { } constructor) Reach(constructor, typeArguments, None);
        var external = _external.Names(definition);
        foreach (var method in definition.Methods.Where(m => m.IsVirtual && !m.IsAbstract))
        {
            var name = ExternalSlots.SlotName(method.Name);
            if (external == null || external.Contains(name) && !IsEqualitySlot(method) || _externalCalls.Contains(name))
                Reach(method, typeArguments, OpenArguments(method));
        }
        if (_equalityTypes.Contains(type.FullName)) ReachEquality(type);
        foreach (var (slot, methodArguments) in _slots.ToList()) ReachImplementations(type, slot, methodArguments);
    }

    // `object.Equals(object)` and `GetHashCode()` of the types of this module are not reached because
    // the BCL may call them: they are reached only where a type is given to the equality of the BCL
    // (EqualityOfArguments), or where this module calls them virtually (`_externalCalls`). The
    // transpiled code compares and hashes with the witnesses, and so do the hand-written methods
    // (they take the witnesses, as `<[T]>::contains`).
    static bool IsEqualitySlot(MethodDefinition method) =>
        method.Name == "Equals" && method.Parameters.Count == 1 && method.Parameters[0].ParameterType.MetadataType == MetadataType.Object
        || method.Name == "GetHashCode" && method.Parameters.Count == 0;

    // the types (by full name) whose equality the BCL may use, with those created later
    readonly HashSet<string> _equalityTypes = [];

    // the generic arguments of the BCL types and methods that compare or hash them: the comparer
    // (`EqualityComparer<T>.Default`), the keys of the hash collections, and the methods that look a
    // value up in a list or a sequence
    void EqualityOfArguments(TypeReference declaringType, MethodDefinition callee, IList<TypeReference> methodArguments)
    {
        var name = declaringType.GetElementType().FullName;
        var typeArguments = ArgumentsOf(declaringType);
        switch (name)
        {
            case "System.Collections.Generic.EqualityComparer`1":
            case "System.Collections.Generic.HashSet`1":
            case "System.Collections.Generic.Dictionary`2":
            case "System.Collections.Concurrent.ConcurrentDictionary`2":
            case "System.Linq.Lookup`2":
                if (typeArguments.Count > 0) EqualityOf(typeArguments[0]);
                return;
            case "System.Collections.Generic.List`1" when callee.Name is "Contains" or "IndexOf" or "LastIndexOf" or "Remove":
                foreach (var argument in typeArguments) EqualityOf(argument);
                return;
            case "System.Array" or "System.Linq.Enumerable" or "System.MemoryExtensions"
                when callee.Name is "IndexOf" or "LastIndexOf" or "Contains" or "Distinct" or "DistinctBy" or "SequenceEqual"
                    or "ToHashSet" or "ToDictionary" or "ToLookup" or "GroupBy" or "GroupJoin" or "Join" or "Except"
                    or "ExceptBy" or "Intersect" or "IntersectBy" or "Union" or "UnionBy" or "CountBy" or "AggregateBy":
                foreach (var argument in methodArguments) EqualityOf(argument);
                return;
            case "System.Object" when callee.Name == "Equals" && callee.IsStatic:
            case "System.Object" when callee.Name == "GetHashCode":
                // `object.Equals(a, b)`: the types are not known
                ExternalCall(callee.Name);
                return;
        }
    }

    // the equality of the type, of its generic arguments (`(A, B)` compares A and B), and of the
    // types created later with its name
    void EqualityOf(TypeReference type)
    {
        foreach (var argument in ArgumentsOf(type)) EqualityOf(argument);
        if (Resolve(type) is not { } definition || definition.Module != _module) return;
        if (!_equalityTypes.Add(type.FullName)) return;
        CreateType(type);
        ReachEquality(type);
    }

    void ReachEquality(TypeReference type)
    {
        for (var current = type; current != null;)
        {
            if (Resolve(current) is not { } definition || definition.Module != _module) break;
            foreach (var method in definition.Methods.Where(m => m.IsVirtual && !m.IsAbstract && IsEqualitySlot(m)))
                Reach(method, ArgumentsOf(current), None);
            current = definition.BaseType == null ? null : Substitute(definition.BaseType, ArgumentsOf(current), None);
        }
    }

    // a slot outside called virtually: the methods with its name in the types created so far and later
    void ExternalCall(string name)
    {
        if (!_externalCalls.Add(name)) return;
        foreach (var type in _created.ToList())
        {
            foreach (var method in Resolve(type)!.Methods.Where(m => m.IsVirtual && !m.IsAbstract && ExternalSlots.SlotName(m.Name) == name))
                Reach(method, ArgumentsOf(type), OpenArguments(method));
        }
    }

    void StaticConstructor(TypeReference type)
    {
        if (Resolve(type) is { } definition && definition.Module == _module
            && definition.Methods.FirstOrDefault(m => m.IsConstructor && m.IsStatic) is { } constructor)
            Reach(constructor, ArgumentsOf(type), None);
    }

    // a method called through its slot reaches its implementations in the types created
    void CallThroughSlot(MethodDefinition slot, IList<TypeReference> methodArguments)
    {
        if (!_slotNames.Add($"{slot.FullName}<{Key(methodArguments)}>")) return;
        _slots.Add((slot, methodArguments));
        foreach (var type in _created.ToList()) ReachImplementations(type, slot, methodArguments);
    }

    void ReachImplementations(TypeReference type, MethodDefinition slot, IList<TypeReference> methodArguments)
    {
        if (Resolve(type) is not { } definition || !Implements(definition, slot.DeclaringType)) return;
        foreach (var (implementation, typeArguments) in Implementations(type, slot, byName: false)) Reach(implementation, typeArguments, methodArguments);
    }

    bool Implements(TypeDefinition type, TypeDefinition slotType)
    {
        for (var current = type; current != null;)
        {
            if (current == slotType) return true;
            if (current.Interfaces.Any(i => Resolve(i.InterfaceType) is { } iface && (iface == slotType || Implements(iface, slotType)))) return true;
            if (current.BaseType == null || Resolve(current.BaseType) is not { } baseType || baseType.Module != _module) return false;
            current = baseType;
        }
        return false;
    }

    // the methods of the type and its base types that may implement the slot: an explicit
    // implementation, or a virtual method with its name and numbers of parameters; with byName, any
    // virtual method with its name (when nothing else was found)
    List<(MethodDefinition, IList<TypeReference>)> Implementations(TypeReference type, MethodDefinition slot, bool byName)
    {
        var found = new List<(MethodDefinition, IList<TypeReference>)>();
        for (var current = type; current != null;)
        {
            if (Resolve(current) is not { } definition || definition.Module != _module) break;
            foreach (var method in definition.Methods)
            {
                if (!method.IsVirtual || method.IsAbstract) continue;
                var matches = method.Overrides.Any(o => o.Name == slot.Name && Resolve(o) == slot)
                    || ExternalSlots.SlotName(method.Name) == slot.Name && (byName
                        || method.Parameters.Count == slot.Parameters.Count && method.GenericParameters.Count == slot.GenericParameters.Count);
                if (matches) found.Add((method, ArgumentsOf(current)));
            }
            current = definition.BaseType == null ? null : Substitute(definition.BaseType, ArgumentsOf(current), None);
        }
        return found.Count == 0 && !byName ? Implementations(type, slot, byName: true) : found;
    }

    void Process(MethodDefinition method, IList<TypeReference> typeArguments, IList<TypeReference> methodArguments)
    {
        TypeReference Sub(TypeReference type) => Substitute(type, typeArguments, methodArguments);

        Mention(Sub(method.ReturnType));
        foreach (var parameter in method.Parameters) Mention(Sub(parameter.ParameterType));
        foreach (var handler in method.Body.ExceptionHandlers) Mention(handler.CatchType == null ? null : Sub(handler.CatchType));
        foreach (var variable in method.Body.Variables)
        {
            Mention(Sub(variable.VariableType));
            CreateType(Sub(variable.VariableType));
        }
        TypeReference? constrained = null;
        foreach (var instruction in method.Body.Instructions)
        {
            if (instruction.OpCode == OpCodes.Constrained)
            {
                constrained = Sub((TypeReference)instruction.Operand);
                Mention(constrained);
                CreateType(constrained);
                continue;
            }
            switch (instruction.Operand)
            {
                case MethodReference callee:
                    Call(instruction.OpCode, callee, constrained, Sub);
                    break;
                case TypeReference type:
                    var substituted = Sub(type);
                    Mention(substituted);
                    CreateType(substituted);
                    StaticConstructor(substituted);
                    break;
                case FieldReference field:
                    var declaringType = Sub(field.DeclaringType);
                    Mention(declaringType);
                    Mention(Substitute(field.FieldType, ArgumentsOf(declaringType), None));
                    StaticConstructor(declaringType);
                    CreateType(Substitute(field.FieldType, ArgumentsOf(declaringType), None));
                    break;
            }
            constrained = null;
        }
    }

    void Call(OpCode opCode, MethodReference callee, TypeReference? constrained, Func<TypeReference, TypeReference> sub)
    {
        var declaringType = sub(callee.DeclaringType);
        IList<TypeReference> methodArguments = callee is GenericInstanceMethod instance ? instance.GenericArguments.Select(sub).ToList() : None;
        foreach (var argument in methodArguments)
        {
            Mention(argument);
            CreateType(argument);
        }
        Mention(declaringType);
        CreateType(declaringType);
        var definition = Resolve(callee);
        var isVirtual = opCode == OpCodes.Callvirt || opCode == OpCodes.Ldvirtftn;
        if (definition == null || definition.Module != _module)
        {
            if (definition != null) EqualityOfArguments(declaringType, definition, methodArguments);
            if (definition == null || !isVirtual || !definition.IsVirtual) return;
            // `EqualityComparer<T>.Equals(T, T)` and `GetHashCode(T)` are not the slots of `object` (they
            // call them, which EqualityOfArguments follows)
            if (declaringType.GetElementType().FullName == "System.Collections.Generic.EqualityComparer`1") return;
            ExternalCall(definition.Name);
            return;
        }
        StaticConstructor(declaringType);
        if (!isVirtual || !definition.IsVirtual)
        {
            Reach(definition, ArgumentsOf(declaringType), methodArguments);
            return;
        }
        if (constrained != null && Resolve(constrained) is { } constrainedType && constrainedType.Module == _module)
        {
            foreach (var (implementation, typeArguments) in Implementations(constrained, definition, byName: false))
                Reach(implementation, typeArguments, methodArguments);
            return;
        }
        if (!definition.IsAbstract) Reach(definition, ArgumentsOf(declaringType), methodArguments);
        CallThroughSlot(definition, methodArguments);
    }

    string Stub()
    {
        int stubbed = 0, constraints = 0, constructors = 0;
        foreach (var method in _module.GetTypes().SelectMany(t => t.Methods).ToList())
        {
            if (_reached.Contains(method) || !method.HasBody) continue;
            // a static constructor runs when a static member is used or an instance is created, which
            // would have reached it: it is removed, rather than left to throw
            if (method.IsConstructor && method.IsStatic)
            {
                method.DeclaringType.Methods.Remove(method);
                constructors++;
                continue;
            }
            var body = method.Body;
            body.Instructions.Clear();
            body.Variables.Clear();
            body.ExceptionHandlers.Clear();
            body.InitLocals = false;
            var il = body.GetILProcessor();
            il.Emit(OpCodes.Ldnull);
            il.Emit(OpCodes.Throw);
            method.DebugInformation.SequencePoints.Clear();
            method.DebugInformation.Scope = null;
            method.DebugInformation.StateMachineKickOffMethod = null;
            // the state machine of an async method or an iterator goes with the body
            for (var i = method.CustomAttributes.Count - 1; i >= 0; i--)
            {
                var name = method.CustomAttributes[i].AttributeType.FullName;
                if (name is "System.Runtime.CompilerServices.AsyncStateMachineAttribute" or "System.Runtime.CompilerServices.IteratorStateMachineAttribute"
                    or "System.Diagnostics.DebuggerHiddenAttribute" or "System.Diagnostics.DebuggerStepThroughAttribute")
                    method.CustomAttributes.RemoveAt(i);
            }
            // not on a method that may be overridden: an override may not be stricter than its base
            if (!method.DeclaringType.IsSealed && method.IsVirtual && !method.IsFinal) { stubbed++; continue; }
            foreach (var parameter in method.GenericParameters)
            {
                constraints += parameter.Constraints.Count;
                parameter.Constraints.Clear();
                parameter.Attributes &= ~GenericParameterAttributes.SpecialConstraintMask;
            }
            stubbed++;
        }
        return $"{stubbed} methods stubbed ({constraints} constraints dropped) and {constructors} static constructors removed, {_instantiations.Count} instantiations of {_reached.Count} methods reached; given to the equality of the BCL: {(_equalityTypes.Count == 0 ? "none" : string.Join(", ", _equalityTypes))}";
    }
}
