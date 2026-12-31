#nullable enable
using r2CsRuntime;

namespace r2CsRuntime
{
    // The witness of the comparison traits of the integers, `bool` and `char` (and the references
    // to them): C# compares them in the order of Rust.
    public struct ComparableWitness<T> : VrcGetVpm.crt_Core.mod_Cmp.t_Ord<T>, VrcGetVpm.crt_Core.mod_Cmp.t_Eq<T>,
        VrcGetVpm.crt_Core.mod_Cmp.t_PartialOrd<T, T>, VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T>
        where T : System.IComparable<T>
    {
        public bool m_Eq(T self, T other) => self.CompareTo(other) == 0;
        public bool m_Ne(T self, T other) => self.CompareTo(other) != 0;
        public void m_AssertReceiverIsTotalEq(T self) { }
        public VrcGetVpm.crt_Core.mod_Option.s_Option<int> m_PartialCmp(T self, T other) =>
            VrcGetVpm.crt_Core.mod_Option.s_Option<int>.Some(m_Cmp(self, other));
        public bool m_Lt(T self, T other) => self.CompareTo(other) < 0;
        public bool m_Le(T self, T other) => self.CompareTo(other) <= 0;
        public bool m_Gt(T self, T other) => self.CompareTo(other) > 0;
        public bool m_Ge(T self, T other) => self.CompareTo(other) >= 0;
        public int m_Cmp(T self, T other) => System.Math.Sign(self.CompareTo(other));
        public T m_Max(T self, T other) => other.CompareTo(self) < 0 ? self : other;
        public T m_Min(T self, T other) => other.CompareTo(self) < 0 ? other : self;
        public T m_Clamp(T self, T min, T max) =>
            min.CompareTo(max) > 0 ? throw new PanicException("assertion failed: min.le(&max)")
            : self.CompareTo(min) < 0 ? min : self.CompareTo(max) > 0 ? max : self;
    }

    // The witness of the order of a type that compares itself. `PartialEq` is the one of its impl.
    public struct ComparableOrdWitness<T, W_T_PartialEq> : VrcGetVpm.crt_Core.mod_Cmp.t_Ord<T>,
        VrcGetVpm.crt_Core.mod_Cmp.t_Eq<T>, VrcGetVpm.crt_Core.mod_Cmp.t_PartialOrd<T, T>,
        VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T>
        where T : System.IComparable<T>
        where W_T_PartialEq : struct, VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T>
    {
        public bool m_Eq(T self, T other) => default(W_T_PartialEq).m_Eq(self, other);
        public bool m_Ne(T self, T other) => default(W_T_PartialEq).m_Ne(self, other);
        public void m_AssertReceiverIsTotalEq(T self) { }
        public VrcGetVpm.crt_Core.mod_Option.s_Option<int> m_PartialCmp(T self, T other) =>
            VrcGetVpm.crt_Core.mod_Option.s_Option<int>.Some(self.CompareTo(other));
        public bool m_Lt(T self, T other) => self.CompareTo(other) < 0;
        public bool m_Le(T self, T other) => self.CompareTo(other) <= 0;
        public bool m_Gt(T self, T other) => self.CompareTo(other) > 0;
        public bool m_Ge(T self, T other) => self.CompareTo(other) >= 0;
        public int m_Cmp(T self, T other) => self.CompareTo(other);
        public T m_Max(T self, T other) => other.CompareTo(self) < 0 ? self : other;
        public T m_Min(T self, T other) => other.CompareTo(self) < 0 ? other : self;
        public T m_Clamp(T self, T min, T max) =>
            min.CompareTo(max) > 0 ? throw new PanicException("assertion failed: min.le(&max)")
            : self.CompareTo(min) < 0 ? min : self.CompareTo(max) > 0 ? max : self;
    }
}

namespace VrcGetVpm
{

// The witnesses of std's impls of the comparison traits that cannot be written in exstd, in the
// modules of the impls in std (see `--dump-impls core::cmp::PartialEq` of the transpiler), and the
// native functions of exstd's impls.

public static partial class crt_Core
{
    public static partial class mod_Str
    {
        public static partial class mod_Traits
        {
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

        // a witness of a trait with supertraits proves them too (see witness.rs)
        public struct Impl_Core_Cmp_Eq_for_Box_T<P_T, W_T_Eq> : crt_Core.mod_Cmp.t_Eq<P_T>
            where W_T_Eq : struct, crt_Core.mod_Cmp.t_Eq<P_T>, crt_Core.mod_Cmp.t_PartialEq<P_T, P_T>
        {
            public void m_AssertReceiverIsTotalEq(P_T self) { }
        }

        public struct Impl_Core_Cmp_PartialOrd_for_Box_T<P_T, W_T_PartialOrd> : crt_Core.mod_Cmp.t_PartialOrd<P_T, P_T>
            where W_T_PartialOrd : struct, crt_Core.mod_Cmp.t_PartialOrd<P_T, P_T>, crt_Core.mod_Cmp.t_PartialEq<P_T, P_T>
        {
            public crt_Core.mod_Option.s_Option<int> m_PartialCmp(P_T self, P_T other) =>
                default(W_T_PartialOrd).m_PartialCmp(self, other);
            public bool m_Lt(P_T self, P_T other) => default(W_T_PartialOrd).m_Lt(self, other);
            public bool m_Le(P_T self, P_T other) => default(W_T_PartialOrd).m_Le(self, other);
            public bool m_Gt(P_T self, P_T other) => default(W_T_PartialOrd).m_Gt(self, other);
            public bool m_Ge(P_T self, P_T other) => default(W_T_PartialOrd).m_Ge(self, other);
        }

        public struct Impl_Core_Cmp_Ord_for_Box_T<P_T, W_T_Ord> : crt_Core.mod_Cmp.t_Ord<P_T>
            where W_T_Ord : struct, crt_Core.mod_Cmp.t_Ord<P_T>, crt_Core.mod_Cmp.t_Eq<P_T>, crt_Core.mod_Cmp.t_PartialOrd<P_T, P_T>, crt_Core.mod_Cmp.t_PartialEq<P_T, P_T>
        {
            public int m_Cmp(P_T self, P_T other) => default(W_T_Ord).m_Cmp(self, other);
            public P_T m_Max(P_T self, P_T other) => default(W_T_Ord).m_Max(self, other);
            public P_T m_Min(P_T self, P_T other) => default(W_T_Ord).m_Min(self, other);
            public P_T m_Clamp(P_T self, P_T min, P_T max) => default(W_T_Ord).m_Clamp(self, min, max);
        }
    }
}
}
