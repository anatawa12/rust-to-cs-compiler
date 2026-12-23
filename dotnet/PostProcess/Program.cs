using Mono.Cecil;
using PostProcess;

// Usage: PostProcess <assembly> [--keep-public <namespace>]... [--strip-attributes]
//
// Rewrites the assembly in place (and its pdb, if there is one) by the passes the options turn on,
// in this order:
//
// --keep-public <namespace>: Internalize. See Internalize.cs.
// --strip-attributes: StripAttributes. See StripAttributes.cs.

var options = Options.Parse(args);

var passes = new List<IPass>();
if (options.KeepPublic.Count != 0) passes.Add(new Internalize(options.KeepPublic));
if (options.StripAttributes) passes.Add(new StripAttributes());

var hasSymbols = File.Exists(Path.ChangeExtension(options.Path, ".pdb"));
using (var assembly = AssemblyDefinition.ReadAssembly(options.Path, new ReaderParameters { ReadWrite = true, ReadSymbols = hasSymbols }))
{
    foreach (var pass in passes)
    {
        var summary = pass.Run(assembly.MainModule);
        Console.WriteLine($"PostProcess: {pass.Name}: {summary} in {Path.GetFileName(options.Path)}");
    }

    assembly.Write(new WriterParameters { WriteSymbols = hasSymbols });
}
