using System.Text;
using VrcGetVpm;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;

namespace r2CsRuntime.Tests;

public class IoTest
{
    // A stream that reads in small chunks (the operations call the blocking methods: FuturesUtil/Io.cs)
    private sealed class ChunkedStream(byte[] content, int chunk = 3) : MemoryStream(content.Length), crt_FuturesIo.mod_IfStd.t_AsyncRead, crt_FuturesIo.mod_IfStd.t_AsyncWrite
    {
        private readonly MemoryStream _content = new(content);
        public int Flushed;

        public Stream AsStream() => this;

        public override int Read(byte[] buffer, int offset, int count) => _content.Read(buffer, offset, Math.Min(count, chunk));

        public override void Flush() => Flushed++;
    }

    // The stream of a NetworkBody, which waits on the network: the operations await its async
    // methods, which complete on the thread pool
    private sealed class NetworkStream(byte[] content, int chunk = 3) : MemoryStream(content.Length)
    {
        private readonly MemoryStream _content = new(content);

        public override int Read(byte[] buffer, int offset, int count) => throw new InvalidOperationException("a blocking read of the network");

        public override async Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken ct)
        {
            await Task.Run(() => { }, ct).ConfigureAwait(false);
            return _content.Read(buffer, offset, Math.Min(count, chunk));
        }
    }

    private sealed class ListStream<T>(params T[] items) : crt_FuturesCore.mod_Stream.t_Stream<T>
    {
        private int _index;

        public RustTask<crt_Core.mod_Option.s_Option<T>> m_Next() => crt_Core.mod_Future.mod_Ready.m_Ready(
            _index < items.Length ? crt_Core.mod_Option.s_Option<T>.v_Some.ctor(items[_index++]) : crt_Core.mod_Option.s_Option<T>.v_None.instance);
    }

    // the kind of the io error that the task throws
    private static s_ErrorKind ThrownKind<T>(Func<RustTask<T>> task)
    {
        var exception = Assert.ThrowsAny<Exception>(() => TestTasks.Run(task));
        Assert.True(IoError.Is(exception));
        return IoError.Kind(exception);
    }

    [Fact]
    public void ErrorKindEquality()
    {
        // unit variants are fresh wrappers on each access; == must compare the variants
        Assert.True(s_ErrorKind.v_NotFound.instance == s_ErrorKind.v_NotFound.instance);
        Assert.False(s_ErrorKind.v_NotFound.instance == s_ErrorKind.v_AlreadyExists.instance);
        Assert.True(crt_Core.mod_Cmp.s_Ordering.v_Less.instance != crt_Core.mod_Cmp.s_Ordering.v_Equal.instance);
        Assert.False(crt_Core.mod_Cmp.s_Ordering.v_Equal.instance != crt_Core.mod_Cmp.s_Ordering.v_Equal.instance);
    }

    // as in Rust, the call only makes the future: its error is that of the task
    [Fact]
    public void ErrorsAreInTheTask()
    {
        var kind = TestTasks.Run(async () =>
        {
            var read = ((crt_FuturesIo.mod_IfStd.t_AsyncRead)new ChunkedStream([1])).m_ReadExact(new byte[2]);
            var result = await TryHelper.CatchTask<ValueTuple, Exception>(read);
            Assert.False(TryHelper.Unwrap(result, out _, out var error));
            return IoError.Kind(error);
        });
        Assert.True(kind == s_ErrorKind.v_UnexpectedEof.instance);
    }

    [Fact]
    public void ContinuationsRunOnTheDrivingThread()
    {
        var thread = Environment.CurrentManagedThreadId;
        var threads = TestTasks.Run(async () =>
        {
            var seen = new List<int>();
            var stream = new ChunkedStream("hello"u8.ToArray());
            await ((crt_FuturesIo.mod_IfStd.t_AsyncRead)stream).m_ReadToEnd(crt_Alloc.mod_Vec.s_Vec<byte>.m_New());
            seen.Add(Environment.CurrentManagedThreadId);
            await IoTasks.Run(() => 1);
            seen.Add(Environment.CurrentManagedThreadId);
            return seen;
        });
        Assert.All(threads, t => Assert.Equal(thread, t));
    }

    [Fact]
    public void ReadToEndAppends()
    {
        var buf = new crt_Alloc.mod_Vec.s_Vec<byte>("ab"u8.ToArray());
        var read = TestTasks.Run(() => ((crt_FuturesIo.mod_IfStd.t_AsyncRead)new ChunkedStream("cdefg"u8.ToArray())).m_ReadToEnd(buf));
        Assert.Equal(5u, read);
        Assert.Equal("abcdefg"u8.ToArray(), buf.m_AsSlice().ToArray());
    }

    [Fact]
    public void ReadToString()
    {
        var buf = (crt_Alloc.mod_String.s_String)"a";
        var read = TestTasks.Run(() => ((crt_FuturesIo.mod_IfStd.t_AsyncRead)new ChunkedStream("bあc"u8.ToArray())).m_ReadToString(buf));
        Assert.Equal(5u, read);
        Assert.Equal("abあc", buf.ToString());

        Assert.True(ThrownKind(() => ((crt_FuturesIo.mod_IfStd.t_AsyncRead)new ChunkedStream([0x61, 0xff])).m_ReadToString(buf)) == s_ErrorKind.v_InvalidData.instance);
        Assert.Equal("abあc", buf.ToString());
    }

    [Fact]
    public void WriteAllAndFlush()
    {
        var stream = new ChunkedStream([]);
        var data = (Slice<byte>)"0123456789"u8.ToArray();
        TestTasks.Run(async () =>
        {
            var writer = (crt_FuturesIo.mod_IfStd.t_AsyncWrite)stream;
            await writer.m_WriteAll(data.Index(Range<nuint>.NewRangeFrom(2)));
            await writer.m_Flush();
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
        var src = new ChunkedStream(content, 5000);
        var dst = new ChunkedStream([]);
        var copied = TestTasks.Run(() => crt_FuturesUtil.mod_Io.mod_Copy.m_Copy(src, dst));
        Assert.Equal(20000ul, copied);
        Assert.Equal(content, dst.ToArray());
        Assert.Equal(1, dst.Flushed);
    }

    [Fact]
    public void NetworkIsAwaited()
    {
        var thread = Environment.CurrentManagedThreadId;
        var buf = new crt_Alloc.mod_Vec.s_Vec<byte>("ab"u8.ToArray());
        var threads = TestTasks.Run(async () =>
        {
            Assert.Equal(5u, await new NetworkBody(new NetworkStream("cdefg"u8.ToArray())).m_ReadToEnd(buf));
            var seen = Environment.CurrentManagedThreadId;
            var content = new byte[20000];
            new Random(1).NextBytes(content);
            var dst = new ChunkedStream([]);
            Assert.Equal(20000ul, await crt_FuturesUtil.mod_Io.mod_Copy.m_Copy<NetworkBody, ChunkedStream>(new NetworkBody(new NetworkStream(content, 5000)), dst));
            Assert.Equal(content, dst.ToArray());
            Assert.Equal(1, dst.Flushed);
            return new[] { seen, Environment.CurrentManagedThreadId };
        });
        Assert.Equal("abcdefg"u8.ToArray(), buf.m_AsSlice().ToArray());
        Assert.All(threads, t => Assert.Equal(thread, t));
    }

    [Theory]
    [InlineData(1)]
    [InlineData(3)]
    [InlineData(100000)]
    public void ReadLine(int chunk)
    {
        var longLine = new string('x', 20000) + "\n";
        var text = "a\nbc\r\n\n" + longLine + "last";
        var reader = crt_FuturesUtil.mod_Io.mod_BufReader.s_BufReader<ChunkedStream>.m_New(new ChunkedStream(Encoding.UTF8.GetBytes(text), chunk));
        var lines = TestTasks.Run(async () =>
        {
            var result = new List<(nuint, string)>();
            while (true)
            {
                var buf = crt_Alloc.mod_String.s_String.m_New();
                var read = await reader.m_ReadLine(buf);
                result.Add((read, buf.ToString()));
                if (read == 0) return result;
            }
        });
        Assert.Equal([(2, "a\n"), (4, "bc\r\n"), (1, "\n"), ((nuint)longLine.Length, longLine), (4, "last"), (0, "")], lines);
    }

    [Fact]
    public void ReadLineAppends()
    {
        var reader = crt_FuturesUtil.mod_Io.mod_BufReader.s_BufReader<ChunkedStream>.m_New(new ChunkedStream("b\nc"u8.ToArray()));
        var buf = (crt_Alloc.mod_String.s_String)"a";
        TestTasks.Run(async () =>
        {
            await reader.m_ReadLine(buf);
            await reader.m_ReadLine(buf);
            return 0;
        });
        Assert.Equal("ab\nc", buf.ToString());
    }

    [Fact]
    public void TryNext()
    {
        var error = new IoErrorException(s_ErrorKind.v_Other.instance, "e");
        var stream = new ListStream<crt_Core.mod_Result.s_Result<int, Exception>>(
            crt_Core.mod_Result.s_Result<int, Exception>.v_Ok.ctor(1),
            crt_Core.mod_Result.s_Result<int, Exception>.v_Err.ctor(error));
        Assert.True(TestTasks.Run(() => stream.m_TryNext()).Value is crt_Core.mod_Option.s_Option<int>.v_Some { f_0: 1 });
        Assert.Same(error, Assert.Throws<IoErrorException>(() => TestTasks.Run(() => stream.m_TryNext())));
        Assert.True(TestTasks.Run(() => stream.m_TryNext()).Value is crt_Core.mod_Option.s_Option<int>.v_None);
    }

    [Fact]
    public void ExceptionsAreErrors()
    {
        static s_ErrorKind KindOf(Action action) => ThrownKind(() => IoTasks.Run(action));

        Assert.True(KindOf(() => File.OpenRead(Path.Combine(Path.GetTempPath(), Guid.NewGuid().ToString()))) == s_ErrorKind.v_NotFound.instance);
        Assert.True(KindOf(() => throw new UnauthorizedAccessException()) == s_ErrorKind.v_PermissionDenied.instance);
        Assert.True(KindOf(() => throw new IOException()) == s_ErrorKind.v_Other.instance);
        Assert.True(KindOf(() => throw new IoErrorException(s_ErrorKind.v_AlreadyExists.instance, "x")) == s_ErrorKind.v_AlreadyExists.instance);
        // other exceptions are bugs, not io errors
        Assert.False(IoError.Is(new InvalidOperationException()));
    }
}
