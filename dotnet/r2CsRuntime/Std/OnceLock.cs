#nullable enable
using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Std
{
    public static partial class mod_Sync
    {
        public static partial class mod_OnceLock
        {
            public class s_OnceLock<T>
            {
                private bool _initialized;
                private T? _value;
                private object _lock = new object();
                public static s_OnceLock<T> m_New() => new();

                public void m_Set(T value)
                {
                    lock (_lock)
                    {
                        if (_initialized) throw RustError.Of(value);
                        _value = value;
                        _initialized = true;
                    }
                }

                public crt_Core.mod_Option.s_Option<T> m_Take()
                {
                    // ReSharper disable InconsistentlySynchronizedField
                    // in original code m_Take takes &mut self
                    if (_initialized)
                    {
                        var result = crt_Core.mod_Option.s_Option<T>.v_Some.ctor(_value!);
                        _initialized = false;
                        _value = default;
                        return result;
                    }
                    else
                    {
                        return crt_Core.mod_Option.s_Option<T>.v_None.instance;
                    }
                    // ReSharper restore InconsistentlySynchronizedField
                }
            }
        }
    }
}
