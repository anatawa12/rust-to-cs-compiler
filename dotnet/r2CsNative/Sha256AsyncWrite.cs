using System.IO;
using System.Security.Cryptography;
using r2CsRuntime;

namespace VrcGetVpm;

// vrc-get-vpm src/utils/sha256_async_write.rs: an AsyncWrite that computes the SHA-256 of what is
// written through it, with CryptoStream in place of sha2.
public partial class crt_VrcGetVpm
{
    public partial class mod_Utils
    {
        public static partial class mod_Sha256AsyncWrite
        {
            public sealed class s_Sha256AsyncWrite<P_W> : crt_FuturesIo.mod_IfStd.t_AsyncWrite, IDisposable
                where P_W : crt_FuturesIo.mod_IfStd.t_AsyncWrite
            {
                private readonly P_W _inner;
                private readonly SHA256 _hasher = SHA256.Create();
                // writes to the inner stream and hashes what is written
                private readonly CryptoStream _stream;

                private s_Sha256AsyncWrite(P_W inner)
                {
                    _inner = inner;
                    _stream = new CryptoStream(inner.AsStream(), _hasher, CryptoStreamMode.Write);
                }

                public static s_Sha256AsyncWrite<P_W> m_New(P_W inner) => new(inner);

                public (P_W, byte[]) m_Finalize()
                {
                    // the stream is not disposed: that would close the inner writer, which is returned
                    _stream.FlushFinalBlock();
                    var hash = _hasher.Hash!;
                    _hasher.Dispose();
                    return (_inner, hash);
                }

                public Stream AsStream() => _stream;

                // dropped without finalize: the inner writer is dropped too
                public void Dispose()
                {
                    _hasher.Dispose();
                    if (_inner is IDisposable disposable) disposable.Dispose();
                }
            }
        }
    }
}
