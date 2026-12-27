using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// For Inline: the calls of the witnesses and the interface methods no call uses.
//
// - `constrained. W callvirt I::m` with W a value type of this module (a witness struct, after the
//   generic bodies are inlined with their type arguments) becomes `call W::m`, the method of W that
//   implements I::m (ECMA-335 III.2.1: for a value type that implements the method, constrained.
//   calls it with the same managed pointer).
// - `box W; dup; ldvirtftn I::m` (the delegate of `default(W).m`) with such a W becomes
//   `box W; ldftn W::m`, as C# writes the delegate of a method of a struct.
// - a method of an interface of this module that no instruction names (`DeadSlots`) goes, with the
//   explicit implementations of it. A method of a value type that implemented only such methods
//   stops being virtual, so that Inline can inline it and TreeShake remove it.
//
// Not the interfaces of the kept namespaces (code outside may implement or call them), nor the
// methods of types that implement interfaces outside this module (they may fill those by name).
static class Devirtualize
{
    // the method of the value type that the call means, or null
    public static MethodReference? Target(Instruction call, ModuleDefinition module)
    {
        TypeReference? constraint;
        if (call.OpCode.Code == Code.Callvirt && call.Previous is { OpCode.Code: Code.Constrained } prefix) constraint = prefix.Operand as TypeReference;
        // `box W; dup; ldvirtftn I::m` (a delegate of `default(W).m`)
        else if (call.OpCode.Code == Code.Ldvirtftn && call.Previous is { OpCode.Code: Code.Dup, Previous: { OpCode.Code: Code.Box } box }) constraint = box.Operand as TypeReference;
        else return null;
        if (constraint == null || constraint is GenericParameter) return null;
        if (call.Operand is not MethodReference slotReference) return null;
        var element = constraint.GetElementType();
        if (element.Module != module || constraint is not (TypeDefinition or GenericInstanceType)) return null;
        var type = element.Resolve();
        if (type is not { IsValueType: true } || type.IsEnum) return null;
        var interfaceType = slotReference.DeclaringType;
        if (interfaceType.GetElementType().Module != module) return null;
        MethodDefinition? slot;
        try { slot = slotReference.Resolve(); } catch { return null; }
        if (slot is not { IsAbstract: true } || slot.DeclaringType.IsInterface != true) return null;

        var typeArguments = TreeShake.Arguments(constraint, null);
        var interfaceName = TreeShake.Canonical(interfaceType, null);
        // the interface as the type declares it, for the signature of the slot in its terms
        string[]? interfaceArguments = null;
        var found = false;
        foreach (var iface in type.Interfaces)
        {
            if (TreeShake.Canonical(iface.InterfaceType, typeArguments) != interfaceName) continue;
            interfaceArguments = TreeShake.Arguments(iface.InterfaceType, typeArguments);
            found = true;
            break;
        }
        if (!found) return null;
        var signature = TreeShake.Signature(slot, interfaceArguments);

        MethodDefinition? implementation = null;
        foreach (var method in type.Methods)
        foreach (var overridden in method.Overrides)
        {
            if (overridden.Name == slot.Name && TreeShake.Canonical(overridden.DeclaringType, typeArguments) == interfaceName && overridden.Resolve() == slot)
                implementation = method;
        }
        if (implementation == null)
        {
            var candidates = type.Methods.Where(method => method.IsVirtual && method.IsPublic && method.Name == slot.Name
                && TreeShake.Signature(method, typeArguments) == signature).ToList();
            if (candidates.Count != 1) return null;
            implementation = candidates[0];
        }
        if (implementation.IsAbstract || !implementation.HasBody) return null;

        MethodReference target;
        if (constraint is GenericInstanceType)
        {
            var reference = new MethodReference(implementation.Name, implementation.ReturnType, constraint)
            {
                HasThis = implementation.HasThis, ExplicitThis = implementation.ExplicitThis, CallingConvention = implementation.CallingConvention,
            };
            foreach (var parameter in implementation.Parameters) reference.Parameters.Add(new ParameterDefinition(parameter.ParameterType));
            foreach (var parameter in implementation.GenericParameters) reference.GenericParameters.Add(new GenericParameter(parameter.Name, reference));
            target = reference;
        }
        else
        {
            target = implementation;
        }
        if (slotReference is GenericInstanceMethod generic)
        {
            if (implementation.GenericParameters.Count != generic.GenericArguments.Count) return null;
            var instance = new GenericInstanceMethod(target);
            foreach (var argument in generic.GenericArguments) instance.GenericArguments.Add(argument);
            target = instance;
        }
        else if (implementation.HasGenericParameters)
        {
            return null;
        }
        return target;
    }

