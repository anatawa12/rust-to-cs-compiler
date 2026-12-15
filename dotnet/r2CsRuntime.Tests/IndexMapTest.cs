using VrcGetVpm;
using static r2CsRuntime.Helpers;
using Map = VrcGetVpm.crt_Indexmap.mod_Map;

namespace r2CsRuntime.Tests;

public class IndexMapTest
{
    private static Map.s_IndexMap<RustStr, uint> Sample()
    {
        var map = Map.s_IndexMap<RustStr, uint>.m_New();
        map.m_Insert(Str("a"u8), 1);
        map.m_Insert(Str("b"u8), 2);
        map.m_Insert(Str("c"u8), 3);
        map.m_Insert(Str("d"u8), 4);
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
        Assert.Equal(2u, Unwrap(map.m_Get(Str("b"u8))));
        Assert.Null(Unwrap(map.m_Get(Str("x"u8))));
        Assert.True(map.m_ContainsKey(Str("d"u8)));
        Assert.Equal("a,b,c,d", Keys(map));
    }

    [Fact]
    public void InsertExistingReplacesValueInPlace()
    {
        var map = Sample();
        Assert.Equal(2u, Unwrap(map.m_Insert(Str("b"u8), 20)));
        Assert.Equal(20u, Unwrap(map.m_Get(Str("b"u8))));
        Assert.Equal("a,b,c,d", Keys(map));
    }

    [Fact]
    public void ShiftRemoveKeepsOrder()
    {
        var map = Sample();
        Assert.Equal(2u, Unwrap(map.m_ShiftRemove(Str("b"u8))));
        Assert.Equal("a,c,d", Keys(map));
        // indices of the shifted entries are updated
        Assert.Equal(3u, Unwrap(map.m_Get(Str("c"u8))));
        Assert.Equal(4u, Unwrap(map.m_Get(Str("d"u8))));
        Assert.Null(Unwrap(map.m_ShiftRemove(Str("b"u8))));
    }

    [Fact]
    public void SwapRemoveMovesLast()
    {
        var map = Sample();
        Assert.Equal(1u, Unwrap(map.m_SwapRemove(Str("a"u8))));
        Assert.Equal("d,b,c", Keys(map));
        Assert.Equal(4u, Unwrap(map.m_Get(Str("d"u8))));
    }

    [Fact]
    public void LookupByOwnedStringKey()
    {
        // `IndexMap<String, _>` looked up by `&str` (`String: Borrow<str>`)
        var map = Map.s_IndexMap<crt_Alloc.mod_String.s_String, uint>.m_New();
        map.m_Insert(Str("key"u8).m_ToOwned(), 7);
        Assert.Equal(7u, Unwrap(map.m_Get(Str("key"u8))));
        Assert.Equal(7u, Unwrap(map.m_Get(Str("key"u8).m_ToOwned())));
    }

    [Fact]
    public void CloneIsIndependent()
    {
        var map = Sample();
        var cloned = map.m_Clone();
        cloned.m_Insert(Str("e"u8), 5);
        cloned.m_ShiftRemove(Str("a"u8));
        Assert.Equal("a,b,c,d", Keys(map));
        Assert.Equal("b,c,d,e", Keys(cloned));
        Assert.Equal(5u, Unwrap(cloned.m_Get(Str("e"u8))));
    }

    [Fact]
    public void FromIterKeysValuesRetain()
    {
        var pairs = new List<(RustStr, uint)> { (Str("x"u8), 1), (Str("y"u8), 2), (Str("x"u8), 3) };
        var map = Map.s_IndexMap<RustStr, uint>.m_FromIter(pairs.GetEnumerator());
        Assert.Equal("x,y", Keys(map));
        Assert.Equal(3u, Unwrap(map.m_Get(Str("x"u8))));
        Assert.Equal(new uint[] { 3, 2 }, Enumerate(map.m_Values()));
        map.m_Retain((_, v) => v != 3);
        Assert.Equal("y", Keys(map));
        Assert.Equal(2u, Unwrap(map.m_Get(Str("y"u8))));
        Assert.Null(Unwrap(map.m_Get(Str("x"u8))));
    }

    private static List<T> Enumerate<T>(IEnumerator<T> e)
    {
        var list = new List<T>();
        while (e.MoveNext()) list.Add(e.Current);
        return list;
    }
}
