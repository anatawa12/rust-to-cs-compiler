#nullable enable
using System.Collections.Generic;
using r2CsRuntime;

namespace VrcGetVpm;

// The memchr crate (finds bytes; serde_json uses it), hand-written: it is SIMD with unsafe code.
// Only the functions serde_json calls.

public static partial class crt_Memchr
{
    public static partial class mod_Memchr
    {
        public static crt_Core.mod_Option.s_Option<nuint> m_Memchr(byte needle, Slice<byte> haystack)
        {
            for (var i = 0; i < haystack.Length; i++)
                if (haystack[i] == needle) return crt_Core.mod_Option.s_Option<nuint>.v_Some.ctor((nuint)i);
            return crt_Core.mod_Option.s_Option<nuint>.v_None.instance;
        }

        public static crt_Core.mod_Option.s_Option<nuint> m_Memchr2(byte needle1, byte needle2, Slice<byte> haystack)
        {
            for (var i = 0; i < haystack.Length; i++)
                if (haystack[i] == needle1 || haystack[i] == needle2)
                    return crt_Core.mod_Option.s_Option<nuint>.v_Some.ctor((nuint)i);
            return crt_Core.mod_Option.s_Option<nuint>.v_None.instance;
        }

        public static crt_Core.mod_Option.s_Option<nuint> m_Memrchr(byte needle, Slice<byte> haystack)
        {
            for (var i = haystack.Length - 1; i >= 0; i--)
                if (haystack[i] == needle) return crt_Core.mod_Option.s_Option<nuint>.v_Some.ctor((nuint)i);
            return crt_Core.mod_Option.s_Option<nuint>.v_None.instance;
        }

        // `Memchr<'_>`, an iterator of the positions
        public static IEnumerator<nuint> m_MemchrIter(byte needle, Slice<byte> haystack)
        {
            for (var i = 0; i < haystack.Length; i++)
                if (haystack[i] == needle) yield return (nuint)i;
        }
    }
}
