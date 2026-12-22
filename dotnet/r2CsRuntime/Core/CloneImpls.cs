#nullable enable
using r2CsRuntime;

namespace VrcGetVpm;

// The witnesses of std's impls of `Clone` for the types that are hand-written in C#, in the
// modules of the impls in std (see `--dump-impls core::clone::Clone` of the transpiler).

public static partial class crt_Core
{
    public static partial class mod_Array
    {
        // `impl<T: Clone, const N: usize> Clone for [T; N]`
        public struct Impl_Core_Clone_Clone_for_Array_T<P_T, W_T_Clone> : crt_Core.mod_Clone.t_Clone<P_T[]>
            where W_T_Clone : struct, crt_Core.mod_Clone.t_Clone<P_T>
        {
            public P_T[] m_Clone(P_T[] self) => System.Array.ConvertAll(self, x => default(W_T_Clone).m_Clone(x));
            public void m_CloneFrom(P_T[] self, P_T[] source) =>
                crt_Core.mod_Clone.t_Clone<P_T[]>.Defaults<Impl_Core_Clone_Clone_for_Array_T<P_T, W_T_Clone>>.m_CloneFrom(self, source);
        }
    }

    public static partial class mod_Marker
    {
        // `impl<T: ?Sized> Clone for PhantomData<T>` (`PhantomData` is hand-written)
        public struct Impl_Core_Clone_Clone_for_PhantomData_T<P_T> : crt_Core.mod_Clone.t_Clone<s_PhantomData<P_T>>
        {
            public s_PhantomData<P_T> m_Clone(s_PhantomData<P_T> self) => self;
            public void m_CloneFrom(s_PhantomData<P_T> self, s_PhantomData<P_T> source) { }
        }
    }

    public static partial class mod_Num
    {
        public static partial class mod_Nonzero
        {
            // `impl<T: ZeroablePrimitive> Clone for NonZero<T>`: immutable in C#
            public struct Impl_Core_Clone_Clone_for_NonZero_T<P_T, A_T_NonZeroInner, W_A_T_NonZeroInner_Clone>
                : crt_Core.mod_Clone.t_Clone<s_NonZero<P_T, A_T_NonZeroInner>>
            {
                public s_NonZero<P_T, A_T_NonZeroInner> m_Clone(s_NonZero<P_T, A_T_NonZeroInner> self) => self;
                public void m_CloneFrom(s_NonZero<P_T, A_T_NonZeroInner> self, s_NonZero<P_T, A_T_NonZeroInner> source) =>
                    crt_Core.mod_Clone.t_Clone<s_NonZero<P_T, A_T_NonZeroInner>>.Defaults<Impl_Core_Clone_Clone_for_NonZero_T<P_T, A_T_NonZeroInner, W_A_T_NonZeroInner_Clone>>.m_CloneFrom(self, source);
            }
        }

        public static partial class mod_NicheTypes
        {
            public struct Impl_Core_Clone_Clone_for_NonZeroU8Inner : crt_Core.mod_Clone.t_Clone<s_NonZeroU8Inner>
            {
                public s_NonZeroU8Inner m_Clone(s_NonZeroU8Inner self) => self;
                public void m_CloneFrom(s_NonZeroU8Inner self, s_NonZeroU8Inner source) =>
                    crt_Core.mod_Clone.t_Clone<s_NonZeroU8Inner>.Defaults<Impl_Core_Clone_Clone_for_NonZeroU8Inner>.m_CloneFrom(self, source);
            }
        }
    }
}

public static partial class crt_Alloc
{
    public static partial class mod_Boxed
    {
        // `impl<T: Clone> Clone for Box<T>`: `Box<T>` is `T` in C#
        public struct Impl_Core_Clone_Clone_for_Box_T<P_T, W_T_Clone> : crt_Core.mod_Clone.t_Clone<P_T>
            where W_T_Clone : struct, crt_Core.mod_Clone.t_Clone<P_T>
        {
            public P_T m_Clone(P_T self) => default(W_T_Clone).m_Clone(self);
            public void m_CloneFrom(P_T self, P_T source) =>
                crt_Core.mod_Clone.t_Clone<P_T>.Defaults<Impl_Core_Clone_Clone_for_Box_T<P_T, W_T_Clone>>.m_CloneFrom(self, source);
        }

        // `impl Clone for Box<str>`: immutable in C#
        public struct Impl_Core_Clone_Clone_for_Box_str : crt_Core.mod_Clone.t_Clone<RustStr>
        {
            public RustStr m_Clone(RustStr self) => self;
            public void m_CloneFrom(RustStr self, RustStr source) =>
                crt_Core.mod_Clone.t_Clone<RustStr>.Defaults<Impl_Core_Clone_Clone_for_Box_str>.m_CloneFrom(self, source);
        }
    }
}

public static partial class crt_Std
{
    public static partial class mod_Path
    {
        // `impl Clone for Box<Path>`: immutable in C#
        public struct Impl_Core_Clone_Clone_for_Box_Path : crt_Core.mod_Clone.t_Clone<s_Path>
        {
            public s_Path m_Clone(s_Path self) => self;
            public void m_CloneFrom(s_Path self, s_Path source) =>
                crt_Core.mod_Clone.t_Clone<s_Path>.Defaults<Impl_Core_Clone_Clone_for_Box_Path>.m_CloneFrom(self, source);
        }
    }
}
