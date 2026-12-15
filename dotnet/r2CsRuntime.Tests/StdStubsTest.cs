using VrcGetVpm;
using static r2CsRuntime.Helpers;
using PathMod = VrcGetVpm.crt_Std.mod_Path;
using OsStrMod = VrcGetVpm.crt_Std.mod_Ffi.mod_OsStr;
using Time = VrcGetVpm.crt_Std.mod_Time;

namespace r2CsRuntime.Tests;

public class StdStubsTest
{
    private static string Utf8(Slice<byte> bytes) => System.Text.Encoding.UTF8.GetString(bytes.AsSpan());
    private static Slice<byte> Bytes(string s) => System.Text.Encoding.UTF8.GetBytes(s);

    // Range is not IEnumerable; `for` uses the GetEnumerator extension
    private static List<nuint> ToList(Range<nuint> range)
    {
        var list = new List<nuint>();
        foreach (var i in range) list.Add(i);
        return list;
    }

    [Fact]
    public void RangeEnumerates()
    {
        Assert.Equal(new nuint[] { 2, 3, 4 }, ToList(Range<nuint>.NewRange(2, 5)));
        Assert.Equal(new nuint[] { 2, 3, 4, 5 }, ToList(Range<nuint>.NewRangeInclusive(2, 5)));
        Assert.Empty(ToList(Range<nuint>.NewRange(5, 5)));
        Assert.Equal(new nuint[] { 0, 1 }, ToList(Range<nuint>.NewRangeTo(2)));
        Range<nuint> full = RangeFull.NewRangeFull();
        Assert.Equal(Range<nuint>.Bound.Unbounded, full.LowerBound);
        Assert.Equal(Range<nuint>.Bound.Unbounded, full.UpperBound);
    }

    [Fact]
    public void SliceEqualityAndStripPrefix()
    {
        Assert.True(Bytes("abc") == Bytes("abc"));
        Assert.True(Bytes("abc") != Bytes("abd"));
        Assert.True(Bytes("abc") != Bytes("ab"));
        Assert.True(OsStrMod.s_OsStr.m_New(Str("a/b"u8)).m_Eq(OsStrMod.s_OsStr.m_New(Str("a/b"u8))));
        Assert.Equal("c", Utf8(Bytes("abc").m_StripPrefix(Bytes("ab")).m_Unwrap()));
        Assert.True(Bytes("abc").m_StripPrefix(Bytes("b")).m_IsNone());
        Assert.True(Bytes("ab").m_StripPrefix(Bytes("abc")).m_IsNone());
    }

    [Fact]
    public void PathHelpers()
    {
        var path = PathMod.s_Path.m_New(Str("dir/file.zip"u8));
        Assert.Equal("dir/file.zip", Utf8(OsStrMod.s_OsString.m_From(path).f_0.m_AsSlice()));
        Assert.Equal("dir/file.zip.sha256", path.m_WithExtension(Str("zip.sha256"u8)).m_Deref().m_ToStringLossy().ToString());

        var temp = System.IO.Path.GetTempFileName();
        Assert.True(PathMod.s_Path.m_New(Str(System.Text.Encoding.UTF8.GetBytes(temp))).m_Exists());
        Assert.True(PathMod.s_Path.m_New(Str(System.Text.Encoding.UTF8.GetBytes(System.IO.Path.GetTempPath()))).m_Exists());
        System.IO.File.Delete(temp);
        Assert.False(PathMod.s_Path.m_New(Str(System.Text.Encoding.UTF8.GetBytes(temp))).m_Exists());
    }

    [Fact]
    public void InstantAndDurationDebug()
    {
        var start = Time.s_Instant.m_Now();
        Assert.True((Time.s_Instant.m_Now() - start).Span >= TimeSpan.Zero);
        Assert.True(start.m_Elapsed().Span >= TimeSpan.Zero);
        Assert.Equal("1.5s", new Time.s_Duration(TimeSpan.FromMilliseconds(1500)).DebugStr().m_AsStr().ToString());
        Assert.Equal("12.3ms", new Time.s_Duration(TimeSpan.FromTicks(123_000)).DebugStr().m_AsStr().ToString());
        Assert.Equal("250µs", new Time.s_Duration(TimeSpan.FromTicks(2_500)).DebugStr().m_AsStr().ToString());
        Assert.Equal("100ns", new Time.s_Duration(TimeSpan.FromTicks(1)).DebugStr().m_AsStr().ToString());
    }
}

public class BuiltinDisplayTest
{
    private sealed class Show(ulong value) : crt_Core.mod_Fmt.t_Display
    {
        public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DisplayFmt(crt_Core.mod_Fmt.s_Formatter f) => value.DisplayFmt(f);
    }

    [Fact]
    public void UlongDisplay() =>
        Assert.Equal("18446744073709551615", new Show(ulong.MaxValue).m_ToString().m_AsStr().ToString());
}
