using System.Text;

using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Alloc
{
    public static partial class mod_String
    {
        public partial class s_String
        {
            public partial RustStr m_AsStr() => RustStr.FromUtf8Unsafe(f_0.m_AsSlice()); // TODO: optimize

            public static explicit operator s_String(string cast) => new s_String { f_0 = new mod_Vec.s_Vec<byte>(Encoding.UTF8.GetBytes(cast)) };

            public partial RustStr m_IntoBoxedStr() => m_AsStr();

            // String::from_utf8_unchecked (the caller has checked the bytes)
            public static s_String m_FromUtf8Unchecked(mod_Vec.s_Vec<byte> bytes) => new s_String { f_0 = bytes };

            public static partial RustStr m_FromUtf8Lossy(Slice<byte> v) =>
                crt_Core.mod_Str.mod_Converts.ValidUpTo(v) == v.m_Len()
                    ? RustStr.FromUtf8Unsafe(v)
                    : new RustStr(System.Text.Encoding.UTF8.GetBytes(System.Text.Encoding.UTF8.GetString(v.ToArray())));
            public Slice<byte> m_AsBytes() => f_0.m_AsSlice();

            // str functions
            public RustStr m_Deref() => m_AsStr();
            public RustStr Index(Range<nuint> range) => m_AsStr().Index(range);
            public partial void m_Push(Rune l_ch_0) => m_PushStr(l_ch_0.EncodeUtf8());

            // `*r = v` through `&mut String`: the C# reference is the object. `o` is moved.
            public void set(s_String o) => f_0 = o.f_0;
            // `mem::replace(r, v)` through `&mut String`: the old contents in a new object
            public s_String replace(s_String o)
            {
                var old = (s_String)MemberwiseClone();
                set(o);
                return old;
            }
        }

        // `Utf8Error` has only the `Debug` and `Display` of the real core in Rust (see exalloc)
        public struct Impl_Core_Fmt_Debug_for_FromUtf8Error : crt_Core.mod_Fmt.t_Debug<s_FromUtf8Error>
        {
            public crt_Core.mod_Result.s_Result<System.ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_FromUtf8Error self, crt_Core.mod_Fmt.s_Formatter f) =>
                DebugHelper.Write(f, $"FromUtf8Error {{ bytes: {FmtHelper.Debug<Slice<byte>, crt_Core.mod_Fmt.Impl_Core_Fmt_Debug_for_Slice_T<byte, crt_Core.mod_Fmt.mod_Num.Impl_Core_Fmt_Debug_for_u8>>(self.f_bytes.m_AsSlice())}, error: {FmtHelper.Debug<crt_Core.mod_Str.mod_Error.s_Utf8Error, crt_Core.mod_Str.mod_Error.Impl_Core_Fmt_Debug_for_Utf8Error>(self.f_error)} }}");
        }

        public struct Impl_Core_Fmt_Display_for_FromUtf8Error : crt_Core.mod_Fmt.t_Display<s_FromUtf8Error>
        {
            public crt_Core.mod_Result.s_Result<System.ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_FromUtf8Error self, crt_Core.mod_Fmt.s_Formatter f) =>
                default(crt_Core.mod_Str.mod_Error.Impl_Core_Fmt_Display_for_Utf8Error).m_Fmt(self.f_error, f);
        }

        // `impl PartialEq<&str> for Cow<'_, str>`: `Cow<str>` is `str` in C#
        public struct Impl_Core_Cmp_PartialEq_Ref_str_for_Cow_str : crt_Core.mod_Cmp.t_PartialEq<RustStr, RustStr>
        {
            public bool m_Eq(RustStr self, RustStr other) => self == other;
            public bool m_Ne(RustStr self, RustStr other) => self != other;
        }
    }
}

public static partial class RustStrExtensions
{
    extension(RustStr str)
    {
        public crt_Alloc.mod_String.s_String m_Replace(Rune from, RustStr to) => 
            str.Replace(from.ToBytes(), to.m_AsBytes());

        public crt_Alloc.mod_String.s_String m_Replace(RustStr from, RustStr to) =>
            str.Replace(from.m_AsBytes(), to.m_AsBytes());

        public static RustStr m_From(crt_Alloc.mod_String.s_String s) => s.m_AsStr();
        public static RustStr m_From(RustStr s) => s;

        private crt_Alloc.mod_String.s_String Replace(Slice<byte> from, Slice<byte> to)
        {
            var data = str.m_AsBytes();

            if (from.Length == 0)
            {
                // Special case: "": insert 'to' to every character boundary
                var result1 = crt_Alloc.mod_Vec.s_Vec<byte>.m_WithCapacity((nuint)(data.Length * (1 + to.Length)));
                for (var index = 0; index < data.Length; )
                {
                    result1.ExtendFromSlice(to);
                    var len = Utf8Utility.Utf8Len(data.At(index));
                    result1.ExtendFromSlice(data.Index(Range<nuint>.NewRange((nuint)index, (nuint)(index + len))));
                    index += len;
                }

                result1.ExtendFromSlice(to);

                return new crt_Alloc.mod_String.s_String { f_0 = result1 };
            }
            else
            {
                var result1 = crt_Alloc.mod_Vec.s_Vec<byte>.m_WithCapacity((nuint)(data.Length * (1 + to.Length)));

                for (;;)
                {
                    var index = ByteSlice.IndexOf(data, from);
                    if (index < 0) break;
                    result1.m_Reserve((nuint)(index + to.Length));

                    result1.ExtendFromSlice(data.Index(Range<nuint>.NewRangeTo((nuint)index)));
                    data = data.Index(Range<nuint>.NewRangeFrom((nuint)(index + from.Length)));

                    result1.ExtendFromSlice(to);
                }

                result1.ExtendFromSlice(data);

                return new crt_Alloc.mod_String.s_String { f_0 = result1 };
            }
        }
    }
}
