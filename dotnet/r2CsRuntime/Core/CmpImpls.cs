#nullable enable
using r2CsRuntime;

namespace VrcGetVpm;

// The witnesses of std's impls of the comparison traits that cannot be written in exstd, in the
// modules of the impls in std (see `--dump-impls core::cmp::PartialEq` of the transpiler), and the
// native functions of exstd's impls.

public static partial class crt_Core
{
    public static partial class mod_Str
    {
        public static partial class mod_Traits
        {
            public static partial bool m_StrEq(RustStr a, RustStr b) => a == b;
            public static partial int m_StrCmp(RustStr a, RustStr b) => ByteSlice.Compare(a.Inner, b.Inner);
        }
    }

    public static partial class mod_Cmp
    {
        public static partial class mod_Impls
        {
            public static partial int m_BoolCmp(bool a, bool b) => a.CompareTo(b);
            public static partial int m_CharCmp(Rune a, Rune b) => a.Value.CompareTo(b.Value);
            public static partial int m_I128Cmp(I128 a, I128 b) => a.Value.CompareTo(b.Value);
            public static partial int m_U128Cmp(U128 a, U128 b) => a.Value.CompareTo(b.Value);
        }
    }

    public static partial class mod_Num
    {
        public static partial class mod_Nonzero
        {
            // `impl<T: ZeroablePrimitive + PartialEq> PartialEq for NonZero<T>`: compares the values,
            // which only the inner type of u8 has for now
            public struct Impl_Core_Cmp_PartialEq_for_NonZero_T<P_T, A_T_NonZeroInner, W_T_PartialEq, W_A_T_NonZeroInner_Clone>
                : crt_Core.mod_Cmp.t_PartialEq<s_NonZero<P_T, A_T_NonZeroInner>, s_NonZero<P_T, A_T_NonZeroInner>>
            {
                public bool m_Eq(s_NonZero<P_T, A_T_NonZeroInner> self, s_NonZero<P_T, A_T_NonZeroInner> other) =>
                    (self.inner, other.inner) is (mod_NicheTypes.s_NonZeroU8Inner a, mod_NicheTypes.s_NonZeroU8Inner b)
                        ? a.inner == b.inner
                        : throw new System.NotSupportedException($"PartialEq for NonZero<{typeof(P_T)}>");
                public bool m_Ne(s_NonZero<P_T, A_T_NonZeroInner> self, s_NonZero<P_T, A_T_NonZeroInner> other) => !m_Eq(self, other);
            }
        }
    }
}

public static partial class crt_Alloc
{
    public static partial class mod_Boxed
    {
        // `Box<T>` is `T` in C#
        public struct Impl_Core_Cmp_PartialEq_for_Box_T<P_T, W_T_PartialEq> : crt_Core.mod_Cmp.t_PartialEq<P_T, P_T>
            where W_T_PartialEq : struct, crt_Core.mod_Cmp.t_PartialEq<P_T, P_T>
        {
            public bool m_Eq(P_T self, P_T other) => default(W_T_PartialEq).m_Eq(self, other);
            public bool m_Ne(P_T self, P_T other) => default(W_T_PartialEq).m_Ne(self, other);
        }

        public struct Impl_Core_Cmp_Eq_for_Box_T<P_T, W_T_Eq, W_T_PartialEq> : crt_Core.mod_Cmp.t_Eq<P_T>
            where W_T_Eq : struct, crt_Core.mod_Cmp.t_Eq<P_T>
            where W_T_PartialEq : struct, crt_Core.mod_Cmp.t_PartialEq<P_T, P_T>
        {
            public void m_AssertReceiverIsTotalEq(P_T self) { }
        }

        public struct Impl_Core_Cmp_PartialOrd_for_Box_T<P_T, W_T_PartialOrd, W_T_PartialEq> : crt_Core.mod_Cmp.t_PartialOrd<P_T, P_T>
            where W_T_PartialOrd : struct, crt_Core.mod_Cmp.t_PartialOrd<P_T, P_T>
            where W_T_PartialEq : struct, crt_Core.mod_Cmp.t_PartialEq<P_T, P_T>
        {
            public crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(P_T self, P_T other) =>
                default(W_T_PartialOrd).m_PartialCmp(self, other);
            public bool m_Lt(P_T self, P_T other) => default(W_T_PartialOrd).m_Lt(self, other);
            public bool m_Le(P_T self, P_T other) => default(W_T_PartialOrd).m_Le(self, other);
            public bool m_Gt(P_T self, P_T other) => default(W_T_PartialOrd).m_Gt(self, other);
            public bool m_Ge(P_T self, P_T other) => default(W_T_PartialOrd).m_Ge(self, other);
        }

        public struct Impl_Core_Cmp_Ord_for_Box_T<P_T, W_T_Ord, W_T_Eq, W_T_PartialEq, W_T_PartialOrd> : crt_Core.mod_Cmp.t_Ord<P_T>
            where W_T_Ord : struct, crt_Core.mod_Cmp.t_Ord<P_T>
            where W_T_Eq : struct, crt_Core.mod_Cmp.t_Eq<P_T>
            where W_T_PartialEq : struct, crt_Core.mod_Cmp.t_PartialEq<P_T, P_T>
            where W_T_PartialOrd : struct, crt_Core.mod_Cmp.t_PartialOrd<P_T, P_T>
        {
            public crt_Core.mod_Cmp.s_Ordering m_Cmp(P_T self, P_T other) => default(W_T_Ord).m_Cmp(self, other);
            public P_T m_Max(P_T self, P_T other) => default(W_T_Ord).m_Max(self, other);
            public P_T m_Min(P_T self, P_T other) => default(W_T_Ord).m_Min(self, other);
            public P_T m_Clamp(P_T self, P_T min, P_T max) => default(W_T_Ord).m_Clamp(self, min, max);
        }
    }
}
