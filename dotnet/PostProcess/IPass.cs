using Mono.Cecil;

namespace PostProcess;

// A rewrite of the module. Run returns what it did, for the build log.
interface IPass
{
    string Name { get; }

    string Run(ModuleDefinition module);
}
