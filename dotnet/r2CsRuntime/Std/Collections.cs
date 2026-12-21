#nullable enable
using System.Collections.Generic;

namespace VrcGetVpm;

// Native parts of exstd/exstd/src/collections/hash/
public static partial class crt_Std
{
    public static partial class mod_Collections
    {
        public static partial class mod_Hash
        {
            public static partial class mod_Map
            {
                public struct Impl_Core_Fmt_Debug_for_HashMap_K_V<P_K, P_V, W_K_Debug, W_V_Debug> : crt_Core.mod_Fmt.t_Debug<s_HashMap<P_K, P_V>>
                    where W_K_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_K>
                    where W_V_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_V>
                {
                    public crt_Core.mod_Result.s_Result<System.ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_HashMap<P_K, P_V> self, crt_Core.mod_Fmt.s_Formatter f) =>
                        DebugHelper.Map<P_K, P_V, W_K_Debug, W_V_Debug>(f, self);
                }
            }

            public static partial class mod_Set
            {
                public struct Impl_Core_Fmt_Debug_for_HashSet_T<P_T, W_T_Debug> : crt_Core.mod_Fmt.t_Debug<s_HashSet<P_T>>
                    where W_T_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_T>
                {
                    public crt_Core.mod_Result.s_Result<System.ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_HashSet<P_T> self, crt_Core.mod_Fmt.s_Formatter f) =>
                        DebugHelper.Set<P_T, W_T_Debug>(f, self);
                }
            }

        }
    }
}

