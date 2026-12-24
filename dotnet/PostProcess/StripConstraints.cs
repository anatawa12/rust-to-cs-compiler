using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Drops the constraints of the generic parameters of every type and method for the size: their rows
// (GenericParamConstraint) and the instantiations of the interfaces that only they use (TypeSpec).
//
// - The constraints that are types of the module (the interfaces of the witnesses, `t_Clone<T>` of
//   `W_T_Clone`). The IL is still correct but no longer verifiable (ECMA-335 III.2.1, III.4.2): a
//   constrained `callvirt` of a method of an interface needs only that the type implements it at
//   run time, which the witness structs do, but the verifier knows the methods of a generic
//   parameter only through its constraints (II.9.11). The runtimes that VPAI runs on (Unity's Mono,
//   with full trust) do not verify IL. Every one of them goes at once, so that no generic parameter
//   without one is a generic argument for one with it (the runtime checks the constraints of the
//   instantiations when it loads them).
// - `System.ValueType`, which the C# compiler writes with the special constraint `valuetype` of
//   `where T : struct` (the flag, which stays, constrains it already: II.10.1.7), but that of the
//   parameters that are generic arguments of a generic outside the module with constraints, or of
//   a parameter that keeps it.
//
// The other constraints, types outside the module, stay.
//
// It runs last, and ILVerify checks the assembly built without it (see Vpai.csproj).
sealed class StripConstraints : IPass
{
    public string Name => "strip-constraints";

    readonly HashSet<GenericParameter> _argumentsOutside = [];
    readonly HashSet<TypeReference> _seen = [];
    // the generic parameters of the module that are arguments of its parameters, by the parameter
    readonly Dictionary<GenericParameter, List<GenericParameter>> _argumentsInside = [];

    public string Run(ModuleDefinition module)
    {
        foreach (var type in module.GetTypes()) Visit(type);
        var pending = new Stack<GenericParameter>(_argumentsOutside);
        while (pending.TryPop(out var parameter))
        {
            foreach (var argument in _argumentsInside.GetValueOrDefault(parameter) ?? [])
                if (_argumentsOutside.Add(argument)) pending.Push(argument);
        }

        int dropped = 0, valueTypes = 0, kept = 0;
        foreach (var type in module.GetTypes())
        {
            foreach (var parameter in type.GenericParameters.Concat(type.Methods.SelectMany(m => m.GenericParameters)))
            {
                for (var i = parameter.Constraints.Count - 1; i >= 0; i--)
                {
                    var element = parameter.Constraints[i].ConstraintType.GetElementType();
                    if (element is GenericParameter) continue;
                    if (element.Scope == module)
                    {
                        parameter.Constraints.RemoveAt(i);
                        dropped++;
                    }
                    else if (element.FullName == "System.ValueType" && parameter.HasNotNullableValueTypeConstraint && !_argumentsOutside.Contains(parameter))
                    {
                        parameter.Constraints.RemoveAt(i);
                        valueTypes++;
                    }
                }
                kept += parameter.Constraints.Count;
            }
        }
        return $"{dropped} constraints of the module and {valueTypes} of System.ValueType dropped ({kept} kept)";
    }

    void Visit(TypeDefinition type)
    {
        Visit(type.BaseType);
        foreach (var i in type.Interfaces) Visit(i.InterfaceType);
        foreach (var p in type.GenericParameters) foreach (var c in p.Constraints) Visit(c.ConstraintType);
        foreach (var f in type.Fields) Visit(f.FieldType);
        foreach (var p in type.Properties) Visit(p.PropertyType);
        foreach (var m in type.Methods)
        {
            Visit(m.ReturnType);
            foreach (var p in m.Parameters) Visit(p.ParameterType);
            foreach (var p in m.GenericParameters) foreach (var c in p.Constraints) Visit(c.ConstraintType);
            foreach (var o in m.Overrides) Visit(o);
            if (!m.HasBody) continue;
            foreach (var v in m.Body.Variables) Visit(v.VariableType);
            foreach (var h in m.Body.ExceptionHandlers) Visit(h.CatchType);
            foreach (var instruction in m.Body.Instructions)
            {
                switch (instruction.Operand)
                {
                    case TypeReference t: Visit(t); break;
                    case MethodReference r: Visit(r); break;
                    case FieldReference f: Visit(f.DeclaringType); Visit(f.FieldType); break;
                    case CallSite s: Visit(s.ReturnType); foreach (var p in s.Parameters) Visit(p.ParameterType); break;
                }
            }
        }
    }

    void Visit(MethodReference method)
    {
        Visit(method.DeclaringType);
        if (method is GenericInstanceMethod instance)
        {
            var element = instance.ElementMethod;
            var parameters = element.DeclaringType.Scope is ModuleDefinition ? element.GenericParameters : Resolve(() => element.Resolve()?.GenericParameters);
            Arguments(parameters, instance.GenericArguments, element.DeclaringType.Scope);
            foreach (var a in instance.GenericArguments) Visit(a);
        }
    }

    void Visit(TypeReference? type)
    {
        if (type == null || !_seen.Add(type)) return;
        switch (type)
        {
            case GenericInstanceType instance:
                var element = instance.ElementType;
                Arguments(element.Scope is ModuleDefinition ? element.GenericParameters : Resolve(() => element.Resolve()?.GenericParameters), instance.GenericArguments, element.Scope);
                foreach (var a in instance.GenericArguments) Visit(a);
                break;
            case TypeSpecification spec:
                Visit(spec.ElementType);
                break;
        }
        Visit(type.DeclaringType);
    }

    static IList<GenericParameter>? Resolve(Func<IList<GenericParameter>?> resolve)
    {
        try { return resolve(); }
        catch (AssemblyResolutionException) { return null; }
    }

    // the generic parameters of the module that are arguments of a generic outside it with
    // constraints, or of one of the module
    void Arguments(IList<GenericParameter>? parameters, IList<TypeReference> arguments, IMetadataScope scope)
    {
        // a generic outside that does not resolve: as if all its parameters had constraints
        if (parameters == null)
        {
            foreach (var a in arguments) if (a is GenericParameter argument) _argumentsOutside.Add(argument);
            return;
        }
        for (var i = 0; i < arguments.Count && i < parameters.Count; i++)
        {
            if (arguments[i] is not GenericParameter argument) continue;
            var parameter = parameters[i];
            if (scope is ModuleDefinition)
            {
                if (!_argumentsInside.TryGetValue(parameter, out var list)) _argumentsInside[parameter] = list = [];
                list.Add(argument);
            }
            else if (parameter.HasConstraints || (parameter.Attributes & GenericParameterAttributes.SpecialConstraintMask) != 0)
            {
                _argumentsOutside.Add(argument);
            }
        }
    }
}
