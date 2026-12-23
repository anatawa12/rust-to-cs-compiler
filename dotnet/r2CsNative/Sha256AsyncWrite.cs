using System.IO;
using System.Security.Cryptography;
using r2CsRuntime;

namespace VrcGetVpm;

// vrc-get-vpm src/utils/sha256_async_write.rs: an AsyncWrite that computes the SHA-256 of what is
// written through it, with IncrementalHash in place of sha2.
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
                private readonly IncrementalHash _hasher = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
                private readonly HashingStream _stream;

                private s_Sha256AsyncWrite(P_W inner)
                {
                    _inner = inner;
                    _stream = new HashingStream(inner.AsStream(), _hasher);
                }

                public static s_Sha256AsyncWrite<P_W> m_New(P_W inner) => new(inner);

                public (P_W, byte[]) m_Finalize()
                {
                    var hash = _hasher.GetHashAndReset();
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

            // writes to the inner stream and hashes what is written
            private sealed class HashingStream(Stream inner, IncrementalHash hasher) : Stream
            {
                public override bool CanRead => false;
                public override bool CanSeek => false;
                public override bool CanWrite => true;
                public override long Length => throw new NotSupportedException();
                public override long Position { get => throw new NotSupportedException(); set => throw new NotSupportedException(); }
                public override void Flush() => inner.Flush();
                public override Task FlushAsync(CancellationToken cancellationToken) => inner.FlushAsync(cancellationToken);
                public override int Read(byte[] buffer, int offset, int count) => throw new NotSupportedException();
                public override long Seek(long offset, SeekOrigin origin) => throw new NotSupportedException();
                public override void SetLength(long value) => throw new NotSupportedException();

                public override void Write(byte[] buffer, int offset, int count)
                {
                    inner.Write(buffer, offset, count);
                    hasher.AppendData(buffer, offset, count);
                }

                public override async Task WriteAsync(byte[] buffer, int offset, int count, CancellationToken cancellationToken)
                {
                    await inner.WriteAsync(buffer, offset, count, cancellationToken).ConfigureAwait(false);
                    hasher.AppendData(buffer, offset, count);
                }
            }
        }
    }
}
