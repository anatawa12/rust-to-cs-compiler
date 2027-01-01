using System.Collections.Generic;
using VrcGetVpm;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using IoResult = VrcGetVpm.crt_Core.mod_Result.s_Result<int, System.Exception>;
// a using alias cannot name `usize`, another alias
#if R2CS_INT_SIZES
using OptUsize = VrcGetVpm.crt_Core.mod_Option.s_Option<int>;
#else
using OptUsize = VrcGetVpm.crt_Core.mod_Option.s_Option<nuint>;
#endif
// `Into<Option<usize>>` of `Option<usize>`
// a using alias cannot name `usize`, another alias
#if R2CS_INT_SIZES
using OptUsizeInto = VrcGetVpm.crt_Core.mod_Convert.Impl_Core_Convert_Into_U_for_T<VrcGetVpm.crt_Core.mod_Option.s_Option<int>, VrcGetVpm.crt_Core.mod_Option.s_Option<int>, VrcGetVpm.crt_Core.mod_Convert.Impl_Core_Convert_From_T_for_T<VrcGetVpm.crt_Core.mod_Option.s_Option<int>>>;
#else
using OptUsizeInto = VrcGetVpm.crt_Core.mod_Convert.Impl_Core_Convert_Into_U_for_T<VrcGetVpm.crt_Core.mod_Option.s_Option<nuint>, VrcGetVpm.crt_Core.mod_Option.s_Option<nuint>, VrcGetVpm.crt_Core.mod_Convert.Impl_Core_Convert_From_T_for_T<VrcGetVpm.crt_Core.mod_Option.s_Option<nuint>>>;
#endif
using UnitResult = VrcGetVpm.crt_Core.mod_Result.s_Result<System.ValueTuple, System.Exception>;

namespace r2CsRuntime.Tests;

public class FuturesTest
{
    // Tasks completed from another thread in the order Complete is called; their continuations
    // come back to the SingleThreadContext in that order
    private sealed class Pending<T>
    {
        private readonly TaskCompletionSource<T> _source = new();
        public bool Started;
        public bool Cancelled;

        public RustTask<T> Task => RustTask.FromTaskWithCancellationToken(ct =>
        {
            Started = true;
            ct.Register(() => Cancelled = true);
            return _source.Task;
        });

        public void Complete(T value) => _source.SetResult(value);
        public void Fail(Exception e) => _source.SetException(e);
    }

    // Runs the actions on another thread after the tasks have started waiting
    private static void Later(params Action[] actions) => Task.Run(async () =>
    {
        await Task.Delay(100);
        foreach (var action in actions) action();
    });

    private static IoResult Ok(int value) => IoResult.v_Ok.ctor(value);
    private static IoResult Err(string message) => IoResult.v_Err.ctor(new IoErrorException(s_ErrorKind.v_Other.instance, message));
    private static UnitResult UnitOk() => UnitResult.v_Ok.ctor(default);
    private static UnitResult UnitErr(string message) => UnitResult.v_Err.ctor(new IoErrorException(s_ErrorKind.v_Other.instance, message));
    private static string? ErrorMessage<T>(crt_Core.mod_Result.s_Result<T, Exception> result) =>
        result.Value is crt_Core.mod_Result.s_Result<T, Exception>.v_Err err ? err.f_0.Message : null;
    // the message of the io error that the task throws
    private static string ThrownMessage<T>(Func<RustTask<T>> task) =>
        Assert.Throws<IoErrorException>(() => TestTasks.Run(task)).Message;

    private static crt_Core.mod_Option.s_Option<usize> NoLimit => crt_Core.mod_Option.s_Option<usize>.None;

    private sealed class ListStream<T>(params T[] items) : crt_FuturesCore.mod_Stream.t_Stream<T>
    {
        private int _index;
        public int Taken => _index;

