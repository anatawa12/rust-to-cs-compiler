using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Removes the types and methods that cannot be reached from the roots: every member of the types
// in the given namespaces (VPAI's entry points; Unity calls them) and the module type.
//
// Reached from a type: its declaring type, base type, interfaces, generic constraints, attributes,
// all its fields (the layout, and the static initializers) and its static constructor; all the
// methods of a delegate type. From a method: its declaring type, signature, attributes, locals,
// catch types and every type, method and field its IL names, with their generic arguments: a
// witness struct is reached when it is a type argument (`m_F<W>`), and its methods through the
// virtual-method rule below.
//
// A virtual method of a reached type is kept when it may be called through a slot:
// - it may override or implement a method of a type outside this module (object.ToString,
//   IEnumerator.MoveNext, IDisposable.Dispose, ...): its name is one of the methods of the
//   supertypes outside, or the base method it overrides is outside;
// - a slot of this module it fills is reached: the base method it overrides (the nearest one with
//   the same name and signature), or a method of an interface the type declares that it implements
//   (explicitly, or else the method of the type or its base types with the same name and signature,
//   after substituting the generic arguments of the interface and the base types).
//
// Fields are not removed; properties and events lose the accessors that are removed and go with
// the last one.
sealed class TreeShake(IReadOnlyCollection<string> rootNamespaces) : IPass
{
    public string Name => "tree-shake";

    readonly HashSet<TypeDefinition> _types = [];
    readonly HashSet<MethodDefinition> _methods = [];
    readonly Queue<object> _queue = new();

    // virtual methods of reached types, waiting for a slot (an interface or base method) they fill
    readonly Dictionary<MethodDefinition, List<MethodDefinition>> _waitingForSlot = [];

    // the names of the methods of the types outside this module in the hierarchy of a type, null if
    // one of them cannot be resolved
    readonly Dictionary<TypeDefinition, HashSet<string>?> _externalNames = [];

    ModuleDefinition _module = null!;

    public string Run(ModuleDefinition module)
    {
        _module = module;
        foreach (var type in module.GetTypes())
        {
            if (type.Name == "<Module>" || rootNamespaces.Contains(TopLevel(type).Namespace))
            {
                MarkType(type);
                foreach (var method in type.Methods) MarkMethod(method);
            }
        }
        while (_queue.Count != 0)
        {
            switch (_queue.Dequeue())
            {
                case TypeDefinition type: ProcessType(type); break;
                case MethodDefinition method: ProcessMethod(method); break;
            }
        }
        return Sweep();
    }

    static TypeDefinition TopLevel(TypeDefinition type)
    {
        while (type.DeclaringType != null) type = type.DeclaringType;
        return type;
    }

    bool InModule(MemberReference member) => member.Module == _module && member switch
    {
        TypeReference type => type.Scope == _module || type is TypeDefinition,
        _ => true,
    };

    void MarkType(TypeDefinition type)
    {
        if (type.Module == _module && _types.Add(type)) _queue.Enqueue(type);
    }

    void MarkMethod(MethodDefinition method)
    {
        if (method.Module != _module || !_methods.Add(method)) return;
        _queue.Enqueue(method);
        if (_waitingForSlot.Remove(method, out var waiting))
            foreach (var implementation in waiting) MarkMethod(implementation);
    }

    void FillsSlot(MethodDefinition slot, MethodDefinition implementation)
    {
        if (_methods.Contains(slot)) MarkMethod(implementation);
        else if (!_waitingForSlot.TryGetValue(slot, out var list)) _waitingForSlot[slot] = [implementation];
        else list.Add(implementation);
    }

    // the name of an explicit implementation (`System.IDisposable.Dispose`) is the part after the last dot
    static string SlotName(MethodDefinition method)
    {
        var name = method.Name;
        var dot = name.LastIndexOf('.');
        return dot <= 0 ? name : name[(dot + 1)..];
    }

