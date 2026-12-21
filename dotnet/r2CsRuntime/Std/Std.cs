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

                public bool m_StartsWith(RustStr l_suffix_0) => m_StartsWith(s_OsStr.m_New(l_suffix_0));
                public bool m_EndsWith(RustStr l_suffix_0) => m_EndsWith(s_OsStr.m_New(l_suffix_0));
            }

            // `impl AsRef<Path> for OsString`: C# names both AsRef impls m_AsRef
            public partial class s_OsString : crt_Core.mod_Convert.t_AsRef<mod_Path.s_Path>
            {
                mod_Path.s_Path crt_Core.mod_Convert.t_AsRef<mod_Path.s_Path>.m_AsRef() => mod_Path.s_Path.m_New(m_Deref());

                public void m_Push(RustStr l_other_0) => m_Push(s_OsStr.m_New(l_other_0));
                public void m_Push(s_OsString l_other_0) => m_Push(l_other_0.m_Deref());

                public static crt_Std.mod_Ffi.mod_OsStr.s_OsString m_From(mod_Path.s_Path l_value_0) =>
                    l_value_0.m_AsOsStr().m_ToOwned();
            }

            // `impl<T: ?Sized + AsRef<OsStr>> From<&T> for OsString`, with the values of the types
            // that implement `AsRef<OsStr>`
            // TODO: `T: AsRef<OsStr>` as a witness
            public struct Impl_Core_Convert_From_Ref_T_for_OsString<P_T> : crt_Core.mod_Convert.t_From<s_OsString, P_T>
            {
                public s_OsString m_From(P_T value) => AsOsStr(value).m_ToOwned();
            }

            internal static s_OsStr AsOsStr<T>(T value) => value switch
            {
                RustStr s => s_OsStr.m_New(s),
                crt_Alloc.mod_String.s_String s => s_OsStr.m_New(s.m_AsStr()),
                s_OsStr s => s,
                s_OsString s => s.m_Deref(),
                mod_Path.s_Path p => p.f_inner,
                mod_Path.s_PathBuf p => p.m_Deref().f_inner,
                _ => throw new NotSupportedException($"AsRef<OsStr> is not implemented for {typeof(T)}"),
            };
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

            public static partial crt_Std.mod_Path.s_Path m_New(crt_Std.mod_Ffi.mod_OsStr.s_OsStr l_s_0) => new s_Path { f_inner = l_s_0 };
            public static s_Path m_New(RustStr packages) => m_New(crt_Std.mod_Ffi.mod_OsStr.s_OsStr.m_New(packages));
            public s_PathBuf m_Join(mod_Ffi.mod_OsStr.s_OsString component) => m_Join(m_New(component.m_Deref()));
            public s_PathBuf m_Join(mod_Ffi.mod_OsStr.s_OsStr component) => m_Join(m_New(component));
            public s_PathBuf m_WithExtension(RustStr extension) => m_WithExtension(mod_Ffi.mod_OsStr.s_OsStr.m_New(extension));
            public bool m_Exists()
            {
                var path = m_ToStringLossy().ToString();
                return System.IO.File.Exists(path) || System.IO.Directory.Exists(path);
            }
            public s_Path m_AsRef() => this;
            public s_Path m_Clone() => this; // immutable
            public static s_Path m_From(s_PathBuf path) => m_New(path.m_IntoOsString().m_Deref());
            public s_Display m_Display() => new s_Display(this);
           
            public static implicit operator s_Path(RustStr original) => m_New(original);
            public static implicit operator s_Path(mod_Ffi.mod_OsStr.s_OsStr original) => m_New(original);
            public static implicit operator s_Path(crt_Alloc.mod_String.s_String original) => original.m_AsStr();
        }
        
        public struct s_Display
        {
            internal s_Path Inner { get; }

            public s_Display(s_Path inner) => Inner = inner;

            public override string ToString() => Inner.f_inner.m_ToStringLossy().ToString();
        }

        // `impl<T: ?Sized + AsRef<OsStr>> From<&T> for PathBuf`
        // TODO: `T: AsRef<OsStr>` as a witness
        public struct Impl_Core_Convert_From_Ref_T_for_PathBuf<P_T> : crt_Core.mod_Convert.t_From<s_PathBuf, P_T>
        {
            public s_PathBuf m_From(P_T value) =>
                default(Impl_Core_Convert_From_OsString_for_PathBuf).m_From(mod_Ffi.mod_OsStr.AsOsStr(value).m_ToOwned());
        }

        public partial class s_PathBuf
        {
            public partial s_Path m_IntoBoxedPath() => this.m_Deref();


            public static implicit operator s_Path(s_PathBuf buf) => buf.m_Deref();
            public void m_Push(mod_Ffi.mod_OsStr.s_OsStr component) => m_Push(s_Path.m_New(component));
            public void m_Push(RustStr component) => m_Push(mod_Ffi.mod_OsStr.s_OsStr.m_New(component));
            public void m_Push(crt_Core.mod_Convert.t_AsRef<s_Path> component) => m_Push(component.m_AsRef());
            public void m_SetExtension(RustStr extension) => m_SetExtension(mod_Ffi.mod_OsStr.s_OsStr.m_New(extension));
            public s_PathBuf m_Joined(mod_Ffi.mod_OsStr.s_OsString path) => m_Joined(s_Path.m_New(path.m_AsRef()));
            public s_PathBuf m_Joined(RustStr path) => m_Joined(s_Path.m_New(path));
        }
    }
}