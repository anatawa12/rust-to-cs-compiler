#nullable enable
namespace VrcGetVpm;

public static partial class crt_Core
{
    public static partial class mod_Cell
    {
        // core::cell::Cell: a C# object is shared by its references, so a plain field is enough
        public sealed class s_Cell<T>
        {
            private T _value;

            private s_Cell(T value) => _value = value;

            public static s_Cell<T> m_New(T value) => new(value);

            public T m_Get() => _value;

            public void m_Set(T value) => _value = value;

            public T m_Replace(T value)
            {
                var old = _value;
                _value = value;
                return old;
            }

            public T m_IntoInner() => _value;

            // `impl<T: Default> Cell<T> { fn take(&self) -> T }`
            public T m_Take<W_T_Default>() where W_T_Default : struct, crt_Core.mod_Default.t_Default<T> =>
                m_Replace(default(W_T_Default).m_Default());
        }
    }
}
