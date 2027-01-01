using System.Collections.Generic;
using VrcGetVpm;
using static r2CsRuntime.Helpers;
using PathMod = VrcGetVpm.crt_Std.mod_Path;
using OsStrMod = VrcGetVpm.crt_Std.mod_Ffi.mod_OsStr;
using Time = VrcGetVpm.crt_Std.mod_Time;
using EqU8 = VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_u8;

namespace r2CsRuntime.Tests;

public class StdStubsTest
{
#if R2CS_CS_LISTS
    private static string Utf8(IReadOnlyList<byte> bytes) => System.Text.Encoding.UTF8.GetString(bytes.ToArray());
#else
    private static string Utf8(Slice<byte> bytes) => System.Text.Encoding.UTF8.GetString(bytes.ToArray());
#endif
#if R2CS_CS_LISTS
    private static IReadOnlyList<byte> Bytes(string s) => System.Text.Encoding.UTF8.GetBytes(s);
#else
    private static Slice<byte> Bytes(string s) => System.Text.Encoding.UTF8.GetBytes(s);
#endif

    // Range is not IEnumerable; `for` uses the GetEnumerator extension
    private static List<usize> ToList(Range<usize> range)
    {
        var list = new List<usize>();
        foreach (var i in range) list.Add(i);
        return list;
    }

    [Fact]
    public void RangeEnumerates()
    {
        Assert.Equal(new usize[] { 2, 3, 4 }, ToList(Range<usize>.NewRange(2, 5)));
        Assert.Equal(new usize[] { 2, 3, 4, 5 }, ToList(Range<usize>.NewRangeInclusive(2, 5)));
        Assert.Empty(ToList(Range<usize>.NewRange(5, 5)));
#if !R2CS_INT_SIZES
        // from `int.MinValue` for `usize` as `int`; Rust does not iterate `..n`
        Assert.Equal(new usize[] { 0, 1 }, ToList(Range<usize>.NewRangeTo(2)));
#endif
        Range<usize> full = RangeFull.NewRangeFull();
        Assert.Equal(Range<usize>.Bound.Unbounded, full.LowerBound);
        Assert.Equal(Range<usize>.Bound.Unbounded, full.UpperBound);
    }

    [Fact]
    public void SliceComparisonsWithWitness()
    {
#if R2CS_CS_LISTS
        Assert.True(Bytes("abc").m_StartsWith<byte, EqU8>(Bytes("ab")));
        Assert.False(Bytes("abc").m_StartsWith<byte, EqU8>(Bytes("b")));
        Assert.True(Bytes("abc").m_EndsWith<byte, EqU8>(Bytes("bc")));
        Assert.False(Bytes("ab").m_EndsWith<byte, EqU8>(Bytes("abc")));
        Assert.True(Bytes("abc").m_Contains<byte, EqU8>((byte)'b'));
        Assert.False(Bytes("abc").m_Contains<byte, EqU8>((byte)'d'));
#else
        Assert.True(Bytes("abc").m_StartsWith<EqU8>(Bytes("ab")));
        Assert.False(Bytes("abc").m_StartsWith<EqU8>(Bytes("b")));
        Assert.True(Bytes("abc").m_EndsWith<EqU8>(Bytes("bc")));
        Assert.False(Bytes("ab").m_EndsWith<EqU8>(Bytes("abc")));
        Assert.True(Bytes("abc").m_Contains<EqU8>((byte)'b'));
        Assert.False(Bytes("abc").m_Contains<EqU8>((byte)'d'));
#endif
        Assert.True(default(OsStrMod.Impl_Core_Cmp_PartialEq_for_OsStr).m_Eq("a/b", "a/b"));
#if !R2CS_CS_LISTS
        Assert.Equal("c", Utf8(Bytes("abc").m_StripPrefix<EqU8>(Bytes("ab")).m_Unwrap()));
        Assert.True(Bytes("abc").m_StripPrefix<EqU8>(Bytes("b")).m_IsNone());
        Assert.True(Bytes("ab").m_StripPrefix<EqU8>(Bytes("abc")).m_IsNone());
        Assert.Equal("a", Utf8(Bytes("abc").m_StripSuffix<EqU8>(Bytes("bc")).m_Unwrap()));
        Assert.True(Bytes("abc").m_StripSuffix<EqU8>(Bytes("b")).m_IsNone());
#endif
    }

    [Fact]
    public void PathHelpers()
    {
        var path = "dir/file.zip";
        Assert.Equal("dir/file.zip.sha256", crt_Std_mod_Path_s_Path_Ext.m_WithExtension<string, crt_Std.mod_Ffi.mod_OsStr.Impl_Core_Convert_AsRef_OsStr_for_str>(path, "zip.sha256"));

        var temp = System.IO.Path.GetTempFileName();
        Assert.True(crt_Std_mod_Path_s_Path_Ext.m_Exists(temp));
        Assert.True(crt_Std_mod_Path_s_Path_Ext.m_Exists(System.IO.Path.GetTempPath()));
        System.IO.File.Delete(temp);
        Assert.False(crt_Std_mod_Path_s_Path_Ext.m_Exists(temp));
    }

    [Fact]
    public void InstantAndDurationDebug()
    {
        var start = Time.s_Instant.m_Now();
        System.Threading.Thread.Sleep(20);
        var elapsed = start.m_Elapsed();
        Assert.True(elapsed.m_AsSecs() > 0 || elapsed.m_SubsecNanos() >= 10_000_000);
        static string Debug(crt_Core.mod_Time.s_Duration d) =>
            FmtHelper.Debug<crt_Core.mod_Time.s_Duration, crt_Core.mod_Time.Impl_Core_Fmt_Debug_for_Duration>(d);
        Assert.Equal("1.5s", Debug(crt_Core.mod_Time.s_Duration.m_New(1, 500_000_000)));
        Assert.Equal("12.3ms", Debug(crt_Core.mod_Time.s_Duration.m_New(0, 12_300_000)));
        Assert.Equal("250µs", Debug(crt_Core.mod_Time.s_Duration.m_New(0, 250_000)));
        Assert.Equal("100ns", Debug(crt_Core.mod_Time.s_Duration.m_New(0, 100)));
        Assert.Equal("2s", Debug(crt_Core.mod_Time.s_Duration.m_New(1, 1_000_000_000)));
    }
}

public class BuiltinDisplayTest
{
    [Fact]
    public void UlongDisplay() =>
        Assert.Equal("18446744073709551615", FmtHelper.Display<ulong, U64Display>(ulong.MaxValue));
}