    void ProcessType(TypeDefinition type)
    {
        if (type.DeclaringType != null) MarkType(type.DeclaringType);
        WalkType(type.BaseType);
        foreach (var iface in type.Interfaces)
        {
            WalkType(iface.InterfaceType);
            WalkAttributes(iface);
        }
        WalkGenericParameters(type);
        WalkAttributes(type);
        foreach (var field in type.Fields)
        {
            WalkType(field.FieldType);
            WalkAttributes(field);
        }
        foreach (var property in type.Properties) WalkAttributes(property);
        foreach (var @event in type.Events) WalkAttributes(@event);

        var isDelegate = type.BaseType is { Namespace: "System", Name: "MulticastDelegate" };
        foreach (var method in type.Methods)
        {
            if (isDelegate || method.IsConstructor && method.IsStatic) MarkMethod(method);
            else if (method.IsVirtual && !type.IsInterface) ProcessVirtual(type, method);
        }
        if (!type.IsInterface) ProcessInterfaces(type);
    }

    // the slots outside, and the base method it overrides
    void ProcessVirtual(TypeDefinition type, MethodDefinition method)
    {
        if (ExternalNames(type) is not { } external || external.Contains(SlotName(method)))
        {
            MarkMethod(method);
            return;
        }
        foreach (var overridden in method.Overrides)
        {
            if (!InModule(overridden.DeclaringType.GetElementType()) || overridden.Resolve() is not { } definition)
            {
                MarkMethod(method);
                return;
            }
            FillsSlot(definition, method);
        }
        if (method.IsReuseSlot)
        {
            if (BaseSlot(type, method) is { } slot) FillsSlot(slot, method);
            else MarkMethod(method); // outside, or not found
        }
    }

    // the nearest base method with the same name and signature, null if it is outside or not found
    MethodDefinition? BaseSlot(TypeDefinition type, MethodDefinition method)
    {
        var signature = Signature(method, null);
        var baseType = type.BaseType;
        string[]? arguments = null;
        while (baseType != null && InModule(baseType.GetElementType()) && baseType.Resolve() is { } definition)
        {
            var baseArguments = Arguments(baseType, arguments);
            foreach (var candidate in definition.Methods)
            {
                if (candidate.IsVirtual && candidate.Name == method.Name && Signature(candidate, baseArguments) == signature)
                    return candidate;
            }
            baseType = definition.BaseType;
            arguments = baseArguments;
        }
        return null;
    }

    // the methods that implement the methods of the interfaces of this module the type declares
    void ProcessInterfaces(TypeDefinition type)
    {
        foreach (var iface in type.Interfaces)
        {
            var interfaceType = iface.InterfaceType;
            if (!InModule(interfaceType.GetElementType()) || interfaceType.Resolve() is not { } definition) continue;
            var interfaceArguments = Arguments(interfaceType, null);
            var interfaceName = Canonical(interfaceType, null);
            foreach (var slot in definition.Methods)
            {
                if (slot.IsStatic) continue;
                if (Implementation(type, slot, interfaceName, Signature(slot, interfaceArguments)) is { } implementation)
                    FillsSlot(slot, implementation);
            }
        }
    }

    // an explicit implementation in the type, else the public virtual method with the same name and
    // signature in it or its base types
    MethodDefinition? Implementation(TypeDefinition type, MethodDefinition slot, string interfaceName, string signature)
    {
        foreach (var method in type.Methods)
        {
            foreach (var overridden in method.Overrides)
            {
                if (overridden.Name == slot.Name && Canonical(overridden.DeclaringType, null) == interfaceName && overridden.Resolve() == slot)
                    return method;
            }
        }
        string[]? arguments = null;
        for (var current = type; current != null;)
        {
            foreach (var method in current.Methods)
            {
                if (method.IsVirtual && method.IsPublic && method.Name == slot.Name && Signature(method, arguments) == signature)
                    return method;
            }
            var baseType = current.BaseType;
            if (baseType == null || !InModule(baseType.GetElementType())) return null;
            arguments = Arguments(baseType, arguments);
            current = baseType.Resolve();
        }
        return null;
    }

    // The signature of a method as a string, in the terms of the reached type: the generic parameters
    // of the type that declares the method are replaced by the arguments (null: they are those of the
    // reached type itself), the ones of the method are by position.
    static string Signature(MethodReference method, string[]? arguments) =>
        $"{Canonical(method.ReturnType, arguments)}({string.Join(",", method.Parameters.Select(p => Canonical(p.ParameterType, arguments)))})`{method.GenericParameters.Count}";

