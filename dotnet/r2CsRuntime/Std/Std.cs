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

    public static partial class mod_Path
    {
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

            public static implicit operator s_Path(RustStr original) => Of(original);
            public static implicit operator s_Path(mod_Ffi.mod_OsStr.s_OsStr original) => Of(original);
            public static implicit operator s_Path(crt_Alloc.mod_String.s_String original) => Of(original.m_AsStr());
        }

        public partial class s_PathBuf
        {
            public partial s_Path m_IntoBoxedPath() => this.m_Deref();

            public static implicit operator s_Path(s_PathBuf buf) => buf.m_Deref();
        }
    }
}
// HashMap with Path keys (`HashMap<PathBuf, V>`, `HashMap<Box<Path>, V>`: the same C# type), for the
// hand-written code: the witnesses of Path, to which those of PathBuf and Box<Path> forward
public static class PathHashMap
{
    public static crt_Core.mod_Option.s_Option<V> InsertPath<V>(
        this crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<crt_Std.mod_Path.s_Path, V> map, crt_Std.mod_Path.s_Path key, V value) =>
        map.m_Insert<crt_Core.mod_Cmp.w_Eq<crt_Std.mod_Path.s_Path, crt_Std.mod_Path.Impl_Core_Cmp_Eq_for_Path, crt_Std.mod_Path.Impl_Core_Cmp_PartialEq_for_Path>, crt_Std.mod_Path.Impl_Core_Hash_Hash_for_Path>(key, value);
}
