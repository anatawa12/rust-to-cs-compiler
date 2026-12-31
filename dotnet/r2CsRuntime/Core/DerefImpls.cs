using r2CsRuntime;

namespace VrcGetVpm;

// The witnesses of `Deref` of the types hand-written in C#

public static partial class crt_Alloc
{
    public static partial class mod_Boxed
    {
        // `impl<T: ?Sized> Deref for Box<T>`: `Box<T>` is `T` in C#
        public struct Impl_Core_Ops_Deref_Deref_for_Box_T<P_T> : crt_Core.mod_Ops.mod_Deref.t_Deref<P_T, P_T>
        {
            public P_T m_Deref(P_T self) => self;
        }
    }

    public static partial class mod_Vec
    {
#if R2CS_CS_LISTS
        public struct Impl_Core_Ops_Deref_Deref_for_Vec_T<P_T> : crt_Core.mod_Ops.mod_Deref.t_Deref<s_Vec<P_T>, IReadOnlyList<P_T>>
#else
        public struct Impl_Core_Ops_Deref_Deref_for_Vec_T<P_T> : crt_Core.mod_Ops.mod_Deref.t_Deref<s_Vec<P_T>, Slice<P_T>>
#endif
        {
#if R2CS_CS_LISTS
            public IReadOnlyList<P_T> m_Deref(s_Vec<P_T> self) => self.m_AsSlice();
#else
            public Slice<P_T> m_Deref(s_Vec<P_T> self) => self.m_AsSlice();
#endif
        }
    }

    public static partial class mod_String
    {
        public struct Impl_Core_Ops_Deref_Deref_for_String : crt_Core.mod_Ops.mod_Deref.t_Deref<string, string>
        {
            public string m_Deref(string self) => self;
        }
    }
}
