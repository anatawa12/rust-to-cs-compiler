using System.Collections.Concurrent;

namespace r2CsRuntime;

// Runs a RustTask to the end on the calling thread, blocking it, as VPAI's SyncedTask does:
// continuations posted from other threads (e.g. after awaiting a .NET Task) are queued and run here.
public sealed class SingleThreadContext : SynchronizationContext
{
    private readonly BlockingCollection<(SendOrPostCallback, object?)> _queue = new();

    private SingleThreadContext() {}

    public override void Post(SendOrPostCallback d, object? state) => _queue.Add((d, state));
    public override void Send(SendOrPostCallback d, object? state) => throw new NotSupportedException();

    public static T Run<T>(Func<RustTask<T>> body) => Run(body, Timeout.InfiniteTimeSpan);

    /// <param name="timeout">the longest wait for the next continuation, not for the whole task</param>
    /// <exception cref="TimeoutException">no continuation was posted in <paramref name="timeout"/></exception>
    public static T Run<T>(Func<RustTask<T>> body, TimeSpan timeout)
    {
        var previous = Current;
        var context = new SingleThreadContext();
        SetSynchronizationContext(context);
        try
        {
            var awaiter = body().GetAwaiter();
            var done = awaiter.IsCompleted;
            if (!done) awaiter.OnCompleted(() => done = true);
            while (!done)
            {
                if (!context._queue.TryTake(out var item, timeout))
                    throw new TimeoutException("the task did not complete");
                item.Item1(item.Item2);
            }
            return awaiter.GetResult();
        }
        finally
        {
            SetSynchronizationContext(previous);
        }
    }
}
