using System.IO;

namespace r2CsRuntime;

// The body of an HTTP response: the `impl AsyncRead` that vrc-get-vpm's HttpClient returns
// (`r2cs_impl_cs_type`). It is not a t_AsyncRead: the reads of those (the files) run in place and
// return a completed task, where the reads of this await the async methods of the stream, since
// they wait on the network. The operations on it are overloads (FuturesUtil/Io.cs).
public sealed class NetworkBody(Stream stream) : IDisposable
{
    public Stream Stream => stream;

    public void Dispose() => stream.Dispose();
}
