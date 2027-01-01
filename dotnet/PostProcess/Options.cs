namespace PostProcess;

sealed class Options
{
    public required string Path { get; init; }

    // the namespaces whose public types stay public (and are the roots of the tree shaking)
    public List<string> KeepPublic { get; } = [];

    // the methods (`Namespace.Type::Name`) that Inline keeps, for the tests
    public List<string> KeepMethods { get; } = [];

    public bool StripAttributes { get; private set; }

    public bool StubSetStateMachine { get; private set; }

    public bool StubUnreached { get; private set; }

    public bool DeadCode { get; private set; }

    public bool DropWitnessInit { get; private set; }
    public bool RemoveNops { get; private set; }
    public bool UnitVariants { get; private set; }

    public bool FoldCompletedAwaits { get; private set; }

    public bool SyncStateMachines { get; private set; }

    public bool Inline { get; private set; }

    public bool Monomorphize { get; private set; }

    public bool StaticWitnesses { get; private set; }

    public bool TreeShake { get; private set; }
    public bool UncacheDelegates { get; private set; }

    public bool MergeLocals { get; private set; }

    public bool Rename { get; private set; }
    public bool StripEmptyLayouts { get; private set; }

    public bool StripConstraints { get; private set; }

    public static Options Parse(string[] args)
    {
        if (args.Length == 0) throw new ArgumentException("no assembly given");
        var options = new Options { Path = args[0] };
        for (var i = 1; i < args.Length; i++)
        {
            switch (args[i])
            {
                case "--keep-public" when i + 1 < args.Length:
                    options.KeepPublic.Add(args[++i]);
                    break;
                case "--strip-attributes":
                    options.StripAttributes = true;
                    break;
                case "--stub-set-state-machine":
                    options.StubSetStateMachine = true;
                    break;
                case "--stub-unreached":
                    options.StubUnreached = true;
                    break;
                case "--dead-code":
                    options.DeadCode = true;
                    break;
                case "--fold-completed-awaits":
                    options.FoldCompletedAwaits = true;
                    break;
                case "--sync-state-machines":
                    options.SyncStateMachines = true;
                    break;
                case "--monomorphize":
                    options.Monomorphize = true;
                    break;
                case "--static-witnesses":
                    options.StaticWitnesses = true;
                    break;
                case "--keep-method" when i + 1 < args.Length:
                    options.KeepMethods.Add(args[++i]);
                    break;
                case "--inline":
                    options.Inline = true;
                    break;
                case "--unit-variants":
                    options.UnitVariants = true;
                    break;
                case "--drop-witness-init":
                    options.DropWitnessInit = true;
                    break;
                case "--remove-nops":
                    options.RemoveNops = true;
                    break;
                case "--merge-locals":
                    options.MergeLocals = true;
                    break;
                case "--uncache-delegates":
                    options.UncacheDelegates = true;
                    break;
                case "--tree-shake":
                    options.TreeShake = true;
                    break;
                case "--strip-empty-layouts":
                    options.StripEmptyLayouts = true;
                    break;
                case "--rename":
                    options.Rename = true;
                    break;
                case "--strip-constraints":
                    options.StripConstraints = true;
                    break;
                default:
                    throw new ArgumentException($"unknown argument: {args[i]}");
            }
        }
        if ((options.StubUnreached || options.TreeShake || options.Rename) && options.KeepPublic.Count == 0) throw new ArgumentException("--stub-unreached, --tree-shake and --rename need --keep-public");
        return options;
    }
}