    // the generic arguments of a supertype, in the terms of the reached type
    static string[]? Arguments(TypeReference type, string[]? arguments) =>
        type is GenericInstanceType instance ? instance.GenericArguments.Select(a => Canonical(a, arguments)).ToArray() : null;

    static string Canonical(TypeReference type, string[]? arguments) => type switch
    {
        GenericParameter { Type: GenericParameterType.Method } parameter => $"!!{parameter.Position}",
        GenericParameter parameter => arguments != null && parameter.Position < arguments.Length ? arguments[parameter.Position] : $"!{parameter.Position}",
        GenericInstanceType instance =>
            $"{instance.ElementType.FullName}<{string.Join(",", instance.GenericArguments.Select(a => Canonical(a, arguments)))}>",
        ArrayType array => $"{Canonical(array.ElementType, arguments)}[{array.Rank}]",
        ByReferenceType byReference => $"{Canonical(byReference.ElementType, arguments)}&",
        PointerType pointer => $"{Canonical(pointer.ElementType, arguments)}*",
        RequiredModifierType modified => $"{Canonical(modified.ElementType, arguments)} modreq({modified.ModifierType.FullName})",
        OptionalModifierType modified => $"{Canonical(modified.ElementType, arguments)} modopt({modified.ModifierType.FullName})",
        _ => type.FullName,
    };

