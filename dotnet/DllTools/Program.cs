// dotnet run --project DllTools -- <command> <dll>
//   size: the sections, metadata heaps and tables of the PE, and per crate (crt_*) the types,
//         methods, IL and the #Strings / #Blob it uses, and the custom attributes by kind

if (args is not ["size", var path])
{
    Console.Error.WriteLine("usage: DllTools size <dll>");
    return 2;
}
Size.Run(path);
return 0;
