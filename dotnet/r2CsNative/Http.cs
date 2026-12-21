using System.IO;
using System.Net;
using System.Net.Http;
using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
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

// vrc-get-vpm `impl HttpClient for reqwest::Client` (src/traits.rs) on System.Net.Http.
// The reqwest feature is not enabled for the transpiled code; pass this to vrc-get-vpm instead.
// The HttpClient is given by the caller, which configures the User-Agent, proxy and timeouts like
// vrc-get does with reqwest::Client::builder().
public sealed class NetHttpClient(HttpClient client) : IHttpClient
{
    // A handler like vrc-get's reqwest::Client: it follows redirects (package zips redirect to
    // GitHub release assets), and does not decompress since reqwest is built without gzip.
    public static HttpClient CreateDefaultClient(string userAgent)
    {
        var client = new HttpClient(new HttpClientHandler
        {
            AllowAutoRedirect = true,
            AutomaticDecompression = DecompressionMethods.None,
        });
        client.DefaultRequestHeaders.UserAgent.ParseAdd(userAgent);
        return client;
    }

    public RustTask<crt_Core.mod_Result.s_Result<t_AsyncRead, s_Error>> m_Get(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers) =>
        IoTasks.Catch<t_AsyncRead>(async () =>
        {
            var request = new HttpRequestMessage(HttpMethod.Get, url);
            for (var iter = headers.m_Iter(); iter.MoveNext();)
                AddHeader(request, iter.Current.Item1.ToString(), iter.Current.Item2.ToString());
            var response = await Send(request);
            ErrorForStatus(response, url);
            return await ResponseBody.Of(response);
        });

    public RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>, s_Error>> m_GetWithEtag(
        Uri url, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> headers, crt_Core.mod_Option.s_Option<RustStr> currentEtag) =>
        IoTasks.Catch<crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>>(async () =>
        {
            var request = new HttpRequestMessage(HttpMethod.Get, url);
            for (var iter = headers.m_Iter(); iter.MoveNext();)
                AddHeader(request, iter.Current.Item1.ToString(), iter.Current.Item2.ToString());
            var etag = currentEtag.Value is crt_Core.mod_Option.s_Option<RustStr>.v_Some some ? some.f_0.ToString() : null;
            if (etag != null) AddHeader(request, "If-None-Match", etag);

            var response = await Send(request);
            ErrorForStatus(response, url);

            // for requests with etag, 304 means cache matched
            if (etag != null && response.StatusCode == HttpStatusCode.NotModified)
            {
                response.Dispose();
                return crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>.v_None.instance;
            }

            // HttpClient parses ETag only in its quoted form; reqwest returns the raw value
            var newEtag = response.Headers.TryGetValues("ETag", out var values) && values.FirstOrDefault() is { } value
                ? crt_Core.mod_Option.s_Option<RustStr>.v_Some.ctor(((crt_Alloc.mod_String.s_String)value).m_AsStr())
                : crt_Core.mod_Option.s_Option<RustStr>.v_None.instance;
            var body = await ResponseBody.Of(response);
            return crt_Core.mod_Option.s_Option<(t_AsyncRead, crt_Core.mod_Option.s_Option<RustStr>)>.v_Some.ctor((body, newEtag));
        });

    private static void AddHeader(HttpRequestMessage request, string name, string value)
    {
        // reqwest takes any header; HttpClient refuses some on the request (content headers etc.)
        if (!request.Headers.TryAddWithoutValidation(name, value))
            throw new IoErrorException(s_ErrorKind.v_InvalidInput.instance, $"invalid header: {name}");
    }

    private async RustTask<HttpResponseMessage> Send(HttpRequestMessage request)
    {
        try
        {
            return await IoTasks.Await(ct => client.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, ct));
        }
        catch (Exception e) when (e is HttpRequestException or TaskCanceledException)
        {
            // like err_mapped in src/utils/mod.rs: reqwest errors are NotFound unless caused by io::Error
            throw new IoErrorException(s_ErrorKind.v_NotFound.instance, $"error sending request for url ({request.RequestUri}) ({e.Message})");
        }
    }

    // reqwest::Response::error_for_status: 4xx and 5xx are errors
    private static void ErrorForStatus(HttpResponseMessage response, Uri url)
    {
        var status = (int)response.StatusCode;
        if (status < 400 || status >= 600) return;
        response.Dispose();
        var kind = status < 500 ? "client" : "server";
        throw new IoErrorException(s_ErrorKind.v_NotFound.instance,
            $"HTTP status {kind} error ({status} {response.ReasonPhrase}) for url ({url})");
    }

    // The response body as AsyncRead. The transpiled code disposes it where Rust drops it
    // (AsyncRead is always r2cs_disposable), which releases the connection like reqwest.
    private sealed class ResponseBody : Stream, t_AsyncRead
    {
        private readonly HttpResponseMessage _response;
        private readonly Stream _inner;

        private ResponseBody(HttpResponseMessage response, Stream inner)
        {
            _response = response;
            _inner = inner;
        }

        public static async RustTask<t_AsyncRead> Of(HttpResponseMessage response)
        {
            var stream = await IoTasks.Await(_ => response.Content.ReadAsStreamAsync());
            return new ResponseBody(response, stream);
        }

        public Stream AsStream() => this;

        public override int Read(byte[] buffer, int offset, int count) => Wrap(() => _inner.Read(buffer, offset, count));

        public override async Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken cancellationToken)
        {
            try
            {
                return await _inner.ReadAsync(buffer, offset, count, cancellationToken).ConfigureAwait(false);
            }
            catch (HttpRequestException e)
            {
                throw new IOException(e.Message, e);
            }
        }

        private static int Wrap(Func<int> read)
        {
            try
            {
                return read();
            }
            catch (HttpRequestException e)
            {
                // a connection lost in the middle of the body is an IO error, as in reqwest
                throw new IOException(e.Message, e);
            }
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                _inner.Dispose();
                _response.Dispose();
            }
            base.Dispose(disposing);
        }

        public override bool CanRead => true;
        public override bool CanSeek => false;
        public override bool CanWrite => false;
        public override long Length => throw new NotSupportedException();
        public override long Position { get => throw new NotSupportedException(); set => throw new NotSupportedException(); }
        public override void Flush() { }
        public override long Seek(long offset, SeekOrigin origin) => throw new NotSupportedException();
        public override void SetLength(long value) => throw new NotSupportedException();
        public override void Write(byte[] buffer, int offset, int count) => throw new NotSupportedException();
    }
}
