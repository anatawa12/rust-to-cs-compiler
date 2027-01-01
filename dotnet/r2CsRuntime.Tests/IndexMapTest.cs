using System.Collections.Generic;
using VrcGetVpm;
using static r2CsRuntime.Helpers;
using Map = VrcGetVpm.crt_Indexmap.mod_Map;

namespace r2CsRuntime.Tests;

public class IndexMapTest
{
    private static Map.s_IndexMap<string, uint> Sample()
    {
        var map = Map.s_IndexMap<string, uint>.m_New();
#if R2CS_DEFAULT_KEYS
        map.m_Insert("a", 1);
        map.m_Insert("b", 2);
        map.m_Insert("c", 3);
        map.m_Insert("d", 4);
#else
        map.m_Insert<StrHash, StrEq>("a", 1);
        map.m_Insert<StrHash, StrEq>("b", 2);
        map.m_Insert<StrHash, StrEq>("c", 3);
        map.m_Insert<StrHash, StrEq>("d", 4);
#endif
        return map;
    }

    private static string Keys<V>(Map.s_IndexMap<string, V> map) =>
        string.Join(",", map.Select(x => x.Item1.ToString()));

    private static T? Unwrap<T>(crt_Core.mod_Option.s_Option<T> option) where T : struct =>
        option is { has: true } some ? some.f_0 : null;

    [Fact]
    public void InsertGetKeepsOrder()
    {
        var map = Sample();
        Assert.Equal(4u, (uint)map.m_Len());
#if R2CS_DEFAULT_KEYS
        Assert.Equal(2u, Unwrap(map.m_Get<string>("b")));
        Assert.Null(Unwrap(map.m_Get<string>("x")));
        Assert.True(map.m_ContainsKey<string>("d"));
#else
        Assert.Equal(2u, Unwrap(map.m_Get<string, StrHash, StrEquivStr>("b")));
        Assert.Null(Unwrap(map.m_Get<string, StrHash, StrEquivStr>("x")));
        Assert.True(map.m_ContainsKey<string, StrHash, StrEquivStr>("d"));
#endif
        Assert.Equal("a,b,c,d", Keys(map));
    }

    [Fact]
    public void InsertExistingReplacesValueInPlace()
    {
        var map = Sample();
#if R2CS_DEFAULT_KEYS
        Assert.Equal(2u, Unwrap(map.m_Insert("b", 20)));
        Assert.Equal(20u, Unwrap(map.m_Get<string>("b")));
#else
        Assert.Equal(2u, Unwrap(map.m_Insert<StrHash, StrEq>("b", 20)));
        Assert.Equal(20u, Unwrap(map.m_Get<string, StrHash, StrEquivStr>("b")));
#endif
        Assert.Equal("a,b,c,d", Keys(map));
    }

    [Fact]
    public void ShiftRemoveKeepsOrder()
    {
        var map = Sample();
#if R2CS_DEFAULT_KEYS
        Assert.Equal(2u, Unwrap(map.m_ShiftRemove<string>("b")));
#else
        Assert.Equal(2u, Unwrap(map.m_ShiftRemove<string, StrHash, StrEquivStr>("b")));
#endif
        Assert.Equal("a,c,d", Keys(map));
        // indices of the shifted entries are updated
#if R2CS_DEFAULT_KEYS
        Assert.Equal(3u, Unwrap(map.m_Get<string>("c")));
        Assert.Equal(4u, Unwrap(map.m_Get<string>("d")));
        Assert.Null(Unwrap(map.m_ShiftRemove<string>("b")));
#else
        Assert.Equal(3u, Unwrap(map.m_Get<string, StrHash, StrEquivStr>("c")));
        Assert.Equal(4u, Unwrap(map.m_Get<string, StrHash, StrEquivStr>("d")));
        Assert.Null(Unwrap(map.m_ShiftRemove<string, StrHash, StrEquivStr>("b")));
#endif
    }

    [Fact]
    public void SwapRemoveMovesLast()
    {
        var map = Sample();
#if R2CS_DEFAULT_KEYS
        Assert.Equal(1u, Unwrap(map.m_SwapRemove<string>("a")));
#else
        Assert.Equal(1u, Unwrap(map.m_SwapRemove<string, StrHash, StrEquivStr>("a")));
#endif
        Assert.Equal("d,b,c", Keys(map));
#if R2CS_DEFAULT_KEYS
        Assert.Equal(4u, Unwrap(map.m_Get<string>("d")));
#else
        Assert.Equal(4u, Unwrap(map.m_Get<string, StrHash, StrEquivStr>("d")));
#endif
    }

    [Fact]
    public void LookupByOwnedStringKey()
    {
        // `IndexMap<String, _>` looked up by `&str` (`String: Borrow<str>`)
        var map = Map.s_IndexMap<string, uint>.m_New();
#if R2CS_DEFAULT_KEYS
        map.m_Insert("key", 7);
        Assert.Equal(7u, Unwrap(map.m_Get<string>("key")));
        Assert.Equal(7u, Unwrap(map.m_Get<string>("key")));
#else
        map.m_Insert<StringHash, StringEq>("key", 7);
        Assert.Equal(7u, Unwrap(map.m_Get<string, StrHash, StrEquivString>("key")));
        Assert.Equal(7u, Unwrap(map.m_Get<string, StringHash, StringEquivString>("key")));
#endif
    }

