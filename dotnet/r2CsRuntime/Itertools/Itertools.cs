#nullable enable
using System;
using System.Collections.Generic;

namespace VrcGetVpm;

// Methods of itertools' `Itertools` trait, as extension methods on iterators.
public static class ItertoolsExt
{
    extension<T>(IEnumerator<T> self)
    {
        public crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, crt_Alloc.mod_Vec.s_Vec<T>> m_IntoGroupMapBy<K>(Func<T, K> keySelector)
        {
            var map = crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, crt_Alloc.mod_Vec.s_Vec<T>>.m_New();
            using var inner = self;
            while (inner.MoveNext())
                map.m_Entry(keySelector(inner.Current)).m_OrDefault().m_Push(inner.Current);
            return map;
        }
    }

    extension<K, V>(IEnumerator<(K, V)> self)
    {
        public crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, crt_Alloc.mod_Vec.s_Vec<V>> m_IntoGroupMap()
        {
            var map = crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<K, crt_Alloc.mod_Vec.s_Vec<V>>.m_New();
            using var inner = self;
            while (inner.MoveNext())
                map.m_Entry(inner.Current.Item1).m_OrDefault().m_Push(inner.Current.Item2);
            return map;
        }
    }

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
                    case crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Ok { f_0: crt_Core.mod_Option.s_Option<T>.v_Some { f_0: var value } }:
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
