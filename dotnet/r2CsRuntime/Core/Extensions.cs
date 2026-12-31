#nullable enable
using System;

namespace VrcGetVpm;

public static partial class RustExt
{
    public static bool m_IsEmpty<T>(this T[] self) => self.Length == 0;

    public static int m_Cmp<C>(this C self, C other) where C : IComparable<C> =>
        self.CompareTo(other) switch
        {
            < 0 => -1,
            0 => 0,
            > 0 => 1,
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
