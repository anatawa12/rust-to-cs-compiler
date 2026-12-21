using VrcGetVpm;
using static r2CsRuntime.Helpers;

namespace r2CsRuntime.Tests;

// `{:?}` of builtin types and runtime collections; derive(Debug) is in tests/fixtures/run/run_debug/.
public class DebugTest
{
    private static string Debug<T>(T value) => DebugHelper.ToDebugString(value).ToString();

    [Fact]
    public void Primitives()
    {
        Assert.Equal("true", Debug(true));
        Assert.Equal("-5", Debug(-5));
        Assert.Equal("255", Debug((byte)255));
        Assert.Equal("18446744073709551615", Debug(ulong.MaxValue));
        Assert.Equal("1.0", Debug(1.0));
        Assert.Equal("0.1", Debug(0.1));
        Assert.Equal("1e20", Debug(1e20));
        Assert.Equal("1e-7", Debug(1e-7));
        Assert.Equal("NaN", Debug(double.NaN));
        Assert.Equal("-inf", Debug(double.NegativeInfinity));
        Assert.Equal("'a'", Debug((Rune)'a'));
        Assert.Equal("'\\''", Debug((Rune)'\''));
        Assert.Equal("'\"'", Debug((Rune)'"'));
    }

    [Fact]
    public void Strings()
    {
        Assert.Equal("\"a\\tb\\n\\\"c\\\" \\\\ \\u{1b} é\"", Debug(Str("a\tb\n\"c\" \\ \u001b é")));
        Assert.Equal("\"it's\"", Debug(Str("it's")));
    }

    [Fact]
    public void Tuples()
    {
        Assert.Equal("()", Debug(default(ValueTuple)));
        Assert.Equal("(1, \"a\")", Debug((1, Str("a"))));
        Assert.Equal("(1,)", Debug(ValueTuple.Create(1)));
        Assert.Equal("(1, 2, 3, 4, 5, 6, 7, 8, 9)", Debug((1, 2, 3, 4, 5, 6, 7, 8, 9)));
    }

    [Fact]
    public void Collections()
    {
        var vec = NewVec((Str("a"), (ushort)1), (Str("b"), (ushort)2));
        Assert.Equal("[(\"a\", 1), (\"b\", 2)]", Debug(vec));
        Assert.Equal("[]", Debug(NewVec<int>()));
        Assert.Equal("[1, 2]", Debug(new[] { 1, 2 }));

        var map = crt_Indexmap.mod_Map.s_IndexMap<RustStr, int>.m_New();
        map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("x"), 1);
        map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("y"), 2);
        Assert.Equal("{\"x\": 1, \"y\": 2}", Debug(map));

        var set = crt_Std.mod_Collections.mod_Hash.mod_Set.s_HashSet<uint>.m_New();
        set.m_Insert<U32Eq, U32PartialEq, U32Hash>(3);
        Assert.Equal("{3}", Debug(set));

        Assert.Equal("Some([1])", Debug(crt_Core.mod_Option.s_Option<crt_Alloc.mod_Vec.s_Vec<int>>.v_Some.ctor(NewVec(1))));
        Assert.Equal("None", Debug(crt_Core.mod_Option.s_Option<int>.v_None.instance));
    }

    [Fact]
    public void Path()
    {
        Assert.Equal("\"dir/a b\"", Debug(crt_Std.mod_Path.s_Path.m_New(Str("dir/a b"))));
    }
}
