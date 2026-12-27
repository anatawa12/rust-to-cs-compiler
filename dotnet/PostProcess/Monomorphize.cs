using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Makes the generic types and methods that are used with one set of type arguments non-generic,
// with the type arguments written in.
//
// The transpiled code is generic where the Rust code is: over the IO and the HTTP client of the
// environment, over the types of a helper that only one caller uses. This DLL gives one type for
// most of them. A generic type costs more than its type parameters: every use of a member of it,
// also its own use of its own field, is a reference (MemberRef) with the instantiated type
// (TypeSpec) in its signature, and the calls of the witnesses of its type parameters cannot be
// made direct (Devirtualize.cs).
//
// What is used with one set comes from StubUnreached, which follows the instantiations from the
// roots: the instances of a generic type that the reached code mentions (in a signature, a local,
// an instruction, the fields and base types of a mentioned instance), and the generic arguments
// the reached generic methods are called with. A type or method is taken when there is one, with
// no generic parameter left in it (a generic root leaves its own). The code that is not reached
// (the stubs, and what only they mention) does not count: it is never run.
//
// Every mention of a taken type `G<..>` becomes `G`, whatever its arguments: in the reached code
// they are the one set, by the above. The generic parameters of G become the arguments, the
// references to its members become the members themselves. A taken method loses its generic
// parameters the same way; only methods that are not virtual are taken (an implementation must
// keep the shape of the method it implements). Not taken: the --keep-public namespaces, the
// --keep-method methods and their types.
//
// Fails if two interfaces of a type or two methods of a type become the same (two instances of a
// taken type in unreached code).
//
// No pass after this may call `ModuleDefinition.GetMemberReferences()`: Cecil reads the references
// of the file again there, and reading a signature adds the generic parameters it names back to
// the type or method it is of.
//
// The name of a taken type keeps its arity (`Name`2`) until Rename, as the later passes look
// some types up by name.
sealed class Monomorphize(StubUnreached reach, IReadOnlyCollection<string> keepPublic, IReadOnlyCollection<string> keepMethods) : IPass
{
    public string Name => "monomorphize";

    readonly Dictionary<TypeDefinition, IList<TypeReference>> _types = [];
    readonly Dictionary<MethodDefinition, IList<TypeReference>> _methods = [];
    readonly Dictionary<MethodReference, MethodDefinition?> _resolvedMethods = [];
    readonly Dictionary<FieldReference, FieldDefinition?> _resolvedFields = [];
    ModuleDefinition _module = null!;

