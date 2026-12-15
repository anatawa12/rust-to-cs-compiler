#nullable enable
using System;

namespace VrcGetVpm;

public static partial class RustExt
{
    public static bool m_IsEmpty<T>(this T[] self) => self.Length == 0;
    public static bool m_IsEmpty(this string self) => self.Length == 0;

    public static crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E> m_Transpose<T, E>(
        this crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>> self) => self switch
    {
        crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>.v_None => crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Ok.ctor(crt_Core.mod_Option.s_Option<T>.v_None.instance),
        crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>.v_Some { f_0: crt_Core.mod_Result.s_Result<T, E>.v_Ok { f_0: var value } } => crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Ok.ctor(crt_Core.mod_Option.s_Option<T>.v_Some.ctor(value)),
        crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>.v_Some { f_0: crt_Core.mod_Result.s_Result<T, E>.v_Err { f_0: var error } } => crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Err.ctor(error),
    };

    public static crt_Core.mod_Cmp.s_Ordering m_Cmp<C>(this C self, C other) where C : IComparable<C> =>
        self.CompareTo(other) switch
        {
            < 0 => crt_Core.mod_Cmp.s_Ordering.v_Less.instance,
            0 => crt_Core.mod_Cmp.s_Ordering.v_Equal.instance,
            > 0 => crt_Core.mod_Cmp.s_Ordering.v_Greater.instance,
        };

    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this nuint self, nuint other) =>
        0 switch
        {
            _ when self < other => crt_Core.mod_Cmp.s_Ordering.v_Less.instance,
            _ when self > other => crt_Core.mod_Cmp.s_Ordering.v_Greater.instance,
            _ => crt_Core.mod_Cmp.s_Ordering.v_Equal.instance,
        };

    public static nuint m_SaturatingSub(this nuint self, nuint other) => self < other ? 0 : self - other;
}

public static partial class ResultExt
{
    extension<T, E>(crt_Core.mod_Result.s_Result<crt_Core.mod_Result.s_Result<T, E>, E> self)
    {
        public crt_Core.mod_Result.s_Result<T, E> m_Flatten() => self switch
        {
            crt_Core.mod_Result.s_Result<crt_Core.mod_Result.s_Result<T, E>, E>.v_Ok { f_0: var value } => value,
            crt_Core.mod_Result.s_Result<crt_Core.mod_Result.s_Result<T, E>, E>.v_Err { f_0: var err } => crt_Core.mod_Result.s_Result<T, E>.v_Err.ctor(err),
        };
    }
}

public static class OptionExt
{
    extension<T>(crt_Core.mod_Option.s_Option<T> self)
    where T : struct
    {
        public crt_Core.mod_Option.s_Option<T> m_Copied() => self;
    }
    

    extension<T>(crt_Core.mod_Option.s_Option<crt_Core.mod_Option.s_Option<T>> self)
    {
        public crt_Core.mod_Option.s_Option<T> m_Flatten() => self switch
        {
            crt_Core.mod_Option.s_Option<crt_Core.mod_Option.s_Option<T>>.v_Some { f_0: var value } => value,
            crt_Core.mod_Option.s_Option<crt_Core.mod_Option.s_Option<T>>.v_None => crt_Core.mod_Option.s_Option<T>.v_None.instance,
        };
    }
}


public static class StructExt
{
    extension<T>(T self) where T : struct
    {
        public static T m_Default() => default(T);
    }
}

