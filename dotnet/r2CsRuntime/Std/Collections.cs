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
                public static partial P_V m_DefaultValue<P_V>() => TraitHelper.Default<P_V>();
            }

        }
    }
}

public static class HashMapCollectExt
{
    extension<K, V, E>(crt_Core.mod_Result.s_Result<crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, V>, E>)
    {
        public static crt_Core.mod_Result.s_Result<crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, V>, E> m_FromIter(IEnumerator<crt_Core.mod_Result.s_Result<(K, V), E>> iterator) =>
            IterHelper.CollectResult<(K, V), E, crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, V>>(iterator, crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, V>.m_FromIter);
    }
}
