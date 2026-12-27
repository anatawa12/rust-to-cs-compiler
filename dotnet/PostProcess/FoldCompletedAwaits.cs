using Mono.Cecil;
using Mono.Cecil.Cil;
using Mono.Cecil.Rocks;

namespace PostProcess;

// Folds the awaits of the async methods of RustTask (the state machines of the builder
// `r2CsRuntime.RustTaskBuilder<T>`) on tasks that are complete when they are awaited.
//
// The C# compiler writes an `await` as
//
//     <task>; callvirt GetAwaiter; stloc V; ldloc V; callvirt get_IsCompleted; brtrue CONTINUE
//     <suspend: store the state n and V in fields; builder.AwaitOnCompleted(ref V, ref this); leave>
//     RESUME: <V from the field; the state back to -1>
//     CONTINUE: ldloc V; callvirt GetResult
//
// and the start of MoveNext (and of each try that holds awaits) branches to RESUME when the state is
// n. A RustTask starts when it is awaited (GetAwaiter runs the state machine), so the task of an
// async method whose awaits are all folded has completed when `IsCompleted` is read: the branch is
// always taken. It becomes `br CONTINUE`, the dispatch to RESUME goes (no code stores n any more),
// and the suspension and the resumption, now unreachable, are removed, with the awaiter fields that
// are no longer used.
//
// The tasks taken as complete, found as the greatest fixed point (see Run):
// - those of an async method whose state machine awaits only such tasks, and the tasks of its
//   parameters (the combinators: `map_ok` etc.) when the arguments of the call are such tasks (the
//   instruction that pushes an argument is found by following the stack through the method),
// - those of a method that returns `RustTask.Ready(..)` or such a task (the hand-written IO, whose
//   operations run when they are called: FuturesUtil/Io.cs, exstd/extokio),
// - those of an interface method of this assembly whose implementations in it are all such methods
//   (the witnesses: a call `default(W).m_F(..)` of a type parameter W). Only those outside the
//   --keep-public namespaces: none outside implements them.
//
// The state machines that no longer suspend become plain methods in SyncStateMachines.cs.
//
// The behavior is that of the await: GetResult gives the value, or throws the exception of the task.
sealed class FoldCompletedAwaits(IReadOnlyCollection<string> keepPublic) : IPass
{
    public string Name => "fold-completed-awaits";

    const string Builder = "r2CsRuntime.RustTaskBuilder`1";
    const string Task = "r2CsRuntime.RustTask`1";

    readonly Dictionary<MethodDefinition, bool> _completed = new();
    readonly HashSet<MethodDefinition> _computing = new();
    int _assumed;
    // the MoveNext of each state machine that does not suspend if the tasks of these parameters of
    // its kickoff method are complete (the combinators, `map_ok` etc., await their argument)
    readonly Dictionary<MethodDefinition, HashSet<int>> _syncMachines = new();
    readonly Dictionary<TypeDefinition, MethodDefinition> _kickoffOf = new();
    // the state machine of each kickoff method (the method that starts it), and its MoveNext
    readonly Dictionary<MethodDefinition, TypeDefinition> _machineOf = new();
    readonly Dictionary<TypeDefinition, MethodDefinition> _moveNext = new();
    readonly Dictionary<TypeDefinition, List<Await>> _awaits = new();
    readonly Dictionary<MethodDefinition, List<MethodDefinition>> _implementations = new();

    // Source: the call that makes the task, or the load of the field that holds a parameter (Parameter)
    sealed record Await(Instruction Source, int Parameter, Instruction GetAwaiter, Instruction Branch, Instruction Resume);

    public string Run(ModuleDefinition module)
    {
        foreach (var type in module.GetTypes())
        {
            if (!type.Fields.Any(f => !f.IsStatic && f.FieldType.GetElementType().FullName == Builder)) continue;
            var moveNext = type.Methods.FirstOrDefault(m => m.Name == "MoveNext" && m.HasBody);
            if (moveNext == null) continue;
            _moveNext[type] = moveNext;
        }
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            foreach (var instruction in method.Body.Instructions)
                if (instruction.Operand is GenericInstanceMethod { Name: "Start" } start && start.DeclaringType.GetElementType().FullName == Builder
                    && start.GenericArguments[0].GetElementType().Resolve() is { } machine && _moveNext.ContainsKey(machine))
                {
                    _machineOf[method] = machine;
                    _kickoffOf[machine] = method;
                }
        }
        foreach (var type in _moveNext.Keys.ToList()) _awaits[type] = FindAwaits(_moveNext[type], _kickoffOf.GetValueOrDefault(type));
        CollectImplementations(module);

