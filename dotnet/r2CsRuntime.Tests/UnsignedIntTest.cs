using VrcGetVpm;

namespace r2CsRuntime.Tests;

public class UnsignedIntTest
{
    private static bool IsOk<T>(crt_Core.mod_Result.s_Result<T, crt_Core.mod_Num.mod_Error.s_ParseIntError> result, out T value)
    {
        if (result.Value is crt_Core.mod_Result.s_Result<T, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Ok ok)
        {
            value = ok.f_0;
            return true;
        }
        value = default!;
        return false;
    }

    [Theory]
    [InlineData("0", 0)]
    [InlineData("255", 255)]
    [InlineData("+7", 7)]
    [InlineData("007", 7)]
    public void ByteParsesValid(string text, byte expected)
    {
        Assert.True(IsOk(byte.m_FromStr(text), out var value));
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
        Assert.False(IsOk(byte.m_FromStr(text), out _));
    }

    [Fact]
    public void UShortBounds()
    {
        Assert.True(IsOk(ushort.m_FromStr("65535"), out var max));
        Assert.Equal(ushort.MaxValue, max);
        Assert.False(IsOk(ushort.m_FromStr("65536"), out _));
    }

    [Fact]
    public void ULongBounds()
    {
        // ulong used to be parsed with ushort.TryParse
        Assert.True(IsOk(ulong.m_FromStr("70000"), out var mid));
        Assert.Equal(70000UL, mid);
        Assert.True(IsOk(ulong.m_FromStr("18446744073709551615"), out var max));
        Assert.Equal(ulong.MaxValue, max);
        Assert.False(IsOk(ulong.m_FromStr("18446744073709551616"), out _));
    }
}
