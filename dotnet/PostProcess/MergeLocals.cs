using Mono.Cecil;
using Mono.Cecil.Cil;
using Mono.Cecil.Rocks;

namespace PostProcess;

// Merges the locals of a method that have the same type and never hold a value at the same time,
// for the size: each local is a type in the signature of the locals (#Blob), and the C# compiler
// (and Inline, for the arguments of the bodies it inlines) gives each variable its own.
//
// Two locals of a type are merged when neither is live where the other is written (a backward
// liveness over the instructions, with edges from the instructions of a `try` to its handlers, and
// from `endfinally` to every `leave` target and handler). A local whose address is taken
// (`ldloca`) is live until that address is consumed, which has to be by a call, a field access or
// `initobj` / `ldobj` / `stobj` in a straight line (through `ldflda`): `initobj`, the constructor
// it is the `this` of and a call it is an `out` argument of (`TryHelper.Unwrap` for `?` of a value) write it. Not merged: a local read before it is written (it relies on the zeroing of
// the locals), one whose address is kept otherwise, and pinned ones. The witnesses (empty structs,
// see DropWitnessInit) have no value, so all the locals of a witness type are one.
//
// Runs before DropWitnessInit, which knows the witness type parameters by their names.
sealed class MergeLocals : IPass
{
    public string Name => "merge-locals";

