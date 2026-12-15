using VrcGetVpm;
using Collect = VrcGetVpm.crt_Core.mod_Iter.mod_Traits.mod_Collect;
using Map = VrcGetVpm.crt_Std.mod_Collections.mod_Hash.mod_Map;
using Set = VrcGetVpm.crt_Std.mod_Collections.mod_Hash.mod_Set;
using IndexMap = VrcGetVpm.crt_Indexmap.mod_Map;
using Vec = VrcGetVpm.crt_Alloc.mod_Vec;
using VecDeque = VrcGetVpm.crt_Alloc.mod_Collections.mod_VecDeque;

namespace r2CsRuntime.Tests;

// `fn f<B: FromIterator<A>>() -> B { iter.collect() }` is emitted as `default(P_B_statics).m_FromIter(iter)`.
public class FromIteratorTest
{
    private static B Collect<B, BStatics, A>(IEnumerable<A> items)
        where B : Collect.t_FromIterator<B, BStatics, A>
        where BStatics : struct, Collect.t_FromIterator<B, BStatics, A>.Statics =>
        default(BStatics).m_FromIter(items.GetEnumerator());

    [Fact]
    public void CollectThroughStatics()
    {
        int[] items = [1, 2, 2, 3];
        Assert.Equal(4u, (uint)Collect<Vec.s_Vec<int>, Vec.s_Vec<int>.Statics, int>(items).m_Len());
        Assert.Equal(4, Collect<VecDeque.s_VecDeque<int>, VecDeque.s_VecDeque<int>.Statics, int>(items).Count());
        Assert.Equal(3u, (uint)Collect<Set.s_HashSet<int>, Set.s_HashSet<int>.Statics, int>(items).m_Len());

        var pairs = items.Select(x => (x, x * 10)).ToArray();
        Assert.Equal(3u, (uint)Collect<Map.s_HashMap<int, int>, Map.s_HashMap<int, int>.Statics, (int, int)>(pairs).m_Len());
        Assert.Equal(3u, (uint)Collect<IndexMap.s_IndexMap<int, int>, IndexMap.s_IndexMap<int, int>.Statics, (int, int)>(pairs).m_Len());
    }
}
