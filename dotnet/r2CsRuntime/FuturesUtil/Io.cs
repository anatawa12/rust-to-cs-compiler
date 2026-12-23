using System.IO;
using System.Text;
using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;

namespace VrcGetVpm;

// futures-util io: AsyncReadExt / AsyncWriteExt and friends over IAsStream.AsStream()
public static partial class FuturesIoExt
{
    private const int CopyBufferSize = 8 * 1024;

    extension(crt_FuturesIo.mod_IfStd.t_AsyncRead self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<nuint, s_Error>> m_ReadToEnd(crt_Alloc.mod_Vec.s_Vec<byte> buf) =>
            IoTasks.Catch(async () =>
            {
                var bytes = await IoTasks.Await(ct => ReadToEndAsync(self.AsStream(), ct));
                buf.ExtendFromSlice(bytes);
                return (nuint)bytes.Length;
            });

        public RustTask<crt_Core.mod_Result.s_Result<nuint, s_Error>> m_ReadToString(crt_Alloc.mod_String.s_String buf) =>
            IoTasks.Catch(async () =>
            {
                var bytes = await IoTasks.Await(ct => ReadToEndAsync(self.AsStream(), ct));
                buf.m_PushStr(Utf8OrInvalidData(bytes));
                return (nuint)bytes.Length;
            });
    }

    extension(crt_FuturesIo.mod_IfStd.t_AsyncRead self)
    {
        // fills the buffer, or fails with UnexpectedEof
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_ReadExact(Slice<byte> buf) =>
            IoTasks.Catch(async () =>
            {
                var (array, offset, length) = buf.AsArrayWithOffsets();
                var stream = self.AsStream();
                var read = 0;
                while (read < length)
                {
                    var n = await IoTasks.Await(ct => stream.ReadAsync(array, offset + read, length - read, ct));
                    if (n == 0) throw new IoErrorException(s_ErrorKind.v_UnexpectedEof.instance, "failed to fill whole buffer");
                    read += n;
                }
                return default(ValueTuple);
            });
    }

    extension(crt_FuturesIo.mod_IfStd.t_AsyncSeek self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<ulong, s_Error>> m_Seek(crt_Core.mod_Io.mod_Seek.s_SeekFrom pos) =>
            IoTasks.Run(() =>
            {
                var stream = self.AsStream();
                return (ulong)(pos switch
                {
                    crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_Start { f_0: var offset } => stream.Seek((long)offset, SeekOrigin.Begin),
                    crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_End { f_0: var offset } => stream.Seek(offset, SeekOrigin.End),
                    crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_Current { f_0: var offset } => stream.Seek(offset, SeekOrigin.Current),
                    _ => throw new InvalidOperationException(),
                });
            });
    }

    extension(crt_FuturesIo.mod_IfStd.t_AsyncWrite self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_WriteAll(Slice<byte> buf) =>
            IoTasks.Catch(() =>
            {
                var (array, offset, length) = buf.AsArrayWithOffsets();
                return IoTasks.Await(ct => self.AsStream().WriteAsync(array, offset, length, ct));
            });

        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_Flush() =>
            IoTasks.Catch(() => IoTasks.Await(ct => self.AsStream().FlushAsync(ct)));
    }

    internal static async Task<byte[]> ReadToEndAsync(Stream stream, CancellationToken ct)
    {
        var result = new MemoryStream();
        var buffer = new byte[CopyBufferSize];
        int read;
        while ((read = await stream.ReadAsync(buffer, 0, buffer.Length, ct).ConfigureAwait(false)) != 0)
            result.Write(buffer, 0, read);
        return result.ToArray();
    }

    internal static async Task<ulong> CopyAsync(Stream reader, Stream writer, CancellationToken ct)
    {
        var buffer = new byte[CopyBufferSize];
        ulong total = 0;
        int read;
        while ((read = await reader.ReadAsync(buffer, 0, buffer.Length, ct).ConfigureAwait(false)) != 0)
        {
            await writer.WriteAsync(buffer, 0, read, ct).ConfigureAwait(false);
            total += (ulong)read;
        }
        // futures::io::copy flushes the writer at the end
        await writer.FlushAsync(ct).ConfigureAwait(false);
        return total;
    }

    private static readonly UTF8Encoding StrictUtf8 = new(false, true);

    // read_to_string and read_line leave the buffer as is and return InvalidData for non UTF-8
    internal static RustStr Utf8OrInvalidData(byte[] bytes)
    {
        try
        {
            StrictUtf8.GetCharCount(bytes);
        }
        catch (DecoderFallbackException)
        {
            throw new IoErrorException(s_ErrorKind.v_InvalidData.instance, "stream did not contain valid UTF-8");
        }
        return new RustStr(bytes);
    }
}

public static partial class crt_FuturesUtil
{
    public static partial class mod_Io
    {
        public static partial class mod_Copy
        {
            public static RustTask<crt_Core.mod_Result.s_Result<ulong, s_Error>> m_Copy<P_R, P_W>(P_R reader, P_W writer)
                where P_R : crt_FuturesIo.mod_IfStd.t_AsyncRead
                where P_W : crt_FuturesIo.mod_IfStd.t_AsyncWrite =>
                IoTasks.Catch(() => IoTasks.Await(ct => FuturesIoExt.CopyAsync(reader.AsStream(), writer.AsStream(), ct)));
        }

        // `futures::io::sink`: a writer that discards what is written
        public static partial class mod_Sink
        {
            public sealed class s_Sink : crt_FuturesIo.mod_IfStd.t_AsyncWrite
            {
                public System.IO.Stream AsStream() => System.IO.Stream.Null;
            }

            public static s_Sink m_Sink() => new();
        }

        public static partial class mod_BufReader
        {
            // IDisposable: dropping a BufReader drops the reader in it (a file is closed)
            public partial class s_BufReader<P_R> : crt_FuturesIo.mod_IfStd.t_AsyncBufRead, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_Core.mod_Marker.t_Unpin, IDisposable
                where P_R : crt_FuturesIo.mod_IfStd.t_AsyncRead
            {
                private readonly P_R _inner;
                private readonly BufferedReadStream _stream;

                private s_BufReader(P_R inner)
                {
                    _inner = inner;
                    _stream = new BufferedReadStream(inner.AsStream());
                }

                public void Dispose() => (_inner as IDisposable)?.Dispose();

                public static s_BufReader<P_R> m_New(P_R inner) => new(inner);

                public Stream AsStream() => _stream;

                // Appends up to and including the next '\n' to buf, and returns the number of bytes (0 at the end)
                public RustTask<crt_Core.mod_Result.s_Result<nuint, s_Error>> m_ReadLine(crt_Alloc.mod_String.s_String buf) =>
                    IoTasks.Catch(async () =>
                    {
                        var line = await IoTasks.Await(ct => _stream.ReadLineAsync(ct));
                        buf.m_PushStr(FuturesIoExt.Utf8OrInvalidData(line));
                        return (nuint)line.Length;
                    });
            }
        }
    }
}