    HashSet<string>? ExternalNames(TypeDefinition type)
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
            if (definition.Module == _module)
            {
                if (ExternalNames(definition) is { } inner) names.UnionWith(inner);
                else ok = false;
                return;
            }
            // outside: all the methods of it and its supertypes
            for (var external = definition; external != null && ok;)
            {
                foreach (var method in external.Methods) names.Add(SlotName(method));
                foreach (var iface in external.Interfaces) Supertype(iface.InterfaceType);
                try { external = external.BaseType?.Resolve(); }
                catch (AssemblyResolutionException) { ok = false; }
            }
        }

        Supertype(type.BaseType);
        foreach (var iface in type.Interfaces) Supertype(iface.InterfaceType);
        return _externalNames[type] = ok ? names : null;
    }

    void ProcessMethod(MethodDefinition method)
    {
        MarkType(method.DeclaringType);
        WalkType(method.ReturnType);
        WalkAttributes(method);
        WalkAttributes(method.MethodReturnType);
        WalkGenericParameters(method);
        foreach (var parameter in method.Parameters)
        {
            WalkType(parameter.ParameterType);
            WalkAttributes(parameter);
        }
        foreach (var overridden in method.Overrides) WalkMethod(overridden);
        if (!method.HasBody) return;
        var body = method.Body;
        foreach (var variable in body.Variables) WalkType(variable.VariableType);
        foreach (var handler in body.ExceptionHandlers) WalkType(handler.CatchType);
        foreach (var instruction in body.Instructions)
        {
            switch (instruction.Operand)
            {
                case TypeReference type: WalkType(type); break;
                case MethodReference callee: WalkMethod(callee); break;
                case FieldReference field: WalkField(field); break;
                case CallSite site:
                    WalkType(site.ReturnType);
                    foreach (var parameter in site.Parameters) WalkType(parameter.ParameterType);
                    break;
            }
        }
    }

    void WalkGenericParameters(IGenericParameterProvider provider)
    {
        if (!provider.HasGenericParameters) return;
        foreach (var parameter in provider.GenericParameters)
        {
            WalkAttributes(parameter);
            foreach (var constraint in parameter.Constraints)
            {
                WalkType(constraint.ConstraintType);
                WalkAttributes(constraint);
            }
        }
    }

    void WalkAttributes(ICustomAttributeProvider provider)
    {
        if (!provider.HasCustomAttributes) return;
        foreach (var attribute in provider.CustomAttributes)
        {
            WalkMethod(attribute.Constructor);
            foreach (var argument in attribute.ConstructorArguments) WalkAttributeArgument(argument);
            foreach (var named in attribute.Fields.Concat(attribute.Properties)) WalkAttributeArgument(named.Argument);
            // named arguments set fields / properties of the attribute type, which is kept whole
            if (InModule(attribute.AttributeType) && attribute.AttributeType.Resolve() is { } type)
                foreach (var setter in type.Methods.Where(m => m.IsSetter)) MarkMethod(setter);
        }
    }

    void WalkAttributeArgument(CustomAttributeArgument argument)
    {
        WalkType(argument.Type);
        switch (argument.Value)
        {
            case TypeReference type: WalkType(type); break;
            case CustomAttributeArgument boxed: WalkAttributeArgument(boxed); break;
            case CustomAttributeArgument[] array:
                foreach (var element in array) WalkAttributeArgument(element);
                break;
        }
    }

    void WalkType(TypeReference? type)
    {
        switch (type)
        {
            case null:
            case GenericParameter:
                return;
            case GenericInstanceType instance:
                WalkType(instance.ElementType);
                foreach (var argument in instance.GenericArguments) WalkType(argument);
                return;
            case IModifierType modified:
                WalkType(modified.ModifierType);
                WalkType(modified.ElementType);
                return;
            case FunctionPointerType pointer:
                WalkType(pointer.ReturnType);
                foreach (var parameter in pointer.Parameters) WalkType(parameter.ParameterType);
                return;
            case TypeSpecification specification: // array, by-ref, pointer, pinned, sentinel
                WalkType(specification.ElementType);
                return;
            case TypeDefinition definition:
                MarkType(definition);
                return;
        }
        if (InModule(type) && type.Resolve() is { } resolved) MarkType(resolved);
    }

    void WalkMethod(MethodReference method)
    {
        WalkType(method.DeclaringType);
        if (method is GenericInstanceMethod instance)
        {
            foreach (var argument in instance.GenericArguments) WalkType(argument);
            method = instance.ElementMethod;
        }
        // the signature of a method outside this module names its types only through generic arguments
        // of the declaring type, which are walked above
        if (method is MethodDefinition definition)
        {
            MarkMethod(definition);
            return;
        }
        if (!InModule(method.DeclaringType.GetElementType())) return;
        if (method.Resolve() is { } resolved) MarkMethod(resolved);
        else throw new InvalidOperationException($"cannot resolve {method}");
    }

    void WalkField(FieldReference field)
    {
        WalkType(field.DeclaringType);
        WalkType(field.FieldType);
    }

    string Sweep()
    {
        int removedTypes = 0, removedMethods = 0;
        foreach (var type in _module.GetTypes().ToList())
        {
            if (!_types.Contains(type))
            {
                // nested types go with their declaring type
                if (type.DeclaringType == null) _module.Types.Remove(type);
                else if (_types.Contains(type.DeclaringType)) type.DeclaringType.NestedTypes.Remove(type);
                removedTypes++;
                continue;
            }
            foreach (var method in type.Methods.ToList())
            {
                if (_methods.Contains(method)) continue;
                type.Methods.Remove(method);
                removedMethods++;
            }
            foreach (var method in type.Methods)
            {
                for (var i = method.Overrides.Count - 1; i >= 0; i--)
                {
                    var overridden = method.Overrides[i];
                    if (InModule(overridden.DeclaringType.GetElementType()) && overridden.Resolve() is { } definition && !_methods.Contains(definition))
                        method.Overrides.RemoveAt(i);
                }
            }
            foreach (var property in type.Properties.ToList())
            {
                if (property.GetMethod != null && !_methods.Contains(property.GetMethod)) property.GetMethod = null;
                if (property.SetMethod != null && !_methods.Contains(property.SetMethod)) property.SetMethod = null;
                property.OtherMethods.Clear();
                if (property.GetMethod == null && property.SetMethod == null) type.Properties.Remove(property);
            }
            foreach (var @event in type.Events.ToList())
            {
                if (@event.AddMethod != null && !_methods.Contains(@event.AddMethod)) @event.AddMethod = null;
                if (@event.RemoveMethod != null && !_methods.Contains(@event.RemoveMethod)) @event.RemoveMethod = null;
                if (@event.InvokeMethod != null && !_methods.Contains(@event.InvokeMethod)) @event.InvokeMethod = null;
                @event.OtherMethods.Clear();
                if (@event.AddMethod == null && @event.RemoveMethod == null) type.Events.Remove(@event);
            }
        }
        var unresolved = _externalNames.Values.Count(names => names == null);
        return $"{removedTypes} types and {removedMethods} methods removed, {_types.Count} types and {_methods.Count} methods kept"
            + $" ({unresolved} types keep all their virtual methods, as a supertype outside could not be resolved)";
    }
}