    [Fact]
    public void CloneIsIndependent()
    {
        var map = Sample();
        var cloned = default(crt_Indexmap.mod_Map.Impl_Core_Clone_Clone_for_IndexMap_K_V<string, uint,
            crt_Core.mod_Clone.mod_Impls.Impl_Core_Clone_Clone_for_Ref_T<string>, crt_Core.mod_Clone.mod_Impls.Impl_Core_Clone_Clone_for_u32>).m_Clone(map);
#if R2CS_DEFAULT_KEYS
        cloned.m_Insert("e", 5);
        cloned.m_ShiftRemove<string>("a");
#else
        cloned.m_Insert<StrHash, StrEq>("e", 5);
        cloned.m_ShiftRemove<string, StrHash, StrEquivStr>("a");
#endif
        Assert.Equal("a,b,c,d", Keys(map));
        Assert.Equal("b,c,d,e", Keys(cloned));
#if R2CS_DEFAULT_KEYS
        Assert.Equal(5u, Unwrap(cloned.m_Get<string>("e")));
#else
        Assert.Equal(5u, Unwrap(cloned.m_Get<string, StrHash, StrEquivStr>("e")));
#endif
    }

    [Fact]
    public void FromIterKeysValuesRetain()
    {
        var pairs = new List<(string, uint)> { ("x", 1), ("y", 2), ("x", 3) };
        var map = default(Map.Impl_Core_Iter_Traits_Collect_FromIterator_Tuple_K_V_for_IndexMap_K_V<string, uint, StrHash, StrEq>).m_FromIter(pairs.GetEnumerator());
        Assert.Equal("x,y", Keys(map));
#if R2CS_DEFAULT_KEYS
        Assert.Equal(3u, Unwrap(map.m_Get<string>("x")));
#else
        Assert.Equal(3u, Unwrap(map.m_Get<string, StrHash, StrEquivStr>("x")));
#endif
        Assert.Equal(new uint[] { 3, 2 }, Enumerate(map.m_Values()));
        map.m_Retain((_, v) => v != 3);
        Assert.Equal("y", Keys(map));
#if R2CS_DEFAULT_KEYS
        Assert.Equal(2u, Unwrap(map.m_Get<string>("y")));
        Assert.Null(Unwrap(map.m_Get<string>("x")));
#else
        Assert.Equal(2u, Unwrap(map.m_Get<string, StrHash, StrEquivStr>("y")));
        Assert.Null(Unwrap(map.m_Get<string, StrHash, StrEquivStr>("x")));
#endif
    }

    [Fact]
    public void IteratorsHaveLenAndNextBack()
    {
        var map = Sample();
        var keys = map.m_Keys();
        Assert.Equal((usize)4, keys.m_Len());
        Assert.Equal("d", keys.m_NextBack().m_Unwrap());
        Assert.Equal(new[] { "a", "b", "c" }, Enumerate(keys));
        Assert.Empty(Enumerate(Map.s_IndexMap<string, uint>.m_New().m_Iter()));
    }

    // the indices of the entries after the removed one, and of the moved one, are updated
    [Fact]
    public void IndicesAfterRemoval()
    {
        var map = Sample();
#if R2CS_DEFAULT_KEYS
        map.m_ShiftRemove<string>("b");
#else
        map.m_ShiftRemove<string, StrHash, StrEquivStr>("b");
#endif
        foreach (var key in new[] { "a", "c", "d" })
#if R2CS_DEFAULT_KEYS
            Assert.Equal(Sample().m_Get<string>(key).m_Unwrap(),
                map.m_Get<string>(key).m_Unwrap());
        map.m_SwapRemove<string>("a");
#else
            Assert.Equal(Sample().m_Get<string, StrHash, StrEquivStr>(key).m_Unwrap(),
                map.m_Get<string, StrHash, StrEquivStr>(key).m_Unwrap());
        map.m_SwapRemove<string, StrHash, StrEquivStr>("a");
#endif
        Assert.Equal("d,c", Keys(map));
#if R2CS_DEFAULT_KEYS
        map.m_Insert("c", 30);
        map.m_Insert("b", 20);
#else
        map.m_Insert<StrHash, StrEq>("c", 30);
        map.m_Insert<StrHash, StrEq>("b", 20);
#endif
        Assert.Equal("d,c,b", Keys(map));
#if R2CS_DEFAULT_KEYS
        Assert.Equal(30u, Unwrap(map.m_Get<string>("c")));
#else
        Assert.Equal(30u, Unwrap(map.m_Get<string, StrHash, StrEquivStr>("c")));
#endif
    }

    private static List<T> Enumerate<T>(IEnumerator<T> e)
    {
        var list = new List<T>();
        while (e.MoveNext()) list.Add(e.Current);
        return list;
    }
}
