#nullable enable
using System;
using System.Collections.Generic;

namespace VrcGetVpm;

// Methods of itertools' `Itertools` trait, as extension methods on iterators.
public static class ItertoolsExt
{
    extension<T, E>(IEnumerator<crt_Core.mod_Result.s_Result<T, E>> self)
    {
        public IEnumerator<crt_Core.mod_Result.s_Result<U, E>> m_MapOk<U>(Func<T, U> map) => self.m_Map(result => result switch
        {
            crt_Core.mod_Result.s_Result<T, E>.v_Ok { f_0: var value } => crt_Core.mod_Result.s_Result<U, E>.v_Ok.ctor(map(value)),
            crt_Core.mod_Result.s_Result<T, E>.v_Err { f_0: var error } => crt_Core.mod_Result.s_Result<U, E>.v_Err.ctor(error),
            _ => throw new InvalidOperationException("unreachable"),
        });
    }

    extension<T, E>(IEnumerator<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>> self)
    {
        /// `flatten_ok` with `Option` as the `IntoIterator`: `Ok(Some(x))` -> `Ok(x)`, `Ok(None)` is skipped.
        public IEnumerator<crt_Core.mod_Result.s_Result<T, E>> m_FlattenOk()
        {
            using var inner = self;
            while (inner.MoveNext())
            {
                switch (inner.Current)
                {
                    case crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Ok { f_0: { has: true, f_0: var value } }:
                        yield return crt_Core.mod_Result.s_Result<T, E>.v_Ok.ctor(value);
                        break;
                    case crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Err { f_0: var error }:
                        yield return crt_Core.mod_Result.s_Result<T, E>.v_Err.ctor(error);
                        break;
                }
            }
        }
    }
}

// the methods with the witnesses of their bounds: classic extension methods, whose type arguments can
// be given explicitly
public static class ItertoolsWitnessExt
{
    // `fn into_group_map_by<K, V, F>(self, f: F) -> HashMap<K, Vec<V>> where K: Hash + Eq`
#if R2CS_CS_LISTS
    public static crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, List<V>> m_IntoGroupMapBy<Item, K, V, W_K_Hash, W_K_Eq>(
#else
    public static crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, crt_Alloc.mod_Vec.s_Vec<V>> m_IntoGroupMapBy<Item, K, V, W_K_Hash, W_K_Eq>(
#endif
        this IEnumerator<V> self, Func<V, K> keySelector)
        where W_K_Hash : struct, crt_Core.mod_Hash.t_Hash<K>
        where W_K_Eq : struct, crt_Core.mod_Cmp.t_Eq<K>, crt_Core.mod_Cmp.t_PartialEq<K, K>
    {
#if R2CS_CS_LISTS
        var map = crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, List<V>>.m_New();
#else
        var map = crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, crt_Alloc.mod_Vec.s_Vec<V>>.m_New();
#endif
        using var inner = self;
        while (inner.MoveNext())
#if R2CS_DEFAULT_KEYS
            map.m_Entry(keySelector(inner.Current)).m_OrDefault<crt_Alloc.mod_Vec.Impl_Core_Default_Default_for_Vec_T<V>>().m_Push(inner.Current);
#else
            map.m_Entry<W_K_Eq, W_K_Hash>(keySelector(inner.Current)).m_OrDefault<crt_Alloc.mod_Vec.Impl_Core_Default_Default_for_Vec_T<V>>().m_Push(inner.Current);
#endif
        return map;
    }

    // `fn into_group_map<K, V>(self) -> HashMap<K, Vec<V>> where K: Hash + Eq`
#if R2CS_CS_LISTS
    public static crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, List<V>> m_IntoGroupMap<Item, K, V, W_K_Hash, W_K_Eq>(
#else
    public static crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, crt_Alloc.mod_Vec.s_Vec<V>> m_IntoGroupMap<Item, K, V, W_K_Hash, W_K_Eq>(
#endif
        this IEnumerator<(K, V)> self)
        where W_K_Hash : struct, crt_Core.mod_Hash.t_Hash<K>
        where W_K_Eq : struct, crt_Core.mod_Cmp.t_Eq<K>, crt_Core.mod_Cmp.t_PartialEq<K, K>
    {
#if R2CS_CS_LISTS
        var map = crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, List<V>>.m_New();
#else
        var map = crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, crt_Alloc.mod_Vec.s_Vec<V>>.m_New();
#endif
        using var inner = self;
        while (inner.MoveNext())
#if R2CS_DEFAULT_KEYS
            map.m_Entry(inner.Current.Item1).m_OrDefault<crt_Alloc.mod_Vec.Impl_Core_Default_Default_for_Vec_T<V>>().m_Push(inner.Current.Item2);
#else
            map.m_Entry<W_K_Eq, W_K_Hash>(inner.Current.Item1).m_OrDefault<crt_Alloc.mod_Vec.Impl_Core_Default_Default_for_Vec_T<V>>().m_Push(inner.Current.Item2);
#endif
        return map;
    }
}
