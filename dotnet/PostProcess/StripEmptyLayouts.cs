using Mono.Cecil;

namespace PostProcess;

// The C# compiler gives a struct without instance fields (a witness) a size of 1 by a ClassLayout row.
// The runtime gives an empty struct that size without it, so the row goes (8 bytes each).
sealed class StripEmptyLayouts : IPass
{
    public string Name => "strip empty layouts";

    public string Run(ModuleDefinition module)
    {
        var count = 0;
        foreach (var type in module.GetTypes())
        {
            if (!type.IsValueType || type.ClassSize != 1 || type.PackingSize > 0 || type.IsExplicitLayout
                || type.Fields.Any(f => !f.IsStatic)) continue;
            type.ClassSize = -1;
            type.PackingSize = -1;
            count++;
        }
        return $"{count} layouts removed";
    }
}
