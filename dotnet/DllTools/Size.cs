using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;
using System.Reflection.PortableExecutable;

static class Size
{
    public static void Run(string path)
    {
        var bytes = File.ReadAllBytes(path);
        using var pe = new PEReader(new MemoryStream(bytes));
        var md = pe.GetMetadataReader();
        var hdr = pe.PEHeaders;
        Console.WriteLine($"file {bytes.Length:N0}");
        foreach (var s in hdr.SectionHeaders) Console.WriteLine($"section {s.Name,-8} raw {s.SizeOfRawData,12:N0}");
        Console.WriteLine($"metadata total {hdr.MetadataSize:N0}");
        foreach (HeapIndex h in Enum.GetValues<HeapIndex>()) Console.WriteLine($"heap {h,-10} {md.GetHeapSize(h),12:N0}");
        long tables = 0;
        var rows = new List<(TableIndex, int, long)>();
        foreach (TableIndex t in Enum.GetValues<TableIndex>())
        {
            int n = md.GetTableRowCount(t); if (n == 0) continue;
            long sz = (long)n * md.GetTableRowSize(t); tables += sz; rows.Add((t, n, sz));
        }
        Console.WriteLine($"tables total {tables:N0}");
        foreach (var (t, n, sz) in rows.OrderByDescending(r => r.Item3).Take(14)) Console.WriteLine($"  table {t,-22} rows {n,9:N0} bytes {sz,11:N0}");
        // IL code: method bodies
        long ilTotal = 0;

        string CrateOf(TypeDefinitionHandle h)
        {
            var td = md.GetTypeDefinition(h);
            while (td.GetDeclaringType() is { IsNil: false } d) { h = d; td = md.GetTypeDefinition(h); }
            var ns = md.GetString(td.Namespace); var name = md.GetString(td.Name);
            if (name.StartsWith("crt_")) return name;
            if (ns == "VrcGetVpm") return "VrcGetVpm (other top-level: *_Ext etc.)";
            if (ns.StartsWith("r2CsRuntime")) return "r2CsRuntime (hand-written)";
            return ns == "" ? "<global>" : ns;
        }

        var stats = new Dictionary<string, Stat>();
        Stat S(string c) => stats.TryGetValue(c, out var s) ? s : stats[c] = new Stat();
        var seenStr = new HashSet<int>(); var seenBlob = new HashSet<int>();
        int StrLen(StringHandle h) { if (h.IsNil) return 0; int off = MetadataTokens.GetHeapOffset(h); if (!seenStr.Add(off)) return 0; return System.Text.Encoding.UTF8.GetByteCount(md.GetString(h)) + 1; }
        int BlobLen(BlobHandle h) { if (h.IsNil) return 0; int off = MetadataTokens.GetHeapOffset(h); if (!seenBlob.Add(off)) return 0; return md.GetBlobReader(h).Length + 1; }
        var specCrate = new Dictionary<EntityHandle, string>();

        foreach (var th in md.TypeDefinitions)
        {
            var c = CrateOf(th); var s = S(c); var td = md.GetTypeDefinition(th);
            s.Types++; s.Strings += StrLen(td.Name) + StrLen(td.Namespace);
            foreach (var gp in td.GetGenericParameters()) s.Strings += StrLen(md.GetGenericParameter(gp).Name);
            foreach (var fh in td.GetFields()) { var f = md.GetFieldDefinition(fh); s.Fields++; s.Strings += StrLen(f.Name); s.Blob += BlobLen(f.Signature); }
            foreach (var mh in td.GetMethods())
            {
                var m = md.GetMethodDefinition(mh); s.Methods++; s.Strings += StrLen(m.Name); s.Blob += BlobLen(m.Signature);
                foreach (var gp in m.GetGenericParameters()) s.Strings += StrLen(md.GetGenericParameter(gp).Name);
                foreach (var ph in m.GetParameters()) s.Strings += StrLen(md.GetParameter(ph).Name);
                if (m.RelativeVirtualAddress != 0)
                {
                    var body = pe.GetMethodBody(m.RelativeVirtualAddress); s.IL += body.Size; ilTotal += body.Size;
                    s.Blob += body.LocalSignature.IsNil ? 0 : BlobLen(md.GetStandaloneSignature(body.LocalSignature).Signature);
                    // tokens used in IL: attribute MethodSpec / TypeSpec / MemberRef blobs to the first crate using them
                    var il = body.GetILBytes()!;
                    for (int i = 0; i + 4 < il.Length; i++)
                    {
                        int tok = BitConverter.ToInt32(il, i); int table = tok >>> 24;
                        if (table is 0x2B or 0x1B or 0x0A && (tok & 0xFFFFFF) is > 0 and < 2000000)
                        {
                            EntityHandle eh;
                            try { eh = MetadataTokens.EntityHandle(tok); } catch { continue; }
                            if (md.GetTableRowCount((TableIndex)table) < (tok & 0xFFFFFF)) continue;
                            specCrate.TryAdd(eh, c);
                        }
                    }
                }
            }
        }
        // rough: the IL is scanned byte by byte for tokens of MethodSpec / TypeSpec / MemberRef (each counted for the first crate using it), so bytes of other operands can be taken for a token
        foreach (var (eh, c) in specCrate)
        {
            var s = S(c);
            switch (eh.Kind)
            {
                case HandleKind.MethodSpecification: s.Blob += BlobLen(md.GetMethodSpecification((MethodSpecificationHandle)eh).Signature); s.Specs++; break;
                case HandleKind.TypeSpecification: s.Blob += BlobLen(md.GetTypeSpecification((TypeSpecificationHandle)eh).Signature); s.Specs++; break;
                case HandleKind.MemberReference: var mr = md.GetMemberReference((MemberReferenceHandle)eh); s.Blob += BlobLen(mr.Signature); s.Strings += StrLen(mr.Name); s.Refs++; break;
            }
        }
        Console.WriteLine($"IL total {ilTotal:N0}");
        Console.WriteLine($"{"crate",-44}{"types",7}{"methods",9}{"fields",8}{"IL",11}{"#Strings",11}{"#Blob",11}{"specs",8}{"memberrefs",11}");
        foreach (var (c, s) in stats.OrderByDescending(kv => kv.Value.IL + kv.Value.Strings + kv.Value.Blob))
            Console.WriteLine($"{c,-44}{s.Types,7:N0}{s.Methods,9:N0}{s.Fields,8:N0}{s.IL,11:N0}{s.Strings,11:N0}{s.Blob,11:N0}{s.Specs,8:N0}{s.Refs,11:N0}");
        var attrCount = new Dictionary<string, int>();
        foreach (var ah in md.CustomAttributes)
        {
            var a = md.GetCustomAttribute(ah);
            string name = a.Constructor.Kind switch
            {
                HandleKind.MemberReference => md.GetMemberReference((MemberReferenceHandle)a.Constructor).Parent is var p && p.Kind == HandleKind.TypeReference ? md.GetString(md.GetTypeReference((TypeReferenceHandle)p).Name) : "?",
                HandleKind.MethodDefinition => md.GetString(md.GetTypeDefinition(md.GetMethodDefinition((MethodDefinitionHandle)a.Constructor).GetDeclaringType()).Name),
                _ => "?",
            };
            name += " on " + a.Parent.Kind;
            attrCount[name] = attrCount.GetValueOrDefault(name) + 1;
        }
        foreach (var (n, c) in attrCount.OrderByDescending(kv => kv.Value).Take(60)) Console.WriteLine($"attr {n,-60} {c,8:N0}");
        int gpMethod = 0, gpType = 0;
        foreach (var th in md.TypeDefinitions) { gpType += md.GetTypeDefinition(th).GetGenericParameters().Count; foreach (var mh in md.GetTypeDefinition(th).GetMethods()) gpMethod += md.GetMethodDefinition(mh).GetGenericParameters().Count; }
        Console.WriteLine($"generic params: on types {gpType:N0}, on methods {gpMethod:N0}");
    }

    private sealed class Stat { public int Types, Methods, Fields, Specs, Refs; public long IL, Strings, Blob; }
}