    public string Run(ModuleDefinition module)
    {
        if (!reach.Complete) return "nothing changed: the instantiations are not known";
        _module = module;
        var all = module.GetTypes().ToList();
        var keptTypes = new HashSet<TypeDefinition>();
        foreach (var type in all)
        {
            var top = type;
            while (top.DeclaringType != null) top = top.DeclaringType;
            if (keepPublic.Contains(top.Namespace) || type.Methods.Any(m => keepMethods.Contains(type.FullName + "::" + m.Name))) keptTypes.Add(type);
        }

        foreach (var type in all)
        {
            if (!type.HasGenericParameters || keptTypes.Contains(type)) continue;
            if (!reach.TypeInstances.TryGetValue(type, out var instances) || instances.Count != 1) continue;
            var arguments = instances.Values.First();
            if (arguments.Count != type.GenericParameters.Count || arguments.Any(a => a.ContainsGenericParameter)) continue;
            _types[type] = arguments;
        }
        foreach (var type in all)
        {
            if (keptTypes.Contains(type)) continue;
            foreach (var method in type.Methods)
            {
                if (!method.HasGenericParameters || method.IsVirtual || method.HasOverrides || method.IsConstructor) continue;
                if (!reach.MethodInstances.TryGetValue(method, out var instances) || instances.Count != 1) continue;
                var arguments = instances.Values.First();
                if (arguments.Count != method.GenericParameters.Count || arguments.Any(a => a.ContainsGenericParameter)) continue;
                // would be the same as an overload that is not generic
                if (type.Methods.Any(m => m != method && m.Name == method.Name && m.Parameters.Count == method.Parameters.Count && !m.HasGenericParameters)) continue;
                _methods[method] = arguments;
            }
        }
        // Every mention must name the one set once the generic parameters of the taken types and
        // methods are their arguments: in the bodies (a method of a generic type that is not taken
        // may be reached for one instance only, and name a taken type with its own parameters), in
        // their signatures, and in the interfaces and base types, which the runtime checks when it
        // loads a type, also one that only unreached code uses. To a fixed point, as dropping one
        // changes what the others name.
        while (all.Aggregate(false, (changed, type) => changed | Check(type))) { }
        if (_types.Count == 0 && _methods.Count == 0) return "nothing used with one set of type arguments";

        // the references are resolved by their signatures: before any signature changes
        foreach (var type in all)
        foreach (var method in type.Methods)
        {
            foreach (var overridden in method.Overrides) Resolve(overridden);
            if (!method.HasBody) continue;
            foreach (var instruction in method.Body.Instructions)
            {
                if (instruction.Operand is MethodReference called) Resolve(called);
                else if (instruction.Operand is FieldReference field) Resolve(field);
            }
        }

        int typeParameters = _types.Keys.Sum(t => t.GenericParameters.Count), methodParameters = _methods.Keys.Sum(m => m.GenericParameters.Count);
        foreach (var type in all) Rewrite(type);
        foreach (var type in _types.Keys) type.GenericParameters.Clear();
        foreach (var method in _methods.Keys)
        {
            method.GenericParameters.Clear();
            // Cecil keeps the calling convention it read, and writes the number of generic
            // parameters only when there are some
            if (method.CallingConvention == MethodCallingConvention.Generic) method.CallingConvention = MethodCallingConvention.Default;
        }

        foreach (var type in all) Stale(type);
        foreach (var type in all)
        {
            var interfaces = new HashSet<string>();
            foreach (var implemented in type.Interfaces)
                if (!interfaces.Add(implemented.InterfaceType.FullName)) throw new InvalidOperationException($"monomorphize: {type.FullName} implements {implemented.InterfaceType.FullName} twice");
            var signatures = new HashSet<string>();
            foreach (var method in type.Methods)
                if (!signatures.Add($"{method.FullName}`{method.GenericParameters.Count}")) throw new InvalidOperationException($"monomorphize: two methods {method.FullName}");
        }
        return $"{_types.Count} types ({typeParameters} type parameters) and {_methods.Count} methods ({methodParameters} type parameters) used with one set of type arguments made non-generic";
    }

    bool Check(TypeDefinition type)
    {
        var changed = false;
        if (type.BaseType != null) changed |= Check(type.BaseType);
        foreach (var implemented in type.Interfaces) changed |= Check(implemented.InterfaceType);
        foreach (var method in type.Methods)
        {
            // a method of a generic type that is not taken may be reached for one instance of the
            // type only: its arguments are then right for that instance, not for the body
            if (type.HasGenericParameters && !_types.ContainsKey(type) && _methods.Remove(method)) changed = true;
            foreach (var overridden in method.Overrides) changed |= Check(overridden);
            if (!method.HasBody || IsStub(method)) continue;
            changed |= Check(method.ReturnType);
            foreach (var parameter in method.Parameters) changed |= Check(parameter.ParameterType);
            foreach (var variable in method.Body.Variables) changed |= Check(variable.VariableType);
            foreach (var handler in method.Body.ExceptionHandlers)
                if (handler.CatchType != null) changed |= Check(handler.CatchType);
            foreach (var instruction in method.Body.Instructions)
            {
                switch (instruction.Operand)
                {
                    case TypeReference operand:
                        changed |= Check(operand);
                        break;
                    case MethodReference operand:
                        changed |= Check(operand);
                        break;
                    case FieldReference operand:
                        changed |= Check(operand.DeclaringType);
                        break;
                }
            }
        }
        return changed;
    }

