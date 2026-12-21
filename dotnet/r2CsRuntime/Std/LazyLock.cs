namespace VrcGetVpm;

public static partial class crt_Std
{
    public static partial class mod_Sync
    {
        public static partial class mod_LazyLock
        {
            public class s_LazyLock<T, F>
            {
                private T _value;

                public s_LazyLock(Func<T> initializer)
                {
                    _value = initializer(); // Note: Semantics difference: called on initialize. This is intended difference
                }

                public static s_LazyLock<T, F> m_New(Func<T> func) => new(func);

                public T m_Deref() => _value;
            }

            // `impl<T, F: FnOnce() -> T> Deref for LazyLock<T, F>` (`F` is the delegate in C#)
            public struct Impl_Core_Ops_Deref_Deref_for_LazyLock_T_F<P_T> : crt_Core.mod_Ops.mod_Deref.t_Deref<s_LazyLock<P_T, Func<P_T>>, P_T>
            {
                public P_T m_Deref(s_LazyLock<P_T, Func<P_T>> self) => self.m_Deref();
            }
        }
    }
}