using VrcGetVpm;

namespace r2CsRuntime.Tests;

public class UnsignedIntTest
{
    private static T FromStr<T, W>(string text)
        where W : struct, crt_Core.mod_Str.mod_Traits.t_FromStr<T, crt_Core.mod_Num.mod_Error.s_ParseIntError> =>
        default(W).m_FromStr(Helpers.Str(text));

    [Theory]
    [InlineData("0", 0)]
    [InlineData("255", 255)]
    [InlineData("+7", 7)]
    [InlineData("007", 7)]
    public void ByteParsesValid(string text, byte expected)
    {
        var value = FromStr<byte, VrcGetVpm.crt_Core.mod_Num.Impl_Core_Str_Traits_FromStr_for_u8>(text);
        Assert.Equal(expected, value);
    }

    [Theory]
    [InlineData("")]
    [InlineData("+")]
    [InlineData("256")]
    [InlineData("-0")]
    [InlineData(" 1")]
    [InlineData("1 ")]
    [InlineData("1a")]
    public void ByteRejectsInvalid(string text)
    {
        Assert.Throws<RustError<crt_Core.mod_Num.mod_Error.s_ParseIntError>>(() => FromStr<byte, VrcGetVpm.crt_Core.mod_Num.Impl_Core_Str_Traits_FromStr_for_u8>(text));
    }

    [Fact]
    public void UShortBounds()
    {
        var max = FromStr<ushort, VrcGetVpm.crt_Core.mod_Num.Impl_Core_Str_Traits_FromStr_for_u16>("65535");
        Assert.Equal(ushort.MaxValue, max);
        Assert.Throws<RustError<crt_Core.mod_Num.mod_Error.s_ParseIntError>>(() => FromStr<ushort, VrcGetVpm.crt_Core.mod_Num.Impl_Core_Str_Traits_FromStr_for_u16>("65536"));
    }

    [Fact]
    public void ULongBounds()
    {
        // ulong used to be parsed with ushort.TryParse
        var mid = FromStr<ulong, VrcGetVpm.crt_Core.mod_Num.Impl_Core_Str_Traits_FromStr_for_u64>("70000");
        Assert.Equal(70000UL, mid);
        var max = FromStr<ulong, VrcGetVpm.crt_Core.mod_Num.Impl_Core_Str_Traits_FromStr_for_u64>("18446744073709551615");
        Assert.Equal(ulong.MaxValue, max);
        Assert.Throws<RustError<crt_Core.mod_Num.mod_Error.s_ParseIntError>>(() => FromStr<ulong, VrcGetVpm.crt_Core.mod_Num.Impl_Core_Str_Traits_FromStr_for_u64>("18446744073709551616"));
    }
}
