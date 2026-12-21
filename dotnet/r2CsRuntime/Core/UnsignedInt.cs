#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Core
{
    public static partial class mod_Num
    {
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
