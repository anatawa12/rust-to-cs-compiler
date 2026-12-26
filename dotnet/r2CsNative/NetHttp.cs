using System.IO;
using System.Net;
using System.Net.Http;
using t_AsyncRead = VrcGetVpm.crt_FuturesIo.mod_IfStd.t_AsyncRead;

namespace VrcGetVpm;

// The .NET parts of the HTTP client in Rust (vrc-get-ws/net-http), which calls them with r2cs_cs.
public static class NetHttp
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

    // The response once its headers are read. The errors of sending are IOException, which
    // IoTasks.Catch makes io::Error.
    public static async Task<HttpResponseMessage> SendAsync(HttpClient client, HttpRequestMessage request, CancellationToken token)
    {
        try
        {
            return await client.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, token).ConfigureAwait(false);
        }
        catch (Exception e) when (e is HttpRequestException or TaskCanceledException)
        {
            throw new IOException(e.Message, e);
        }
    }

    // netstandard2.0 has no ReadAsStreamAsync taking a token. The response is read with
    // ResponseHeadersRead, so this only gets the stream of the body: the reads of the body take
    // their token (ResponseBody.ReadAsync).
    public static async Task<t_AsyncRead> ReadBodyAsync(HttpResponseMessage response, CancellationToken token)
    {
        token.ThrowIfCancellationRequested();
        return new ResponseBody(response, await response.Content.ReadAsStreamAsync().ConfigureAwait(false));
    }

    // The response body as AsyncRead: disposing it disposes the response
    private sealed class ResponseBody(HttpResponseMessage response, Stream inner) : Stream, t_AsyncRead, r2CsRuntime.INetworkStream
    {
        public Stream AsStream() => this;

        public override int Read(byte[] buffer, int offset, int count)
        {
            try
            {
                return inner.Read(buffer, offset, count);
            }
            catch (HttpRequestException e)
            {
                // a connection lost in the middle of the body is an IO error, as in reqwest
                throw new IOException(e.Message, e);
            }
        }

        public override async Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken cancellationToken)
        {
            try
            {
                return await inner.ReadAsync(buffer, offset, count, cancellationToken).ConfigureAwait(false);
            }
            catch (HttpRequestException e)
            {
                throw new IOException(e.Message, e);
            }
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                inner.Dispose();
                response.Dispose();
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
