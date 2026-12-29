#nullable enable
using VrcGetVpm;

namespace r2CsRuntime;

// `expr?` (and a match of the same shape) is `if (TryHelper.Unwrap(expr, out var val, out var err)) { .. } else { .. }`:
// smaller than a switch over the variants, which is the bulk of the lowering of `?`
public static class TryHelper
{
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

    // the call of C# code that throws, as a `Result`
    public static crt_Core.mod_Result.s_Result<T, E> Catch<T, E>(Func<T> call) where E : Exception
    {
        try
        {
            return crt_Core.mod_Result.s_Result<T, E>.v_Ok.ctor(call());
        }
        catch (E e)
        {
            return crt_Core.mod_Result.s_Result<T, E>.v_Err.ctor(e);
        }
    }
}
