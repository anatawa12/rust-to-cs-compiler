using System.IO;

namespace r2CsRuntime;

// A stream whose reads wait on the network (an HTTP response): the IO operations await its async
// methods, where those of the others (the files) block (FuturesUtil/Io.cs)
public interface INetworkStream
{
    static bool Waits(Stream stream) => stream is INetworkStream || stream is BufferedReadStream { Waits: true };
}
