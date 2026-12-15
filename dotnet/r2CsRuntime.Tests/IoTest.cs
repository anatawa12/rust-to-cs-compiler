using System.Text;
using VrcGetVpm;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;

namespace r2CsRuntime.Tests;

public class IoTest
{
    // A stream that completes reads and writes asynchronously on the thread pool, in small chunks
    private sealed class SlowStream(byte[] content, int chunk = 3) : MemoryStream(content.Length), crt_FuturesIo.mod_IfStd.t_AsyncRead, crt_FuturesIo.mod_IfStd.t_AsyncWrite
    {
        private readonly MemoryStream _content = new(content);
        public int Flushed;

        public Stream AsStream() => this;

        public override async Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken ct)
        {
            await Task.Run(() => { }, ct).ConfigureAwait(false);
            return _content.Read(buffer, offset, Math.Min(count, chunk));
        }

        public override async Task WriteAsync(byte[] buffer, int offset, int count, CancellationToken ct)
        {
            await Task.Run(() => { }, ct).ConfigureAwait(false);
            Write(buffer, offset, count);
        }

        public override async Task FlushAsync(CancellationToken ct)
        {
            await Task.Run(() => { }, ct).ConfigureAwait(false);
            Flushed++;
        }
    }

    private sealed class ListStream<T>(params T[] items) : crt_FuturesCore.mod_Stream.t_Stream<T>
    {
        private int _index;

        public RustTask<crt_Core.mod_Option.s_Option<T>> m_Next() => crt_Core.mod_Future.mod_Ready.m_Ready(
            _index < items.Length ? crt_Core.mod_Option.s_Option<T>.v_Some.ctor(items[_index++]) : crt_Core.mod_Option.s_Option<T>.v_None.instance);
    }

    private static T Ok<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) => result.Value switch
    {
        crt_Core.mod_Result.s_Result<T, s_Error>.v_Ok ok => ok.f_0,
        crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err => throw new Exception(err.f_0.f_message.ToString()),
        _ => throw new InvalidOperationException(),
    };

    private static s_Error Err<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) =>
        result.Value is crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err ? err.f_0 : throw new Exception("not an error");

    [Fact]
    public void ErrorKindEquality()
    {
        // unit variants are fresh wrappers on each access; == must compare the variants
        Assert.True(s_ErrorKind.v_NotFound.instance == s_ErrorKind.v_NotFound.instance);
        Assert.False(s_ErrorKind.v_NotFound.instance == s_ErrorKind.v_AlreadyExists.instance);
        Assert.True(crt_Core.mod_Cmp.s_Ordering.v_Less.instance != crt_Core.mod_Cmp.s_Ordering.v_Equal.instance);
        Assert.False(crt_Core.mod_Cmp.s_Ordering.v_Equal.instance != crt_Core.mod_Cmp.s_Ordering.v_Equal.instance);
    }

    [Fact]
    public void ContinuationsRunOnTheDrivingThread()
    {
        var thread = Environment.CurrentManagedThreadId;
        var threads = SingleThreadContext.Run(async () =>
        {
            var seen = new List<int>();
            var stream = new SlowStream("hello"u8.ToArray());
            Ok(await ((crt_FuturesIo.mod_IfStd.t_AsyncRead)stream).m_ReadToEnd(crt_Alloc.mod_Vec.s_Vec<byte>.m_New()));
            seen.Add(Environment.CurrentManagedThreadId);
            Ok(await IoTasks.Run(() => 1));
            seen.Add(Environment.CurrentManagedThreadId);
            return seen;
        });
        Assert.All(threads, t => Assert.Equal(thread, t));
    }

    [Fact]
    public void ReadToEndAppends()
    {
        var buf = new crt_Alloc.mod_Vec.s_Vec<byte>("ab"u8.ToArray());
        var read = SingleThreadContext.Run(() => ((crt_FuturesIo.mod_IfStd.t_AsyncRead)new SlowStream("cdefg"u8.ToArray())).m_ReadToEnd(buf));
        Assert.Equal(5u, Ok(read));
        Assert.Equal("abcdefg"u8.ToArray(), buf.m_AsSlice().AsSpan().ToArray());
    }

    [Fact]
    public void ReadToString()
    {
        var buf = (crt_Alloc.mod_String.s_String)"a";
        var read = SingleThreadContext.Run(() => ((crt_FuturesIo.mod_IfStd.t_AsyncRead)new SlowStream("bあc"u8.ToArray())).m_ReadToString(buf));
        Assert.Equal(5u, Ok(read));
        Assert.Equal("abあc", buf.ToString());

        var invalid = SingleThreadContext.Run(() => ((crt_FuturesIo.mod_IfStd.t_AsyncRead)new SlowStream([0x61, 0xff])).m_ReadToString(buf));
        Assert.True(Err(invalid).m_Kind() == s_ErrorKind.v_InvalidData.instance);
        Assert.Equal("abあc", buf.ToString());
    }

    [Fact]
    public void WriteAllAndFlush()
    {
        var stream = new SlowStream([]);
        var data = (Slice<byte>)"0123456789"u8.ToArray();
        SingleThreadContext.Run(async () =>
        {
            var writer = (crt_FuturesIo.mod_IfStd.t_AsyncWrite)stream;
            Ok(await writer.m_WriteAll(data.Index(Range<nuint>.NewRangeFrom(2))));
            Ok(await writer.m_Flush());
            return 0;
        });
        Assert.Equal("23456789"u8.ToArray(), stream.ToArray());
        Assert.Equal(1, stream.Flushed);
    }

    [Fact]
    public void CopyFlushes()
    {
        var content = new byte[20000];
        new Random(1).NextBytes(content);
        var src = new SlowStream(content, 5000);
        var dst = new SlowStream([]);
        var copied = SingleThreadContext.Run(() => crt_FuturesUtil.mod_Io.mod_Copy.m_Copy(src, dst));
        Assert.Equal(20000ul, Ok(copied));
        Assert.Equal(content, dst.ToArray());
        Assert.Equal(1, dst.Flushed);
    }

    [Theory]
    [InlineData(1)]
    [InlineData(3)]
    [InlineData(100000)]
    public void ReadLine(int chunk)
    {
        var longLine = new string('x', 20000) + "\n";
        var text = "a\nbc\r\n\n" + longLine + "last";
        var reader = crt_FuturesUtil.mod_Io.mod_BufReader.s_BufReader<SlowStream>.m_New(new SlowStream(Encoding.UTF8.GetBytes(text), chunk));
        var lines = SingleThreadContext.Run(async () =>
        {
            var result = new List<(nuint, string)>();
            while (true)
            {
                var buf = crt_Alloc.mod_String.s_String.m_New();
                var read = Ok(await reader.m_ReadLine(buf));
                result.Add((read, buf.ToString()));
                if (read == 0) return result;
            }
        });
        Assert.Equal([(2, "a\n"), (4, "bc\r\n"), (1, "\n"), ((nuint)longLine.Length, longLine), (4, "last"), (0, "")], lines);
    }

    [Fact]
    public void ReadLineAppends()
    {
        var reader = crt_FuturesUtil.mod_Io.mod_BufReader.s_BufReader<SlowStream>.m_New(new SlowStream("b\nc"u8.ToArray()));
        var buf = (crt_Alloc.mod_String.s_String)"a";
        SingleThreadContext.Run(async () =>
        {
            Ok(await reader.m_ReadLine(buf));
            Ok(await reader.m_ReadLine(buf));
            return 0;
        });
        Assert.Equal("ab\nc", buf.ToString());
    }

    [Fact]
    public void TryNext()
    {
        var error = s_Error.New(s_ErrorKind.v_Other.instance, "e");
        var stream = new ListStream<crt_Core.mod_Result.s_Result<int, s_Error>>(
            crt_Core.mod_Result.s_Result<int, s_Error>.v_Ok.ctor(1),
            crt_Core.mod_Result.s_Result<int, s_Error>.v_Err.ctor(error));
        var results = SingleThreadContext.Run(async () => new[] { await stream.m_TryNext(), await stream.m_TryNext(), await stream.m_TryNext() });
        Assert.True(Ok(results[0]).Value is crt_Core.mod_Option.s_Option<int>.v_Some { f_0: 1 });
        Assert.Same(error, Err(results[1]));
        Assert.True(Ok(results[2]).Value is crt_Core.mod_Option.s_Option<int>.v_None);
    }

    [Fact]
    public void ExceptionsBecomeErrors()
    {
        s_ErrorKind KindOf(Action action) => Err(SingleThreadContext.Run(() => IoTasks.Run(action))).m_Kind();

        Assert.True(KindOf(() => File.OpenRead(Path.Combine(Path.GetTempPath(), Guid.NewGuid().ToString()))) == s_ErrorKind.v_NotFound.instance);
        Assert.True(KindOf(() => throw new UnauthorizedAccessException()) == s_ErrorKind.v_PermissionDenied.instance);
        Assert.True(KindOf(() => throw new IOException()) == s_ErrorKind.v_Other.instance);
        Assert.True(KindOf(() => throw new IoErrorException(s_ErrorKind.v_AlreadyExists.instance, "x")) == s_ErrorKind.v_AlreadyExists.instance);
        // other exceptions are bugs, not io errors
        Assert.Throws<InvalidOperationException>(() => SingleThreadContext.Run(() => IoTasks.Run(() => throw new InvalidOperationException())));
    }
}