    public string Run(ModuleDefinition module)
    {
        int before = 0, removed = 0;
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody || method.Body.Variables.Count < 2) continue;
            before += method.Body.Variables.Count;
            method.Body.SimplifyMacros();
            removed += Merge(method);
            method.Body.OptimizeMacros();
        }
        return $"{removed} of {before} locals merged into others";
    }

    static int Merge(MethodDefinition method)
    {
        var body = method.Body;
        var variables = body.Variables;
        var instructions = body.Instructions;
        var count = instructions.Count;
        var n = variables.Count;
        var index = new Dictionary<Instruction, int>();
        for (var i = 0; i < count; i++) index[instructions[i]] = i;

        var witness = new bool[n];
        var excluded = new bool[n];
        for (var v = 0; v < n; v++)
        {
            var type = variables[v].VariableType;
            if (variables[v].IsPinned || type.IsPinned) { excluded[v] = true; continue; }
            try { witness[v] = DropWitnessInit.IsWitness(type); } catch { witness[v] = false; }
        }

        var depths = Inline.StackDepths(method);
        var words = (n + 63) / 64;
        var use = new ulong[count][];
        var def = new ulong[count][];
        for (var i = 0; i < count; i++) { use[i] = new ulong[words]; def[i] = new ulong[words]; }

        var targeted = new HashSet<Instruction>();
        foreach (var instruction in instructions)
        {
            if (instruction.Operand is Instruction target) targeted.Add(target);
            else if (instruction.Operand is Instruction[] targets) targeted.UnionWith(targets);
        }
        foreach (var handler in body.ExceptionHandlers)
        {
            foreach (var x in new[] { handler.TryStart, handler.TryEnd, handler.HandlerStart, handler.HandlerEnd, handler.FilterStart })
                if (x != null) targeted.Add(x);
        }

        for (var i = 0; i < count; i++)
        {
            var instruction = instructions[i];
            if (instruction.Operand is not VariableDefinition variable) continue;
            var v = variable.Index;
            if (witness[v]) continue;
            switch (instruction.OpCode.Code)
            {
                case Code.Ldloc:
                    Set(use[i], v);
                    break;
                case Code.Stloc:
                    Set(def[i], v);
                    break;
                case Code.Ldloca:
                    if (depths == null || !AddressUse(method, instructions, i, depths, targeted, use, def, v)) excluded[v] = true;
                    break;
                default:
                    excluded[v] = true;
                    break;
            }
        }
        if (depths == null)
            for (var v = 0; v < n; v++) if (!witness[v]) excluded[v] = true;

        // successors
        var successors = new List<int>[count];
        var leaves = new List<(int, int)>();
        var handlerStarts = body.ExceptionHandlers.SelectMany(h => new[] { h.HandlerStart, h.FilterStart }).Where(x => x != null).Select(x => index[x!]).ToList();
        foreach (var instruction in instructions)
            if (instruction.OpCode.Code is Code.Leave && instruction.Operand is Instruction target) leaves.Add((index[instruction], index[target]));
        for (var i = 0; i < count; i++)
        {
            var list = successors[i] = [];
            var instruction = instructions[i];
            var opcode = instruction.OpCode;
            switch (instruction.Operand)
            {
                case Instruction target when opcode.FlowControl is FlowControl.Branch or FlowControl.Cond_Branch:
                    list.Add(index[target]);
                    break;
                case Instruction[] targets:
                    list.AddRange(targets.Select(x => index[x]));
                    break;
            }
            // to where the `leave`s out of its `try` go (an exception goes on to the handlers of the
            // `try`s around it, by the edges below)
            if (opcode.Code is Code.Endfinally)
            {
                foreach (var handler in body.ExceptionHandlers)
                {
                    var start = index[handler.HandlerStart];
                    var end = handler.HandlerEnd == null ? count : index[handler.HandlerEnd];
                    if (i < start || i >= end) continue;
                    var tryStart = index[handler.TryStart];
                    var tryEnd = index[handler.TryEnd];
                    foreach (var (leave, target) in leaves)
                        if (leave >= tryStart && leave < tryEnd && (target < tryStart || target >= tryEnd)) list.Add(target);
                }
            }
            var ends = opcode.FlowControl is FlowControl.Branch or FlowControl.Return or FlowControl.Throw || opcode.Code is Code.Endfinally or Code.Endfilter or Code.Leave;
            if (!ends && i + 1 < count) list.Add(i + 1);
            foreach (var handler in body.ExceptionHandlers)
            {
                var start = index[handler.TryStart];
                var end = handler.TryEnd == null ? count : index[handler.TryEnd];
                if (i < start || i >= end) continue;
                list.Add(index[handler.HandlerStart]);
                if (handler.FilterStart != null) list.Add(index[handler.FilterStart]);
            }
            if (opcode.Code == Code.Endfilter) list.AddRange(handlerStarts);
        }

        // liveness
        var liveIn = new ulong[count][];
        var liveOut = new ulong[count][];
        for (var i = 0; i < count; i++) { liveIn[i] = new ulong[words]; liveOut[i] = new ulong[words]; }
        bool changed;
        do
        {
            changed = false;
            for (var i = count - 1; i >= 0; i--)
            {
                var o = liveOut[i];
                foreach (var s in successors[i])
                    for (var w = 0; w < words; w++) o[w] |= liveIn[s][w];
                var li = liveIn[i];
                for (var w = 0; w < words; w++)
                {
                    var value = use[i][w] | (o[w] & ~def[i][w]);
                    if (value != li[w]) { li[w] = value; changed = true; }
                }
            }
        } while (changed);

        // read before written
        for (var v = 0; v < n; v++)
            if (Get(liveIn[0], v)) excluded[v] = true;

        var interferes = new HashSet<(int, int)>();
        for (var i = 0; i < count; i++)
        {
            // what an instruction writes interferes with what is live after it, and with what else
            // it writes (the `out` arguments of a call)
            for (var d = 0; d < n; d++)
            {
                if (!Get(def[i], d)) continue;
                for (var v = 0; v < n; v++)
                    if (v != d && (Get(liveOut[i], v) || Get(def[i], v))) { interferes.Add((d, v)); interferes.Add((v, d)); }
            }
        }

        // the first local of each type, and those that can share it
        var replacement = new VariableDefinition?[n];
        var slots = new Dictionary<string, List<(int Slot, List<int> Members)>>();
        for (var v = 0; v < n; v++)
        {
            if (excluded[v] && !witness[v]) continue;
            var key = TreeShake.Canonical(variables[v].VariableType, null);
            if (!slots.TryGetValue(key, out var list)) slots[key] = list = [];
            var placed = false;
            foreach (var (slot, members) in list)
            {
                if (!witness[v] && members.Any(m => interferes.Contains((m, v)))) continue;
                members.Add(v);
                replacement[v] = variables[slot];
                placed = true;
                break;
            }
            if (!placed) list.Add((v, [v]));
        }

        var merged = 0;
        for (var v = 0; v < n; v++) if (replacement[v] != null) merged++;
        if (merged == 0) return 0;
        var removedVariables = new HashSet<VariableDefinition>();
        for (var v = 0; v < n; v++) if (replacement[v] != null) removedVariables.Add(variables[v]);
        var map = new Dictionary<VariableDefinition, VariableDefinition>();
        for (var v = 0; v < n; v++) if (replacement[v] is { } r) map[variables[v]] = r;
        foreach (var instruction in instructions)
            if (instruction.Operand is VariableDefinition variable && map.TryGetValue(variable, out var r)) instruction.Operand = r;
        if (method.DebugInformation.Scope is { } scope) FixScope(scope, map);
        foreach (var variable in removedVariables) variables.Remove(variable);
        return merged;
    }

    static void FixScope(ScopeDebugInformation scope, Dictionary<VariableDefinition, VariableDefinition> map)
    {
        for (var i = scope.Variables.Count - 1; i >= 0; i--)
        {
            var debug = scope.Variables[i];
            var variable = map.Keys.FirstOrDefault(v => v.Index == debug.Index);
            if (variable == null) continue;
            var replacement = map[variable];
            scope.Variables.RemoveAt(i);
            if (scope.Variables.All(x => x.Index != replacement.Index)) scope.Variables.Insert(i, new VariableDebugInformation(replacement, debug.Name));
        }
        foreach (var inner in scope.Scopes) FixScope(inner, map);
    }

    // an `ldloca` at i: the local is live until its address is consumed, and `initobj` or the
    // constructor it is `this` of write it there; false if the address is kept or the code branches
    static bool AddressUse(MethodDefinition method, Mono.Collections.Generic.Collection<Instruction> instructions, int i,
        Dictionary<Instruction, int> depths, HashSet<Instruction> targeted, ulong[][] use, ulong[][] def, int v)
    {
        if (!depths.TryGetValue(instructions[i], out var depth)) return false; // unreachable
        var field = false; // the address is of a field of the local, which writing does not write all of
        for (var j = i + 1; j < instructions.Count; j++)
        {
            var instruction = instructions[j];
            if (targeted.Contains(instruction)) return false;
            if (!depths.TryGetValue(instruction, out var before)) return false;
            var opcode = instruction.OpCode;
            var pops = Inline.Pops(method, instruction, before);
            if (pops < 0) return false;
            if (before - pops > depth)
            {
                if (opcode.FlowControl is FlowControl.Branch or FlowControl.Cond_Branch or FlowControl.Return or FlowControl.Throw) return false;
                continue;
            }
            // the instruction that takes the address
            var isThis = before - pops == depth;
            switch (opcode.Code)
            {
                case Code.Initobj when isThis && !field:
                    if (j != i + 1) goto default;
                    Set(def[j], v);
                    return true;
                case Code.Call when isThis && !field && instruction.Operand is MethodReference { Name: ".ctor" } constructor
                                    && TreeShake.Canonical(constructor.DeclaringType, null) == TreeShake.Canonical(method.Body.Variables[v].VariableType, null):
                    Set(def[j], v);
                    return true;
                // the field of a struct local: its address goes on in the place of the local's
                case Code.Ldflda when isThis:
                    field = true;
                    continue;
                // an `out` argument (`TryHelper.Unwrap(r, out ok, out err)` for `?`): the call
                // writes it, as C# makes it
                case Code.Call or Code.Callvirt when !field && OutArgument(instruction, before, pops, depth) && !Spanned(use, i, j, v):
                    Set(def[j], v);
                    return true;
                case Code.Call or Code.Callvirt or Code.Newobj:
                {
                    var returnType = ((MethodReference)instruction.Operand).ReturnType;
                    if (returnType.IsByReference || returnType.IsPointer) return false;
                    break;
                }
                case Code.Ldfld or Code.Stfld or Code.Ldobj or Code.Stobj or Code.Initobj:
                case Code.Ldind_I or Code.Ldind_I1 or Code.Ldind_I2 or Code.Ldind_I4 or Code.Ldind_I8 or Code.Ldind_U1 or Code.Ldind_U2 or Code.Ldind_U4
                    or Code.Ldind_R4 or Code.Ldind_R8 or Code.Ldind_Ref:
                    break;
                default:
                    return false;
            }
            for (var k = i; k <= j; k++) Set(use[k], v);
            return true;
        }
        return false;
    }

    // whether the pointer at the depth is an `out` parameter of the call
    static bool OutArgument(Instruction call, int before, int pops, int depth)
    {
        var callee = (MethodReference)call.Operand;
        var position = depth - (before - pops);
        if (callee.HasThis) position--;
        if (position < 0 || position >= callee.Parameters.Count) return false;
        MethodDefinition? definition;
        try { definition = callee.Resolve(); } catch { definition = null; }
        var parameter = definition != null ? definition.Parameters[position] : callee.Parameters[position];
        return parameter.IsOut && parameter.ParameterType.IsByReference;
    }

    // whether the local is already live between the instructions (an earlier ldloca of it)
    static bool Spanned(ulong[][] use, int i, int j, int v)
    {
        for (var k = i; k <= j; k++) if (Get(use[k], v)) return true;
        return false;
    }

    static void Set(ulong[] bits, int v) => bits[v / 64] |= 1UL << (v % 64);
    static bool Get(ulong[] bits, int v) => (bits[v / 64] & (1UL << (v % 64))) != 0;
}
