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

                public partial class s_HashMap<P_K, P_V>
                {
                    // `HashMap::from_iter` called with an `IntoIterator` (e.g. an array); `collect()` uses the
                    // `IEnumerator` overload generated from Rust.
                    public static s_HashMap<P_K, P_V> m_FromIter(IEnumerable<(P_K, P_V)> iterable) =>
                        m_FromIter(iterable.GetEnumerator());
                }
            }

            public static partial class mod_Set
            {
                public partial class s_HashSet<P_T>
                {
                    // `HashSet::from_iter` called with an `IntoIterator` (e.g. an array); `collect()` uses the
                    // `IEnumerator` overload generated from Rust.
                    public static s_HashSet<P_T> m_FromIter(IEnumerable<P_T> iterable) =>
                        m_FromIter(iterable.GetEnumerator());

                    public partial IEnumerator<P_T> m_Drain()
                    {
                        var values = new List<P_T>();
                        var keys = f_map.m_Keys();
                        while (keys.MoveNext()) values.Add(keys.Current);
                        f_map.m_Clear();
                        return values.GetEnumerator();
                    }
                }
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
