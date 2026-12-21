using System.Text;

using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Alloc
{
    public static partial class mod_String
    {
        public partial class s_String : crt_Core.mod_Fmt.t_Display, crt_Core.mod_Fmt.t_Debug
        {
            public partial RustStr m_AsStr() => RustStr.FromUtf8Unsafe(f_0.m_AsSlice()); // TODO: optimize

            public static explicit operator s_String(string cast) => new s_String { f_0 = new mod_Vec.s_Vec<byte>(Encoding.UTF8.GetBytes(cast)) };

            public partial RustStr m_IntoBoxedStr() => m_AsStr();
            public Slice<byte> m_AsBytes() => f_0.m_AsSlice();

            // str functions
            public RustStr m_AsRef() => m_AsStr().m_AsRef();
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DisplayFmt(crt_Core.mod_Fmt.s_Formatter p_0) => m_AsStr().DisplayFmt(p_0);
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DebugFmt(crt_Core.mod_Fmt.s_Formatter p_0) => m_AsStr().DebugFmt(p_0);
            public RustStr m_Deref() => m_AsStr();
            // C# string interpolation of `{s}` (Display) calls ToString
            public override string ToString() => m_AsStr().ToString();
            public partial void m_Push(Rune l_ch_0) => m_PushStr(l_ch_0.EncodeUtf8());
        }
    }
}

public static partial class RustStrExtensions
{
    extension(RustStr str)
    {
        public crt_Alloc.mod_String.s_String m_Replace(Rune from, RustStr to) => 
            str.Replace(from.ToBytes(), to.m_AsBytes());

        public crt_Alloc.mod_String.s_String m_ToOwned() => new crt_Alloc.mod_String.s_String()
            { f_0 = new crt_Alloc.mod_Vec.s_Vec<byte>(str.m_AsBytes().ToArray()) };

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

    // Box<RustStr>
    extension(crt_Core.mod_Option.s_Option<RustStr> self)
    {
        public crt_Core.mod_Option.s_Option<RustStr> m_AsDeref() => self;
    }

    extension(crt_Core.mod_Option.s_Option<crt_Alloc.mod_String.s_String> self)
    {
        public crt_Core.mod_Option.s_Option<RustStr> m_AsDeref() => self.m_Map(x => x.m_AsStr());
    }

    extension(string self)
    {
        // TODO: remove this
        public crt_Alloc.mod_String.s_String m_AsRef() => (crt_Alloc.mod_String.s_String)(self);
    }
}
