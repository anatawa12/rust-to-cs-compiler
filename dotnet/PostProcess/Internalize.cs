using Mono.Cecil;

namespace PostProcess;

// Makes every public top-level type internal except the ones in the given namespaces.
// The runtime and the transpiled code are public so that the test projects can use them, but in
// VPAI's single DLL they must not be visible to (or clash with) other assemblies in a Unity project.
// Member visibility is kept, so reflection on public members still works.
sealed class Internalize(IReadOnlyCollection<string> keepPublic) : IPass
{
    public string Name => "internalize";

    public string Run(ModuleDefinition module)
    {
        var internalized = 0;
        foreach (var type in module.Types)
        {
            if (!type.IsPublic || keepPublic.Contains(type.Namespace)) continue;
            type.IsPublic = false;
            internalized++;
        }
        return $"{internalized} public types made internal";
    }
}
