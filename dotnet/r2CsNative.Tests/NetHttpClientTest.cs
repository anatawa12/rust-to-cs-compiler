using System.Text;
using r2CsRuntime;
using r2CsRuntime.Tests;
using VrcGetVpm;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using t_AsyncRead = VrcGetVpm.crt_FuturesIo.mod_IfStd.t_AsyncRead;
using Headers = VrcGetVpm.crt_Indexmap.mod_Map.s_IndexMap<VrcGetVpm.RustStr, VrcGetVpm.RustStr>;

namespace r2CsNative.Tests;

public sealed class NetHttpClientTest : IDisposable
{
    private readonly LocalHttpServer _server = new();
    private readonly HttpClient _client = NetHttpClient.CreateDefaultClient("r2cs-test");
    private readonly NetHttpClient _http;

    public NetHttpClientTest() => _http = new NetHttpClient(_client);

    public void Dispose()
    {
        _client.Dispose();
        _server.Dispose();
    }

    private static T Run<T>(Func<RustTask<T>> body) => TestTasks.Run(body);

    internal static RustStr S(string text) => ((crt_Alloc.mod_String.s_String)text).m_AsStr();

    internal static Headers H(params (string name, string value)[] pairs)
    {
        var headers = Headers.m_New();
        foreach (var (name, value) in pairs) headers.m_Insert<StrHash, StrEq>(S(name), S(value));
        return headers;
    }

    private static crt_Core.mod_Option.s_Option<RustStr> Etag(string? etag) => etag == null
        ? crt_Core.mod_Option.s_Option<RustStr>.v_None.instance
        : crt_Core.mod_Option.s_Option<RustStr>.v_Some.ctor(S(etag));

    internal static T Ok<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) => result.Value switch
    {
        crt_Core.mod_Result.s_Result<T, s_Error>.v_Ok ok => ok.f_0,
        crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err => throw new Exception(err.f_0.f_message.ToString()),
        _ => throw new InvalidOperationException(),
    };

    internal static s_Error Err<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) =>
        result.Value is crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err ? err.f_0 : throw new Exception("not an error");

    private static string ReadAll(t_AsyncRead body)
    {
        using var reader = new StreamReader(body.AsStream(), Encoding.UTF8);
        return reader.ReadToEnd();
    }

    [Fact]
    public void GetSendsHeaders()
    {
        _server.Route("/a.json", LocalHttpServer.Response.Ok("content"));
        var body = Ok(Run(() => _http.m_Get(_server.Url("a.json"), H(("Authorization", "Bearer token"), ("X-Custom", "1")))));
        Assert.Equal("content", ReadAll(body));
        var request = Assert.Single(_server.Requests);
        Assert.Equal("Bearer token", request.Headers["Authorization"]);
        Assert.Equal("1", request.Headers["X-Custom"]);
        Assert.Equal("r2cs-test", request.Headers["User-Agent"]);
    }

    [Fact]
    public void GetFollowsRedirects()
    {
        _server.Route("/old", new LocalHttpServer.Response(302, [], new Dictionary<string, string> { ["Location"] = "/new" }));
        _server.Route("/new", LocalHttpServer.Response.Ok("moved"));
        Assert.Equal("moved", ReadAll(Ok(Run(() => _http.m_Get(_server.Url("old"), H())))));
    }

    [Fact]
    public void GetLargeBody()
    {
        var content = new byte[3_000_000];
        new Random(1).NextBytes(content);
        _server.Route("/big.zip", LocalHttpServer.Response.Ok(content));
        var body = Ok(Run(() => _http.m_Get(_server.Url("big.zip"), H())));
        var memory = new MemoryStream();
        body.AsStream().CopyTo(memory);
        Assert.Equal(content, memory.ToArray());
    }

    [Theory]
    [InlineData(404)]
    [InlineData(403)]
    [InlineData(500)]
    public void GetErrorStatus(int status)
    {
        _server.Route("/error", LocalHttpServer.Response.Error(status));
        var error = Err(Run(() => _http.m_Get(_server.Url("error"), H())));
        // reqwest errors are NotFound (err_mapped in vrc-get-vpm src/utils/mod.rs)
        Assert.True(error.f_kind == s_ErrorKind.v_NotFound.instance, $"{error.f_kind}");
        Assert.Contains(status.ToString(), error.f_message.ToString());
    }

    [Fact]
    public void GetConnectionRefused()
    {
        var url = _server.Url("a.json");
        _server.Dispose();
        var error = Err(Run(() => _http.m_Get(url, H())));
        Assert.True(error.f_kind == s_ErrorKind.v_NotFound.instance, $"{error.f_kind}");
    }

    [Fact]
    public void GetWithEtag()
    {
        _server.RouteWithEtag("/vpm.json", "{}", "\"v1\"");

        // no cached etag: the content and the new etag
        var first = Ok(Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(("Authorization", "token")), Etag(null))));
        var (body, etag) = Assert.IsType<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>.v_Some>(first.Value).f_0;
        Assert.Equal("{}", ReadAll(body));
        Assert.Equal("\"v1\"", Assert.IsType<crt_Core.mod_Option.s_Option<RustStr>.v_Some>(etag.Value).f_0.ToString());
        Assert.Null(_server.Requests[0].Headers["If-None-Match"]);

        // the cached etag matches: 304, None
        var second = Ok(Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(("Authorization", "token")), Etag("\"v1\""))));
        Assert.IsType<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>.v_None>(second.Value);
        Assert.Equal("\"v1\"", _server.Requests[1].Headers["If-None-Match"]);
        Assert.Equal("token", _server.Requests[1].Headers["Authorization"]);

        // an old etag: the content
        var third = Ok(Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(), Etag("\"v0\""))));
        Assert.IsType<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>.v_Some>(third.Value);
    }

    [Fact]
    public void GetWithEtagWithoutEtagHeader()
    {
        _server.Route("/vpm.json", LocalHttpServer.Response.Ok("{}"));
        var result = Ok(Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(), Etag(null))));
        var (_, etag) = Assert.IsType<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>.v_Some>(result.Value).f_0;
        Assert.IsType<crt_Core.mod_Option.s_Option<RustStr>.v_None>(etag.Value);
    }

    [Fact]
    public void GetWithEtagErrorStatus()
    {
        _server.Route("/vpm.json", LocalHttpServer.Response.Error(404));
        var error = Err(Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(), Etag("\"v1\""))));
        Assert.True(error.f_kind == s_ErrorKind.v_NotFound.instance, $"{error.f_kind}");
    }
}
