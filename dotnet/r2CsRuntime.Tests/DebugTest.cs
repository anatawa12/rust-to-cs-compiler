using VrcGetVpm;
using static r2CsRuntime.Helpers;

namespace r2CsRuntime.Tests;

// `{:?}` of builtin types and runtime collections; derive(Debug) is in tests/fixtures/run/run_debug/.
public class DebugTest
{
    private static string Debug<T, W>(T value) where W : struct, crt_Core.mod_Fmt.t_Debug<T> =>
        FmtHelper.Debug<T, W>(value);

    [Fact]
    public void Primitives()
    {
        Assert.Equal("true", Debug<bool, BoolDebug>(true));
        Assert.Equal("-5", Debug<int, I32Debug>(-5));
        Assert.Equal("255", Debug<byte, U8Debug>(255));
        Assert.Equal("18446744073709551615", Debug<ulong, U64Debug>(ulong.MaxValue));
        Assert.Equal("1.0", Debug<double, F64Debug>(1.0));
        Assert.Equal("0.1", Debug<double, F64Debug>(0.1));
        Assert.Equal("1e20", Debug<double, F64Debug>(1e20));
        Assert.Equal("1e-7", Debug<double, F64Debug>(1e-7));
        Assert.Equal("NaN", Debug<double, F64Debug>(double.NaN));
        Assert.Equal("-inf", Debug<double, F64Debug>(double.NegativeInfinity));
        Assert.Equal("'a'", Debug<Rune, CharDebug>((Rune)'a'));
        Assert.Equal("'\\''", Debug<Rune, CharDebug>((Rune)'\''));
        Assert.Equal("'\"'", Debug<Rune, CharDebug>((Rune)'"'));
    }

    [Fact]
    public void Strings()
    {
        Assert.Equal("\"a\\tb\\n\\\"c\\\" \\\\ \\u{1b} é\"", Debug<RustStr, StrDebug>(Str("a\tb\n\"c\" \\ \u001b é")));
        Assert.Equal("\"it's\"", Debug<RustStr, StrDebug>(Str("it's")));
    }

    [Fact]
    public void Tuples()
    {
        Assert.Equal("()", Debug<ValueTuple, UnitDebug>(default));
        Assert.Equal("(1, \"a\")", Debug<(int, RustStr), crt_Core.mod_Fmt.Impl_Core_Fmt_Debug_for_Tuple_U_T<int, RustStr, I32Debug, StrDebug>>((1, Str("a"))));
        Assert.Equal("(1,)", Debug<ValueTuple<int>, crt_Core.mod_Fmt.Impl_Core_Fmt_Debug_for_Tuple_T<int, I32Debug>>(ValueTuple.Create(1)));
    }

    [Fact]
    public void Collections()
    {
        var vec = NewVec((Str("a"), (ushort)1), (Str("b"), (ushort)2));
        Assert.Equal("[(\"a\", 1), (\"b\", 2)]", Debug<crt_Alloc.mod_Vec.s_Vec<(RustStr, ushort)>,
            crt_Alloc.mod_Vec.Impl_Core_Fmt_Debug_for_Vec_T<(RustStr, ushort), crt_Core.mod_Fmt.Impl_Core_Fmt_Debug_for_Tuple_U_T<RustStr, ushort, StrDebug, U16Debug>>>(vec));
        Assert.Equal("[]", Debug<crt_Alloc.mod_Vec.s_Vec<int>, crt_Alloc.mod_Vec.Impl_Core_Fmt_Debug_for_Vec_T<int, I32Debug>>(NewVec<int>()));

        var map = crt_Indexmap.mod_Map.s_IndexMap<RustStr, int>.m_New();
        map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("x"), 1);
        map.m_Insert<StrHash, StrEq, StrPartialEq>(Str("y"), 2);
        Assert.Equal("{\"x\": 1, \"y\": 2}", Debug<crt_Indexmap.mod_Map.s_IndexMap<RustStr, int>,
            crt_Indexmap.mod_Map.Impl_Core_Fmt_Debug_for_IndexMap_K_V<RustStr, int, StrDebug, I32Debug>>(map));

        var set = crt_Std.mod_Collections.mod_Hash.mod_Set.s_HashSet<uint>.m_New();
        set.m_Insert<U32Eq, U32PartialEq, U32Hash>(3);
        Assert.Equal("{3}", Debug<crt_Std.mod_Collections.mod_Hash.mod_Set.s_HashSet<uint>,
            crt_Std.mod_Collections.mod_Hash.mod_Set.Impl_Core_Fmt_Debug_for_HashSet_T<uint, U32Debug>>(set));

        Assert.Equal("Some([1])", Debug<crt_Core.mod_Option.s_Option<crt_Alloc.mod_Vec.s_Vec<int>>,
            crt_Core.mod_Option.Impl_Core_Fmt_Debug_for_Option_T<crt_Alloc.mod_Vec.s_Vec<int>, crt_Alloc.mod_Vec.Impl_Core_Fmt_Debug_for_Vec_T<int, I32Debug>>>(
            crt_Core.mod_Option.s_Option<crt_Alloc.mod_Vec.s_Vec<int>>.v_Some.ctor(NewVec(1))));
        Assert.Equal("None", Debug<crt_Core.mod_Option.s_Option<int>, crt_Core.mod_Option.Impl_Core_Fmt_Debug_for_Option_T<int, I32Debug>>(
            crt_Core.mod_Option.s_Option<int>.v_None.instance));
    }

    [Fact]
    public void Path()
    {
        Assert.Equal("\"dir/a b\"", Debug<crt_Std.mod_Path.s_Path, crt_Std.mod_Path.Impl_Core_Fmt_Debug_for_Path>(crt_Std.mod_Path.s_Path.m_New(Str("dir/a b"))));
    }

    [Fact]
    public void FloatDisplay()
    {
        Assert.Equal("1", FmtHelper.Display<double, F64Display>(1.0));
        Assert.Equal("0.1", FmtHelper.Display<double, F64Display>(0.1));
        Assert.Equal("100000000000000000000", FmtHelper.Display<double, F64Display>(1e20));
        Assert.Equal("0.0000001", FmtHelper.Display<double, F64Display>(1e-7));
        Assert.Equal("-1.5", FmtHelper.Display<double, F64Display>(-1.5));
    }
}