        public RustTask<crt_Core.mod_Option.s_Option<T>> m_Next() => crt_Core.mod_Future.mod_Ready.m_Ready(
            _index < items.Length ? crt_Core.mod_Option.s_Option<T>.Some(items[_index++]) : crt_Core.mod_Option.s_Option<T>.None);
    }

    private static List<T> Collect<T>(crt_FuturesCore.mod_Stream.t_Stream<T> stream) => TestTasks.Run(async () =>
    {
        var result = new List<T>();
        while ((await stream.m_Next()) is { has: true, f_0: var item }) result.Add(item);
        return result;
    });

    [Fact]
    public void CancelNotStartedTask()
    {
        var started = false;
        var task = RustTask.New(async () =>
        {
            started = true;
            await crt_Core.mod_Future.mod_Ready.m_Ready(0);
            return 1;
        });
        task.Cancel();
        Assert.False(started);
        Assert.Throws<RustCancellationException>(() => task.GetAwaiter().GetResult());
    }

    [Fact]
    public void JoinAllKeepsOrder()
    {
        var a = new Pending<int>();
        var b = new Pending<int>();
        var c = new Pending<int>();
        Later(() => c.Complete(3), () => a.Complete(1), () => b.Complete(2));
        var thread = Environment.CurrentManagedThreadId;
        var result = TestTasks.Run(async () =>
        {
            var values = await crt_FuturesUtil.mod_Future.mod_JoinAll.m_JoinAll(new[] { a.Task, b.Task, c.Task }.AsEnumerable().GetEnumerator());
            Assert.Equal(thread, Environment.CurrentManagedThreadId);
            return values;
        });
        Assert.Equal([1, 2, 3], result.m_AsSlice().ToArray());
    }

    [Fact]
    public void JoinAllCancelsOthersOnException()
    {
        var a = new Pending<int>();
        var b = new Pending<int>();
        Later(() => a.Fail(new InvalidOperationException("boom")));
        var e = Assert.Throws<InvalidOperationException>(() => TestTasks.Run(() =>
            crt_FuturesUtil.mod_Future.mod_JoinAll.m_JoinAll(new[] { a.Task, b.Task }.AsEnumerable().GetEnumerator())));
        Assert.Equal("boom", e.Message);
        Assert.True(b.Cancelled);
    }

    [Fact]
    public void CancelJoinCancelsChildren()
    {
        var a = new Pending<int>();
        var b = new Pending<int>();
        var timer = new Pending<int>();
        Later(() => timer.Complete(0));
        TestTasks.Run(async () =>
        {
            var join = crt_FuturesUtil.mod_Future.mod_Join.m_Join(a.Task, b.Task);
            var awaiter = join.GetAwaiter();
            await timer.Task;
            Assert.False(awaiter.IsCompleted);
            join.Cancel();
            Assert.True(awaiter.IsCompleted);
            return 0;
        });
        Assert.True(a.Cancelled);
        Assert.True(b.Cancelled);
    }

    [Fact]
    public void TryJoin()
    {
        var a = new Pending<IoResult>();
        var b = new Pending<IoResult>();
        Later(() => b.Complete(Ok(2)), () => a.Complete(Ok(1)));
        var ok = TestTasks.Run(() => crt_FuturesUtil.mod_Future.mod_TryJoin.m_TryJoin<int, Exception, int>(a.Task, b.Task));
        Assert.Equal((1, 2), ok);

        a = new Pending<IoResult>();
        b = new Pending<IoResult>();
        Later(() => b.Complete(Err("b failed")));
        var err = TestTasks.Run(() => RustTask.TryJoin(a.Task, b.Task));
        Assert.Equal("b failed", ErrorMessage(err));
        Assert.True(a.Cancelled);

        a = new Pending<IoResult>();
        b = new Pending<IoResult>();
        Later(() => a.Complete(Err("a failed")));
        Assert.Equal("a failed", ThrownMessage(() => crt_FuturesUtil.mod_Future.mod_TryJoin.m_TryJoin<int, Exception, int>(a.Task, b.Task)));
        Assert.True(b.Cancelled);
    }