        // the greatest fixed point: from all the state machines that await only RustTasks, remove those
        // that await a task not complete, until none is removed. A cycle (a witness of `&mut W` that
        // awaits the method of W, a recursion) is taken as complete: a run is finite, and at its end
        // is an await that is complete without the cycle.
        foreach (var (machine, awaits) in _awaits)
            if (Parameters(_moveNext[machine], awaits) is { } parameters) _syncMachines[_moveNext[machine]] = parameters;
        bool changed;
        do
        {
            changed = false;
            _completed.Clear();
            foreach (var (machine, awaits) in _awaits)
            {
                var moveNext = _moveNext[machine];
                if (!_syncMachines.ContainsKey(moveNext)) continue;
                if (awaits.All(a => a.Parameter >= 0 || IsComplete(a.Source, moveNext))) continue;
                _syncMachines.Remove(moveNext);
                changed = true;
            }
        } while (changed);

        int folded = 0, machines = 0, bytes = 0, fields = 0;
        foreach (var (machine, awaits) in _awaits)
        {
            var moveNext = _moveNext[machine];
            var foldable = awaits.Where(a => a.Parameter < 0 && IsComplete(a.Source, moveNext)).ToList();
            if (foldable.Count == 0) continue;
            var before = Size(moveNext.Body);
            Fold(moveNext, foldable);
            moveNext.Body.OptimizeMacros();
            bytes += before - Size(moveNext.Body);
            folded += foldable.Count;
            if (foldable.Count == awaits.Count) machines++;
        }
        fields += RemoveUnusedFields(module);
        // R2CS_FOLD_DEBUG=1: the callees of the awaits not folded
        if (Environment.GetEnvironmentVariable("R2CS_FOLD_DEBUG") != null)
        {
            var callees = new Dictionary<string, int>();
            foreach (var (machine, awaits) in _awaits)
            foreach (var a in awaits.Where(a => a.Parameter < 0 && !IsComplete(a.Source, _moveNext[machine])))
            {
                var reference = (MethodReference)a.Source.Operand;
                var key = reference.DeclaringType.GetElementType().Name + "::" + reference.Name;
                callees[key] = callees.GetValueOrDefault(key) + 1;
            }
            foreach (var (callee, count) in callees.OrderByDescending(x => x.Value)) Console.WriteLine($"fold-completed-awaits: not folded: {count} {callee}");
        }
        return $"{folded} awaits of complete tasks folded ({bytes} bytes of IL), {machines} state machines no longer suspend, {fields} fields removed";
    }

    // the parameters whose tasks the state machine awaits, or null if it awaits other than RustTasks
    static HashSet<int>? Parameters(MethodDefinition moveNext, List<Await> awaits)
    {
        // any other await (of a .NET task) may suspend
        var getAwaiters = moveNext.Body.Instructions.Count(i => i.Operand is MethodReference { Name: "GetAwaiter" });
        if (getAwaiters != awaits.Count) return null;
        return awaits.Where(a => a.Parameter >= 0).Select(a => a.Parameter).ToHashSet();
    }

    static List<Await> FindAwaits(MethodDefinition moveNext, MethodDefinition? kickoff)
    {
        var awaits = new List<Await>();
        foreach (var getAwaiter in moveNext.Body.Instructions)
        {
            if (getAwaiter.Operand is not MethodReference { Name: "GetAwaiter" } reference || reference.DeclaringType.GetElementType().FullName != Task) continue;
            var source = getAwaiter.Previous;
            var parameter = -1;
            // `ldarg.0; ldfld p`: the field of a parameter p of the kickoff method (named as it)
            if (source?.OpCode.Code == Code.Ldfld && source.Previous?.OpCode.Code == Code.Ldarg_0 && kickoff != null
                && kickoff.Parameters.FirstOrDefault(p => p.Name == ((FieldReference)source.Operand).Name) is { } hoisted)
                parameter = hoisted.Index + (kickoff.HasThis ? 1 : 0);
            else if (source?.OpCode.Code is not (Code.Call or Code.Callvirt)) continue;
            // stloc V; ldloc V; callvirt get_IsCompleted; brtrue CONTINUE
            var store = getAwaiter.Next;
            var load = store?.Next;
            var isCompleted = load?.Next;
            var branch = isCompleted?.Next;
            if (!IsStore(store) || !IsLoad(load) || Local(moveNext, store!) != Local(moveNext, load!)) continue;
            if (isCompleted!.Operand is not MethodReference { Name: "get_IsCompleted" }) continue;
            if (branch!.OpCode.Code is not (Code.Brtrue or Code.Brtrue_S)) continue;
            var resume = Resume(branch);
            if (resume == null) continue;
            awaits.Add(new Await(source!, parameter, getAwaiter, branch, resume));
        }
        return awaits;
    }

    // the first instruction after the `leave` that ends the suspension
    static Instruction? Resume(Instruction branch)
    {
        var target = (Instruction)branch.Operand;
        for (var i = branch.Next; i != null && i != target; i = i.Next)
            if (i.OpCode.Code is Code.Leave or Code.Leave_S)
                return i.Next != target ? i.Next : null;
        return null;
    }

    // the task the call makes in the method is complete
    bool IsComplete(Instruction source, MethodDefinition method)
    {
        if (source.OpCode.Code is not (Code.Call or Code.Callvirt) || source.Operand is not MethodReference reference) return false;
        if (!IsComplete(reference, source.OpCode.Code == Code.Callvirt)) return false;
        // and the tasks it awaits of its arguments
        if (Resolve(reference) is { } callee && _machineOf.TryGetValue(callee, out var machine))
        {
            // taken as complete in a cycle, but no longer in the set
            if (!_syncMachines.TryGetValue(_moveNext[machine], out var parameters)) return false;
            foreach (var parameter in parameters)
                if (Producer(method, source, parameter) is not { } producer || !IsComplete(producer, method))
                    return false;
        }
        return true;
    }

    static MethodDefinition? Resolve(MethodReference reference)
    {
        try { return reference.Resolve(); }
        catch (AssemblyResolutionException) { return null; }
    }

    readonly Dictionary<MethodDefinition, Dictionary<Instruction, Instruction?[]>?> _stacks = new();

    // the instruction that pushes the argument of the call, if it is the same on all paths
    Instruction? Producer(MethodDefinition method, Instruction call, int argument)
    {
        if (!_stacks.TryGetValue(method, out var stacks)) _stacks[method] = stacks = Stacks(method);
        if (stacks == null || !stacks.TryGetValue(call, out var stack)) return null;
        var reference = (MethodReference)call.Operand;
        var arity = reference.Parameters.Count + (reference.HasThis ? 1 : 0);
        return stack.Length < arity ? null : stack[stack.Length - arity + argument];
    }

    // the instruction that pushed each value on the stack before each instruction (null where the
    // paths that join there differ), or null if the depths do not agree
    internal static Dictionary<Instruction, Instruction?[]>? Stacks(MethodDefinition method)
    {
        var body = method.Body;
        var stacks = new Dictionary<Instruction, Instruction?[]>();
        var work = new Stack<Instruction>();
        bool Merge(Instruction? at, Instruction?[] stack)
        {
            if (at == null) return true;
            if (!stacks.TryGetValue(at, out var known))
            {
                stacks[at] = stack;
                work.Push(at);
                return true;
            }
            if (known.Length != stack.Length) return false;
            var changed = false;
            for (var i = 0; i < known.Length; i++)
                if (known[i] != null && known[i] != stack[i]) { known[i] = null; changed = true; }
            if (changed) work.Push(at);
            return true;
        }
        Merge(body.Instructions[0], []);
        foreach (var handler in body.ExceptionHandlers)
        {
            Merge(handler.HandlerStart, handler.HandlerType is ExceptionHandlerType.Catch or ExceptionHandlerType.Filter ? [null] : []);
            if (handler.FilterStart != null) Merge(handler.FilterStart, [null]);
        }
        while (work.Count != 0)
        {
            var instruction = work.Pop();
            var stack = stacks[instruction];
            var pops = Inline.Pops(method, instruction, stack.Length);
            if (pops < 0 || pops > stack.Length) return null;
            Instruction?[] after;
            if (instruction.OpCode.Code == Code.Dup) after = [.. stack, stack[^1]];
            else
            {
                var pushes = Inline.Pushes(instruction);
                after = [.. stack[..^pops], .. Enumerable.Repeat(pushes == 1 ? instruction : null, pushes)];
            }
            switch (instruction.Operand)
            {
                case Instruction target when instruction.OpCode.Code is Code.Leave or Code.Leave_S:
                    if (!Merge(target, [])) return null;
                    break;
                case Instruction target:
                    if (!Merge(target, after)) return null;
                    break;
                case Instruction[] targets:
                    foreach (var target in targets) if (!Merge(target, after)) return null;
                    break;
            }
            if (instruction.OpCode.FlowControl is not (FlowControl.Branch or FlowControl.Return or FlowControl.Throw)
                && instruction.OpCode.Code is not (Code.Endfinally or Code.Endfilter or Code.Leave or Code.Leave_S))
                if (!Merge(instruction.Next, after)) return null;
        }
        return stacks;
    }

    bool IsComplete(MethodReference reference, bool virtualCall)
    {
        MethodDefinition? method;
        try { method = reference.Resolve(); }
        catch (AssemblyResolutionException) { return false; }
        if (method == null) return false;
        if (method.FullName == "r2CsRuntime.RustTask`1<T> r2CsRuntime.RustTask::Ready(T)") return true;
        if (method.Module != reference.Module && method.Module != null && !IsSameModule(method, reference)) return false;
        if (_completed.TryGetValue(method, out var known)) return known;
        // a cycle is complete (the greatest fixed point). A result that took that is not kept: it
        // may not hold once the method in the cycle is found not complete
        if (!_computing.Add(method))
        {
            _assumed++;
            return true;
        }
        var assumed = _assumed;
        var result = Compute(method, virtualCall);
        _computing.Remove(method);
        if (!result || assumed == _assumed) _completed[method] = result;
        return result;
    }

    static bool IsSameModule(MethodDefinition method, MethodReference reference) => method.Module == reference.Module;

    bool Compute(MethodDefinition method, bool virtualCall)
    {
        if (method.DeclaringType.IsInterface)
        {
            if (keepPublic.Contains(method.DeclaringType.Namespace) || !_implementations.TryGetValue(method, out var implementations) || implementations.Count == 0)
                return false;
            return implementations.All(m => IsComplete(m, false));
        }
        // a call of an overridable method may run an override
        if (virtualCall && method.IsVirtual && !method.IsFinal && !method.DeclaringType.IsSealed && !method.DeclaringType.IsValueType) return false;
        if (!method.HasBody) return false;
        if (_machineOf.TryGetValue(method, out var machine)) return _syncMachines.ContainsKey(_moveNext[machine]);
        // returns only complete tasks: each `ret` right after the call that made the task
        foreach (var instruction in method.Body.Instructions)
        {
            if (instruction.OpCode.Code != Code.Ret) continue;
            var previous = instruction.Previous;
            if (previous == null || !IsComplete(previous, method)) return false;
        }
        return method.ReturnType.GetElementType().FullName == Task;
    }

    // the methods of this assembly that implement each interface method of it
    void CollectImplementations(ModuleDefinition module)
    {
        foreach (var type in module.GetTypes())
        foreach (var implemented in type.Interfaces)
        {
            var definition = implemented.InterfaceType.Resolve();
            if (definition == null || definition.Module != module) continue;
            foreach (var slot in definition.Methods)
            {
                var explicitly = type.Methods.Where(m => m.Overrides.Any(o => o.Name == slot.Name && o.DeclaringType.GetElementType().Resolve() == definition)).ToList();
                // implicitly: all the methods that may be the one, by the name and the counts
                var candidates = explicitly.Count != 0 ? explicitly
                    : type.Methods.Where(m => m.IsVirtual && m.Name == slot.Name && m.Parameters.Count == slot.Parameters.Count && m.GenericParameters.Count == slot.GenericParameters.Count).ToList();
                if (!_implementations.TryGetValue(slot, out var list)) _implementations[slot] = list = [];
                // a slot without an implementation here (a default method, or one of a base type) is not known
                if (candidates.Count == 0 || candidates.Any(m => !m.HasBody)) { list.Add(slot); continue; }
                list.AddRange(candidates);
            }
        }
    }

    static void Fold(MethodDefinition moveNext, List<Await> awaits)
    {
        var body = moveNext.Body;
        Inline.AttachSequencePoints(moveNext);
        body.SimplifyMacros();
        var il = body.GetILProcessor();
        foreach (var a in awaits)
        {
            // ldloc V; callvirt get_IsCompleted; brtrue CONTINUE  ->  br CONTINUE
            var isCompleted = a.Branch.Previous;
            var load = isCompleted.Previous;
            load.OpCode = OpCodes.Nop;
            load.Operand = null;
            isCompleted.OpCode = OpCodes.Nop;
            isCompleted.Operand = null;
            a.Branch.OpCode = OpCodes.Br;
            RemoveDispatch(moveNext, il, a.Resume);
        }
        RemoveUnreachable(moveNext);
        RemoveNops(moveNext);
    }

    // the branches to the resumption (the dispatch by the state), and to the `br` to it of the Debug build
    static void RemoveDispatch(MethodDefinition moveNext, ILProcessor il, Instruction resume)
    {
        foreach (var instruction in moveNext.Body.Instructions.ToList())
        {
            if (instruction.Operand is Instruction[] targets)
            {
                for (var i = 0; i < targets.Length; i++)
                    if (targets[i] == resume) targets[i] = instruction.Next;
            }
            else if (instruction.Operand == resume)
            {
                switch (instruction.OpCode.StackBehaviourPop)
                {
                    case StackBehaviour.Popi:
                        instruction.OpCode = OpCodes.Pop;
                        instruction.Operand = null;
                        break;
                    case StackBehaviour.Pop1_pop1:
                        instruction.OpCode = OpCodes.Pop;
                        instruction.Operand = null;
                        il.InsertAfter(instruction, il.Create(OpCodes.Pop));
                        break;
                    case StackBehaviour.Pop0 when instruction.OpCode.Code == Code.Br && instruction.Previous?.OpCode.FlowControl is FlowControl.Branch or FlowControl.Return or FlowControl.Throw:
                        RemoveDispatch(moveNext, il, instruction);
                        break;
                    default:
                        throw new InvalidOperationException($"{moveNext.FullName}: {instruction} branches to a resumption");
                }
            }
        }
    }

    // the instructions that no path from the start reaches, and the handlers of the trys they were
    internal static void RemoveUnreachable(MethodDefinition method)
    {
        var body = method.Body;
        var reached = new HashSet<Instruction>();
        var work = new Stack<Instruction>();
        void Reach(Instruction? instruction)
        {
            if (instruction != null && reached.Add(instruction)) work.Push(instruction);
        }
        Reach(body.Instructions[0]);
        bool changed;
        do
        {
            while (work.Count != 0)
            {
                var instruction = work.Pop();
                switch (instruction.Operand)
                {
                    case Instruction target: Reach(target); break;
                    case Instruction[] targets: foreach (var target in targets) Reach(target); break;
                }
                if (instruction.OpCode.FlowControl is not (FlowControl.Branch or FlowControl.Return or FlowControl.Throw)
                    && instruction.OpCode.Code is not (Code.Endfinally or Code.Endfilter or Code.Leave or Code.Leave_S))
                    Reach(instruction.Next);
            }
            changed = false;
            foreach (var handler in body.ExceptionHandlers)
            {
                if (reached.Contains(handler.HandlerStart)) continue;
                if (!InRange(body, handler.TryStart, handler.TryEnd).Any(reached.Contains)) continue;
                Reach(handler.HandlerStart);
                Reach(handler.FilterStart);
                changed = true;
            }
        } while (changed || work.Count != 0);

        var dead = body.Instructions.Where(i => !reached.Contains(i)).ToHashSet();
        if (dead.Count == 0) return;
        Instruction? NextLive(Instruction? instruction)
        {
            while (instruction != null && dead.Contains(instruction)) instruction = instruction.Next;
            return instruction;
        }
        foreach (var handler in body.ExceptionHandlers.ToList())
        {
            if (!reached.Contains(handler.HandlerStart))
            {
                body.ExceptionHandlers.Remove(handler);
                continue;
            }
            handler.TryStart = NextLive(handler.TryStart);
            handler.TryEnd = NextLive(handler.TryEnd);
            handler.HandlerEnd = NextLive(handler.HandlerEnd);
        }
        var points = method.DebugInformation.SequencePoints;
        for (var i = points.Count - 1; i >= 0; i--)
            if (Inline.InstructionOf(points[i]) is { } at && dead.Contains(at)) points.RemoveAt(i);
        foreach (var instruction in dead) body.Instructions.Remove(instruction);
    }

    static IEnumerable<Instruction> InRange(MethodBody body, Instruction start, Instruction? end)
    {
        for (var i = start; i != null && i != end; i = i.Next) yield return i;
    }

    // the nops left by Fold, and the branches to the next instruction
    internal static void RemoveNops(MethodDefinition method)
    {
        var body = method.Body;
        var marked = method.DebugInformation.SequencePoints.Select(Inline.InstructionOf).ToHashSet();
        foreach (var instruction in body.Instructions.ToList())
        {
            var removable = instruction.OpCode == OpCodes.Nop
                || (instruction.OpCode == OpCodes.Br && instruction.Operand == instruction.Next);
            if (!removable || instruction.Next == null) continue;
            if (marked.Contains(instruction)) continue;
            Retarget(body, instruction, instruction.Next);
            body.Instructions.Remove(instruction);
        }
    }

    internal static void Retarget(MethodBody body, Instruction from, Instruction to)
    {
        foreach (var instruction in body.Instructions)
        {
            if (instruction.Operand == from) instruction.Operand = to;
            else if (instruction.Operand is Instruction[] targets)
                for (var i = 0; i < targets.Length; i++)
                    if (targets[i] == from) targets[i] = to;
        }
        foreach (var handler in body.ExceptionHandlers)
        {
            if (handler.TryStart == from) handler.TryStart = to;
            if (handler.TryEnd == from) handler.TryEnd = to;
            if (handler.HandlerStart == from) handler.HandlerStart = to;
            if (handler.HandlerEnd == from) handler.HandlerEnd = to;
            if (handler.FilterStart == from) handler.FilterStart = to;
        }
    }

    // the instance fields of the state machines that no instruction uses any more
    int RemoveUnusedFields(ModuleDefinition module)
    {
        var used = new HashSet<FieldDefinition>();
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            foreach (var instruction in method.Body.Instructions)
                if (instruction.Operand is FieldReference field && field.Resolve() is { } definition)
                    used.Add(definition);
        }
        var removed = 0;
        foreach (var machine in _moveNext.Keys)
        foreach (var field in machine.Fields.ToList())
        {
            if (field.IsStatic || used.Contains(field)) continue;
            machine.Fields.Remove(field);
            removed++;
        }
        return removed;
    }

    // the size the body is written at (CodeSize is that of the body read)
    internal static int Size(MethodBody body) => body.Instructions.Sum(i => i.GetSize());

    static bool IsStore(Instruction? instruction) => instruction?.OpCode.Code is Code.Stloc or Code.Stloc_S or Code.Stloc_0 or Code.Stloc_1 or Code.Stloc_2 or Code.Stloc_3;
    static bool IsLoad(Instruction? instruction) => instruction?.OpCode.Code is Code.Ldloc or Code.Ldloc_S or Code.Ldloc_0 or Code.Ldloc_1 or Code.Ldloc_2 or Code.Ldloc_3;

    static int Local(MethodDefinition method, Instruction instruction) => instruction.OpCode.Code switch
    {
        Code.Stloc_0 or Code.Ldloc_0 => 0,
        Code.Stloc_1 or Code.Ldloc_1 => 1,
        Code.Stloc_2 or Code.Ldloc_2 => 2,
        Code.Stloc_3 or Code.Ldloc_3 => 3,
        _ => ((VariableDefinition)instruction.Operand).Index,
    };
}
