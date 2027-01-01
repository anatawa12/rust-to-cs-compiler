using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Removes the caches that the C# compiler makes for delegates of static methods and of lambdas
// without captures:
//
//     ldsfld F; dup; brtrue.s L; pop; <target>; ldftn M; newobj D; dup; stsfld F; L:
//
// becomes `<target>; ldftn M; newobj D`, which makes the delegate each time (they are made to read
// a few JSON values). The fields and the `<>O` classes of them are then removed by TreeShake.
sealed class UncacheDelegates : IPass
{
    public string Name => "uncache-delegates";

    public string Run(ModuleDefinition module)
    {
        var removed = 0;
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            removed += Uncache(method);
        }
        return $"{removed} delegate caches removed";
    }

    static int Uncache(MethodDefinition method)
    {
        var instructions = method.Body.Instructions;
        var removed = 0;
        for (var i = 0; i + 8 < instructions.Count; i++)
        {
            var load = instructions[i];
            var store = instructions[i + 8];
            if (load.OpCode != OpCodes.Ldsfld || store.OpCode != OpCodes.Stsfld) continue;
            var field = (FieldReference)load.Operand;
            var name = field.DeclaringType.Name;
            if (!(name.StartsWith("<>O") || field.Name.StartsWith("<>9__"))) continue;
            if (((FieldReference)store.Operand).FullName != field.FullName) continue;
            if (instructions[i + 1].OpCode != OpCodes.Dup || instructions[i + 3].OpCode != OpCodes.Pop
                || instructions[i + 2].OpCode.FlowControl != FlowControl.Cond_Branch
                || instructions[i + 5].OpCode != OpCodes.Ldftn || instructions[i + 6].OpCode != OpCodes.Newobj
                || instructions[i + 7].OpCode != OpCodes.Dup) continue;
            var referenced = DropWitnessInit.Referenced(method);
            // the branch of the cache goes to the instruction after it: nothing else may go into it
            if (Enumerable.Range(i + 1, 8).Any(j => referenced.Contains(instructions[j]))) continue;
            var after = instructions[i + 9];
            if (instructions[i + 2].Operand != after) continue;
            // the first instruction may be a target: it becomes the one that loads the target
            var target = instructions[i + 4];
            load.OpCode = target.OpCode;
            load.Operand = target.Operand;
            foreach (var j in new[] { 8, 7, 4, 3, 2, 1 }) instructions.RemoveAt(i + j);
            removed++;
        }
        return removed;
    }
}
