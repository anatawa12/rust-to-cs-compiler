using System.Net.Http;
using r2CsRuntime;

namespace VrcGetVpm;

// vrc-get-vpm's HttpClient (src/traits.rs) as a C# interface, for the callers that choose the
// client at run time. HttpClientWitness is the witness of HttpClient for it: pass IHttpClient and
// HttpClientWitness as the type arguments of vrc-get-vpm's functions taking an HttpClient.
public interface IHttpClient
{
    RustTask<NetworkBody> m_Get(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<string, string> headers);

    RustTask<crt_Core.mod_Option.s_Option<(NetworkBody, crt_Core.mod_Option.s_Option<string>)>> m_GetWithEtag(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<string, string> headers, crt_Core.mod_Option.s_Option<string> currentEtag);
}

public struct HttpClientWitness : crt_VrcGetVpm.mod_Traits.t_HttpClient<IHttpClient>
{
    public RustTask<NetworkBody> m_Get(
        IHttpClient self, Uri url, crt_Indexmap.mod_Map.s_IndexMap<string, string> headers) =>
        self.m_Get(url, headers);

    public RustTask<crt_Core.mod_Option.s_Option<(NetworkBody, crt_Core.mod_Option.s_Option<string>)>> m_GetWithEtag(
        IHttpClient self, Uri url, crt_Indexmap.mod_Map.s_IndexMap<string, string> headers, crt_Core.mod_Option.s_Option<string> currentEtag) =>
        self.m_GetWithEtag(url, headers, currentEtag);
}

// The HTTP client on System.Net.Http (vrc-get-ws/net-http, in Rust) as an IHttpClient
public sealed class NetHttpClient(HttpClient client) : IHttpClient
{
    public static HttpClient CreateDefaultClient(string userAgent) => NetHttp.CreateDefaultClient(userAgent);

    public RustTask<NetworkBody> m_Get(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<string, string> headers) =>
        default(crt_NetHttp.Impl_VrcGetVpm_Traits_HttpClient_for_NetHttpClient).m_Get(client, url, headers);

    public RustTask<crt_Core.mod_Option.s_Option<(NetworkBody, crt_Core.mod_Option.s_Option<string>)>> m_GetWithEtag(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<string, string> headers, crt_Core.mod_Option.s_Option<string> currentEtag) =>
        default(crt_NetHttp.Impl_VrcGetVpm_Traits_HttpClient_for_NetHttpClient).m_GetWithEtag(client, url, headers, currentEtag);
}
