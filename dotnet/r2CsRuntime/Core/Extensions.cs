#nullable enable
using System;

namespace VrcGetVpm;

public static partial class RustExt
{
    public static bool m_IsEmpty<T>(this T[] self) => self.Length == 0;
    public static bool m_IsEmpty(this string self) => self.Length == 0;

    public static crt_Core.mod_Cmp.s_Ordering m_Cmp<C>(this C self, C other) where C : IComparable<C> =>
        self.CompareTo(other) switch
        {
            < 0 => crt_Core.mod_Cmp.s_Ordering.v_Less.instance,
            0 => crt_Core.mod_Cmp.s_Ordering.v_Equal.instance,
            > 0 => crt_Core.mod_Cmp.s_Ordering.v_Greater.instance,
        };

}

public static class OptionExt
{
    extension<T>(crt_Core.mod_Option.s_Option<T> self)
    where T : struct
    {
        public crt_Core.mod_Option.s_Option<T> m_Copied() => self;
    }
}
