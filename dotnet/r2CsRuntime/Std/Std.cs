using System.Collections;
using r2CsRuntime;

namespace VrcGetVpm;

public partial class crt_Std
{
    public static partial class mod_Ffi
    {
        public static partial class mod_OsStr
        {
            public partial class s_OsStr
            {
                public static partial crt_Std.mod_Ffi.mod_OsStr.s_OsStr m_FromEncodedBytesUnchecked(Slice<byte> l_bytes_0) =>
                    s_OsStr.ctor(l_bytes_0);

                public bool m_StartsWith(RustStr l_suffix_0) => m_StartsWith(Of(l_suffix_0));
                public bool m_EndsWith(RustStr l_suffix_0) => m_EndsWith(Of(l_suffix_0));

                // `OsStr::new(s)` with a `&str`, for the hand-written code
                public static s_OsStr Of(RustStr s) =>
                    m_New<RustStr, Impl_Core_Convert_AsRef_OsStr_for_str>(s);
            }

            public partial class s_OsString
            {
                public static crt_Std.mod_Ffi.mod_OsStr.s_OsString m_From(mod_Path.s_Path l_value_0) =>
                    default(Impl_Alloc_Borrow_ToOwned_for_OsStr).m_ToOwned(l_value_0.m_AsOsStr());
            }
        }
    }

    public static partial class mod_Ffi
    {
        public static partial class mod_OsStr
        {
            public struct Impl_Core_Fmt_Debug_for_OsStr : crt_Core.mod_Fmt.t_Debug<s_OsStr>
            {
                public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_OsStr self, crt_Core.mod_Fmt.s_Formatter f) =>
                    DebugHelper.Write(f, DebugHelper.Quote(self.m_ToStringLossy().ToString(), '"'));
            }

            public struct Impl_Core_Fmt_Debug_for_OsString : crt_Core.mod_Fmt.t_Debug<s_OsString>
            {
                public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_OsString self, crt_Core.mod_Fmt.s_Formatter f) =>
                    default(Impl_Core_Fmt_Debug_for_OsStr).m_Fmt(default(Impl_Core_Ops_Deref_Deref_for_OsString).m_Deref(self), f);
            }
        }
    }

    public static partial class mod_Path
    {
        public struct Impl_Core_Fmt_Debug_for_Path : crt_Core.mod_Fmt.t_Debug<s_Path>
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_Path self, crt_Core.mod_Fmt.s_Formatter f) =>
                DebugHelper.Write(f, DebugHelper.Quote(self.f_inner.m_ToStringLossy().ToString(), '"'));
        }

        public struct Impl_Core_Fmt_Debug_for_PathBuf : crt_Core.mod_Fmt.t_Debug<s_PathBuf>
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_PathBuf self, crt_Core.mod_Fmt.s_Formatter f) =>
                default(Impl_Core_Fmt_Debug_for_Path).m_Fmt(self.m_Deref(), f);
        }

        // `impl Display for path::Display<'_>`
        public struct Impl_Core_Fmt_Display_for_Display : crt_Core.mod_Fmt.t_Display<s_Display>
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_Display self, crt_Core.mod_Fmt.s_Formatter f) =>
                f.m_WriteStr(self.Inner.f_inner.m_ToStringLossy());
        }

        public partial class s_Path
        {
            public static partial crt_Std.mod_Path.s_Path m_FromInner(crt_Std.mod_Ffi.mod_OsStr.s_OsStr l_s_0) => new s_Path { f_inner = l_s_0 };

            // `Path::new(s)` with a `&str` or a `&OsStr`, for the hand-written code
            public static s_Path Of(RustStr s) => m_FromInner(mod_Ffi.mod_OsStr.s_OsStr.Of(s));
            public static s_Path Of(mod_Ffi.mod_OsStr.s_OsStr s) => m_FromInner(s);

            public bool m_Exists()
            {
                var path = m_ToStringLossy().ToString();
                return System.IO.File.Exists(path) || System.IO.Directory.Exists(path);
            }
            public s_Path m_Clone() => this; // immutable
            public static s_Path m_From(s_PathBuf path) => path.m_Deref();
            public s_Display m_Display() => new s_Display(this);

            public static implicit operator s_Path(RustStr original) => Of(original);
            public static implicit operator s_Path(mod_Ffi.mod_OsStr.s_OsStr original) => Of(original);
            public static implicit operator s_Path(crt_Alloc.mod_String.s_String original) => Of(original.m_AsStr());
        }

        public struct s_Display
        {
            internal s_Path Inner { get; }

            public s_Display(s_Path inner) => Inner = inner;

            public override string ToString() => Inner.f_inner.m_ToStringLossy().ToString();
        }

        public partial class s_PathBuf
        {
            public partial s_Path m_IntoBoxedPath() => this.m_Deref();

            public static implicit operator s_Path(s_PathBuf buf) => buf.m_Deref();
        }
    }
}