    // fails on a generic parameter of a taken type or method that is still named
    void Stale(TypeDefinition type)
    {
        void Visit(TypeReference? reference, string where)
        {
            switch (reference)
            {
                case GenericParameter parameter:
                    var count = parameter.Owner switch
                    {
                        TypeDefinition or MethodDefinition => parameter.Owner.GenericParameters.Contains(parameter) ? int.MaxValue : -1,
                        TypeReference owner => Definition(owner)?.GenericParameters.Count ?? int.MaxValue,
                        MethodReference owner => Resolve(owner)?.GenericParameters.Count ?? int.MaxValue,
                        _ => int.MaxValue,
                    };
                    if (parameter.Position < 0 || parameter.Position >= count) throw new InvalidOperationException($"monomorphize: a generic parameter of {parameter.Owner} is left in {where}");
                    break;
                case GenericInstanceType instance:
                    foreach (var argument in instance.GenericArguments) Visit(argument, where);
                    break;
                case TypeSpecification specification:
                    Visit(specification.ElementType, where);
                    break;
            }
        }
        void Signature(IMethodSignature signature, string where)
        {
            Visit(signature.ReturnType, where);
            foreach (var parameter in signature.Parameters) Visit(parameter.ParameterType, where);
        }
        Visit(type.BaseType, type.FullName);
        foreach (var implemented in type.Interfaces) Visit(implemented.InterfaceType, type.FullName);
        foreach (var field in type.Fields) Visit(field.FieldType, field.FullName);
        foreach (var method in type.Methods)
        {
            var where = method.FullName;
            Signature(method, where);
            foreach (var overridden in method.Overrides)
            {
                Visit(overridden.DeclaringType, where);
                Signature(overridden, where);
            }
            if (!method.HasBody) continue;
            foreach (var variable in method.Body.Variables) Visit(variable.VariableType, where);
            foreach (var instruction in method.Body.Instructions)
            {
                switch (instruction.Operand)
                {
                    case TypeReference operand:
                        Visit(operand, where);
                        break;
                    case MethodReference operand:
                        Visit(operand.DeclaringType, where);
                        if (operand is GenericInstanceMethod instance)
                        {
                            foreach (var argument in instance.GenericArguments) Visit(argument, where);
                            Signature(instance.ElementMethod, where + " calling " + operand.FullName);
                        }
                        else Signature(operand, where + " calling " + operand.FullName);
                        break;
                    case FieldReference operand:
                        Visit(operand.DeclaringType, where);
                        Visit(operand.FieldType, where + " using " + operand.FullName);
                        break;
                }
            }
        }
    }

    static bool IsStub(MethodDefinition method) =>
        method.Body.Instructions.Count == 2 && method.Body.Instructions[0].OpCode.Code == Code.Ldnull && method.Body.Instructions[1].OpCode.Code == Code.Throw;

    bool Check(MethodReference method)
    {
        var changed = Check(method.DeclaringType);
        if (method is not GenericInstanceMethod instance) return changed;
        foreach (var argument in instance.GenericArguments) changed |= Check(argument);
        if (Resolve(method) is { } definition && _methods.TryGetValue(definition, out var arguments) && !Same(instance.GenericArguments, arguments))
        {
            _methods.Remove(definition);
            changed = true;
        }
        return changed;
    }

    // drops the taken types that the type names with other arguments than their one set
    bool Check(TypeReference type)
    {
        var changed = false;
        switch (type)
        {
            case GenericInstanceType instance:
                foreach (var argument in instance.GenericArguments) changed |= Check(argument);
                if (Definition(instance.ElementType) is { } definition && _types.TryGetValue(definition, out var arguments) && !Same(instance.GenericArguments, arguments))
                {
                    _types.Remove(definition);
                    changed = true;
                }
                break;
            case TypeSpecification specification:
                changed |= Check(specification.ElementType);
                break;
        }
        return changed;
    }

    bool Same(IList<TypeReference> named, IList<TypeReference> arguments)
    {
        var evaluated = named.Select(Evaluate).ToList();
        return !evaluated.Any(a => a.ContainsGenericParameter) && StubUnreached.Key(evaluated) == StubUnreached.Key(arguments);
    }

    // with the generic parameters of the taken types and methods replaced by their arguments
    TypeReference Evaluate(TypeReference type)
    {
        switch (type)
        {
            case GenericParameter parameter:
                return Taken(parameter) ?? type;
            case GenericInstanceType instance:
            {
                var result = new GenericInstanceType(instance.ElementType);
                foreach (var argument in instance.GenericArguments) result.GenericArguments.Add(Evaluate(argument));
                return result;
            }
            case ArrayType array: return new ArrayType(Evaluate(array.ElementType), array.Rank);
            case ByReferenceType byReference: return new ByReferenceType(Evaluate(byReference.ElementType));
            case PointerType pointer: return new PointerType(Evaluate(pointer.ElementType));
            default: return type;
        }
    }

