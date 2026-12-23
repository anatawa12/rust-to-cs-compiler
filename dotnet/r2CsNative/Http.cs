using System.Net.Http;
using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using t_AsyncRead = VrcGetVpm.crt_FuturesIo.mod_IfStd.t_AsyncRead;

namespace VrcGetVpm;

// vrc-get-vpm's HttpClient (src/traits.rs) as a C# interface, for the callers that choose the
// client at run time. HttpClientWitness is the witness of HttpClient for it: pass IHttpClient and
// HttpClientWitness as the type arguments of vrc-get-vpm's functions taking an HttpClient.
public interface IHttpClient
{
    RustTask<crt_Core.mod_Result.s_Result<t_AsyncRead, s_Error>> m_Get(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers);

    RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>, s_Error>> m_GetWithEtag(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers, crt_Core.mod_Option.s_Option<RustStr> currentEtag);
}

public struct HttpClientWitness : crt_VrcGetVpm.mod_Traits.t_HttpClient<IHttpClient>
{
    public RustTask<crt_Core.mod_Result.s_Result<t_AsyncRead, s_Error>> m_Get(
        IHttpClient self, Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers) =>
        self.m_Get(url, headers);

    public RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>, s_Error>> m_GetWithEtag(
        IHttpClient self, Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers, crt_Core.mod_Option.s_Option<RustStr> currentEtag) =>
        self.m_GetWithEtag(url, headers, currentEtag);
}

// The HTTP client on System.Net.Http (vrc-get-ws/net-http, in Rust) as an IHttpClient
public sealed class NetHttpClient(HttpClient client) : IHttpClient
{
    public static HttpClient CreateDefaultClient(string userAgent) => NetHttp.CreateDefaultClient(userAgent);

    public RustTask<crt_Core.mod_Result.s_Result<t_AsyncRead, s_Error>> m_Get(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers) =>
        default(crt_NetHttp.Impl_VrcGetVpm_Traits_HttpClient_for_NetHttpClient).m_Get(client, url, headers);

    public RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>, s_Error>> m_GetWithEtag(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers, crt_Core.mod_Option.s_Option<RustStr> currentEtag) =>
        default(crt_NetHttp.Impl_VrcGetVpm_Traits_HttpClient_for_NetHttpClient).m_GetWithEtag(client, url, headers, currentEtag);
}
