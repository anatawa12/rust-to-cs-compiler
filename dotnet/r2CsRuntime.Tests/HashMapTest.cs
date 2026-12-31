using System.Collections.Generic;
using VrcGetVpm;
using static r2CsRuntime.Helpers;
using Map = VrcGetVpm.crt_Std.mod_Collections.mod_Hash.mod_Map;
using Set = VrcGetVpm.crt_Std.mod_Collections.mod_Hash.mod_Set;
using Vec = VrcGetVpm.crt_Alloc.mod_Vec;

namespace r2CsRuntime.Tests;

public class HashMapTest
{
    private static T? Unwrap<T>(crt_Core.mod_Option.s_Option<T> option) where T : struct =>
        option is { has: true } some ? some.f_0 : null;

    private static List<T> Enumerate<T>(IEnumerator<T> e)
    {
        var list = new List<T>();
        while (e.MoveNext()) list.Add(e.Current);
        return list;
    }

    [Fact]
    public void InsertGetRemoveIndex()
    {
        var map = Map.s_HashMap<string, uint>.m_New();
        Assert.Null(Unwrap(map.m_Insert<StrEq, StrHash>("a", 1)));
        Assert.Equal(1u, Unwrap(map.m_Insert<StrEq, StrHash>("a", 2)));
        Assert.Equal(2u, default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<string, string, uint, StrEq, StrHash, StrBorrowStr, StrEq, StrHash>).m_Index(map, "a"));
        Assert.Equal(2u, Unwrap(map.m_Remove<string, StrEq, StrHash, StrBorrowStr, StrHash, StrEq>("a")));
        Assert.True(map.m_IsEmpty());
        Assert.Throws<PanicException>(() => default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<string, string, uint, StrEq, StrHash, StrBorrowStr, StrEq, StrHash>).m_Index(map, "a"));
    }

    [Fact]
    public void EntryOrDefaultAndOrInsert()
    {
#if R2CS_CS_LISTS
        var map = Map.s_HashMap<string, List<uint>>.m_New();
#else
        var map = Map.s_HashMap<string, Vec.s_Vec<uint>>.m_New();
#endif
        map.m_Entry<StrEq, StrHash>("a").m_OrDefault<Vec.Impl_Core_Default_Default_for_Vec_T<uint>>().m_Push(1u);
        map.m_Entry<StrEq, StrHash>("a").m_OrDefault<Vec.Impl_Core_Default_Default_for_Vec_T<uint>>().m_Push(2u);
#if R2CS_CS_LISTS
        Assert.Equal(new uint[] { 1, 2 }, Enumerate(default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<string, string, List<uint>, StrEq, StrHash, StrBorrowStr, StrEq, StrHash>).m_Index(map, "a").m_Iter()));
#else
        Assert.Equal(new uint[] { 1, 2 }, Enumerate(default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<string, string, Vec.s_Vec<uint>, StrEq, StrHash, StrBorrowStr, StrEq, StrHash>).m_Index(map, "a").m_Iter()));
#endif

        var counts = Map.s_HashMap<string, uint>.m_New();
        Assert.Equal(0u, counts.m_Entry<StrEq, StrHash>("x").m_OrDefault<VrcGetVpm.crt_Core.mod_Default.Impl_Core_Default_Default_for_u32>());
        Assert.Equal(0u, counts.m_Entry<StrEq, StrHash>("x").m_OrInsert(5));
        Assert.Equal(7u, counts.m_Entry<StrEq, StrHash>("y").m_OrInsert(7));
    }

    [Fact]
    public void OccupiedEntryInsertReplaces()
    {
        var map = Map.s_HashMap<string, uint>.m_New();
        map.m_Insert<StrEq, StrHash>("a", 1);
        var entry = map.m_Entry<StrEq, StrHash>("a");
        var occupied = Assert.IsType<Map.s_Entry<string, uint>.v_Occupied>(entry.Value).f_0;
        Assert.Equal(1u, occupied.m_Insert(10));
        Assert.Equal(10u, occupied.m_Get());
        Assert.Equal(10u, default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<string, string, uint, StrEq, StrHash, StrBorrowStr, StrEq, StrHash>).m_Index(map, "a"));
    }

    [Fact]
    public void HashSetOperations()
    {
        var set = default(Set.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_HashSet_T<string, StrEq, StrHash>).m_FromIter(new[] { "a", "b", "a" }.m_IntoIter()); // the caller calls into_iter
        Assert.Equal(2u, (uint)set.m_Len());
        Assert.True(set.m_Contains<string, StrEq, StrHash, StrBorrowStr, StrHash, StrEq>("b"));
        Assert.False(set.m_Insert<StrEq, StrHash>("b"));
        Assert.True(set.m_Insert<StrEq, StrHash>("c"));
        Assert.True(set.m_Remove<string, StrEq, StrHash, StrBorrowStr, StrHash, StrEq>("a"));
        Assert.False(set.m_Contains<string, StrEq, StrHash, StrBorrowStr, StrHash, StrEq>("a"));

        var drained = Enumerate(set.m_Drain()).Select(x => x.ToString()).OrderBy(x => x);
        Assert.Equal(new[] { "b", "c" }, drained);
        Assert.True(set.m_IsEmpty());
        Assert.False(set.m_Contains<string, StrEq, StrHash, StrBorrowStr, StrHash, StrEq>("b"));
    }
}
