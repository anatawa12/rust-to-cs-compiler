using Mono.Cecil;
using Mono.Cecil.Cil;
using Mono.Cecil.Rocks;

namespace PostProcess;

// Makes the async methods of RustTask whose state machines never suspend plain methods: the body
// of MoveNext becomes that of the method, which returns `RustTask.Ready(result)`, and the state
// machine goes. Those are the state machines left without a call of the builder's
// AwaitOnCompleted (FoldCompletedAwaits.cs removes the suspensions of the awaits it folds).
//
// A RustTask runs when it is awaited, and the plain method runs when it is called, so only the
// methods that are awaited at once at every call (`call; callvirt GetAwaiter`) are taken: not
// those whose task is kept or passed on (to `join_all`, from a closure), nor those something
// outside may call (the --keep-public namespaces, the implementations of the interfaces outside).
// A call of an interface method counts for all its implementations. An exception of the body is
// then thrown by the call, not by GetResult, in the same protected region.
//
// In the body:
// - the fields of the state machine become local variables, but the fields of the parameters the
//   body only reads, which become the parameters themselves (`ldarg.0; ldfld F` -> `ldarg n`),
// - the state is always -1 (not started, or running): its reads are folded, and with them the
//   branches on it that the compiler writes at the start and in the finally blocks,
// - a `this` that no instruction uses (the object of a store whose value throws: an arm of a
//   switch expression that returns early) becomes `ldnull`,
// - the catch that gives the exception to the builder (SetException) is removed,
// - `builder.SetResult(result)` becomes `RustTask.Ready(result)`, which the method returns.
//
// The state machines of a Debug build are classes; those are left as they are.
sealed class SyncStateMachines(IReadOnlyCollection<string> keepPublic) : IPass
{
    public string Name => "sync-state-machines";

    const string Builder = "r2CsRuntime.RustTaskBuilder`1";

    // `RustTask.Ready<T>(T)`, which StubUnreached keeps for this pass
    public static MethodDefinition? FindReady(ModuleDefinition module) =>
        module.GetType("r2CsRuntime.RustTask")?.Methods.FirstOrDefault(m => m.Name == "Ready" && m.GenericParameters.Count == 1 && m.Parameters.Count == 1);

    public string Run(ModuleDefinition module)
    {
        var ready = FindReady(module);
        if (ready == null) return "no RustTask.Ready";

        // the state machines and the methods that start them
        var machines = new List<(MethodDefinition Kickoff, TypeReference Instance, TypeDefinition Machine, MethodDefinition MoveNext)>();
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            foreach (var instruction in method.Body.Instructions)
                if (instruction.Operand is GenericInstanceMethod { Name: "Start" } start && start.DeclaringType.GetElementType().FullName == Builder
                    && start.GenericArguments[0].GetElementType().Resolve() is { IsValueType: true } machine && machine.Module == module
                    && machine.Methods.FirstOrDefault(m => m.Name == "MoveNext" && m.HasBody) is { } moveNext)
                    machines.Add((method, start.GenericArguments[0], machine, moveNext));
        }

