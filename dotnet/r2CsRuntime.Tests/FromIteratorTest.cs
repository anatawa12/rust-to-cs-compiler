using System.Collections.Generic;
using VrcGetVpm;
using Collect = VrcGetVpm.crt_Core.mod_Iter.mod_Traits.mod_Collect;
using Map = VrcGetVpm.crt_Std.mod_Collections.mod_Hash.mod_Map;
using Set = VrcGetVpm.crt_Std.mod_Collections.mod_Hash.mod_Set;
using IndexMap = VrcGetVpm.crt_Indexmap.mod_Map;
using Vec = VrcGetVpm.crt_Alloc.mod_Vec;
using VecDeque = VrcGetVpm.crt_Alloc.mod_Collections.mod_VecDeque;

namespace r2CsRuntime.Tests;

// `fn f<B: FromIterator<A>>() -> B { iter.collect() }` is emitted as `default(W_B_FromIterator_A).m_FromIter(iter)`.
public class FromIteratorTest
{
    private static B Collect<B, A, W>(IEnumerable<A> items)
        where W : struct, Collect.t_FromIterator<B, A> =>
        default(W).m_FromIter(items.GetEnumerator());

    [Fact]
    public void CollectThroughWitnesses()
    {
        int[] items = [1, 2, 2, 3];
#if R2CS_CS_LISTS
        Assert.Equal(4u, (uint)Collect<List<int>, int, Vec.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_Vec_T<int>>(items).m_Len());
#else
        Assert.Equal(4u, (uint)Collect<Vec.s_Vec<int>, int, Vec.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_Vec_T<int>>(items).m_Len());
#endif
        Assert.Equal(4, Collect<VecDeque.s_VecDeque<int>, int, VecDeque.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_VecDeque_T<int>>(items).Count());
        Assert.Equal(3u, (uint)Collect<Set.s_HashSet<int>, int, Set.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_HashSet_T<int, I32Eq, I32Hash>>(items).m_Len());

        var pairs = items.Select(x => (x, x * 10)).ToArray();
        Assert.Equal(3u, (uint)Collect<Map.s_HashMap<int, int>, (int, int), Map.Impl_Core_Iter_Traits_Collect_FromIterator_Tuple_K_V_for_HashMap_K_V<int, int, I32Eq, I32Hash>>(pairs).m_Len());
        Assert.Equal(3u, (uint)Collect<IndexMap.s_IndexMap<int, int>, (int, int), IndexMap.Impl_Core_Iter_Traits_Collect_FromIterator_Tuple_K_V_for_IndexMap_K_V<int, int, I32Hash, I32Eq>>(pairs).m_Len());
    }
}
