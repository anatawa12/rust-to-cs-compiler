using System.Text;
using r2CsRuntime;
using r2CsRuntime.Tests;
using VrcGetVpm;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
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

    // the io error that the task throws
    internal static Exception Thrown<T>(Func<RustTask<T>> body)
    {
        var exception = Assert.ThrowsAny<Exception>(() => TestTasks.Run(body));
        Assert.True(IoError.Is(exception), exception.ToString());
        return exception;
    }

    private static string ReadAll(NetworkBody body)
    {
        using var reader = new StreamReader(body.Stream, Encoding.UTF8);
        return reader.ReadToEnd();
    }

    [Fact]
    public void GetSendsHeaders()
    {
        _server.Route("/a.json", LocalHttpServer.Response.Ok("content"));
        var body = Run(() => _http.m_Get(_server.Url("a.json"), H(("Authorization", "Bearer token"), ("X-Custom", "1"))));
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
        Assert.Equal("moved", ReadAll(Run(() => _http.m_Get(_server.Url("old"), H()))));
    }

    [Fact]
    public void GetLargeBody()
    {
        var content = new byte[3_000_000];
        new Random(1).NextBytes(content);
        _server.Route("/big.zip", LocalHttpServer.Response.Ok(content));
        var body = Run(() => _http.m_Get(_server.Url("big.zip"), H()));
        var memory = new MemoryStream();
        body.Stream.CopyTo(memory);
        Assert.Equal(content, memory.ToArray());
    }

    [Theory]
    [InlineData(404)]
    [InlineData(403)]
    [InlineData(500)]
    public void GetErrorStatus(int status)
    {
        _server.Route("/error", LocalHttpServer.Response.Error(status));
        var error = Thrown(() => _http.m_Get(_server.Url("error"), H()));
        // reqwest errors are NotFound (err_mapped in vrc-get-vpm src/utils/mod.rs)
        Assert.True(IoError.Kind(error) == s_ErrorKind.v_NotFound.instance, error.ToString());
        Assert.Contains(status.ToString(), error.Message);
    }

    [Fact]
    public void GetConnectionRefused()
    {
        var url = _server.Url("a.json");
        _server.Dispose();
        var error = Thrown(() => _http.m_Get(url, H()));
        Assert.True(IoError.Kind(error) == s_ErrorKind.v_NotFound.instance, error.ToString());
    }

    [Fact]
    public void GetWithEtag()
    {
        _server.RouteWithEtag("/vpm.json", "{}", "\"v1\"");

        // no cached etag: the content and the new etag
        var first = Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(("Authorization", "token")), Etag(null)));
        var (body, etag) = Assert.IsType<crt_Core.mod_Option.s_Option<(NetworkBody, crt_Core.mod_Option.s_Option<RustStr>)>.v_Some>(first.Value).f_0;
        Assert.Equal("{}", ReadAll(body));
        Assert.Equal("\"v1\"", Assert.IsType<crt_Core.mod_Option.s_Option<RustStr>.v_Some>(etag.Value).f_0.ToString());
        Assert.Null(_server.Requests[0].Headers["If-None-Match"]);

        // the cached etag matches: 304, None
        var second = Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(("Authorization", "token")), Etag("\"v1\"")));
        Assert.IsType<crt_Core.mod_Option.s_Option<(NetworkBody, crt_Core.mod_Option.s_Option<RustStr>)>.v_None>(second.Value);
        Assert.Equal("\"v1\"", _server.Requests[1].Headers["If-None-Match"]);
        Assert.Equal("token", _server.Requests[1].Headers["Authorization"]);

        // an old etag: the content
        var third = Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(), Etag("\"v0\"")));
        Assert.IsType<crt_Core.mod_Option.s_Option<(NetworkBody, crt_Core.mod_Option.s_Option<RustStr>)>.v_Some>(third.Value);
    }

    [Fact]
    public void GetWithEtagWithoutEtagHeader()
    {
        _server.Route("/vpm.json", LocalHttpServer.Response.Ok("{}"));
        var result = Run(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(), Etag(null)));
        var (_, etag) = Assert.IsType<crt_Core.mod_Option.s_Option<(NetworkBody, crt_Core.mod_Option.s_Option<RustStr>)>.v_Some>(result.Value).f_0;
        Assert.IsType<crt_Core.mod_Option.s_Option<RustStr>.v_None>(etag.Value);
    }

    [Fact]
    public void GetWithEtagErrorStatus()
    {
        _server.Route("/vpm.json", LocalHttpServer.Response.Error(404));
        var error = Thrown(() => _http.m_GetWithEtag(_server.Url("vpm.json"), H(), Etag("\"v1\"")));
        Assert.True(IoError.Kind(error) == s_ErrorKind.v_NotFound.instance, error.ToString());
    }
}