    // whether the prefix of the call can go: nothing points at it
    public static bool CanDropPrefix(MethodDefinition caller, Instruction prefix, Func<SequencePoint, Instruction, bool> isAt)
    {
        var body = caller.Body;
        foreach (var instruction in body.Instructions)
        {
            if (instruction.Operand == prefix) return false;
            if (instruction.Operand is Instruction[] targets && targets.Contains(prefix)) return false;
        }
        foreach (var handler in body.ExceptionHandlers)
        {
            if (handler.TryStart == prefix || handler.TryEnd == prefix || handler.HandlerStart == prefix
                || handler.HandlerEnd == prefix || handler.FilterStart == prefix)
                return false;
        }
        return !caller.DebugInformation.HasSequencePoints || !caller.DebugInformation.SequencePoints.Any(point => isAt(point, prefix));
    }

    // removes the methods of the interfaces that no instruction names; returns the methods that
    // stopped being virtual
    public static List<MethodDefinition> DeadSlots(ModuleDefinition module, Func<TypeDefinition, bool> isKept)
    {
        var named = new HashSet<MethodDefinition>();
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            foreach (var instruction in method.Body.Instructions)
            {
                if (instruction.Operand is not MethodReference reference) continue;
                if (reference is GenericInstanceMethod generic) reference = generic.ElementMethod;
                if (reference.DeclaringType.GetElementType().Module != module) continue;
                try { if (reference.Resolve() is { } definition) named.Add(definition); } catch { }
            }
        }

        var dead = new HashSet<MethodDefinition>();
        foreach (var type in module.GetTypes())
        {
            if (!type.IsInterface || isKept(type) || type.HasProperties || type.HasEvents) continue;
            foreach (var method in type.Methods)
                if (method.IsAbstract && !method.IsStatic && !named.Contains(method)) dead.Add(method);
        }
        if (dead.Count == 0) return [];

        var devirtualized = new List<MethodDefinition>();
        foreach (var type in module.GetTypes())
        {
            if (type.IsInterface) continue;
            // the slots each method fills
            var fills = new Dictionary<MethodDefinition, List<MethodDefinition>>();
            var outside = false;
            foreach (var iface in type.Interfaces)
            {
                var interfaceType = iface.InterfaceType;
                TypeDefinition? definition = null;
                if (interfaceType.GetElementType().Module == module)
                    try { definition = interfaceType.Resolve(); } catch { }
                if (definition == null) { outside = true; continue; }
                var interfaceArguments = TreeShake.Arguments(interfaceType, null);
                var interfaceName = TreeShake.Canonical(interfaceType, null);
                foreach (var slot in definition.Methods)
                {
                    if (slot.IsStatic) continue;
                    var signature = TreeShake.Signature(slot, interfaceArguments);
                    MethodDefinition? implementation = null;
                    foreach (var method in type.Methods)
                    foreach (var overridden in method.Overrides)
                        if (overridden.Name == slot.Name && TreeShake.Canonical(overridden.DeclaringType, null) == interfaceName && overridden.Resolve() == slot)
                            implementation = method;
                    implementation ??= type.Methods.FirstOrDefault(method => method.IsVirtual && method.IsPublic && method.Name == slot.Name
                        && TreeShake.Signature(method, null) == signature);
                    if (implementation == null) continue;
                    if (!fills.TryGetValue(implementation, out var list)) fills[implementation] = list = [];
                    list.Add(slot);
                }
            }

            foreach (var method in type.Methods)
            {
                for (var i = method.Overrides.Count - 1; i >= 0; i--)
                {
                    MethodDefinition? overridden;
                    try { overridden = method.Overrides[i].Resolve(); } catch { overridden = null; }
                    if (overridden != null && dead.Contains(overridden)) method.Overrides.RemoveAt(i);
                }
                if (!method.IsVirtual || method.IsAbstract || outside || !type.IsValueType || !method.IsNewSlot) continue;
                if (method.HasOverrides) continue;
                if (fills.TryGetValue(method, out var slots) ? !slots.All(dead.Contains) : !method.IsPrivate) continue;
                method.IsVirtual = false;
                method.IsFinal = false;
                method.IsNewSlot = false;
                devirtualized.Add(method);
            }
        }

        foreach (var slot in dead) slot.DeclaringType.Methods.Remove(slot);
        return devirtualized;
    }
}
