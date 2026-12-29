using System.Runtime.CompilerServices;
using System.Runtime.ExceptionServices;
using VrcGetVpm;

namespace r2CsRuntime;

/// <summary>
/// The type represents Future in Rust.
/// </summary>
/// <remarks>
/// A RustTask is not thread-safe: it starts when awaited first and runs continuations inline.
/// The code that awaits .NET tasks (FromTaskWithCancellationToken) needs a SynchronizationContext
/// that runs posted continuations on one thread, the one driving the root task.
/// VPAI runs the root task blocking on the main thread with such a context (SyncedTask).
/// Without it a continuation runs on a thread pool thread, racing with the thread driving the task.
/// </remarks>
/// <typeparam name="TResult"></typeparam>
[AsyncMethodBuilder(typeof(RustTaskBuilder<>))]
public class RustTask<TResult> : IRustTaskHandle, IRustAwaiter
{
    internal TaskState State;
    internal IAsyncStateMachine? StateMachine { get; set; }

    internal TResult? Result;
    internal ExceptionDispatchInfo? Exception;

    internal enum TaskState
    {
        Created,
        Running,
        CompletedSuccessfully,
        Failed,
        Cancelled,
    }

    // The task is its own awaiter (a class): an `await` stores it in a field of the type that the
    // state machine has anyway, and clears the field with `ldnull` instead of `initobj` of a struct
    public RustTask<TResult> GetAwaiter()
    {
        if (State == TaskState.Created)
        {
            // We start task on await-ing task so we start here
            StartTask();
        }

        return this;
    }

    public void Cancel()
    {
        if (IsCompleted) return; // Nothing to do if completed or canceled
        if (StateMachine == null) throw new InvalidOperationException("Task is not initialized");
        if (State == TaskState.Created)
        {
            // never started: nothing to stop
            State = TaskState.Cancelled;
            StateMachine = null;
            RunCallOnCompleted();
            return;
        }
        State = TaskState.Cancelled;
        _awaitingTaskAwaiter?.Cancel();
        if (StateMachine != null) throw new InvalidOperationException("Task does not cancelled");
        RunCallOnCompleted();
    }

    bool IRustTaskHandle.IsCompleted => IsCompleted;

    void IRustTaskHandle.Start(Action onCompleted)
    {
        var awaiter = GetAwaiter();
        if (awaiter.IsCompleted) onCompleted();
        else awaiter.OnCompleted(onCompleted);
    }

    void IRustTaskHandle.ThrowIfFailed()
    {
        if (State is TaskState.Failed or TaskState.Cancelled) GetResult();
    }

    private Action? _onCompleted;
    private IRustAwaiter? _awaitingTaskAwaiter;

    #region Awaiter Implementation

    public bool IsCompleted => State is TaskState.CompletedSuccessfully or TaskState.Failed or TaskState.Cancelled;

    public void OnCompleted(Action completion)
    {
        if (_onCompleted != null) throw new InvalidOperationException("Task already has an onCompleted method");
        _onCompleted = completion;
    }

    public TResult GetResult()
    {
        switch (State)
        {
            case TaskState.Created:
            case TaskState.Running:
                throw new InvalidOperationException("Tha tasks is not completed yet");
            case TaskState.CompletedSuccessfully:
                return Result!;
            case TaskState.Failed:
                Exception!.Throw();
                throw new InvalidOperationException("Unreachable");
            case TaskState.Cancelled:
                throw RustCancellationException.Instance;
            default:
                throw new InvalidOperationException("Unreachable");
        }
    }

    #endregion

    private void StartTask()
    {
        if (StateMachine == null) throw new InvalidOperationException("Task is not initialized");
        if (State != TaskState.Created) throw new InvalidOperationException("Task is already running");
        State = TaskState.Running;
        StateMachine.MoveNext();
    }

    internal void SetResult(TResult result)
    {
        if (State != TaskState.Running) throw new InvalidOperationException($"Task is not running: {State}");
        Result = result;
        State = TaskState.CompletedSuccessfully;
        StateMachine = null;
        RunCallOnCompleted();
    }

