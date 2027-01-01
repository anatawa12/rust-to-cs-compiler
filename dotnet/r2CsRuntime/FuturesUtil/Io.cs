using System.IO;
using System.Text;
using r2CsRuntime;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;

namespace VrcGetVpm;

// futures-util io: AsyncReadExt / AsyncWriteExt and friends over IAsStream.AsStream().
// The operations on the files run here with the blocking methods of the stream, as those of
// tokio's fs (see exstd/extokio/src/fs.rs), and return a completed task, whose awaits PostProcess
// folds (FoldCompletedAwaits.cs). They are `async` for the exceptions, which are the error of the
// task (not thrown by the call). The body of an HTTP response is not one of these streams but a
// NetworkBody, whose operations (the overloads here) await the async methods of its stream.
public static partial class FuturesIoExt
{
    private const int CopyBufferSize = 8 * 1024;

    extension(crt_FuturesIo.mod_IfStd.t_AsyncRead self)
    {
#if R2CS_CS_LISTS
        public async RustTask<usize> m_ReadToEnd(List<byte> buf)
#else
        public async RustTask<usize> m_ReadToEnd(crt_Alloc.mod_Vec.s_Vec<byte> buf)
#endif
        {
            var bytes = ReadToEnd(self.AsStream());
            buf.ExtendFromSlice(bytes);
            return (usize)bytes.Length;
        }

        // fills the buffer, or fails with UnexpectedEof
#if R2CS_CS_LISTS
        public async RustTask<ValueTuple> m_ReadExact(IReadOnlyList<byte> buf)
#else
        public async RustTask<ValueTuple> m_ReadExact(Slice<byte> buf)
#endif
        {
            var (array, offset, length) = buf.AsArrayWithOffsets();
            var stream = self.AsStream();
            for (var read = 0; read < length;) read += Filled(stream.Read(array, offset + read, length - read));
            return default;
        }
    }

    extension(NetworkBody self)
    {
#if R2CS_CS_LISTS
        public async RustTask<usize> m_ReadToEnd(List<byte> buf)
#else
        public async RustTask<usize> m_ReadToEnd(crt_Alloc.mod_Vec.s_Vec<byte> buf)
#endif
        {
            var bytes = await IoTasks.Await(ct => ReadToEndAsync(self.Stream, ct));
            buf.ExtendFromSlice(bytes);
            return (usize)bytes.Length;
        }
    }

    private static int Filled(int read) =>
#if R2CS_CS_ENUMS
        read != 0 ? read : throw new IoErrorException(s_ErrorKind.v_UnexpectedEof, "failed to fill whole buffer");
#else
        read != 0 ? read : throw new IoErrorException(s_ErrorKind.v_UnexpectedEof.instance, "failed to fill whole buffer");
#endif

    extension(crt_FuturesIo.mod_IfStd.t_AsyncSeek self)
    {
        public async RustTask<ulong> m_Seek(crt_Core.mod_Io.mod_Seek.s_SeekFrom pos)
        {
            var stream = self.AsStream();
            return (ulong)(pos switch
            {
                crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_Start { f_0: var offset } => stream.Seek((long)offset, SeekOrigin.Begin),
                crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_End { f_0: var offset } => stream.Seek(offset, SeekOrigin.End),
                crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_Current { f_0: var offset } => stream.Seek(offset, SeekOrigin.Current),
                _ => throw new InvalidOperationException(),
            });
        }
    }

    // the writers are files (or write to one)
    extension(crt_FuturesIo.mod_IfStd.t_AsyncWrite self)
    {
#if R2CS_CS_LISTS
        public async RustTask<ValueTuple> m_WriteAll(IReadOnlyList<byte> buf)
#else
        public async RustTask<ValueTuple> m_WriteAll(Slice<byte> buf)
#endif
        {
            var (array, offset, length) = buf.AsArrayWithOffsets();
            self.AsStream().Write(array, offset, length);
            return default;
        }

        public async RustTask<ValueTuple> m_Flush()
        {
            self.AsStream().Flush();
            return default;
        }
    }

