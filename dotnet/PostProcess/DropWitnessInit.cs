using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Removes the initialization of the witness in a call `default(W).m_F(..)`, which C# compiles to
//
//     ldloca.s V; dup; initobj W; <arguments>; [constrained. W] call(virt) m_F
//
// The `dup; initobj W` (7 bytes) does nothing there: a witness is a struct without fields, and the
// locals are zeroed at the start of the method (localsinit), so the address already points to a
// value of it. Taken as a witness: a struct without instance fields, or a type parameter named
// `W_..` with the struct constraint (the generated witness parameters, which are only given the
// witness structs). Runs before Rename, which renames the type parameters.
sealed class DropWitnessInit : IPass
{
    public string Name => "drop-witness-init";

    public string Run(ModuleDefinition module)
    {
        var removed = 0;
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody || !method.Body.InitLocals) continue;
            removed += Drop(method);
        }
        return $"{removed} initializations removed ({removed * 7} bytes of IL)";
    }

    static int Drop(MethodDefinition method)
    {
        var body = method.Body;
        var instructions = body.Instructions;
        var referenced = Referenced(method);
        var removed = 0;
        for (var i = 2; i < instructions.Count; i++)
        {
            var initobj = instructions[i];
            var dup = instructions[i - 1];
            if (initobj.OpCode != OpCodes.Initobj || dup.OpCode != OpCodes.Dup) continue;
            var ldloca = instructions[i - 2].OpCode;
            if (ldloca != OpCodes.Ldloca && ldloca != OpCodes.Ldloca_S) continue;
            if (!IsWitness((TypeReference)initobj.Operand)) continue;
            if (referenced.Contains(dup) || referenced.Contains(initobj)) continue;
            instructions.RemoveAt(i);
            instructions.RemoveAt(i - 1);
            i -= 2;
            removed++;
        }
        return removed;
    }

    internal static bool IsWitness(TypeReference type)
    {
        if (type is GenericParameter parameter)
            return parameter.HasNotNullableValueTypeConstraint && parameter.Name.StartsWith("W_");
        if (type.IsArray || type.IsPointer || type.IsByReference) return false;
        // for a generic struct (`Impl_..<P_T, W_T_..>`), the fields are those of the definition
        var definition = type.Resolve();
        return definition is { IsValueType: true, IsEnum: false } && definition.Fields.All(field => field.IsStatic);
    }

    // the instructions that branches, exception handlers and debug information point at
    internal static HashSet<Instruction> Referenced(MethodDefinition method)
    {
        var body = method.Body;
        var referenced = new HashSet<Instruction>();
        foreach (var instruction in body.Instructions)
        {
            switch (instruction.Operand)
            {
                case Instruction target:
                    referenced.Add(target);
                    break;
                case Instruction[] targets:
                    referenced.UnionWith(targets);
                    break;
            }
        }
        foreach (var handler in body.ExceptionHandlers)
        {
            referenced.Add(handler.TryStart);
            referenced.Add(handler.TryEnd);
            referenced.Add(handler.HandlerStart);
            referenced.Add(handler.HandlerEnd);
            if (handler.FilterStart != null) referenced.Add(handler.FilterStart);
        }
        if (method.DebugInformation is { } debug)
        {
            var offsets = new HashSet<int>(debug.SequencePoints.Select(point => point.Offset));
            foreach (var instruction in body.Instructions)
                if (offsets.Contains(instruction.Offset)) referenced.Add(instruction);
            if (debug.Scope != null) AddScopes(debug.Scope, body, referenced);
        }
        referenced.Remove(null!);
        return referenced;
    }

    static void AddScopes(ScopeDebugInformation scope, MethodBody body, HashSet<Instruction> referenced)
    {
        foreach (var offset in new[] { scope.Start, scope.End })
        {
            if (offset.IsEndOfMethod) continue;
            var instruction = body.Instructions.FirstOrDefault(x => x.Offset == offset.Offset);
            if (instruction != null) referenced.Add(instruction);
        }
        if (scope.HasScopes)
            foreach (var inner in scope.Scopes) AddScopes(inner, body, referenced);
    }
}
