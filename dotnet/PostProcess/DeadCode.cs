using Mono.Cecil;
using Mono.Cecil.Cil;
using Mono.Cecil.Rocks;

namespace PostProcess;

// Removes the code that can never run because it needs a value nothing makes: `isinst T` of a class
// T of this module that no reached code creates gives null, so the branch on it is decided, and the
// side not taken is removed. Most of these are variants of the Rust enums (`v_X`) that VPAI never
// makes: the other operations of an enum of options, the kinds of an error that the runtime does not
// report. The removed code may have been the only code that made another class or called a method, so
// StubUnreached runs again, and this repeats until nothing is folded.
//
// T is taken as created if code outside T uses a constructor (a derived class calls that of its
// base), a static method or a static field of T: the value of a unit variant is made by T itself (its
// static constructor), and got through those. Not taken: value types and interfaces (their name in
// the `isinst` is not that of the class created), the --keep-public namespaces (Unity makes the
// objects), and, if the module calls Activator, the classes with a public parameterless constructor
// (`new T()` of a type parameter).
//
// The `isinst` is folded only where the branch follows it (also through a local variable, `stloc x;
// ldloc x`, that no other path enters between). Runs before the passes that rely on the reached
// instantiations (Monomorphize), which are those of the last run of StubUnreached.
sealed class DeadCode(StubUnreached reachability, IReadOnlyCollection<string> keepPublic) : IPass
{
    public string Name => "dead-code";

    public string Run(ModuleDefinition module)
    {
        int folded = 0, bytes = 0, rounds = 0;
        var types = new HashSet<TypeDefinition>();
        var reached = reachability.ReachedCount;
        while (true)
        {
            var (count, size) = Fold(module, types);
            if (count == 0) break;
            folded += count;
            bytes += size;
            rounds++;
            reachability.Run(module);
        }
        return $"{folded} tests of {types.Count} classes never created folded ({bytes} bytes of IL) in {rounds} rounds, {reached - reachability.ReachedCount} methods no longer reached";
    }

    (int Count, int Bytes) Fold(ModuleDefinition module, HashSet<TypeDefinition> folded)
    {
        var created = new HashSet<TypeDefinition>();
        var tests = new List<(MethodDefinition Method, Instruction Test, TypeDefinition Type)>();
        var activator = false;
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            foreach (var instruction in method.Body.Instructions)
            {
                if (instruction.OpCode.Code == Code.Isinst)
                {
                    if (((TypeReference)instruction.Operand).GetElementType() is TypeDefinition { IsValueType: false, IsInterface: false } tested)
                        tests.Add((method, instruction, tested));
                    continue;
                }
                if (instruction.Operand is not MemberReference member || member is TypeReference) continue;
                if (member.DeclaringType.FullName == "System.Activator") activator = true;
                if (instruction.OpCode.Code is Code.Newobj or Code.Call or Code.Ldftn or Code.Ldsfld or Code.Ldsflda
                    && member.DeclaringType.GetElementType() is TypeDefinition owner && owner != type)
                    created.Add(owner);
            }
        }

        bool NeverCreated(TypeDefinition type) => !created.Contains(type) && !IsKept(type)
            && !(activator && type.Methods.Any(m => m.IsConstructor && !m.IsStatic && m.IsPublic && m.Parameters.Count == 0));

        int count = 0, bytes = 0;
        foreach (var group in tests.Where(t => NeverCreated(t.Type)).GroupBy(t => t.Method))
        {
            var method = group.Key;
            var body = method.Body;
            var before = FoldCompletedAwaits.Size(body);
            var done = 0;
            body.SimplifyMacros();
            foreach (var (_, test, type) in group)
            {
                if (!FoldTest(body, test)) continue;
                folded.Add(type);
                done++;
            }
            if (done != 0)
            {
                FoldCompletedAwaits.RemoveUnreachable(method);
                RemoveUnusedLoads(method);
                FoldCompletedAwaits.RemoveNops(method);
                RemoveUnusedVariables(method);
            }
            body.OptimizeMacros();
            count += done;
            bytes += before - FoldCompletedAwaits.Size(body);
        }
        return (count, bytes);
    }

    bool IsKept(TypeDefinition type)
    {
        while (type.DeclaringType != null) type = type.DeclaringType;
        return keepPublic.Contains(type.Namespace);
    }

    // `isinst T; [stloc x; ldloc x;] brfalse L` -> `pop; [ldnull; stloc x;] br L`, and of brtrue
    // without the branch; false (and nothing changed) if another instruction follows
    static bool FoldTest(MethodBody body, Instruction test)
    {
        var targets = Targets(body);
        var branch = test.Next;
        Instruction? store = null;
        if (branch is { OpCode.Code: Code.Stloc, Next: { OpCode.Code: Code.Ldloc } load } && load.Operand == branch.Operand)
        {
            if (targets.Contains(branch) || targets.Contains(load)) return false;
            store = branch;
            branch = load.Next;
        }
        if (branch?.OpCode.Code is not (Code.Brfalse or Code.Brtrue) || targets.Contains(branch)) return false;

        var il = body.GetILProcessor();
        test.OpCode = OpCodes.Pop;
        test.Operand = null;
        if (store != null)
        {
            il.InsertBefore(store, il.Create(OpCodes.Ldnull));
            body.Instructions.Remove(store.Next);
        }
        if (branch.OpCode.Code == Code.Brfalse) branch.OpCode = OpCodes.Br;
        else
        {
            branch.OpCode = OpCodes.Nop;
            branch.Operand = null;
        }
        return true;
    }

    static HashSet<Instruction> Targets(MethodBody body)
    {
        var targets = new HashSet<Instruction>();
        foreach (var instruction in body.Instructions)
        {
            if (instruction.Operand is Instruction target) targets.Add(target);
            else if (instruction.Operand is Instruction[] several) targets.UnionWith(several);
        }
        foreach (var handler in body.ExceptionHandlers)
            foreach (var at in new[] { handler.TryStart, handler.TryEnd, handler.HandlerStart, handler.HandlerEnd, handler.FilterStart })
                if (at != null) targets.Add(at);
        return targets;
    }

    // `ldloc x; pop`, the value that was tested
    static void RemoveUnusedLoads(MethodDefinition method)
    {
        var body = method.Body;
        var targets = Targets(body);
        foreach (var pop in body.Instructions.Where(i => i.OpCode.Code == Code.Pop).ToList())
        {
            if (targets.Contains(pop) || pop.Previous is not { OpCode.Code: Code.Ldloc or Code.Ldarg or Code.Dup } load) continue;
            foreach (var instruction in new[] { load, pop })
            {
                instruction.OpCode = OpCodes.Nop;
                instruction.Operand = null;
            }
        }
    }

    // the local variables of the removed code
    static void RemoveUnusedVariables(MethodDefinition method)
    {
        var body = method.Body;
        var used = body.Instructions.Select(i => i.Operand).OfType<VariableDefinition>().ToHashSet();
        var unused = body.Variables.Where(v => !used.Contains(v)).ToList();
        if (method.DebugInformation.Scope is { } scope) StaticWitnesses.DropScope(scope, unused);
        foreach (var variable in unused) body.Variables.Remove(variable);
    }
}
