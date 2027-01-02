#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Core
{
    public static partial class mod_Convert
    {
        public static partial class mod_Num
        {
            public static partial bool m_I128InRange(I128 l__value_0, I128 l__min_0, I128 l__max_0) =>
                l__value_0.Value >= l__min_0.Value && l__value_0.Value <= l__max_0.Value;

            public static partial bool m_U128AtMost(U128 l__value_0, U128 l__max_0) =>
                l__value_0.Value <= l__max_0.Value;
        }
    }

    public static partial class mod_Num
    {
        // an optional sign followed by one or more ASCII digits, in the range of the type
        private static System.Numerics.BigInteger? ParseWide(string text, bool signed, System.Numerics.BigInteger min, System.Numerics.BigInteger max)
        {
            var i = 0;
            var negative = false;
            if (i < text.Length && (text[i] == '+' || (signed && text[i] == '-')))
            {
                negative = text[i] == '-';
                i++;
            }
            if (i == text.Length) return null;
            var value = System.Numerics.BigInteger.Zero;
            for (; i < text.Length; i++)
            {
                if (text[i] < '0' || text[i] > '9') return null;
                value = value * 10 + (text[i] - '0');
            }
            if (negative) value = -value;
            return value < min || value > max ? null : value;
        }

        public static partial crt_Core.mod_Option.s_Option<I128> m_ParseI128(string l__src_0) =>
            ParseWide(l__src_0, true, I128.Min, I128.Max) is { } value
                ? crt_Core.mod_Option.s_Option<I128>.Some(new I128(value))
                : crt_Core.mod_Option.s_Option<I128>.None;

        public static partial crt_Core.mod_Option.s_Option<U128> m_ParseU128(string l__src_0) =>
            ParseWide(l__src_0, false, System.Numerics.BigInteger.Zero, U128.Max) is { } value
                ? crt_Core.mod_Option.s_Option<U128>.Some(new U128(value))
                : crt_Core.mod_Option.s_Option<U128>.None;

        // `s.parse::<u8>().ok()` and the others, without the exception of the error (the transpiler
        // calls these)
        public static crt_Core.mod_Option.s_Option<byte> m_OkParseU8(string source) =>
            m_ParseUnsigned(source, byte.MaxValue) is { has: true, f_0: var value }
                ? crt_Core.mod_Option.s_Option<byte>.Some((byte)value)
                : crt_Core.mod_Option.s_Option<byte>.None;

        public static crt_Core.mod_Option.s_Option<ushort> m_OkParseU16(string source) =>
            m_ParseUnsigned(source, ushort.MaxValue) is { has: true, f_0: var value }
                ? crt_Core.mod_Option.s_Option<ushort>.Some((ushort)value)
                : crt_Core.mod_Option.s_Option<ushort>.None;

        public static crt_Core.mod_Option.s_Option<uint> m_OkParseU32(string source) =>
            m_ParseUnsigned(source, uint.MaxValue) is { has: true, f_0: var value }
                ? crt_Core.mod_Option.s_Option<uint>.Some((uint)value)
                : crt_Core.mod_Option.s_Option<uint>.None;

        public static crt_Core.mod_Option.s_Option<ulong> m_OkParseU64(string source) =>
            m_ParseUnsigned(source, ulong.MaxValue) is { has: true, f_0: var value }
                ? crt_Core.mod_Option.s_Option<ulong>.Some((ulong)value)
                : crt_Core.mod_Option.s_Option<ulong>.None;

        public static crt_Core.mod_Option.s_Option<crt_Core.mod_Num.mod_Nonzero.s_NonZero<byte, crt_Core.mod_Num.mod_NicheTypes.s_NonZeroU8Inner>> m_OkParseNonZeroU8(string source) =>
            m_ParseUnsigned(source, byte.MaxValue) is { has: true, f_0: var value } && value != 0
                ? crt_Core.mod_Option.s_Option<crt_Core.mod_Num.mod_Nonzero.s_NonZero<byte, crt_Core.mod_Num.mod_NicheTypes.s_NonZeroU8Inner>>.Some(new crt_Core.mod_Num.mod_Nonzero.s_NonZero<byte, crt_Core.mod_Num.mod_NicheTypes.s_NonZeroU8Inner> { inner = new crt_Core.mod_Num.mod_NicheTypes.s_NonZeroU8Inner { inner = (byte)value } })
                : crt_Core.mod_Option.s_Option<crt_Core.mod_Num.mod_Nonzero.s_NonZero<byte, crt_Core.mod_Num.mod_NicheTypes.s_NonZeroU8Inner>>.None;

        // an optional leading `+` followed by one or more ASCII digits, up to `max`
        public static partial crt_Core.mod_Option.s_Option<ulong> m_ParseUnsigned(string l_src_0, ulong l_max_0)
        {
            var none = crt_Core.mod_Option.s_Option<ulong>.None;
            var text = l_src_0;
            ulong value = 0;
            var i = text.Length > 0 && text[0] == '+' ? 1 : 0;
            if (i == text.Length) return none;
            for (; i < text.Length; i++)
            {
                var c = text[i];
                if (c < '0' || c > '9') return none;
                var digit = (ulong)(c - '0');
                if (value > (l_max_0 - digit) / 10) return none;
                value = value * 10 + digit;
            }
            return crt_Core.mod_Option.s_Option<ulong>.Some(value);
        }
    }
}
