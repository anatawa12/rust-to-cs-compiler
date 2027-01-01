using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Removes the nops that the passes leave where they take instructions away (Inline, StaticWitnesses
// and others replace them with nops, which branches and handlers may point at), and the branches
// to the next instruction. The sequence point of a nop moves to the next instruction, which is
// what runs on that line; a nop before an instruction with its own point has no code on its line.
sealed class RemoveNops : IPass
{
    public string Name => "remove-nops";

    public string Run(ModuleDefinition module)
    {
        var removed = 0;
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            var points = method.DebugInformation.SequencePoints;
            // the points of the methods no pass has changed are still by offset
            if (points.Count != 0 && Inline.InstructionOf(points[0]) == null) Inline.AttachSequencePoints(method);
            MovePoints(method);
            var before = method.Body.Instructions.Count;
            FoldCompletedAwaits.RemoveNops(method);
            removed += before - method.Body.Instructions.Count;
        }
        return $"{removed} instructions removed";
    }

    static void MovePoints(MethodDefinition method)
    {
        var points = method.DebugInformation.SequencePoints;
        var marked = points.Select(Inline.InstructionOf).ToHashSet();
        // backwards, so that a run of nops hands its first point on
        for (var i = method.Body.Instructions.Count - 2; i >= 0; i--)
        {
            var nop = method.Body.Instructions[i];
            if (nop.OpCode != OpCodes.Nop || !marked.Contains(nop)) continue;
            var index = 0;
            while (!Inline.IsAt(points[index], nop)) index++;
            var point = points[index];
            points.RemoveAt(index);
            var next = nop.Next;
            while (next.OpCode == OpCodes.Nop && !marked.Contains(next) && next.Next != null) next = next.Next;
            if (marked.Add(next)) points.Insert(index, Inline.Copy(point, next));
            marked.Remove(nop);
        }
    }
}
