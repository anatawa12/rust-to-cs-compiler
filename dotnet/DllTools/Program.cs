// dotnet run --project DllTools -- <command> <dll> ...
//   size <dll>: the sections, metadata heaps and tables of the PE, and per crate the types,
//         methods, IL and the #Strings / #Blob it uses, and the custom attributes by kind
//   (the old names of a DLL renamed by PostProcess are read from <dll>.names.tsv next to it)
//   modules <dll> [crate] [depth]: the types, methods and IL per module (mod_*) of the crates (or of
//         one crate, e.g. VrcGetVpm), down to the depth (default 2)

if (args.Length >= 2) Naming.Load(args[1]);

switch (args)
{
    case ["size", var path]:
        Size.Run(path);
        return 0;
    case ["modules", var path, ..]:
        Modules.Run(path, args.Length > 2 ? args[2] : null, args.Length > 3 ? int.Parse(args[3]) : 2);
        return 0;
    default:
        Console.Error.WriteLine("usage: DllTools size <dll> | modules <dll> [crate] [depth]");
        return 2;
}
