using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_SerdeCore
{
    public static partial class mod_Format
    {
        public partial class s_Buf
        {
            // `str::from_utf8_unchecked` (unsafe) of the bytes written with `fmt::Write`
            public partial RustStr m_AsStr() => RustStr.FromUtf8Unsafe(f_bytes.Index(Range<nuint>.NewRangeTo(f_offset)));
        }
    }
}
