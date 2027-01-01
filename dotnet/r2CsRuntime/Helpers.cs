using VrcGetVpm;

namespace r2CsRuntime;

public static class Helpers
{
    public static Exception Returns<T>(T value) => new ReturnException<T>(value);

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

    /// The string of the UTF-8, with U+FFFD for the invalid sequences
#if R2CS_CS_LISTS
    public static string Utf8(IReadOnlyList<byte> bytes)
#else
    public static string Utf8(Slice<byte> bytes)
#endif
    {
        var (array, offset, length) = bytes.AsArrayWithOffsets();
        return System.Text.Encoding.UTF8.GetString(array, offset, length);
    }

#if R2CS_CS_LISTS
    public static IReadOnlyList<T> AsList<T>(IReadOnlyList<T> value) => value;

#endif
    /// The string of the first `length` bytes
#if R2CS_CS_LISTS
    public static string Utf8(IReadOnlyList<byte> bytes, usize length)
#else
    public static string Utf8(Slice<byte> bytes, usize length)
#endif
    {
        var (array, offset, _) = bytes.AsArrayWithOffsets();
        return System.Text.Encoding.UTF8.GetString(array, offset, (int)length);
    }

    /// Copies `source` into `destination` at `at`
#if R2CS_CS_LISTS
    public static void CopyAt(IReadOnlyList<byte> destination, usize at, IReadOnlyList<byte> source)
#else
    public static void CopyAt(Slice<byte> destination, usize at, Slice<byte> source)
#endif
    {
        var (array, offset, length) = source.AsArrayWithOffsets();
#if R2CS_CS_LISTS
        var (into, start) = ((byte[])destination, 0);
#else
        var (into, start, _) = destination.AsArrayWithOffsets();
#endif
        Array.Copy(array, offset, into, start + (int)at, length);
    }

    /// `collect::<String>()` of strings or chars
    public static string Concat<T>(IEnumerator<T> parts)
    {
        var builder = new System.Text.StringBuilder();
        while (parts.MoveNext()) builder.Append(parts.Current);
        return builder.ToString();
    }

#if R2CS_CS_LISTS
    public static List<T> NewVec<T>(params T[] contents) => new List<T>(contents);
#else
    public static crt_Alloc.mod_Vec.s_Vec<T> NewVec<T>(params T[] contents) => new crt_Alloc.mod_Vec.s_Vec<T>(contents);
#endif

    // `[value; len]`: the value is `Copy` or a const
    public static T[] RepeatArray<T>(T value, usize len)
    {
        var array = new T[len];
        for (var i = 0; i < array.Length; i++) array[i] = value;
        return array;
    }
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
