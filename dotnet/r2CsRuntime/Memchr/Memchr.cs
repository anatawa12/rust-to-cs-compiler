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
#if R2CS_CS_LISTS
        public static crt_Core.mod_Option.s_Option<usize> m_Memrchr(byte needle, IReadOnlyList<byte> haystack)
#else
        public static crt_Core.mod_Option.s_Option<usize> m_Memrchr(byte needle, Slice<byte> haystack)
#endif
        {
            for (var i = haystack.Length - 1; i >= 0; i--)
                if (haystack[i] == needle) return crt_Core.mod_Option.s_Option<usize>.Some((usize)i);
            return crt_Core.mod_Option.s_Option<usize>.None;
        }

        // `Memchr<'_>`, an iterator of the positions
#if R2CS_CS_LISTS
        public static IEnumerator<usize> m_MemchrIter(byte needle, IReadOnlyList<byte> haystack)
#else
        public static IEnumerator<usize> m_MemchrIter(byte needle, Slice<byte> haystack)
#endif
        {
            for (var i = 0; i < haystack.Length; i++)
                if (haystack[i] == needle) yield return (usize)i;
        }
    }
}