    // the argument of a generic parameter of a taken type or method
    TypeReference? Taken(GenericParameter parameter)
    {
        if (parameter.Type == GenericParameterType.Type)
            return parameter.Owner is TypeReference owner && Definition(owner) is { } definition && _types.TryGetValue(definition, out var arguments) ? arguments[parameter.Position] : null;
        return parameter.Owner is MethodReference method && Resolve(method) is { } called && _methods.TryGetValue(called, out var methodArguments) ? methodArguments[parameter.Position] : null;
    }

    MethodDefinition? Resolve(MethodReference reference)
    {
        if (reference is MethodDefinition definition) return definition;
        if (_resolvedMethods.TryGetValue(reference, out var resolved)) return resolved;
        try { resolved = reference.Resolve(); }
        catch (AssemblyResolutionException) { resolved = null; }
        // the generic parameters in the signature of a reference are owned by its element method
        if (reference is GenericInstanceMethod instance) _resolvedMethods[instance.ElementMethod] = resolved;
        return _resolvedMethods[reference] = resolved;
    }

    FieldDefinition? Resolve(FieldReference reference)
    {
        if (reference is FieldDefinition definition) return definition;
        if (_resolvedFields.TryGetValue(reference, out var resolved)) return resolved;
        try { resolved = reference.Resolve(); }
        catch (AssemblyResolutionException) { resolved = null; }
        return _resolvedFields[reference] = resolved;
    }

    TypeDefinition? Definition(TypeReference type)
    {
        if (type is TypeDefinition definition) return definition;
        if (type.Scope != _module && type.Module != _module) return null;
        try { return type.Resolve(); }
        catch (AssemblyResolutionException) { return null; }
    }

    void Rewrite(TypeDefinition type)
    {
        if (type.BaseType != null) type.BaseType = Type(type.BaseType);
        foreach (var implemented in type.Interfaces) implemented.InterfaceType = Type(implemented.InterfaceType);
        Constraints(type);
        foreach (var field in type.Fields) field.FieldType = Type(field.FieldType);
        foreach (var property in type.Properties) property.PropertyType = Type(property.PropertyType);
        foreach (var declared in type.Events) declared.EventType = Type(declared.EventType);
        foreach (var method in type.Methods)
        {
            method.ReturnType = Type(method.ReturnType);
            foreach (var parameter in method.Parameters) parameter.ParameterType = Type(parameter.ParameterType);
            Constraints(method);
            for (var i = 0; i < method.Overrides.Count; i++) method.Overrides[i] = Method(method.Overrides[i]);
            if (!method.HasBody) continue;
            var body = method.Body;
            foreach (var variable in body.Variables) variable.VariableType = Type(variable.VariableType);
            foreach (var handler in body.ExceptionHandlers)
                if (handler.CatchType != null) handler.CatchType = Type(handler.CatchType);
            foreach (var instruction in body.Instructions)
            {
                switch (instruction.Operand)
                {
                    case TypeReference operand:
                        instruction.Operand = Type(operand);
                        break;
                    case MethodReference operand:
                        instruction.Operand = Method(operand);
                        break;
                    case FieldReference operand:
                        instruction.Operand = Field(operand);
                        break;
                    case CallSite site:
                        site.ReturnType = Type(site.ReturnType);
                        foreach (var parameter in site.Parameters) parameter.ParameterType = Type(parameter.ParameterType);
                        break;
                }
            }
            if (method.DebugInformation.Scope is { } scope) Constants(scope);
        }
    }

    void Constants(ScopeDebugInformation scope)
    {
        foreach (var constant in scope.Constants) constant.ConstantType = Type(constant.ConstantType);
        foreach (var inner in scope.Scopes) Constants(inner);
    }

    void Constraints(IGenericParameterProvider provider)
    {
        foreach (var parameter in provider.GenericParameters)
        foreach (var constraint in parameter.Constraints)
            constraint.ConstraintType = Type(constraint.ConstraintType);
    }

