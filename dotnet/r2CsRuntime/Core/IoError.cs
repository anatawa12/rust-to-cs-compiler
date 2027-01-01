using System.IO;
using r2CsRuntime;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;

namespace r2CsRuntime;

// The `io::Error` that Rust code makes (`io::Error::new(kind, message)`)
public sealed class IoErrorException : IOException
{
    public s_ErrorKind Kind { get; }

    public IoErrorException(s_ErrorKind kind, string message) : base(message) => Kind = kind;
}

// `io::Error` is `System.Exception` in C#: the .NET IO APIs report their errors by exceptions, which
// are thrown through the Rust code as they are.
public static class IoError
{
    // Whether the exception is an `io::Error`, or of an error enum that can hold one (whose C# type
    // is `System.Exception` too): a `catch` of one takes only these
    public static bool Is(Exception exception) => exception is
        IOException or UnauthorizedAccessException or InvalidDataException or ArgumentException or NotSupportedException
        or RustException;

    // Only the kinds vrc-get-vpm looks at are told apart. AlreadyExists cannot be told from the
    // exception type, so the operations that can fail with it check for it.
    public static s_ErrorKind Kind(Exception exception) => exception switch
    {
        IoErrorException e => e.Kind,
#if R2CS_CS_ENUMS
        FileNotFoundException or DirectoryNotFoundException => s_ErrorKind.v_NotFound,
        UnauthorizedAccessException => s_ErrorKind.v_PermissionDenied,
#else
        FileNotFoundException or DirectoryNotFoundException => s_ErrorKind.v_NotFound.instance,
        UnauthorizedAccessException => s_ErrorKind.v_PermissionDenied.instance,
#endif
        // broken zip or compressed data
#if R2CS_CS_ENUMS
        InvalidDataException => s_ErrorKind.v_InvalidData,
        PathTooLongException or ArgumentException or NotSupportedException => s_ErrorKind.v_InvalidInput,
        _ => s_ErrorKind.v_Other,
#else
        InvalidDataException => s_ErrorKind.v_InvalidData.instance,
        PathTooLongException or ArgumentException or NotSupportedException => s_ErrorKind.v_InvalidInput.instance,
        _ => s_ErrorKind.v_Other.instance,
#endif
    };
}

// Helpers for hand-written IO. Blocking operations run on the thread pool with Run; the continuation
// comes back through RustTask.FromTaskWithCancellationToken (see Task.cs for the thread it runs on).
public static class IoTasks
{
    public static RustTask<T> Await<T>(Func<CancellationToken, Task<T>> action) =>
        RustTask.FromTaskWithCancellationToken(action);

    public static async RustTask<ValueTuple> Await(Func<CancellationToken, Task> action) =>
        await RustTask.FromTaskWithCancellationToken(async ct =>
        {
            await action(ct).ConfigureAwait(false);
            return default(ValueTuple);
        });

    // Runs the blocking operation on the thread pool
    public static RustTask<T> Run<T>(Func<T> action) => Await(ct => Task.Run(action, ct));

    public static RustTask<ValueTuple> Run(Action action) =>
        Run(() =>
        {
            action();
            return default(ValueTuple);
        });
}
