using Mono.Cecil;
using Mono.Cecil.Cil;
using Mono.Cecil.Rocks;

namespace PostProcess;

// Replaces the classes of the unit variants of the enums with numbers.
//
// An enum is a class with a field `object inner` that holds an object of the class of the variant,
// a nested class of the enum. A unit variant `v_A` is then a class with a private constructor, a
// static field `r2cs_value` with the one object, a static constructor that makes it, and the enum
// has a constructor that takes it. Nothing reads from that object: it is only made and tested.
//
// Here the value of such a variant becomes a boxed int32, a number that no other unit variant of
// this module has:
//
//     ldsfld v_A::r2cs_value; newobj E::.ctor(v_A)   ->   ldc.i4 n; newobj E::.ctor(int32)
//     call v_A::get_instance()                       ->   ldc.i4 n; newobj E::.ctor(int32)
//     isinst v_A; brtrue / brfalse                   ->   ldc.i4 n; call UnitVariant::Is(object, int32); ..
//
// and the class, its constructors, its field and the constructors of the enum that take the unit
// variants go (the enum gets one that takes the number). A variant that the module mentions in any
// other way (a local variable, a type argument, a signature) stays a class. The numbers go to the
// variants by the number of the places that name them, so that the most used have the short forms
// of `ldc.i4`.
//
// Runs before Rename (it finds the variants by the names of the transpiler) and after TreeShake.
// Not for the enums of the kept namespaces.
sealed class UnitVariants(List<string> keepPublic) : IPass
{
    public string Name => "unit-variants";

    enum Kind { Test, Value, Instance }

    readonly record struct Site(MethodDefinition Method, Instruction Instruction, Kind Kind);

    // the unit variants, with the constructor of the enum that takes each (none for a variant that
    // is tested but never made)
    readonly Dictionary<TypeDefinition, MethodDefinition?> _variants = [];
    readonly Dictionary<MethodDefinition, TypeDefinition> _constructors = [];
    readonly Dictionary<TypeDefinition, List<Site>> _sites = [];
    readonly HashSet<TypeDefinition> _kept = [];

    public string Run(ModuleDefinition module)
    {
        foreach (var type in module.GetTypes())
        {
            if (!IsUnitVariant(type, out var constructor)) continue;
            _variants[type] = constructor;
            if (constructor != null) _constructors[constructor] = type;
            _sites[type] = [];
        }
        var found = _variants.Count;
        foreach (var type in module.GetTypes())
        {
            if (!_variants.ContainsKey(type)) Scan(type);
        }
        foreach (var variant in _kept) _variants.Remove(variant);
        if (_variants.Count == 0) return "no unit variants";

        var helper = Helper(module);
        var touched = new HashSet<MethodDefinition>();
        foreach (var variant in _variants.Keys)
        foreach (var site in _sites[variant])
        {
            if (touched.Add(site.Method)) site.Method.Body.SimplifyMacros();
        }
        var number = 0;
        var sites = 0;
        var enums = new Dictionary<TypeDefinition, MethodDefinition>();
        var owners = new HashSet<TypeDefinition>();
        foreach (var (variant, constructor) in _variants.OrderByDescending(pair => _sites[pair.Key].Count).ThenBy(pair => pair.Key.FullName, StringComparer.Ordinal))
        {
            var owner = variant.DeclaringType;
            owners.Add(owner);
            enums.TryGetValue(owner, out var numbered);
            if (constructor == null)
            {
                // never made: only the tests are left
            }
            else if (numbered == null)
            {
                // the constructor for the first variant becomes the one that takes the number
                enums[owner] = numbered = constructor;
                var parameter = numbered.Parameters[0];
                parameter.ParameterType = module.TypeSystem.Int32;
                var body = numbered.Body;
                var store = body.Instructions.Single(instruction => instruction.OpCode.Code == Code.Stfld);
                body.GetILProcessor().InsertBefore(store, Instruction.Create(OpCodes.Box, module.TypeSystem.Int32));
            }
            else
            {
                owner.Methods.Remove(constructor);
            }
            foreach (var site in _sites[variant])
            {
                var instruction = site.Instruction;
                var il = site.Method.Body.GetILProcessor();
                switch (site.Kind)
                {
                    case Kind.Test:
                        instruction.OpCode = OpCodes.Ldc_I4;
                        instruction.Operand = number;
                        il.InsertAfter(instruction, Instruction.Create(OpCodes.Call, helper));
                        break;
                    case Kind.Value:
                    {
                        var create = instruction.Next;
                        create.Operand = Numbered(numbered!, ((MethodReference)create.Operand).DeclaringType, module);
                        instruction.OpCode = OpCodes.Ldc_I4;
                        instruction.Operand = number;
                        break;
                    }
                    case Kind.Instance:
                    {
                        // the class of the variant has the type parameters of the enum
                        TypeReference declaring = owner;
                        if (((MethodReference)instruction.Operand).DeclaringType is GenericInstanceType instance)
                        {
                            var generic = new GenericInstanceType(owner);
                            foreach (var argument in instance.GenericArguments) generic.GenericArguments.Add(argument);
                            declaring = generic;
                        }
                        instruction.OpCode = OpCodes.Ldc_I4;
                        instruction.Operand = number;
                        il.InsertAfter(instruction, Instruction.Create(OpCodes.Newobj, Numbered(numbered!, declaring, module)));
                        break;
                    }
                }
                sites++;
            }
            owner.NestedTypes.Remove(variant);
            number++;
        }
        foreach (var method in touched) method.Body.OptimizeMacros();
        return $"{_variants.Count} unit variants of {owners.Count} enums made numbers at {sites} places ({found - _variants.Count} stay classes)";
    }

