#nullable enable
using VrcGetVpm;

namespace VrcGetVpm
{
    public static partial class crt_Core
    {
        public static partial class mod_Clone
        {
            public partial interface t_Clone<P_Self>
            {
                public static partial class Defaults<W_Self_Clone>
                {
                    // TODO: C# cannot replace the value behind a reference to a class
                    public static partial void m_CloneFrom(P_Self self, P_Self l_source_0) =>
                        throw new System.NotSupportedException("Clone::clone_from");
                }
            }
        }
    }

    public static partial class crt_Alloc
    {
        public static partial class mod_Borrow
        {
            public partial interface t_ToOwned<P_Self, A_Owned>
            {
                public static partial class Defaults<W_Self_ToOwned, W_Self_Owned_Borrow_Self>
                {
                    // TODO: C# cannot replace the value behind a reference to a class
                    public static partial void m_CloneInto(P_Self self, A_Owned l_target_0) =>
                        throw new System.NotSupportedException("ToOwned::clone_into");
                }
            }
        }
    }
}

namespace r2CsRuntime
{
    // The witnesses of `Clone` built into the compiler (see `builtin_witness_cs` of the
    // transpiler).

    /// `()`, closures and fn pointers: C# shares the value (the captures of a closure).
    public struct Builtin_Clone_Value<T> : crt_Core.mod_Clone.t_Clone<T>
    {
        public T m_Clone(T self) => self;
        public void m_CloneFrom(T self, T source) =>
            crt_Core.mod_Clone.t_Clone<T>.Defaults<Builtin_Clone_Value<T>>.m_CloneFrom(self, source);
    }

    public struct Builtin_Clone_Tuple2<T1, T2, W1, W2> : crt_Core.mod_Clone.t_Clone<(T1, T2)>
        where W1 : struct, crt_Core.mod_Clone.t_Clone<T1>
        where W2 : struct, crt_Core.mod_Clone.t_Clone<T2>
    {
        public (T1, T2) m_Clone((T1, T2) self) =>
            (default(W1).m_Clone(self.Item1), default(W2).m_Clone(self.Item2));
        public void m_CloneFrom((T1, T2) self, (T1, T2) source) =>
            crt_Core.mod_Clone.t_Clone<(T1, T2)>.Defaults<Builtin_Clone_Tuple2<T1, T2, W1, W2>>.m_CloneFrom(self, source);
    }

    public struct Builtin_Clone_Tuple3<T1, T2, T3, W1, W2, W3> : crt_Core.mod_Clone.t_Clone<(T1, T2, T3)>
        where W1 : struct, crt_Core.mod_Clone.t_Clone<T1>
        where W2 : struct, crt_Core.mod_Clone.t_Clone<T2>
        where W3 : struct, crt_Core.mod_Clone.t_Clone<T3>
    {
        public (T1, T2, T3) m_Clone((T1, T2, T3) self) =>
            (default(W1).m_Clone(self.Item1), default(W2).m_Clone(self.Item2), default(W3).m_Clone(self.Item3));
        public void m_CloneFrom((T1, T2, T3) self, (T1, T2, T3) source) =>
            crt_Core.mod_Clone.t_Clone<(T1, T2, T3)>.Defaults<Builtin_Clone_Tuple3<T1, T2, T3, W1, W2, W3>>.m_CloneFrom(self, source);
    }
}
