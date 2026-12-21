using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using r2CsRuntime;
using r2CsRuntime.Tests;
using VrcGetVpm;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using s_File = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_File;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;
using DefaultEnvironmentIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo;
using DefaultProjectIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo;
using IoWitness = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_IoTrait_for_T<VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo, VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_Tokio_TokioIoTraitImpl_for_DefaultProjectIo>;
using PackageInstaller = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller;

namespace r2CsNative.Tests;

public sealed class PackageInstallerTest : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "r2cs-pkg-" + Guid.NewGuid());
    private readonly DefaultEnvironmentIo _envIo;
    private readonly DefaultProjectIo _projectIo;

    public PackageInstallerTest()
    {
        Directory.CreateDirectory(_root);
        _envIo = DefaultEnvironmentIo.m_New(P(_root));
        _projectIo = DefaultProjectIo.m_New(P(_root));
    }

    public void Dispose() => Directory.Delete(_root, true);

    private static s_Path P(string path) => s_Path.m_New(((crt_Alloc.mod_String.s_String)path).m_AsStr());
    private static RustStr S(string text) => ((crt_Alloc.mod_String.s_String)text).m_AsStr();
    private string Full(string path) => Path.Combine(_root, path);
    private static T Run<T>(Func<RustTask<T>> body) => TestTasks.Run(body);

    private static T Ok<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) => result.Value switch
    {
        crt_Core.mod_Result.s_Result<T, s_Error>.v_Ok ok => ok.f_0,
        crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err => throw new Exception(err.f_0.f_message.ToString()),
        _ => throw new InvalidOperationException(),
    };

    private static s_Error Err<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) =>
        result.Value is crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err ? err.f_0 : throw new Exception("not an error");

    private static byte[] Zip(params (string name, string? content)[] entries)
    {
        var memory = new MemoryStream();
        using (var archive = new ZipArchive(memory, ZipArchiveMode.Create, true))
        {
            foreach (var (name, content) in entries)
            {
                var entry = archive.CreateEntry(name);
                if (content == null) continue;
                using var writer = new StreamWriter(entry.Open());
                writer.Write(content);
            }
        }
        return memory.ToArray();
    }

    private crt_Core.mod_Result.s_Result<ValueTuple, s_Error> Extract(byte[] zip, string dest, out s_File file)
    {
        File.WriteAllBytes(Full("package.zip"), zip);
        var opened = file = Ok(Run(() => default(IoWitness).m_Open(_projectIo, P("package.zip"))));
        // read a little so that extracting starts from the middle, as after hashing
        opened.AsStream().ReadByte();
        return Run(() => crt_VrcGetVpm.mod_Utils.mod_ExtractZip.m_ExtractZip(opened, _projectIo, P(dest)));
    }

    [Fact]
    public void ExtractZip()
    {
        var zip = Zip(("empty/", null), ("dir/a.txt", "a"), ("b\\c.txt", "c"), ("./d.txt", "d"));
        Ok(Extract(zip, "Packages/pkg", out var file));
        Assert.True(Directory.Exists(Full("Packages/pkg/empty")));
        Assert.Equal("a", File.ReadAllText(Full("Packages/pkg/dir/a.txt")));
        Assert.Equal("c", File.ReadAllText(Full(OperatingSystem.IsWindows() ? "Packages/pkg/b\\c.txt" : "Packages/pkg/b/c.txt")));
        Assert.Equal("d", File.ReadAllText(Full("Packages/pkg/d.txt")));
        // the zip file is consumed
        Assert.False(file.AsStream().CanRead);
    }

    [Theory]
    [InlineData("../evil.txt")]
    [InlineData("/evil.txt")]
    [InlineData("a/../../evil.txt")]
    public void ExtractZipRejectsTraversal(string name)
    {
        var error = Err(Extract(Zip(("ok.txt", "ok"), (name, "evil")), "Packages/pkg", out _));
        Assert.True(error.m_Kind() == s_ErrorKind.v_InvalidData.instance);
        Assert.Contains("directory traversal", error.f_message.ToString());
        Assert.False(File.Exists(Full("Packages/evil.txt")));
        Assert.False(File.Exists(Full("evil.txt")));
    }

    [Fact]
    public void ExtractBrokenZip()
    {
        Assert.True(Err(Extract("not a zip file"u8.ToArray(), "Packages/pkg", out _)).m_Kind() == s_ErrorKind.v_InvalidData.instance);
        Assert.True(Err(Extract(Zip(("a.txt", "a")), "/abs", out _)).m_Kind() == s_ErrorKind.v_InvalidInput.instance);
    }

    private static string Hex(byte[] bytes) => Convert.ToHexString(bytes).ToLowerInvariant();
    private static crt_Core.mod_Option.s_Option<RustStr> Some(string text) => crt_Core.mod_Option.s_Option<RustStr>.v_Some.ctor(S(text));
    private static crt_Core.mod_Option.s_Option<RustStr> None => crt_Core.mod_Option.s_Option<RustStr>.v_None.instance;

    private s_File? LoadCache(crt_Core.mod_Option.s_Option<RustStr> repoHash) =>
        Run(() => PackageInstaller.m_TryLoadPackageCache(_envIo, P("pkg.zip"), P("pkg.zip.sha256"), repoHash)).Value is
            crt_Core.mod_Option.s_Option<s_File>.v_Some { f_0: var file } ? file : null;

    [Fact]
    public void TryLoadPackageCache()
    {
        var content = Encoding.UTF8.GetBytes("zip content");
        var hash = Hex(SHA256.HashData(content));
        File.WriteAllBytes(Full("pkg.zip"), content);

        Assert.Null(LoadCache(None)); // no sha file
        File.WriteAllText(Full("pkg.zip.sha256"), $"{hash} pkg.zip\n");

        var file = LoadCache(None);
        Assert.NotNull(file);
        Assert.Equal(0, file.AsStream().Position);
        file.Dispose();
        LoadCache(Some(hash.ToUpperInvariant()))!.Dispose();

        Assert.Null(LoadCache(Some(new string('0', 64)))); // the repository has another hash
        LoadCache(Some("not hex"))!.Dispose(); // an invalid hash in the repository is ignored like Rust

        File.WriteAllBytes(Full("pkg.zip"), Encoding.UTF8.GetBytes("changed"));
        Assert.Null(LoadCache(None)); // content changed
        File.WriteAllText(Full("pkg.zip.sha256"), "short");
        Assert.Null(LoadCache(None));
    }

    private sealed class FakeHttp(byte[] content) : IHttpClient
    {
        public readonly List<(Uri, string)> Requests = new();

        private sealed class Response(byte[] content) : MemoryStream(content), crt_FuturesIo.mod_IfStd.t_AsyncRead
        {
            public Stream AsStream() => this;
        }

        public RustTask<crt_Core.mod_Result.s_Result<crt_FuturesIo.mod_IfStd.t_AsyncRead, s_Error>> m_Get(Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers)
        {
            var pairs = new List<string>();
            for (var iter = headers.m_Iter(); iter.MoveNext();) pairs.Add($"{iter.Current.Item1}={iter.Current.Item2}");
            Requests.Add((url, string.Join(",", pairs)));
            return crt_Core.mod_Future.mod_Ready.m_Ready(crt_Core.mod_Result.s_Result<crt_FuturesIo.mod_IfStd.t_AsyncRead, s_Error>.v_Ok.ctor(new Response(content)));
        }

        public RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<(crt_FuturesIo.mod_IfStd.t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>, s_Error>> m_GetWithEtag(
            Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers, crt_Core.mod_Option.s_Option<RustStr> etag) => throw new NotSupportedException();
    }

    [Fact]
    public void DownloadPackageZip()
    {
        var content = new byte[300000];
        new Random(1).NextBytes(content);
        var http = new FakeHttp(content);
        var headers = crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr>.m_New();
        headers.m_Insert<StrHash, StrEq, StrPartialEq>(S("Authorization"), S("token"));
        var url = new Uri("https://example.com/pkg.zip");

        var (file, hash) = Ok(Run(() => PackageInstaller.m_DownloadPackageZip<IHttpClient, HttpClientWitness>(
            crt_Core.mod_Option.s_Option<IHttpClient>.v_Some.ctor(http), _envIo, headers, P("pkg.zip"), P("pkg.zip.sha256"), S("pkg.zip"), url)));
        Assert.Equal([(url, "Authorization=token")], http.Requests);
        Assert.Equal(SHA256.HashData(content), hash);
        Assert.Equal(0, file.AsStream().Position);
        file.Dispose();
        Assert.Equal(content, File.ReadAllBytes(Full("pkg.zip")));
        Assert.Equal($"{Hex(hash)} pkg.zip\n", File.ReadAllText(Full("pkg.zip.sha256")));

        // the downloaded file is then a valid cache
        LoadCache(crt_Core.mod_Option.s_Option<RustStr>.v_Some.ctor(S(Hex(hash))))!.Dispose();

        var offline = Run(() => PackageInstaller.m_DownloadPackageZip<IHttpClient, HttpClientWitness>(
            crt_Core.mod_Option.s_Option<IHttpClient>.v_None.instance, _envIo, headers, P("pkg.zip"), P("pkg.zip.sha256"), S("pkg.zip"), url));
        Assert.True(Err(offline).m_Kind() == s_ErrorKind.v_NotFound.instance);
    }
}
