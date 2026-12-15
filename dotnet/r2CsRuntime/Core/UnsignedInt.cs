#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

internal static class UnsignedIntParser
{
    /// Parses an unsigned integer like Rust's `FromStr`: an optional leading `+` followed by
    /// one or more ASCII digits, without surrounding whitespace, and must not overflow.
    internal static crt_Core.mod_Result.s_Result<T, crt_Core.mod_Num.mod_Error.s_ParseIntError> Parse<T>(
        string text, ulong max, Func<ulong, T> convert)
    {
        var error = crt_Core.mod_Result.s_Result<T, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Err.ctor(
            crt_Core.mod_Num.mod_Error.s_ParseIntError.instance);
        ulong value = 0;
        var i = text.Length > 0 && text[0] == '+' ? 1 : 0;
        if (i == text.Length) return error;
        for (; i < text.Length; i++)
        {
            var c = text[i];
            if (c < '0' || c > '9') return error;
            var digit = (ulong)(c - '0');
            if (value > (max - digit) / 10) return error;
            value = value * 10 + digit;
        }
        return crt_Core.mod_Result.s_Result<T, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Ok.ctor(convert(value));
    }
}

public static class ByteExt
{
    extension(byte self)
    {
        public bool m_IsAsciiDigit() => self >= '0' && self <= '9';

        public static crt_Core.mod_Result.s_Result<byte, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(string text) =>
            UnsignedIntParser.Parse(text, byte.MaxValue, v => (byte)v);
        public static crt_Core.mod_Result.s_Result<byte, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(RustStr text) =>
            UnsignedIntParser.Parse(text.ToString(), byte.MaxValue, v => (byte)v);
    }
}

public static class UShortExt
{
    extension(ushort)
    {
        public static crt_Core.mod_Result.s_Result<ushort, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(string text) =>
            UnsignedIntParser.Parse(text, ushort.MaxValue, v => (ushort)v);
        public static crt_Core.mod_Result.s_Result<ushort, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(RustStr text) =>
            UnsignedIntParser.Parse(text.ToString(), ushort.MaxValue, v => (ushort)v);
    }
}

public static class ULongExt
{
    extension(ulong self)
    {
        public ulong m_WrappingMul(ulong rhs) => unchecked(self * rhs);
    }

    extension(ulong)
    {
        public static ulong c_MAX => ulong.MaxValue;

        public static crt_Core.mod_Result.s_Result<ulong, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(string text) =>
            UnsignedIntParser.Parse(text, ulong.MaxValue, v => v);
        public static crt_Core.mod_Result.s_Result<ulong, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(RustStr text) =>
            UnsignedIntParser.Parse(text.ToString(), ulong.MaxValue, v => v);
    }
}