    internal void SetException(Exception exception)
    {
        if (exception == RustCancellationException.Instance)
        {
            if (State != TaskState.Cancelled) throw new InvalidOperationException("Task is not cancelled");
            StateMachine = null;
            return;
        }
        if (exception is ReturnException<TResult> e)
        {
            SetResult(e.Value);
            return;
        }
        if (State != TaskState.Running) throw new InvalidOperationException($"Task is not running: {State}");
        Exception = ExceptionDispatchInfo.Capture(exception);
        State = TaskState.Failed;
        StateMachine = null;
        RunCallOnCompleted();
    }

    internal void AwaitOnCompleted<TAwaiter, TStateMachine>(
        ref TAwaiter awaiter, ref TStateMachine stateMachine)
        where TAwaiter : INotifyCompletion, IRustAwaiter
        where TStateMachine : IAsyncStateMachine
    {
        _awaitingTaskAwaiter = awaiter;
        awaiter.OnCompleted(stateMachine.MoveNext);
    }

    private void RunCallOnCompleted()
    {
        _onCompleted?.Invoke();
    }
}

// A RustTask without its result type, for TaskSet
public interface IRustTaskHandle
{
    bool IsCompleted { get; }

    // Starts the task if not yet, and calls onCompleted once it completes (now if completed)
    void Start(Action onCompleted);

    void Cancel();

    // Rethrows the exception (or cancellation) the task completed with
    void ThrowIfFailed();
}

// Runs tasks concurrently and gives them in the order they complete: the core of
// FuturesUnordered, join_all, try_for_each_concurrent and others.
// A task starts when added. Like dropping the futures in Rust, CancelAll stops the remaining ones;
// the combinators call it when they return early, fail, or are cancelled.
public sealed class TaskSet
{
    private readonly HashSet<IRustTaskHandle> _running = new(ReferenceEqualityComparer.Instance);
    private readonly Queue<IRustTaskHandle> _completed = new();
    private WakeUp? _waiting;

    public int Count => _running.Count + _completed.Count;

    public void Add(IRustTaskHandle task)
    {
        _running.Add(task);
        task.Start(() =>
        {
            _running.Remove(task);
            _completed.Enqueue(task);
            var waiting = _waiting;
            _waiting = null;
            waiting?.Wake();
        });
    }

    // The next completed task, or null if no task is left
    public async RustTask<IRustTaskHandle?> NextCompleted()
    {
        while (_completed.Count == 0)
        {
            if (_running.Count == 0) return null;
            await (_waiting = new WakeUp());
        }
        return _completed.Dequeue();
    }

    public void CancelAll()
    {
        foreach (var task in _running.ToArray()) task.Cancel();
        _completed.Clear();
    }

    private sealed class ReferenceEqualityComparer : IEqualityComparer<IRustTaskHandle>
    {
        public static readonly ReferenceEqualityComparer Instance = new();
        public bool Equals(IRustTaskHandle? x, IRustTaskHandle? y) => ReferenceEquals(x, y);
        public int GetHashCode(IRustTaskHandle obj) => RuntimeHelpers.GetHashCode(obj);
    }

    // Awaited until Wake is called; Cancel resumes it with the cancellation
    private sealed class WakeUp : IRustAwaiter
    {
        private Action? _continuation;
        private bool _cancelled;

        public WakeUp GetAwaiter() => this;
        public bool IsCompleted => false;

        public void GetResult()
        {
            if (_cancelled) throw RustCancellationException.Instance;
        }

        public void OnCompleted(Action continuation) => _continuation = continuation;

        public void Wake()
        {
            var continuation = _continuation;
            _continuation = null;
            continuation?.Invoke();
        }

        public void Cancel()
        {
            _cancelled = true;
            Wake();
        }
    }
}

// This interface must not be implemented.
public interface INeverImplemented
{
}

