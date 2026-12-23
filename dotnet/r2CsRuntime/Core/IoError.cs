using System.IO;
using r2CsRuntime;

namespace VrcGetVpm
{
    public static partial class crt_Core
    {
        public static partial class mod_Io
        {
            public static partial class mod_Error
            {
                public partial class s_Error
                {
                    public static s_Error New(s_ErrorKind kind, string message) =>
                        new s_Error { f_kind = kind, f_message = (crt_Alloc.mod_String.s_String)message };

                    // Only the kinds vrc-get-vpm looks at are told apart. AlreadyExists cannot be told
                    // from the exception type, so the operations that can fail with it check for it.
                    public static s_Error FromException(Exception exception) => exception switch
                    {
                        IoErrorException e => e.Error,
                        FileNotFoundException or DirectoryNotFoundException => New(s_ErrorKind.v_NotFound.instance, exception.Message),
                        UnauthorizedAccessException => New(s_ErrorKind.v_PermissionDenied.instance, exception.Message),
                        // broken zip or compressed data
                        InvalidDataException => New(s_ErrorKind.v_InvalidData.instance, exception.Message),
                        PathTooLongException or ArgumentException or NotSupportedException => New(s_ErrorKind.v_InvalidInput.instance, exception.Message),
                        _ => New(s_ErrorKind.v_Other.instance, exception.Message),
                    };

                    public static bool IsIoException(Exception exception) => exception is IoErrorException
                        or IOException or UnauthorizedAccessException or InvalidDataException or ArgumentException or NotSupportedException;
                }
            }
        }
    }
}

namespace r2CsRuntime
{
    using VrcGetVpm;
    using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
    using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;

    // Carries an io::Error through C# code until IoTasks.Catch turns it back into Err
    public class IoErrorException : Exception
    {
        public s_Error Error { get; }

        public IoErrorException(s_Error error) : base(error.f_message.ToString()) => Error = error;
        public IoErrorException(s_ErrorKind kind, string message) : this(s_Error.New(kind, message)) { }
    }

    // Helpers for hand-written IO that returns `io::Result<T>`.
    //
    // The .NET IO APIs report errors by exceptions. Write the operation as code that throws, and
    // wrap it with Catch to return Err(io::Error) instead.
    // Blocking operations run on the thread pool with Run; the continuation comes back through
    // RustTask.FromTaskWithCancellationToken (see Task.cs for the thread it runs on).
    public static class IoTasks
    {
        public static async RustTask<crt_Core.mod_Result.s_Result<T, s_Error>> Catch<T>(Func<RustTask<T>> body)
        {
            try
            {
                return crt_Core.mod_Result.s_Result<T, s_Error>.v_Ok.ctor(await body());
            }
            catch (Exception e) when (s_Error.IsIoException(e))
            {
                return crt_Core.mod_Result.s_Result<T, s_Error>.v_Err.ctor(s_Error.FromException(e));
            }
        }

        // Awaits the .NET task (Await) and returns Err for its IO exceptions
        public static RustTask<crt_Core.mod_Result.s_Result<T, s_Error>> Catch<T>(Func<CancellationToken, Task<T>> action) =>
            Catch(() => Await(action));

        public static RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> Catch(Func<CancellationToken, Task> action) =>
            Catch(() => Await(action));

        public static RustTask<T> Await<T>(Func<CancellationToken, Task<T>> action) =>
            RustTask.FromTaskWithCancellationToken(action);

        public static async RustTask<ValueTuple> Await(Func<CancellationToken, Task> action) =>
            await RustTask.FromTaskWithCancellationToken(async ct =>
            {
                await action(ct).ConfigureAwait(false);
                return default(ValueTuple);
            });

        // Runs the blocking operation on the thread pool
        public static RustTask<crt_Core.mod_Result.s_Result<T, s_Error>> Run<T>(Func<T> action) =>
            Catch(ct => Task.Run(action, ct));

        public static RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> Run(Action action) =>
            Run(() =>
            {
                action();
                return default(ValueTuple);
            });

        // Runs the operation here (for the blocking ones of std)
        public static crt_Core.mod_Result.s_Result<T, s_Error> Try<T>(Func<T> action)
        {
            try
            {
                return crt_Core.mod_Result.s_Result<T, s_Error>.v_Ok.ctor(action());
            }
            catch (Exception e) when (s_Error.IsIoException(e))
            {
                return crt_Core.mod_Result.s_Result<T, s_Error>.v_Err.ctor(s_Error.FromException(e));
            }
        }

        public static crt_Core.mod_Result.s_Result<ValueTuple, s_Error> Try(Action action) =>
            Try(() =>
            {
                action();
                return default(ValueTuple);
            });

        // `?` for io::Result in hand-written code: the error goes to the enclosing Catch
        public static T Unwrap<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) => result.Value switch
        {
            crt_Core.mod_Result.s_Result<T, s_Error>.v_Ok ok => ok.f_0,
            crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err => throw new IoErrorException(err.f_0),
            _ => throw new InvalidOperationException(),
        };
    }
}