        var lazy = Lazy(module);
        int made = 0, bytes = 0, skipped = 0;
        foreach (var (kickoff, instance, machine, moveNext) in machines)
        {
            if (lazy.Contains(kickoff) || IsKept(kickoff.DeclaringType)) continue;
            if (moveNext.Body.Instructions.Any(i => i.Operand is MethodReference { Name: "AwaitOnCompleted" or "AwaitUnsafeOnCompleted" })) continue;
            var before = FoldCompletedAwaits.Size(kickoff.Body) + FoldCompletedAwaits.Size(moveNext.Body);
            if (!Convert(module, kickoff, instance, machine, moveNext, ready))
            {
                skipped++;
                if (Environment.GetEnvironmentVariable("R2CS_SYNC_DEBUG") != null) Console.WriteLine($"sync-state-machines: skipped {kickoff.FullName}");
                continue;
            }
            machine.DeclaringType.NestedTypes.Remove(machine);
            bytes += before - FoldCompletedAwaits.Size(kickoff.Body);
            made++;
        }
        return $"{made} async methods that never suspend made plain methods ({bytes} bytes of IL), {skipped} of an unknown shape left";
    }

    bool IsKept(TypeDefinition type)
    {
        while (type.DeclaringType != null) type = type.DeclaringType;
        return keepPublic.Contains(type.Namespace);
    }

    // the methods whose task may not be awaited at once: those used other than by a call followed
    // by GetAwaiter (also through an interface method they may implement), and those that may
    // implement or override a method outside
    static HashSet<MethodDefinition> Lazy(ModuleDefinition module)
    {
        var lazy = new HashSet<MethodDefinition>();
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (method.IsVirtual && !method.IsNewSlot) lazy.Add(method);
            if (!method.HasBody) continue;
            foreach (var i in method.Body.Instructions)
                if (i.Operand is MethodReference reference && Resolve(reference) is { } target
                    && !(i.OpCode.Code is Code.Call or Code.Callvirt && i.Next is { OpCode.Code: Code.Call or Code.Callvirt, Operand: MethodReference { Name: "GetAwaiter" } }))
                    lazy.Add(target);
        }
        foreach (var type in module.GetTypes())
        foreach (var implemented in type.Interfaces)
        {
            var definition = Resolve(implemented.InterfaceType);
            if (definition == null || definition.Module != module)
            {
                foreach (var method in type.Methods) if (method.IsVirtual) lazy.Add(method);
                continue;
            }
            foreach (var slot in definition.Methods)
            {
                if (!lazy.Contains(slot)) continue;
                // all the methods that may be the one, by the name and the counts
                foreach (var method in type.Methods)
                    if (method.Overrides.Any(o => o.Name == slot.Name && Resolve(o.DeclaringType) == definition)
                        || (method.IsVirtual && method.Name == slot.Name && method.Parameters.Count == slot.Parameters.Count && method.GenericParameters.Count == slot.GenericParameters.Count))
                        lazy.Add(method);
            }
        }
        return lazy;
    }

    static MethodDefinition? Resolve(MethodReference reference)
    {
        try { return reference.Resolve(); }
        catch (AssemblyResolutionException) { return null; }
    }

    static TypeDefinition? Resolve(TypeReference reference)
    {
        try { return reference.GetElementType().Resolve(); }
        catch (AssemblyResolutionException) { return null; }
    }

    static bool Convert(ModuleDefinition module, MethodDefinition kickoff, TypeReference instance, TypeDefinition machine, MethodDefinition moveNext, MethodDefinition ready)
    {
        Inline.AttachSequencePoints(moveNext);
        kickoff.Body.SimplifyMacros();
        var body = moveNext.Body;
        body.SimplifyMacros();
        var self = body.ThisParameter;

        FieldDefinition? FieldOf(Instruction instruction) =>
            instruction.Operand is FieldReference reference && reference.Resolve() is { } field && field.DeclaringType == machine ? field : null;
        bool IsSelf(Instruction? instruction) => instruction is { OpCode.Code: Code.Ldarg } && instruction.Operand == self;

        var builder = machine.Fields.SingleOrDefault(f => !f.IsStatic && f.FieldType.GetElementType().FullName == Builder);
        var state = machine.Fields.Where(f => !f.IsStatic && f.FieldType.FullName == "System.Int32" && f.Name.Contains("state")).ToList();
        if (builder == null || state.Count != 1) return false;

        // the parameters stored in the fields: `ldloca M; ldarg n; stfld F`
        var parameters = new Dictionary<FieldDefinition, ParameterDefinition>();
        foreach (var instruction in kickoff.Body.Instructions)
            if (instruction.OpCode.Code == Code.Stfld && FieldOf(instruction) is { } field
                && instruction.Previous is { OpCode.Code: Code.Ldarg, Operand: ParameterDefinition parameter })
                parameters[field] = parameter;

        // the catch of the builder: its handler has SetException
        var instructions = body.Instructions;
        var catches = body.ExceptionHandlers.Where(h => h.HandlerType == ExceptionHandlerType.Catch
            && Range(h.HandlerStart, h.HandlerEnd).Any(i => i.Operand is MethodReference { Name: "SetException" })).ToList();
        if (catches.Count != 1) return false;
        var handler = catches[0];
        var handled = Range(handler.HandlerStart, handler.HandlerEnd).ToHashSet();
        if (handler.HandlerEnd == null || body.ExceptionHandlers.Any(h => h != handler && handled.Contains(h.HandlerStart))) return false;

        var stacks = FoldCompletedAwaits.Stacks(moveNext);
        if (stacks == null) return false;

        // every use of `this` is the object of a load or a store of a field
        var objects = new Dictionary<Instruction, Instruction>();
        var written = new HashSet<FieldDefinition>();
        Instruction? setResult = null;
        foreach (var instruction in instructions)
        {
            if (handled.Contains(instruction)) continue;
            if (instruction.Operand is MethodReference { Name: "SetResult" } set && set.DeclaringType.GetElementType().FullName == Builder)
            {
                if (setResult != null || instruction.Next?.OpCode.Code != Code.Ret) return false;
                if (!stacks.TryGetValue(instruction, out var stack) || stack.Length != 2 || stack[0] is not { OpCode.Code: Code.Ldflda } address || FieldOf(address) != builder) return false;
                setResult = instruction;
                continue;
            }
            if (FieldOf(instruction) is not { } field) continue;
            switch (instruction.OpCode.Code)
            {
                case Code.Ldfld when field != builder && IsSelf(instruction.Previous):
                    objects[instruction] = instruction.Previous;
                    break;
                case Code.Ldflda when field != state[0] && IsSelf(instruction.Previous):
                    objects[instruction] = instruction.Previous;
                    if (field != builder) written.Add(field);
                    break;
                case Code.Stfld when field != builder && stacks.TryGetValue(instruction, out var stack) && stack.Length >= 2 && IsSelf(stack[^2]):
                    objects[instruction] = stack[^2]!;
                    written.Add(field);
                    break;
                default:
                    return false;
            }
        }
        if (setResult == null) return false;
        var used = objects.Values.ToHashSet();
        if (used.Count != objects.Count) return false;
        // the others are not used at all: the object of a store whose value throws (an arm of a
        // switch expression that returns early)
        var unused = instructions.Where(i => !handled.Contains(i) && i.Operand == self && !used.Contains(i)).ToList();
        if (unused.Any(i => !IsUnused(moveNext, stacks, i))) return false;
        // the builder is only for SetResult
        if (objects.Keys.Count(i => FieldOf(i) == builder) != 1) return false;

        // -- the shape is known: rewrite --

        var call = new MethodReference("MoveNext", module.TypeSystem.Void, instance) { HasThis = true };
        var sub = new Inline.Substitution(moveNext, call, module);
        var locals = body.Variables.ToDictionary(v => v, v => new VariableDefinition(sub.Type(v.VariableType)));
        var fields = new Dictionary<FieldDefinition, VariableDefinition>();
        VariableDefinition Local(FieldDefinition field)
        {
            if (!fields.TryGetValue(field, out var local)) fields[field] = local = new VariableDefinition(sub.Type(field.FieldType));
            return local;
        }
        static void Nop(Instruction instruction)
        {
            instruction.OpCode = OpCodes.Nop;
            instruction.Operand = null;
        }

        foreach (var instruction in unused)
        {
            instruction.OpCode = OpCodes.Ldnull;
            instruction.Operand = null;
        }

        // the catch of the builder
        body.ExceptionHandlers.Remove(handler);
        var points = moveNext.DebugInformation.SequencePoints;
        for (var i = points.Count - 1; i >= 0; i--)
            if (Inline.InstructionOf(points[i]) is { } at && handled.Contains(at)) points.RemoveAt(i);
        var after = handler.HandlerEnd;
        foreach (var instruction in handled) instructions.Remove(instruction);
        foreach (var other in body.ExceptionHandlers)
        {
            if (handled.Contains(other.TryEnd)) other.TryEnd = after;
            if (handled.Contains(other.HandlerEnd)) other.HandlerEnd = after;
        }

        var stateLoads = new List<Instruction>();
        foreach (var (instruction, self0) in objects)
        {
            var field = FieldOf(instruction)!;
            Nop(self0);
            if (field == builder)
            {
                Nop(instruction);
                continue;
            }
            if (field == state[0])
            {
                if (instruction.OpCode.Code == Code.Ldfld)
                {
                    instruction.OpCode = OpCodes.Ldc_I4;
                    instruction.Operand = -1;
                    stateLoads.Add(instruction);
                }
                else
                {
                    // `ldc.i4 n; stfld state`
                    instruction.OpCode = OpCodes.Pop;
                    instruction.Operand = null;
                    if (instruction.Previous is { OpCode.Code: Code.Ldc_I4 } constant && self0.Next == constant)
                    {
                        Nop(constant);
                        Nop(instruction);
                    }
                }
                continue;
            }
            if (parameters.TryGetValue(field, out var parameter) && !written.Contains(field))
            {
                instruction.OpCode = OpCodes.Ldarg;
                instruction.Operand = parameter;
                continue;
            }
            instruction.Operand = Local(field);
            instruction.OpCode = instruction.OpCode.Code switch
            {
                Code.Ldfld => OpCodes.Ldloc,
                Code.Ldflda => OpCodes.Ldloca,
                _ => OpCodes.Stloc,
            };
        }

        // builder.SetResult(result) -> RustTask.Ready(result)
        var made = new GenericInstanceMethod(ready);
        made.GenericArguments.Add(((GenericInstanceType)kickoff.ReturnType).GenericArguments[0]);
        setResult.Operand = made;

        // the other operands, in the terms of the method
        foreach (var instruction in instructions)
            instruction.Operand = instruction.Operand switch
            {
                VariableDefinition variable when locals.TryGetValue(variable, out var local) => local,
                TypeReference type => sub.Type(type),
                FieldReference field => sub.Field(field),
                MethodReference method when instruction != setResult => sub.Method(method),
                _ => instruction.Operand,
            };
        foreach (var other in body.ExceptionHandlers)
            if (other.CatchType != null) other.CatchType = sub.Type(other.CatchType);

        // move the body
        var target = kickoff.Body;
        var moved = instructions.ToList();
        var handlers = body.ExceptionHandlers.ToList();
        var moving = points.ToList();
        instructions.Clear();
        body.ExceptionHandlers.Clear();
        points.Clear();
        target.Instructions.Clear();
        target.ExceptionHandlers.Clear();
        target.Variables.Clear();
        kickoff.DebugInformation.SequencePoints.Clear();
        kickoff.DebugInformation.Scope = null;
        kickoff.CustomDebugInformations.Clear();
        foreach (var local in locals.Values) target.Variables.Add(local);
        foreach (var local in fields.Values) target.Variables.Add(local);
        target.InitLocals = true;
        var il = target.GetILProcessor();
        // the parameters whose fields are written
        foreach (var (field, parameter) in parameters)
            if (fields.TryGetValue(field, out var local))
            {
                il.Emit(OpCodes.Ldarg, parameter);
                il.Emit(OpCodes.Stloc, local);
            }
        foreach (var instruction in moved) target.Instructions.Add(instruction);
        foreach (var other in handlers) target.ExceptionHandlers.Add(other);
        foreach (var point in moving) kickoff.DebugInformation.SequencePoints.Add(point);

        FoldState(target, stateLoads);
        ToBranches(target);
        FoldCompletedAwaits.RemoveUnreachable(kickoff);
        FoldCompletedAwaits.RemoveNops(kickoff);
        target.OptimizeMacros();
        return true;
    }

    // whether no instruction pops the value this one pushes: it stays on the stack to a `throw` or
    // a `leave`
    static bool IsUnused(MethodDefinition method, Dictionary<Instruction, Instruction?[]> stacks, Instruction push)
    {
        foreach (var (instruction, stack) in stacks)
        {
            var at = Array.IndexOf(stack, push);
            if (at < 0) continue;
            if (Array.LastIndexOf(stack, push) != at) return false;
            var pops = Inline.Pops(method, instruction, stack.Length);
            if (pops < 0 || at >= stack.Length - pops) return false;
            if (instruction.OpCode.Code is Code.Leave or Code.Leave_S or Code.Throw or Code.Rethrow) continue;
            if (instruction.OpCode.Code is Code.Ret or Code.Endfinally or Code.Endfilter) return false;
            // it is there in each successor (not merged with another value)
            var successors = new List<Instruction?>();
            switch (instruction.Operand)
            {
                case Instruction target: successors.Add(target); break;
                case Instruction[] targets: successors.AddRange(targets); break;
            }
            if (instruction.OpCode.FlowControl != FlowControl.Branch) successors.Add(instruction.Next);
            foreach (var successor in successors)
                if (successor == null || !stacks.TryGetValue(successor, out var next) || at >= next.Length || next[at] != push)
                    return false;
        }
        return true;
    }

    static IEnumerable<Instruction> Range(Instruction start, Instruction? end)
    {
        for (var i = start; i != null && i != end; i = i.Next) yield return i;
    }

    // The state is -1: `ldc.i4 -1; stloc S` at the start, and the uses of S
    static void FoldState(MethodBody body, List<Instruction> loads)
    {
        static void Nop(Instruction instruction)
        {
            instruction.OpCode = OpCodes.Nop;
            instruction.Operand = null;
        }
        foreach (var load in loads)
        {
            if (load.Next is not { OpCode.Code: Code.Stloc, Operand: VariableDefinition local } store) continue;
            if (body.Instructions.Any(i => i != store && i.Operand == local && i.OpCode.Code != Code.Ldloc)) continue;
            var left = false;
            foreach (var use in body.Instructions.Where(i => i.OpCode.Code == Code.Ldloc && i.Operand == local).ToList())
            {
                var next = use.Next;
                switch (next?.OpCode.Code)
                {
                    case Code.Pop:
                        Nop(use);
                        Nop(next);
                        break;
                    case Code.Brtrue:
                        Nop(use);
                        next.OpCode = OpCodes.Br;
                        break;
                    case Code.Brfalse or Code.Switch:
                        Nop(use);
                        Nop(next);
                        break;
                    case Code.Ldc_I4 when next.Next is { OpCode.Code: Code.Pop } first && first.Next is { OpCode.Code: Code.Pop } second:
                        Nop(use);
                        Nop(next);
                        Nop(first);
                        Nop(second);
                        break;
                    case Code.Ldc_I4 when next.Next is { Operand: Instruction } branch && Taken(branch.OpCode.Code, (int)next.Operand) is { } taken:
                        Nop(use);
                        Nop(next);
                        if (taken) branch.OpCode = OpCodes.Br;
                        else Nop(branch);
                        break;
                    default:
                        left = true;
                        break;
                }
            }
            if (left) continue;
            Nop(load);
            Nop(store);
        }
    }

    // whether the branch that compares -1 with the value is taken, or null if it is not one known
    static bool? Taken(Code code, int value) => code switch
    {
        Code.Beq => -1 == value,
        Code.Bne_Un => -1 != value,
        Code.Bge => -1 >= value,
        Code.Bgt => -1 > value,
        Code.Ble => -1 <= value,
        Code.Blt => -1 < value,
        _ => null,
    };

    // the `leave`s that no longer leave a protected region (those of the catch of the builder)
    static void ToBranches(MethodBody body)
    {
        var index = new Dictionary<Instruction, int>();
        for (var i = 0; i < body.Instructions.Count; i++) index[body.Instructions[i]] = i;
        int At(Instruction? instruction) => instruction == null ? body.Instructions.Count : index[instruction];
        foreach (var instruction in body.Instructions)
        {
            if (instruction.OpCode.Code != Code.Leave) continue;
            var at = index[instruction];
            var inside = body.ExceptionHandlers.Any(h =>
                (At(h.TryStart) <= at && at < At(h.TryEnd)) || (At(h.FilterStart ?? h.HandlerStart) <= at && at < At(h.HandlerEnd)));
            if (!inside) instruction.OpCode = OpCodes.Br;
        }
    }
}