    internal static byte[] ReadToEnd(Stream stream)
    {
        var result = new MemoryStream();
        stream.CopyTo(result, CopyBufferSize);
        return result.ToArray();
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

    // futures::io::copy flushes the writer at the end
    internal static async RustTask<ulong> Copy(Stream reader, Stream writer)
    {
        var buffer = new byte[CopyBufferSize];
        ulong total = 0;
        for (int read; (read = reader.Read(buffer, 0, buffer.Length)) != 0; total += (ulong)read)
            writer.Write(buffer, 0, read);
        writer.Flush();
        return total;
    }

    // The reads wait on the network. The writer is a file (or writes to one).
    internal static RustTask<ulong> CopyAsync(Stream reader, Stream writer) =>
        IoTasks.Await(async ct =>
        {
            var buffer = new byte[CopyBufferSize];
            ulong total = 0;
            for (int read; (read = await reader.ReadAsync(buffer, 0, buffer.Length, ct).ConfigureAwait(false)) != 0; total += (ulong)read)
                writer.Write(buffer, 0, read);
            writer.Flush();
            return total;
        });

    private static readonly UTF8Encoding StrictUtf8 = new(false, true);

    // read_to_string and read_line leave the buffer as is and fail with InvalidData for non UTF-8
    internal static string Utf8OrInvalidData(byte[] bytes)
    {
        try
        {
            StrictUtf8.GetCharCount(bytes);
        }
        catch (DecoderFallbackException)
        {
#if R2CS_CS_ENUMS
            throw new IoErrorException(s_ErrorKind.v_InvalidData, "stream did not contain valid UTF-8");
#else
            throw new IoErrorException(s_ErrorKind.v_InvalidData.instance, "stream did not contain valid UTF-8");
#endif
        }
        return Encoding.UTF8.GetString(bytes);
    }
}

public static partial class crt_FuturesUtil
{
    public static partial class mod_Io
    {
        public static partial class mod_Copy
        {
            public static RustTask<ulong> m_Copy<P_R, P_W>(P_R reader, P_W writer)
                where P_R : crt_FuturesIo.mod_IfStd.t_AsyncRead
                where P_W : crt_FuturesIo.mod_IfStd.t_AsyncWrite =>
                FuturesIoExt.Copy(reader.AsStream(), writer.AsStream());

            // from the body of an HTTP response. P_R is NetworkBody: the call names the type
            // arguments of the reader and the writer.
            public static RustTask<ulong> m_Copy<P_R, P_W>(NetworkBody reader, P_W writer)
                where P_W : crt_FuturesIo.mod_IfStd.t_AsyncWrite =>
                FuturesIoExt.CopyAsync(reader.Stream, writer.AsStream());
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

                public mod_Lines.s_Lines<s_BufReader<P_R>> m_Lines() => new(this);
            }
        }

        // `AsyncBufReadExt::lines`: split at `\n` or `\r\n`, without a last empty line
        public static partial class mod_Lines
        {
            // IDisposable: dropping it drops the reader in it
            public sealed class s_Lines<P_R>(P_R reader)
                : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<string, Exception>>, crt_Core.mod_Marker.t_Unpin, IDisposable
                where P_R : crt_FuturesIo.mod_IfStd.t_AsyncBufRead
            {
                private readonly BufferedReadStream _stream = (BufferedReadStream)reader.AsStream();

                public void Dispose() => (reader as IDisposable)?.Dispose();

                public RustTask<crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<string, Exception>>> m_Next()
                {
                    try
                    {
                        var line = _stream.ReadLine();
                        if (line.Length == 0)
                            return RustTask.Ready(crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<string, Exception>>.None);
                        return Some(crt_Core.mod_Result.s_Result<string, Exception>.v_Ok.ctor(
                            WithoutNewline(FuturesIoExt.Utf8OrInvalidData(line))));
                    }
                    catch (Exception e) when (IoError.Is(e))
                    {
                        return Some(crt_Core.mod_Result.s_Result<string, Exception>.v_Err.ctor(e));
                    }
                }

                private static RustTask<crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<string, Exception>>> Some(
                    crt_Core.mod_Result.s_Result<string, Exception> line) =>
                    RustTask.Ready(crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<string, Exception>>.Some(line));

                private static string WithoutNewline(string line) =>
                    line.EndsWith("\r\n", StringComparison.Ordinal) ? line.Substring(0, line.Length - 2)
                    : line.EndsWith("\n", StringComparison.Ordinal) ? line.Substring(0, line.Length - 1)
                    : line;
            }
        }
    }
}
