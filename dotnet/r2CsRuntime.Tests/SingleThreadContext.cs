using System.Collections.Concurrent;

namespace r2CsRuntime.Tests;

// Runs a RustTask to the end on the calling thread, as VPAI's SyncedTask does:
// continuations posted from other threads are queued and run here.
public sealed class SingleThreadContext : SynchronizationContext
{
    private readonly BlockingCollection<(SendOrPostCallback, object?)> _queue = new();

    public override void Post(SendOrPostCallback d, object? state) => _queue.Add((d, state));
    public override void Send(SendOrPostCallback d, object? state) => throw new NotSupportedException();

    public static T Run<T>(Func<RustTask<T>> body)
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
                if (!context._queue.TryTake(out var item, TimeSpan.FromSeconds(30)))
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
