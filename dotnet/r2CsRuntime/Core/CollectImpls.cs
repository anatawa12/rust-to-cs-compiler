#nullable enable
using System.Collections.Generic;
using r2CsRuntime;

namespace VrcGetVpm;

// The witnesses of the `FromIterator` impls of excore that cannot be written in Rust: they need
// an iterator adapter, which would not be converted to `IEnumerator` (see `IterHelper`).
public static partial class crt_Core
{
    public static partial class mod_Option
    {
        // `impl<T, V: FromIterator<T>> FromIterator<Option<T>> for Option<V>`
        public partial struct Impl_Core_Iter_Traits_Collect_FromIterator_Option_T_for_Option_V<P_T, P_V, W_V_FromIterator_T>
            : crt_Core.mod_Iter.mod_Traits.mod_Collect.t_FromIterator<s_Option<P_V>, s_Option<P_T>>
            where W_V_FromIterator_T : struct, crt_Core.mod_Iter.mod_Traits.mod_Collect.t_FromIterator<P_V, P_T>
        {
            public s_Option<P_V> m_FromIter(IEnumerator<s_Option<P_T>> iter) =>
                IterHelper.CollectOption(iter, default(W_V_FromIterator_T).m_FromIter);
        }
    }

    public static partial class mod_Result
    {
        // `impl<T, E, V: FromIterator<T>> FromIterator<Result<T, E>> for Result<V, E>`
        public partial struct Impl_Core_Iter_Traits_Collect_FromIterator_Result_T_E_for_Result_V_E<P_T, P_E, P_V, W_V_FromIterator_T>
            : crt_Core.mod_Iter.mod_Traits.mod_Collect.t_FromIterator<s_Result<P_V, P_E>, s_Result<P_T, P_E>>
            where W_V_FromIterator_T : struct, crt_Core.mod_Iter.mod_Traits.mod_Collect.t_FromIterator<P_V, P_T>
        {
            public s_Result<P_V, P_E> m_FromIter(IEnumerator<s_Result<P_T, P_E>> iter) =>
                IterHelper.CollectResult(iter, default(W_V_FromIterator_T).m_FromIter);
        }
    }
}
