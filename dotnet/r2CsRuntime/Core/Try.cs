#nullable enable
using System.IO;
using VrcGetVpm;

namespace r2CsRuntime;

// A Rust function that returns `Result<T, E>` returns the `T` in C#, and throws the `E`: itself if
// its C# type is an exception (`io::Error` is any exception that IoError.Is), else in RustError<E>.
// `Result` is a value only where it is one in Rust: variables, fields, the values of closures.

// Carries the error of a type that is not an exception in C#
public sealed class RustError<E> : Exception
{
    public E Error { get; }

    public RustError(E error) => Error = error;

    public override string Message => Error?.ToString() ?? "";
}

// The base of the exceptions of the error enums with `r2cs_exception` (VrcGetException)
public class RustException : Exception
{
    public RustException(string message) : base(message)
    {
    }
}

// The errors of a type parameter, which can be an exception or not
public static class RustError
{
    public static Exception Of<E>(E error) => error as Exception ?? new RustError<E>(error);

    public static bool Is<E>(Exception exception) =>
        exception is RustError<E> || exception is E && (typeof(E) != typeof(Exception) || IoError.Is(exception));

    public static E Get<E>(Exception exception) =>
        exception is RustError<E> error ? error.Error : (E)(object)exception;
}

public static class TryHelper
{
    // A match of `Ok(val)` / `Err(err)`: smaller than a switch over the variants
    public static bool Unwrap<T, E>(crt_Core.mod_Result.s_Result<T, E> result, out T val, out E err)
    {
        if (result is crt_Core.mod_Result.s_Result<T, E>.v_Ok ok)
        {
            val = ok.f_0;
            err = default!;
            return true;
        }
        val = default!;
        err = ((crt_Core.mod_Result.s_Result<T, E>.v_Err)result.Value).f_0;
        return false;
    }

    public static bool Unwrap<T>(crt_Core.mod_Option.s_Option<T> option, out T val)
    {
        if (option is crt_Core.mod_Option.s_Option<T>.v_Some some)
        {
            val = some.f_0;
            return true;
        }
        val = default!;
        return false;
    }

    // A `Result` value, returned from (or `?` in) a function that throws
    public static T OrThrow<T, E>(crt_Core.mod_Result.s_Result<T, E> result) =>
        Unwrap(result, out var val, out var err) ? val : throw RustError.Of(err);

    // The panic of `f().unwrap()` of a function that throws
    public static PanicException UnwrapFailed<E, W_E_Debug>(E error)
        where W_E_Debug : struct, crt_Core.mod_Fmt.t_Debug<E> =>
        new($"called `Result::unwrap()` on an `Err` value: {FmtHelper.Debug<E, W_E_Debug>(error)}");

    // A task that throws, used as a future of `Result`
    public static async RustTask<crt_Core.mod_Result.s_Result<T, E>> CatchTask<T, E>(RustTask<T> task)
    {
        try
        {
            return crt_Core.mod_Result.s_Result<T, E>.v_Ok.ctor(await task);
        }
        catch (Exception e) when (RustError.Is<E>(e))
        {
            return crt_Core.mod_Result.s_Result<T, E>.v_Err.ctor(RustError.Get<E>(e));
        }
    }

    // A future of `Result` returned from a function that throws
    public static async RustTask<T> UnwrapTask<T, E>(RustTask<crt_Core.mod_Result.s_Result<T, E>> task) =>
        OrThrow(await task);

    // A function that throws, used as a function that returns `Result`
    public static crt_Core.mod_Result.s_Result<T, E> Catch<T, E>(Func<T> call)
    {
        try
        {
            return crt_Core.mod_Result.s_Result<T, E>.v_Ok.ctor(call());
        }
        catch (Exception e) when (RustError.Is<E>(e))
        {
            return crt_Core.mod_Result.s_Result<T, E>.v_Err.ctor(RustError.Get<E>(e));
        }
    }

    // Statements where C# has only an expression
    public static T Eval<T>(Func<T> body) => body();
}