public interface IRustAwaiter : INotifyCompletion
{
    public void Cancel();
}

public struct RustTaskBuilder<T>
{
    public static RustTaskBuilder<T> Create() => new RustTaskBuilder<T>();

    public void Start<TStateMachine>(ref TStateMachine stateMachine)
        where TStateMachine : IAsyncStateMachine
    {
        // We assign task before boxing stateMachine to let both on-stack and boxed TStateMachine have Task
        Task = new RustTask<T>();
        Task.StateMachine = stateMachine;
    }

    public void SetStateMachine(IAsyncStateMachine stateMachine) => 
        throw new NotSupportedException("SetStateMachine is legacy function that are not used");

    public void SetException(Exception exception) => Task.SetException(exception);
    public void SetResult(T result) => Task.SetResult(result);

    public void AwaitOnCompleted<TAwaiter, TStateMachine>(
        ref TAwaiter awaiter, ref TStateMachine stateMachine)
        where TAwaiter : INotifyCompletion, IRustAwaiter
        where TStateMachine : IAsyncStateMachine =>
        Task.AwaitOnCompleted(ref awaiter, ref stateMachine);

    public void AwaitUnsafeOnCompleted<TAwaiter, TStateMachine>(
        ref TAwaiter awaiter, ref TStateMachine stateMachine)
        where TAwaiter : struct, ICriticalNotifyCompletion, INeverImplemented
        where TStateMachine : IAsyncStateMachine =>
        throw new NotSupportedException();

    public RustTask<T> Task { get; private set; }
}

public class RustCancellationException : Exception
{
    public static RustCancellationException Instance { get; } = new RustCancellationException();
    private RustCancellationException() { }
}

public static class RustTask
{
    public static RustTask<T> New<T>(Func<RustTask<T>> closure) => closure();

    // a task that has completed with the value
    public static RustTask<T> Ready<T>(T value) => new() { State = RustTask<T>.TaskState.CompletedSuccessfully, Result = value };

    // try_join! macro
    public static RustTask<crt_Core.mod_Result.s_Result<(T1, T2), TE>> TryJoin<T1, T2, TE>(RustTask<crt_Core.mod_Result.s_Result<T1, TE>> t1, RustTask<crt_Core.mod_Result.s_Result<T2, TE>> t2) =>
        TryHelper.CatchTask<(T1, T2), TE>(crt_FuturesUtil.mod_Future.mod_TryJoin.m_TryJoin<T1, TE, T2>(t1, t2));

    public static async RustTask<T> FromTaskWithCancellationToken<T>(Func<CancellationToken, Task<T>> action)
    {
        var cts = new CancellationTokenSource();
        var task = action(cts.Token);
        var awaiter = task.GetAwaiter();
        if (awaiter.IsCompleted)
        {
            return awaiter.GetResult();
        }
        else
        {
            return await new TaskWrapper<T>(awaiter, cts);
        }
    }

    private class TaskWrapper<TResult> : IRustAwaiter
    {
        private TaskAwaiter<TResult> _underlying;
        private Action? _continuation;
        private readonly CancellationTokenSource _cts;

        public TaskWrapper(TaskAwaiter<TResult> underlying, CancellationTokenSource cts)
        {
            _underlying = underlying;
            _cts = cts;
            _underlying.OnCompleted(OnCompleted);
        }

        public TaskWrapper<TResult> GetAwaiter() => this;

        public bool IsCompleted => _underlying.IsCompleted || _cts.IsCancellationRequested;

        public TResult GetResult()
        {
            if (_cts.IsCancellationRequested) throw RustCancellationException.Instance;
            return _underlying.GetResult();
        }

        private void OnCompleted()
        {
            var continuation = _continuation;
            _continuation = null;
            continuation?.Invoke();
        }

        public void OnCompleted(Action continuation) => _continuation = continuation;

        public void Cancel()
        {
            _cts.Cancel();
            OnCompleted();
        }
    }
}
