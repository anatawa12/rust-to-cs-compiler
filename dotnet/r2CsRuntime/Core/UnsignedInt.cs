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
        private static System.Numerics.BigInteger? ParseWide(RustStr src, bool signed, System.Numerics.BigInteger min, System.Numerics.BigInteger max)
        {
            var text = src.ToString();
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

        public static partial crt_Core.mod_Option.s_Option<I128> m_ParseI128(RustStr l__src_0) =>
            ParseWide(l__src_0, true, I128.Min, I128.Max) is { } value
                ? crt_Core.mod_Option.s_Option<I128>.v_Some.ctor(new I128(value))
                : crt_Core.mod_Option.s_Option<I128>.v_None.instance;

        public static partial crt_Core.mod_Option.s_Option<U128> m_ParseU128(RustStr l__src_0) =>
            ParseWide(l__src_0, false, System.Numerics.BigInteger.Zero, U128.Max) is { } value
                ? crt_Core.mod_Option.s_Option<U128>.v_Some.ctor(new U128(value))
                : crt_Core.mod_Option.s_Option<U128>.v_None.instance;

        // an optional leading `+` followed by one or more ASCII digits, up to `max`
        public static partial crt_Core.mod_Option.s_Option<ulong> m_ParseUnsigned(RustStr l_src_0, ulong l_max_0)
        {
            var none = crt_Core.mod_Option.s_Option<ulong>.v_None.instance;
            var text = l_src_0.ToString();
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
            return crt_Core.mod_Option.s_Option<ulong>.v_Some.ctor(value);
        }
    }
}

public static class ByteExt
{
    extension(byte self)
    {
        public bool m_IsAsciiDigit() => self >= '0' && self <= '9';
    }
}
