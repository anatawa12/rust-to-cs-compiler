using VrcGetVpm;
using static r2CsRuntime.Helpers;
using Map = VrcGetVpm.crt_Indexmap.mod_Map;

namespace r2CsRuntime.Tests;

public class IndexMapTest
{
    private static Map.s_IndexMap<RustStr, uint> Sample()
    {
        var map = Map.s_IndexMap<RustStr, uint>.m_New();
        map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("a"), 1);
        map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("b"), 2);
        map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("c"), 3);
        map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("d"), 4);
        return map;
    }

    private static string Keys<V>(Map.s_IndexMap<RustStr, V> map) =>
        string.Join(",", map.Select(x => x.Item1.ToString()));

    private static T? Unwrap<T>(crt_Core.mod_Option.s_Option<T> option) where T : struct =>
        option.Value is crt_Core.mod_Option.s_Option<T>.v_Some some ? some.f_0 : null;

    [Fact]
    public void InsertGetKeepsOrder()
    {
        var map = Sample();
        Assert.Equal(4u, (uint)map.m_Len());
        Assert.Equal(2u, Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("b"))));
        Assert.Null(Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("x"))));
        Assert.True(map.m_ContainsKey<RustStr, StrHash, StrEquivStr>(Str("d")));
        Assert.Equal("a,b,c,d", Keys(map));
    }

    [Fact]
    public void InsertExistingReplacesValueInPlace()
    {
        var map = Sample();
        Assert.Equal(2u, Unwrap(map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("b"), 20)));
        Assert.Equal(20u, Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("b"))));
        Assert.Equal("a,b,c,d", Keys(map));
    }

    [Fact]
    public void ShiftRemoveKeepsOrder()
    {
        var map = Sample();
        Assert.Equal(2u, Unwrap(map.m_ShiftRemove<RustStr, StrHash, StrEquivStr>(Str("b"))));
        Assert.Equal("a,c,d", Keys(map));
        // indices of the shifted entries are updated
        Assert.Equal(3u, Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("c"))));
        Assert.Equal(4u, Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("d"))));
        Assert.Null(Unwrap(map.m_ShiftRemove<RustStr, StrHash, StrEquivStr>(Str("b"))));
    }

    [Fact]
    public void SwapRemoveMovesLast()
    {
        var map = Sample();
        Assert.Equal(1u, Unwrap(map.m_SwapRemove<RustStr, StrHash, StrEquivStr>(Str("a"))));
        Assert.Equal("d,b,c", Keys(map));
        Assert.Equal(4u, Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("d"))));
    }

    [Fact]
    public void LookupByOwnedStringKey()
    {
        // `IndexMap<String, _>` looked up by `&str` (`String: Borrow<str>`)
        var map = Map.s_IndexMap<crt_Alloc.mod_String.s_String, uint>.m_New();
        map.m_Insert<StringHash, StringEq, StringPartialEq>((crt_Alloc.mod_String.s_String)"key", 7);
        Assert.Equal(7u, Unwrap(map.m_Get<RustStr, StrHash, StrEquivString>(Str("key"))));
        Assert.Equal(7u, Unwrap(map.m_Get<crt_Alloc.mod_String.s_String, StringHash, StringEquivString>((crt_Alloc.mod_String.s_String)"key")));
    }

    [Fact]
    public void CloneIsIndependent()
    {
        var map = Sample();
        var cloned = default(crt_Indexmap.mod_Map.Impl_Core_Clone_Clone_for_IndexMap_K_V<RustStr, uint,
            crt_Core.mod_Clone.mod_Impls.Impl_Core_Clone_Clone_for_Ref_T<RustStr>, crt_Core.mod_Clone.mod_Impls.Impl_Core_Clone_Clone_for_u32>).m_Clone(map);
        cloned.m_Insert<StrHash, StrEq, StrPartialEq>(Str("e"), 5);
        cloned.m_ShiftRemove<RustStr, StrHash, StrEquivStr>(Str("a"));
        Assert.Equal("a,b,c,d", Keys(map));
        Assert.Equal("b,c,d,e", Keys(cloned));
        Assert.Equal(5u, Unwrap(cloned.m_Get<RustStr, StrHash, StrEquivStr>(Str("e"))));
    }

    [Fact]
    public void FromIterKeysValuesRetain()
    {
        var pairs = new List<(RustStr, uint)> { (Str("x"), 1), (Str("y"), 2), (Str("x"), 3) };
        var map = default(Map.Impl_Core_Iter_Traits_Collect_FromIterator_Tuple_K_V_for_IndexMap_K_V<RustStr, uint, StrHash, StrEq, StrPartialEq>).m_FromIter(pairs.GetEnumerator());
        Assert.Equal("x,y", Keys(map));
        Assert.Equal(3u, Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("x"))));
        Assert.Equal(new uint[] { 3, 2 }, Enumerate(map.m_Values()));
        map.m_Retain((_, v) => v != 3);
        Assert.Equal("y", Keys(map));
        Assert.Equal(2u, Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("y"))));
        Assert.Null(Unwrap(map.m_Get<RustStr, StrHash, StrEquivStr>(Str("x"))));
    }

    private static List<T> Enumerate<T>(IEnumerator<T> e)
    {
        var list = new List<T>();
        while (e.MoveNext()) list.Add(e.Current);
        return list;
    }
}