    static MethodReference Numbered(MethodDefinition numbered, TypeReference declaring, ModuleDefinition module)
    {
        if (declaring is not GenericInstanceType) return numbered;
        var reference = new MethodReference(numbered.Name, module.TypeSystem.Void, declaring) { HasThis = true };
        reference.Parameters.Add(new ParameterDefinition(module.TypeSystem.Int32));
        return reference;
    }

    // `static bool Is(object value, int number) => value is int n && n == number`
    static MethodDefinition Helper(ModuleDefinition module)
    {
        var types = module.TypeSystem;
        var type = new TypeDefinition("r2CsRuntime", "UnitVariant",
            TypeAttributes.NotPublic | TypeAttributes.Abstract | TypeAttributes.Sealed | TypeAttributes.BeforeFieldInit, types.Object);
        var method = new MethodDefinition("Is", MethodAttributes.Assembly | MethodAttributes.Static | MethodAttributes.HideBySig, types.Boolean);
        method.Parameters.Add(new ParameterDefinition("value", ParameterAttributes.None, types.Object));
        method.Parameters.Add(new ParameterDefinition("number", ParameterAttributes.None, types.Int32));
        var il = method.Body.GetILProcessor();
        var no = Instruction.Create(OpCodes.Ldc_I4_0);
        il.Emit(OpCodes.Ldarg_0);
        il.Emit(OpCodes.Isinst, types.Int32);
        il.Emit(OpCodes.Brfalse_S, no);
        il.Emit(OpCodes.Ldarg_0);
        il.Emit(OpCodes.Unbox_Any, types.Int32);
        il.Emit(OpCodes.Ldarg_1);
        il.Emit(OpCodes.Ceq);
        il.Emit(OpCodes.Ret);
        il.Append(no);
        il.Emit(OpCodes.Ret);
        type.Methods.Add(method);
        module.Types.Add(type);
        return method;
    }

    // whether the type is the class of a unit variant, with the constructor of the enum that takes it
    bool IsUnitVariant(TypeDefinition type, out MethodDefinition? constructor)
    {
        constructor = null;
        if (!type.IsNested || !type.IsClass || type.IsValueType || type.IsInterface || !type.Name.StartsWith("v_")) return false;
        if (type.HasNestedTypes || type.HasInterfaces || type.HasEvents || type.BaseType?.FullName != "System.Object") return false;
        if (type.Fields.Count != 1 || type.Fields[0] is not { IsStatic: true, Name: "r2cs_value" }) return false;
        if (type.Methods.Any(method => method.Name is not (".ctor" or ".cctor" or "get_instance"))) return false;
        var owner = type.DeclaringType;
        TypeDefinition top = owner;
        while (top.DeclaringType != null) top = top.DeclaringType;
        if (keepPublic.Contains(top.Namespace)) return false;
        if (owner.Fields.Count(field => !field.IsStatic) != 1 || !owner.Fields.Any(field => field is { IsStatic: false, Name: "inner", FieldType.FullName: "System.Object" })) return false;
        var constructors = owner.Methods.Where(method => method is { IsConstructor: true, IsStatic: false, Parameters.Count: 1 }
            && method.Parameters[0].ParameterType.GetElementType() == type).ToList();
        if (constructors.Count == 0) return true;
        if (constructors.Count != 1 || !constructors[0].HasBody) return false;
        // `inner = value`
        var body = constructors[0].Body;
        if (body.HasExceptionHandlers || body.HasVariables) return false;
        var stores = body.Instructions.Where(instruction => instruction.OpCode.Code == Code.Stfld).ToList();
        if (stores.Count != 1 || stores[0].Previous?.OpCode.Code != Code.Ldarg_1) return false;
        if (body.Instructions.Count(instruction => instruction.OpCode.Code is Code.Ldarg_1 or Code.Ldarg_S or Code.Ldarg or Code.Ldarga or Code.Ldarga_S or Code.Starg or Code.Starg_S) != 1) return false;
        constructor = constructors[0];
        return true;
    }

