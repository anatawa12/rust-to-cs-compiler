#nullable enable
using r2CsRuntime;
using System.Collections.Generic;

namespace VrcGetVpm;

// Native parts of exstd/exindexmap/src/map.rs
public static partial class crt_Indexmap
{
    public static partial class mod_Map
    {
        // `iter`, `keys` and the others: over a copy, for `len` and `next_back` (`SliceIter`). The
        // map is borrowed while the iterator lives.
#if R2CS_CS_LISTS
        internal static IEnumerator<R> IterEntries<T, R>(List<T> entries, System.Func<T, R> map)
#else
        internal static IEnumerator<R> IterEntries<T, R>(crt_Alloc.mod_Vec.s_Vec<T> entries, System.Func<T, R> map)
#endif
        {
            var items = new R[(int)entries.m_Len()];
            var count = 0;
            foreach (var entry in entries) items[count++] = map(entry);
            return new SliceIter<R>(items, 0, count);
        }

        /// key -> index of entries
        public partial class s_RawIndex<P_K>
        {
            private Dictionary<P_K, int>? _table;

            private s_RawIndex(Dictionary<P_K, int>? table) => _table = table;

            public static partial s_RawIndex<P_K> m_New() => new(null);

#if R2CS_DEFAULT_KEYS
            public partial void m_Init() => _table ??= new Dictionary<P_K, int>();
#else
            public partial void m_Init<W_K_Hash, W_K_Eq>()
                where W_K_Hash : struct, crt_Core.mod_Hash.t_Hash<P_K>
                where W_K_Eq : struct, crt_Core.mod_Cmp.t_Eq<P_K>, crt_Core.mod_Cmp.t_PartialEq<P_K, P_K> =>
                _table ??= new Dictionary<P_K, int>(new KeyComparer<P_K, W_K_Hash, W_K_Eq>());
#endif

            public partial s_RawIndex<P_K> m_Copy() =>
                new(_table == null ? null : new Dictionary<P_K, int>(_table, _table.Comparer));

            public partial crt_Core.mod_Option.s_Option<usize> m_Find<P_Q>(P_Q key) =>
                _table != null && _table.TryGetValue((P_K)(object)key!, out var index)
                    ? crt_Core.mod_Option.s_Option<usize>.Some((usize)index)
                    : crt_Core.mod_Option.s_Option<usize>.None;

            public partial void m_Insert(P_K key, usize index) => _table![key] = (int)index;
            public partial void m_Erase(P_K key) => _table!.Remove(key);
            public partial void m_Clear() => _table?.Clear();
        }

#if !R2CS_DEFAULT_KEYS
        private sealed class KeyComparer<P_K, W_Hash, W_Eq> : IEqualityComparer<P_K>
            where W_Hash : struct, crt_Core.mod_Hash.t_Hash<P_K>
            where W_Eq : struct, crt_Core.mod_Cmp.t_PartialEq<P_K, P_K>
        {
            public bool Equals(P_K? a, P_K? b) => default(W_Eq).m_Eq(a!, b!);
            public int GetHashCode(P_K key) => (int)m_HashKey<P_K, W_Hash>(key);
        }
#endif
    }
}
