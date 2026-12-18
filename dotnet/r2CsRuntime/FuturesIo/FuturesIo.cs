namespace VrcGetVpm
{
    // futures-io.
    // The transpiled code never calls poll_* nor implements these traits; the implementations are
    // hand-written (files, HTTP responses) and give the System.IO.Stream to read from or write to.
    // The extension methods (read_to_end etc.) are in FuturesUtil/Io.cs.
    public static partial class crt_FuturesIo
    {
        public static partial class mod_IfStd
        {
            // always r2cs_disposable (see CodeGenerator::new): disposed where Rust drops it
            public interface t_AsyncRead : r2CsRuntime.IAsStream, System.IDisposable
            {
            }

            public interface t_AsyncWrite : r2CsRuntime.IAsStream
            {
            }

            public interface t_AsyncSeek : r2CsRuntime.IAsStream
            {
            }

            public interface t_AsyncBufRead : t_AsyncRead
            {
            }
        }
    }
}

namespace r2CsRuntime
{
    // One base interface so that a type implementing several of the IO traits has one AsStream
    public interface IAsStream
    {
        System.IO.Stream AsStream();
    }
}
