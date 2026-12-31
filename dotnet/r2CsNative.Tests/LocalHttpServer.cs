using System.Collections.Generic;
using System.Collections.Concurrent;
using System.Collections.Specialized;
using System.Net;
using System.Net.Sockets;
using System.Text;

namespace r2CsNative.Tests;

// An HTTP server on 127.0.0.1 for the tests of NetHttpClient and the install flow.
// Routes map a path to a response; requests are recorded.
public sealed class LocalHttpServer : IDisposable
{
    public sealed record Response(int Status, byte[] Body, IReadOnlyDictionary<string, string>? Headers = null)
    {
        public static Response Ok(byte[] body, IReadOnlyDictionary<string, string>? headers = null) => new(200, body, headers);
        public static Response Ok(string body) => new(200, Encoding.UTF8.GetBytes(body));
        public static Response Error(int status) => new(status, Encoding.UTF8.GetBytes($"status {status}"));
    }

    public sealed record Request(string Path, NameValueCollection Headers);

    private readonly HttpListener _listener = new();
    private readonly ConcurrentDictionary<string, Func<HttpListenerRequest, Response>> _routes = new();
    private readonly ConcurrentQueue<Request> _requests = new();
    private readonly Task _loop;

    public Uri BaseUrl { get; }

    public LocalHttpServer()
    {
        BaseUrl = new Uri($"http://127.0.0.1:{FreePort()}/");
        _listener.Prefixes.Add(BaseUrl.ToString());
        _listener.Start();
        _loop = Task.Run(Loop);
    }

    public Uri Url(string path) => new(BaseUrl, path);

    public IReadOnlyList<Request> Requests => _requests.ToArray();

    public IEnumerable<Request> RequestsTo(string path) => Requests.Where(x => x.Path == path);

    public void Route(string path, Func<HttpListenerRequest, Response> handler) => _routes[path] = handler;

    public void Route(string path, Response response) => Route(path, _ => response);

    // A JSON resource with an ETag, answering 304 to a matching If-None-Match
    public void RouteWithEtag(string path, string content, string etag) => Route(path, request =>
        request.Headers["If-None-Match"] == etag
            ? new Response(304, [], new Dictionary<string, string> { ["ETag"] = etag })
            : new Response(200, Encoding.UTF8.GetBytes(content), new Dictionary<string, string> { ["ETag"] = etag }));

    private static int FreePort()
    {
        var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        var port = ((IPEndPoint)listener.LocalEndpoint).Port;
        listener.Stop();
        return port;
    }

    private async Task Loop()
    {
        while (_listener.IsListening)
        {
            HttpListenerContext context;
            try
            {
                context = await _listener.GetContextAsync();
            }
            catch (Exception) when (!_listener.IsListening)
            {
                return;
            }
            catch (ObjectDisposedException)
            {
                return;
            }

            var path = context.Request.Url!.AbsolutePath;
            _requests.Enqueue(new Request(path, new NameValueCollection(context.Request.Headers)));
            var response = _routes.TryGetValue(path, out var handler)
                ? handler(context.Request)
                : Response.Error(404);
            try
            {
                context.Response.StatusCode = response.Status;
                foreach (var (name, value) in response.Headers ?? new Dictionary<string, string>())
                    context.Response.Headers[name] = value;
                if (response.Status != 304)
                {
                    context.Response.ContentLength64 = response.Body.Length;
                    await context.Response.OutputStream.WriteAsync(response.Body);
                }
                context.Response.Close();
            }
            catch (Exception) when (!_listener.IsListening)
            {
                return;
            }
            catch (HttpListenerException)
            {
                // the client went away
            }
        }
    }

    private bool _disposed;

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        _listener.Stop();
        _listener.Close();
        try
        {
            _loop.Wait(TimeSpan.FromSeconds(5));
        }
        catch (AggregateException)
        {
        }
    }
}
