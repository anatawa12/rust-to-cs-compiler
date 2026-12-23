// dotnet run --project DllTools -- <command> <dll> ...
//   size <dll>: the sections, metadata heaps and tables of the PE, and per crate (crt_*) the types,
//         methods, IL and the #Strings / #Blob it uses, and the custom attributes by kind
//   modules <dll> [crate] [depth]: the types, methods and IL per module (mod_*) of the crates (or of
//         one crate, e.g. crt_VrcGetVpm), down to the depth (default 2)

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
