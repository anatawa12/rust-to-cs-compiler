#nullable enable
using r2CsRuntime;

namespace VrcGetVpm;

// `OrderedFloat` of ordered-float, and the items of num-traits that its impls name, hand-written
// for serde-value: both crates have unsafe code. NaN equals NaN and is greater than the other
// values, and `-0.0` equals `0.0`. The values are compared as `double` (which keeps the order of
// `float`).

public static partial class crt_OrderedFloat
{
    public partial class s_OrderedFloat<P_T>
    {
        public required P_T f_0;

        public static s_OrderedFloat<P_T> ctor(P_T f_0) => new s_OrderedFloat<P_T> { f_0 = f_0 };

        internal double AsDouble => System.Convert.ToDouble((object)f_0!);
    }

    internal static bool Eq(double a, double b) => double.IsNaN(a) ? double.IsNaN(b) : a == b;

    internal static crt_Core.mod_Cmp.s_Ordering Cmp(double a, double b)
    {
        if (double.IsNaN(a)) return double.IsNaN(b) ? crt_Core.mod_Cmp.s_Ordering.v_Equal.instance : crt_Core.mod_Cmp.s_Ordering.v_Greater.instance;
        if (double.IsNaN(b)) return crt_Core.mod_Cmp.s_Ordering.v_Less.instance;
        return a < b ? crt_Core.mod_Cmp.s_Ordering.v_Less.instance
            : a > b ? crt_Core.mod_Cmp.s_Ordering.v_Greater.instance
            : crt_Core.mod_Cmp.s_Ordering.v_Equal.instance;
    }

    // the same for the equal values (the values themselves differ from ordered-float's)
    internal static ulong HashBits(double v) =>
        double.IsNaN(v) ? 0x7ff8_0000_0000_0000UL : v == 0.0 ? 0UL : (ulong)System.BitConverter.DoubleToInt64Bits(v);

    // the impls with `T: Float` (the witnesses of the bounds are not used)
    public struct Impl_Core_Cmp_PartialEq_for_OrderedFloat_T<P_T, A_T_FromStrRadixErr, W_T_Float>
        : crt_Core.mod_Cmp.t_PartialEq<s_OrderedFloat<P_T>, s_OrderedFloat<P_T>>
    {
        public bool m_Eq(s_OrderedFloat<P_T> self, s_OrderedFloat<P_T> other) => Eq(self.AsDouble, other.AsDouble);
        public bool m_Ne(s_OrderedFloat<P_T> self, s_OrderedFloat<P_T> other) => !m_Eq(self, other);
    }

    public struct Impl_Core_Cmp_Ord_for_OrderedFloat_T<P_T, A_T_FromStrRadixErr, W_T_Float>
        : crt_Core.mod_Cmp.t_Ord<s_OrderedFloat<P_T>>
    {
        public crt_Core.mod_Cmp.s_Ordering m_Cmp(s_OrderedFloat<P_T> self, s_OrderedFloat<P_T> other) => Cmp(self.AsDouble, other.AsDouble);
        public s_OrderedFloat<P_T> m_Max(s_OrderedFloat<P_T> self, s_OrderedFloat<P_T> other) =>
            m_Cmp(self, other).Value is crt_Core.mod_Cmp.s_Ordering.v_Greater ? self : other;
        public s_OrderedFloat<P_T> m_Min(s_OrderedFloat<P_T> self, s_OrderedFloat<P_T> other) =>
            m_Cmp(self, other).Value is crt_Core.mod_Cmp.s_Ordering.v_Greater ? other : self;
        public s_OrderedFloat<P_T> m_Clamp(s_OrderedFloat<P_T> self, s_OrderedFloat<P_T> min, s_OrderedFloat<P_T> max) =>
            m_Cmp(self, min).Value is crt_Core.mod_Cmp.s_Ordering.v_Less ? min
            : m_Cmp(self, max).Value is crt_Core.mod_Cmp.s_Ordering.v_Greater ? max
            : self;
    }

    public struct Impl_Core_Hash_Hash_for_OrderedFloat_T<P_T, A_T_FromStrRadixErr, W_T_Float>
        : crt_Core.mod_Hash.t_Hash<s_OrderedFloat<P_T>>
    {
        public void m_Hash<P_H, W_H_Hasher>(s_OrderedFloat<P_T> self, P_H state)
            where W_H_Hasher : struct, crt_Core.mod_Hash.t_Hasher<P_H>
            => default(W_H_Hasher).m_WriteU64(state, HashBits(self.AsDouble));

#if R2CS_CS_LISTS
        public void m_HashSlice<P_H, W_H_Hasher>(IReadOnlyList<s_OrderedFloat<P_T>> data, P_H state)
#else
        public void m_HashSlice<P_H, W_H_Hasher>(Slice<s_OrderedFloat<P_T>> data, P_H state)
#endif
            where W_H_Hasher : struct, crt_Core.mod_Hash.t_Hasher<P_H>
        {
            foreach (var value in data) m_Hash<P_H, W_H_Hasher>(value, state);
        }
    }
}

// the items of num-traits in the type arguments of the impls above
public static partial class crt_NumTraits
{
    public partial class s_ParseFloatError { }

    public struct Impl_NumTraits_Num_for_f32 { }
    public struct Impl_NumTraits_Num_for_f64 { }

    public static partial class mod_Float
    {
        // the bundle of `Float: Num + NumCast + PartialOrd + ..` (see witness.rs), with the
        // associated types of `Num` and of the operators
        public struct w_Float<P_Self, A_FromStrRadixErr, A_1, A_2, A_3, A_4, A_5, A_6, W_1, W_2, W_3, W_4, W_5, W_6, W_7, W_8> { }

        public struct Impl_NumTraits_Float_Float_for_f32 { }
        public struct Impl_NumTraits_Float_Float_for_f64 { }
    }

    public static partial class mod_Identities
    {
        public struct Impl_NumTraits_Identities_Zero_for_f32 { }
        public struct Impl_NumTraits_Identities_Zero_for_f64 { }
        public struct Impl_NumTraits_Identities_One_for_f32 { }
        public struct Impl_NumTraits_Identities_One_for_f64 { }
    }

    public static partial class mod_Cast
    {
        public struct Impl_NumTraits_Cast_NumCast_for_f32 { }
        public struct Impl_NumTraits_Cast_NumCast_for_f64 { }
        public struct Impl_NumTraits_Cast_ToPrimitive_for_f32 { }
        public struct Impl_NumTraits_Cast_ToPrimitive_for_f64 { }
    }
}
