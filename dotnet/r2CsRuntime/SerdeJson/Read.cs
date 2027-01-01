// not with `--serde-json`, where r2cs_json reads the JSON (see Directory.Build.targets)
#if R2CS_SERDE_JSON_READER
#nullable enable

namespace VrcGetVpm;

public static partial class crt_SerdeJson
{
    public static partial class mod_Read
    {
        public partial class s_SliceRead
        {
            // serde_json reads the bytes in words with pointers: the index of the next `"`, `\`
            // or (if forbidden) control character, from the one after the current
            public partial void m_SkipToEscape(bool forbidControlCharacters)
            {
                var length = (usize)f_slice.Length;
                if (f_index == length || IsEscape(f_slice[(int)f_index], forbidControlCharacters))
                    return;
                f_index += 1;
                while (f_index < length && !IsEscape(f_slice[(int)f_index], forbidControlCharacters))
                    f_index += 1;
            }

            private static bool IsEscape(byte ch, bool includingControlCharacters) =>
                ch == (byte)'"' || ch == (byte)'\\' || (includingControlCharacters && ch < 0x20);
        }

        // serde_json writes the bytes through a raw pointer: a WTF-8 code point (a surrogate is
        // allowed) at the end of the buffer
#if R2CS_CS_LISTS
        public static partial void m_PushWtf8Codepoint(uint n, List<byte> scratch)
#else
        public static partial void m_PushWtf8Codepoint(uint n, crt_Alloc.mod_Vec.s_Vec<byte> scratch)
#endif
        {
            if (n < 0x80)
            {
                scratch.m_Push((byte)n);
            }
            else if (n < 0x800)
            {
                scratch.m_Push((byte)(((n >> 6) & 0b0001_1111) | 0b1100_0000));
                scratch.m_Push((byte)((n & 0b0011_1111) | 0b1000_0000));
            }
            else if (n < 0x1_0000)
            {
                scratch.m_Push((byte)(((n >> 12) & 0b0000_1111) | 0b1110_0000));
                scratch.m_Push((byte)(((n >> 6) & 0b0011_1111) | 0b1000_0000));
                scratch.m_Push((byte)((n & 0b0011_1111) | 0b1000_0000));
            }
            else
            {
                scratch.m_Push((byte)(((n >> 18) & 0b0000_0111) | 0b1111_0000));
                scratch.m_Push((byte)(((n >> 12) & 0b0011_1111) | 0b1000_0000));
                scratch.m_Push((byte)(((n >> 6) & 0b0011_1111) | 0b1000_0000));
                scratch.m_Push((byte)((n & 0b0011_1111) | 0b1000_0000));
            }
        }
    }
}
#endif