    TypeReference Type(TypeReference type)
    {
        switch (type)
        {
            case GenericParameter parameter:
                return Taken(parameter) is { } taken ? Type(taken) : type;
            case GenericInstanceType instance:
            {
                if (Definition(instance.ElementType) is { } definition && _types.ContainsKey(definition)) return definition;
                var changed = false;
                var arguments = new TypeReference[instance.GenericArguments.Count];
                for (var i = 0; i < arguments.Length; i++)
                {
                    arguments[i] = Type(instance.GenericArguments[i]);
                    changed |= arguments[i] != instance.GenericArguments[i];
                }
                if (!changed) return type;
                var result = new GenericInstanceType(instance.ElementType);
                foreach (var argument in arguments) result.GenericArguments.Add(argument);
                return result;
            }
            case ArrayType array:
            {
                var element = Type(array.ElementType);
                if (element == array.ElementType) return type;
                var result = new ArrayType(element);
                if (!array.IsVector)
                {
                    result.Dimensions.Clear();
                    foreach (var dimension in array.Dimensions) result.Dimensions.Add(dimension);
                }
                return result;
            }
            case ByReferenceType byReference:
            {
                var element = Type(byReference.ElementType);
                return element == byReference.ElementType ? type : new ByReferenceType(element);
            }
            case PointerType pointer:
            {
                var element = Type(pointer.ElementType);
                return element == pointer.ElementType ? type : new PointerType(element);
            }
            case PinnedType pinned:
            {
                var element = Type(pinned.ElementType);
                return element == pinned.ElementType ? type : new PinnedType(element);
            }
            case RequiredModifierType required:
            {
                var element = Type(required.ElementType);
                return element == required.ElementType ? type : new RequiredModifierType(required.ModifierType, element);
            }
            case OptionalModifierType optional:
            {
                var element = Type(optional.ElementType);
                return element == optional.ElementType ? type : new OptionalModifierType(optional.ModifierType, element);
            }
            default:
                return type;
        }
    }

    FieldReference Field(FieldReference field)
    {
        if (field is FieldDefinition) return field;
        var declaringType = Type(field.DeclaringType);
        if (declaringType is not GenericInstanceType && Resolve(field) is { } definition && definition.Module == _module) return definition;
        var fieldType = Type(field.FieldType);
        return declaringType == field.DeclaringType && fieldType == field.FieldType ? field : new FieldReference(field.Name, fieldType, declaringType);
    }

    MethodReference Method(MethodReference method)
    {
        if (method is MethodDefinition) return method;
        var instance = method as GenericInstanceMethod;
        var element = instance?.ElementMethod ?? method;
        var definition = Resolve(method);
        var taken = definition != null && _methods.ContainsKey(definition);
        var declaringType = Type(element.DeclaringType);

        MethodReference result;
        if (element is MethodDefinition || declaringType is not GenericInstanceType && definition != null && definition.Module == _module)
            result = definition!;
        else
        {
            var returnType = Type(element.ReturnType);
            var parameters = element.Parameters.Select(p => Type(p.ParameterType)).ToList();
            var same = declaringType == element.DeclaringType && returnType == element.ReturnType && !taken
                && parameters.Select((p, i) => p == element.Parameters[i].ParameterType).All(x => x);
            if (same) result = element;
            else
            {
                result = new MethodReference(element.Name, returnType, declaringType)
                {
                    HasThis = element.HasThis, ExplicitThis = element.ExplicitThis,
                    CallingConvention = taken && element.CallingConvention == MethodCallingConvention.Generic ? MethodCallingConvention.Default : element.CallingConvention,
                };
                foreach (var parameter in parameters) result.Parameters.Add(new ParameterDefinition(parameter));
                if (!taken)
                    foreach (var _ in element.GenericParameters) result.GenericParameters.Add(new GenericParameter(result));
            }
        }
        if (instance == null || taken) return result;
        var arguments = instance.GenericArguments.Select(Type).ToList();
        if (result == element && arguments.Select((a, i) => a == instance.GenericArguments[i]).All(x => x)) return method;
        var call = new GenericInstanceMethod(result);
        foreach (var argument in arguments) call.GenericArguments.Add(argument);
        return call;
    }
}
