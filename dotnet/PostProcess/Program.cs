using Mono.Cecil;
using PostProcess;

// Usage: PostProcess <assembly> [--keep-public <namespace>]... [--strip-attributes] [--stub-set-state-machine] [--stub-unreached] [--dead-code] [--fold-completed-awaits] [--sync-state-machines] [--inline [--keep-method <type>::<name>]...] [--monomorphize] [--static-witnesses] [--tree-shake] [--strip-empty-layouts] [--unit-variants] [--merge-locals] [--drop-witness-init] [--rename] [--strip-constraints]
//
// Rewrites the assembly in place (and its pdb, if there is one) by the passes the options turn on,
// in this order:
//
// The last, CheckReferences, always runs: it fails if the assembly refers to a definition a pass removed.
//
// --keep-public <namespace>: Internalize. See Internalize.cs.
// --strip-attributes: StripAttributes. See StripAttributes.cs.
// --stub-set-state-machine: StubSetStateMachine. See StubSetStateMachine.cs.
// --stub-unreached: StubUnreached, from the --keep-public namespaces. See StubUnreached.cs.
// --dead-code: DeadCode (needs --stub-unreached), but the --keep-public namespaces. See DeadCode.cs.
// --fold-completed-awaits: FoldCompletedAwaits. See FoldCompletedAwaits.cs.
// --sync-state-machines: SyncStateMachines. See SyncStateMachines.cs.
// --inline: Inline, the methods that are smaller at their calls, but those --keep-method names. See Inline.cs.
// --monomorphize: Monomorphize (needs --stub-unreached), but the --keep-public namespaces and the
//   --keep-method methods. See Monomorphize.cs.
// --static-witnesses: StaticWitnesses, but the --keep-public namespaces. See StaticWitnesses.cs.
// --uncache-delegates: UncacheDelegates. See UncacheDelegates.cs.
// --tree-shake: TreeShake, from the --keep-public namespaces. See TreeShake.cs.
// --strip-empty-layouts: StripEmptyLayouts. See StripEmptyLayouts.cs.
// --merge-locals: MergeLocals. See MergeLocals.cs.
// --unit-variants: UnitVariants. See UnitVariants.cs.
// --drop-witness-init: DropWitnessInit. See DropWitnessInit.cs.
// --rename: Rename, but the --keep-public namespaces; the old names in <assembly>.names.tsv. See Rename.cs.
// --strip-constraints: StripConstraints, which makes the assembly unverifiable. See StripConstraints.cs.

var options = Options.Parse(args);

var passes = new List<IPass>();
if (options.KeepPublic.Count != 0) passes.Add(new Internalize(options.KeepPublic));
if (options.StripAttributes) passes.Add(new StripAttributes());
if (options.StubSetStateMachine) passes.Add(new StubSetStateMachine());
var stubUnreached = options.StubUnreached ? new StubUnreached(options.KeepPublic) : null;
if (stubUnreached != null) passes.Add(stubUnreached);
if (options.DeadCode && stubUnreached != null) passes.Add(new DeadCode(stubUnreached, options.KeepPublic));
if (options.Monomorphize && stubUnreached != null) passes.Add(new Monomorphize(stubUnreached, options.KeepPublic, options.KeepMethods));
if (options.FoldCompletedAwaits) passes.Add(new FoldCompletedAwaits(options.KeepPublic));
if (options.SyncStateMachines) passes.Add(new SyncStateMachines(options.KeepPublic));
if (options.Inline) passes.Add(new Inline(options.KeepPublic, options.KeepMethods));
if (options.StaticWitnesses) passes.Add(new StaticWitnesses(options.KeepPublic));
if (options.UncacheDelegates) passes.Add(new UncacheDelegates());
if (options.TreeShake) passes.Add(new TreeShake(options.KeepPublic));
if (options.UnitVariants) passes.Add(new UnitVariants(options.KeepPublic));
if (options.StripEmptyLayouts) passes.Add(new StripEmptyLayouts());
if (options.MergeLocals) passes.Add(new MergeLocals());
if (options.DropWitnessInit) passes.Add(new DropWitnessInit());
if (options.RemoveNops) passes.Add(new RemoveNops());
if (options.Rename) passes.Add(new Rename(options.KeepPublic, Path.ChangeExtension(options.Path, ".names.tsv")));
if (options.StripConstraints) passes.Add(new StripConstraints());
passes.Add(new CheckReferences());

// the assemblies outside: the ones next to it (Unity's stubs), and those of this runtime, whose netstandard
// facade forwards to them (TreeShake looks the methods of the base types and interfaces outside up)
var resolver = new DefaultAssemblyResolver();
resolver.AddSearchDirectory(Path.GetDirectoryName(Path.GetFullPath(options.Path))!);
resolver.AddSearchDirectory(Path.GetDirectoryName(typeof(object).Assembly.Location)!);

var hasSymbols = File.Exists(Path.ChangeExtension(options.Path, ".pdb"));
using (var assembly = AssemblyDefinition.ReadAssembly(options.Path, new ReaderParameters { ReadWrite = true, ReadSymbols = hasSymbols, AssemblyResolver = resolver }))
{
    foreach (var pass in passes)
    {
        var summary = pass.Run(assembly.MainModule);
        Console.WriteLine($"PostProcess: {pass.Name}: {summary} in {Path.GetFileName(options.Path)}");
    }

    assembly.Write(new WriterParameters { WriteSymbols = hasSymbols });
}
