using VrcGetVpm;

namespace r2CsRuntime;

public static class Helpers
{
    public static Exception Returns<T>(T value) => new ReturnException<T>(value);
    public static Exception Panic<T>(T value) => new PanicException(value as object);

    /// Runs the lambda expression with ThrowReturns support
    public static T Tr<T>(Func<T> func)
    {
        try
        {
            return func();
        }
        catch (ReturnException<T> e)
        {
            return e.Value;
        }
    }

    public static void Loop(string nama, Action action)
    {
        while (true)
        {
            try
            {
                action();
            }
            catch (BreakException b) when (b.Name == nama)
            {
                break;
            }
            catch (ContinueException b) when (b.Name == nama)
            {
                continue;
            }
        }
    }

    public static T Try<T, R>(VrcGetVpm.crt_Core.mod_Result.s_Result<T, R> result)
    {
        return result switch
        {
            VrcGetVpm.crt_Core.mod_Result.s_Result<T, R>.v_Ok ok => ok.f_0,
            _ => throw new NotImplementedException()
        };
    }
    
    public static T Try<T>(VrcGetVpm.crt_Core.mod_Option.s_Option<T> result)
    {
        return result switch
        {
            VrcGetVpm.crt_Core.mod_Option.s_Option<T>.v_Some ok => ok.f_0,
            _ => throw new NotImplementedException()
        };
    }

    public static RustStr Str(ReadOnlySpan<byte> contents) => new(contents);
    public static crt_Alloc.mod_String.s_String Format(string contents) => (crt_Alloc.mod_String.s_String)(contents);
    public static crt_Alloc.mod_Vec.s_Vec<T> NewVec<T>(params T[] contents) => new crt_Alloc.mod_Vec.s_Vec<T>(contents);
}

public sealed class ReturnException<T> : Exception
{
    public T Value { get; }

    public ReturnException(T value)
    {
        Value = value;
    }
}

internal class BreakException : Exception
{
    public readonly string Name;
    public BreakException(string name) => Name = name;
}

internal class ContinueException : Exception
{
    public readonly string Name;
    public ContinueException(string name) => Name = name;
}

/// Runtime part of `assert!(cond, "fmt", ...)`. The message is only built when the assertion fails.
public static class Asserts
{
    public static void assert<T>(bool cond, Func<T> msg)
    {
        if (!cond) throw new PanicException(msg());
    }
}

public class PanicException : Exception
{
    public object? Value { get; }
    public PanicException(object? value) : base(value?.ToString())
    {
        Value = value;
    }
}