    void Scan(TypeDefinition type)
    {
        Keep(type.BaseType);
        foreach (var implemented in type.Interfaces) Keep(implemented.InterfaceType);
        foreach (var parameter in type.GenericParameters)
        foreach (var constraint in parameter.Constraints)
            Keep(constraint.ConstraintType);
        foreach (var field in type.Fields) Keep(field.FieldType);
        foreach (var method in type.Methods)
        {
            foreach (var overridden in method.Overrides) Keep(overridden);
            foreach (var parameter in method.GenericParameters)
            foreach (var constraint in parameter.Constraints)
                Keep(constraint.ConstraintType);
            if (!_constructors.ContainsKey(method))
            {
                Keep(method.ReturnType);
                foreach (var parameter in method.Parameters) Keep(parameter.ParameterType);
            }
            if (!method.HasBody) continue;
            var body = method.Body;
            foreach (var variable in body.Variables) Keep(variable.VariableType);
            foreach (var handler in body.ExceptionHandlers) Keep(handler.CatchType);
            foreach (var instruction in body.Instructions)
            {
                switch (instruction.Operand)
                {
                    case TypeReference reference:
                        if (instruction.OpCode.Code == Code.Isinst && Variant(reference) is { } tested
                            && instruction.Next?.OpCode.Code is Code.Brtrue or Code.Brtrue_S or Code.Brfalse or Code.Brfalse_S)
                            _sites[tested].Add(new Site(method, instruction, Kind.Test));
                        else
                            Keep(reference);
                        break;
                    case FieldReference reference:
                        if (instruction.OpCode.Code == Code.Ldsfld && Variant(reference.DeclaringType) is { } loaded
                            && instruction.Next is { OpCode.Code: Code.Newobj, Operand: MethodReference create } && _variants[loaded] is { } taker && Resolve(create) == taker)
                        {
                            _sites[loaded].Add(new Site(method, instruction, Kind.Value));
                        }
                        else
                        {
                            Keep(reference.DeclaringType);
                            Keep(reference.FieldType);
                        }
                        break;
                    case MethodReference reference:
                        if (instruction.OpCode.Code == Code.Call && reference.Name == "get_instance" && Variant(reference.DeclaringType) is { } made
                            && _variants[made] != null)
                        {
                            _sites[made].Add(new Site(method, instruction, Kind.Instance));
                        }
                        else if (Resolve(reference) is { } definition && _constructors.TryGetValue(definition, out var taken))
                        {
                            // with the `ldsfld` before it, which is the site
                            if (instruction.OpCode.Code != Code.Newobj || instruction.Previous is not { OpCode.Code: Code.Ldsfld, Operand: FieldReference field }
                                || Variant(field.DeclaringType) != taken)
                                _kept.Add(taken);
                            Keep(reference.DeclaringType);
                        }
                        else
                        {
                            Keep(reference);
                        }
                        break;
                }
            }
        }
    }

    static MethodDefinition? Resolve(MethodReference reference)
    {
        try { return reference.Resolve(); } catch { return null; }
    }

    // the unit variant that the type is, with the type arguments of the enum if it has some
    TypeDefinition? Variant(TypeReference type)
    {
        if (type is GenericInstanceType instance)
        {
            if (instance.ElementType is not TypeDefinition element || !_variants.ContainsKey(element)) return null;
            foreach (var argument in instance.GenericArguments) Keep(argument);
            return element;
        }
        return type is TypeDefinition definition && _variants.ContainsKey(definition) ? definition : null;
    }

    void Keep(MethodReference reference)
    {
        Keep(reference.DeclaringType);
        Keep(reference.ReturnType);
        foreach (var parameter in reference.Parameters) Keep(parameter.ParameterType);
        if (reference is GenericInstanceMethod instance)
        {
            foreach (var argument in instance.GenericArguments) Keep(argument);
            Keep(instance.ElementMethod);
        }
    }

    // the variants that the type mentions stay classes
    void Keep(TypeReference? type)
    {
        switch (type)
        {
            case null or GenericParameter:
                break;
            case GenericInstanceType instance:
                Keep(instance.ElementType);
                foreach (var argument in instance.GenericArguments) Keep(argument);
                break;
            case IModifierType modifier:
                Keep(modifier.ModifierType);
                Keep(modifier.ElementType);
                break;
            case FunctionPointerType pointer:
                Keep(pointer.ReturnType);
                foreach (var parameter in pointer.Parameters) Keep(parameter.ParameterType);
                break;
            case TypeSpecification specification:
                Keep(specification.ElementType);
                break;
            case TypeDefinition definition:
                if (_variants.ContainsKey(definition)) _kept.Add(definition);
                break;
        }
    }
}
