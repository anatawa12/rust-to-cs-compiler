using System.IO;
using System.Text;
using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;

namespace VrcGetVpm;

// futures-util io: AsyncReadExt / AsyncWriteExt and friends over IAsStream.AsStream().
// The operations run here with the blocking methods of the stream, as those of tokio's fs (see
// exstd/extokio/src/fs.rs), and return a completed task, whose awaits PostProcess folds
// (FoldCompletedAwaits.cs). SingleThreadContext.Run blocks the thread anyway.
public static partial class FuturesIoExt
{
    private const int CopyBufferSize = 8 * 1024;

    extension(crt_FuturesIo.mod_IfStd.t_AsyncRead self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<nuint, s_Error>> m_ReadToEnd(crt_Alloc.mod_Vec.s_Vec<byte> buf) =>
            RustTask.Ready(IoTasks.Try(() =>
            {
                var bytes = ReadToEnd(self.AsStream());
                buf.ExtendFromSlice(bytes);
                return (nuint)bytes.Length;
            }));

        public RustTask<crt_Core.mod_Result.s_Result<nuint, s_Error>> m_ReadToString(crt_Alloc.mod_String.s_String buf) =>
            RustTask.Ready(IoTasks.Try(() =>
            {
                var bytes = ReadToEnd(self.AsStream());
                buf.m_PushStr(Utf8OrInvalidData(bytes));
                return (nuint)bytes.Length;
            }));
    }

    extension(crt_FuturesIo.mod_IfStd.t_AsyncRead self)
    {
        // fills the buffer, or fails with UnexpectedEof
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_ReadExact(Slice<byte> buf) =>
            RustTask.Ready(IoTasks.Try(() =>
            {
                var (array, offset, length) = buf.AsArrayWithOffsets();
                var stream = self.AsStream();
                var read = 0;
                while (read < length)
                {
                    var n = stream.Read(array, offset + read, length - read);
                    if (n == 0) throw new IoErrorException(s_ErrorKind.v_UnexpectedEof.instance, "failed to fill whole buffer");
                    read += n;
                }
            }));
    }

    extension(crt_FuturesIo.mod_IfStd.t_AsyncSeek self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<ulong, s_Error>> m_Seek(crt_Core.mod_Io.mod_Seek.s_SeekFrom pos) =>
            RustTask.Ready(IoTasks.Try(() =>
            {
                var stream = self.AsStream();
                return (ulong)(pos switch
                {
                    crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_Start { f_0: var offset } => stream.Seek((long)offset, SeekOrigin.Begin),
                    crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_End { f_0: var offset } => stream.Seek(offset, SeekOrigin.End),
                    crt_Core.mod_Io.mod_Seek.s_SeekFrom.v_Current { f_0: var offset } => stream.Seek(offset, SeekOrigin.Current),
                    _ => throw new InvalidOperationException(),
                });
            }));
    }

    extension(crt_FuturesIo.mod_IfStd.t_AsyncWrite self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_WriteAll(Slice<byte> buf) =>
            RustTask.Ready(IoTasks.Try(() =>
            {
                var (array, offset, length) = buf.AsArrayWithOffsets();
                self.AsStream().Write(array, offset, length);
            }));

        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_Flush() =>
            RustTask.Ready(IoTasks.Try(() => self.AsStream().Flush()));
    }

    internal static byte[] ReadToEnd(Stream stream)
    {
        var result = new MemoryStream();
        stream.CopyTo(result, CopyBufferSize);
        return result.ToArray();
    }

    internal static ulong Copy(Stream reader, Stream writer)
    {
        var buffer = new byte[CopyBufferSize];
        ulong total = 0;
        int read;
        while ((read = reader.Read(buffer, 0, buffer.Length)) != 0)
        {
            writer.Write(buffer, 0, read);
            total += (ulong)read;
        }
        // futures::io::copy flushes the writer at the end
        writer.Flush();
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
                RustTask.Ready(IoTasks.Try(() => FuturesIoExt.Copy(reader.AsStream(), writer.AsStream())));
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
                    RustTask.Ready(IoTasks.Try(() =>
                    {
                        var line = _stream.ReadLine();
                        buf.m_PushStr(FuturesIoExt.Utf8OrInvalidData(line));
                        return (nuint)line.Length;
                    }));
            }
        }
    }
}
