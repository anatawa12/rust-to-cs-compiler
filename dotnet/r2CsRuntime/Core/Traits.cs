#nullable enable
using System;
using System.Collections.Generic;
using r2CsRuntime;

namespace VrcGetVpm;

/// `Clone`, `PartialEq`, `Ord` and `PartialOrd` for builtin types, same as core's impls.
/// The transpiler does not emit impls for builtin types, so they are written here.
public static class BuiltinTraitsExt
{
    public static bool m_Clone(this bool self) => self;
    public static byte m_Clone(this byte self) => self;
    public static ushort m_Clone(this ushort self) => self;
    public static uint m_Clone(this uint self) => self;
    public static ulong m_Clone(this ulong self) => self;
#if !R2CS_INT_SIZES
    public static usize m_Clone(this usize self) => self;
#endif
    public static sbyte m_Clone(this sbyte self) => self;
    public static short m_Clone(this short self) => self;
    public static int m_Clone(this int self) => self;
    public static long m_Clone(this long self) => self;
#if !R2CS_INT_SIZES
    public static isize m_Clone(this isize self) => self;
#endif
    public static float m_Clone(this float self) => self;
    public static double m_Clone(this double self) => self;
    public static Rune m_Clone(this Rune self) => self;
    public static bool m_Eq(this bool self, bool other) => self == other;
    public static bool m_Eq(this byte self, byte other) => self == other;
    public static bool m_Eq(this ushort self, ushort other) => self == other;
    public static bool m_Eq(this uint self, uint other) => self == other;
    public static bool m_Eq(this ulong self, ulong other) => self == other;
#if !R2CS_INT_SIZES
    public static bool m_Eq(this usize self, usize other) => self == other;
#endif
    public static bool m_Eq(this sbyte self, sbyte other) => self == other;
    public static bool m_Eq(this short self, short other) => self == other;
    public static bool m_Eq(this int self, int other) => self == other;
    public static bool m_Eq(this long self, long other) => self == other;
#if !R2CS_INT_SIZES
    public static bool m_Eq(this isize self, isize other) => self == other;
#endif
    public static bool m_Eq(this Rune self, Rune other) => self.Equals(other);
    public static int m_Cmp(this bool self, bool other) => Math.Sign(self.CompareTo(other));
    public static int m_Cmp(this byte self, byte other) => self < other ? -1 : self > other ? 1 : 0;
    public static int m_Cmp(this ushort self, ushort other) => self < other ? -1 : self > other ? 1 : 0;
    public static int m_Cmp(this uint self, uint other) => self < other ? -1 : self > other ? 1 : 0;
    public static int m_Cmp(this ulong self, ulong other) => self < other ? -1 : self > other ? 1 : 0;
#if !R2CS_INT_SIZES
    public static int m_Cmp(this usize self, usize other) => self < other ? -1 : self > other ? 1 : 0;
#endif
    public static int m_Cmp(this sbyte self, sbyte other) => self < other ? -1 : self > other ? 1 : 0;
    public static int m_Cmp(this short self, short other) => self < other ? -1 : self > other ? 1 : 0;
    public static int m_Cmp(this int self, int other) => self < other ? -1 : self > other ? 1 : 0;
    public static int m_Cmp(this long self, long other) => self < other ? -1 : self > other ? 1 : 0;
#if !R2CS_INT_SIZES
    public static int m_Cmp(this isize self, isize other) => self < other ? -1 : self > other ? 1 : 0;
#endif
    public static int m_Cmp(this Rune self, Rune other) => Math.Sign(self.Value.CompareTo(other.Value));
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this bool self, bool other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this byte self, byte other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this ushort self, ushort other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this uint self, uint other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this ulong self, ulong other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
#if !R2CS_INT_SIZES
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this usize self, usize other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
#endif
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this sbyte self, sbyte other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this short self, short other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this int self, int other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this long self, long other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
#if !R2CS_INT_SIZES
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this isize self, isize other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
#endif
    public static crt_Core.mod_Option.s_Option<int> m_PartialCmp(this Rune self, Rune other) => crt_Core.mod_Option.s_Option<int>.Some(self.m_Cmp(other));
}



/// `Display` for builtin types that are formatted through a `Formatter` (e.g. `value.fmt(f)` in a Display impl).
/// `format!` arguments are interpolated directly and do not come here.
public static class BuiltinDisplayExt
{
    public static void DisplayFmt(this ulong self, System.Text.StringBuilder f) =>
        f.m_WriteStr(self.ToString(System.Globalization.CultureInfo.InvariantCulture));
}