    [Fact]
    public void FuturesUnorderedGivesInCompletionOrder()
    {
        var a = new Pending<int>();
        var b = new Pending<int>();
        var futures = crt_FuturesUtil.mod_Stream.mod_FuturesUnordered.s_FuturesUnordered<RustTask<int>, int>.m_FromIter(new[] { a.Task, b.Task }.AsEnumerable().GetEnumerator());
        Assert.False(a.Started); // started on next
        Later(() => b.Complete(2), () => a.Complete(1));
        Assert.Equal([2, 1], Collect(futures));
        Assert.True(futures.m_IsEmpty());
    }

    [Fact]
    public void FilterMapAndMapOk()
    {
        var evens = new ListStream<int>(1, 2, 3, 4).m_FilterMap(x => crt_Core.mod_Future.mod_Ready.m_Ready(
            x % 2 == 0 ? crt_Core.mod_Option.s_Option<int>.Some(x * 10) : crt_Core.mod_Option.s_Option<int>.None));
        Assert.Equal([20, 40], Collect(evens));

        var results = new ListStream<IoResult>(Ok(1), Err("e"), Ok(2), Ok(3))
            .m_TryFilterMap(x => crt_Core.mod_Future.mod_Ready.m_Ready(x == 3
                ? crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<int>, Exception>.v_Ok.ctor(crt_Core.mod_Option.s_Option<int>.None)
                : crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<int>, Exception>.v_Ok.ctor(crt_Core.mod_Option.s_Option<int>.Some(x))))
            .m_MapOk(x => x + 100);
        Assert.Equal(["101", "e", "102"], Collect(results).Select(r => ErrorMessage(r) ?? ((IoResult.v_Ok)r.Value).f_0.ToString()));
    }

    [Theory]
    [InlineData(0, 5)]
    [InlineData(2, 2)]
    public void TryForEachConcurrentRunsConcurrently(int limit, int expectedMax)
    {
        var running = 0;
        var maxRunning = 0;
        var done = new List<int>();
        var stream = new ListStream<IoResult>(Ok(1), Ok(2), Ok(3), Ok(4), Ok(5));
        TestTasks.Run(() => stream.m_TryForEachConcurrent<int, Exception, OptUsize, OptUsizeInto>(
            crt_Core.mod_Option.s_Option<usize>.Some((usize)limit),
            x => RustTask.New(async () =>
            {
                maxRunning = Math.Max(maxRunning, ++running);
                await RustTask.FromTaskWithCancellationToken(ct => Task.Delay(10 * (6 - x), ct).ContinueWith(_ => 0, ct));
                running--;
                done.Add(x);
                return UnitOk();
            })));
        Assert.Equal(expectedMax, maxRunning);
        Assert.Equal([1, 2, 3, 4, 5], done.Order());
    }

    [Fact]
    public void TryForEachConcurrentStopsAtError()
    {
        var slow = new Pending<UnitResult>();
        var failing = new Pending<UnitResult>();
        Later(() => failing.Complete(UnitErr("failed")));
        var stream = new ListStream<IoResult>(Ok(1), Ok(2));
        Assert.Equal("failed", ThrownMessage(() => stream.m_TryForEachConcurrent<int, Exception, OptUsize, OptUsizeInto>(NoLimit, x => x == 1 ? slow.Task : failing.Task)));
        Assert.True(slow.Cancelled);

        var errorStream = new ListStream<IoResult>(Ok(1), Err("stream error"), Ok(3));
        var called = new List<int>();
        Assert.Equal("stream error", ThrownMessage(() => errorStream.m_TryForEachConcurrent<int, Exception, OptUsize, OptUsizeInto>(NoLimit, x =>
        {
            called.Add(x);
            return crt_Core.mod_Future.mod_Ready.m_Ready(UnitOk());
        })));
        Assert.Equal([1], called);
        Assert.Equal(2, errorStream.Taken);
    }
}
