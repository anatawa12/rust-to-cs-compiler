using VrcGetVpm;
using static r2CsRuntime.Helpers;

namespace r2CsRuntime.Tests;

public class SmallCratesTest
{
    // the transpiled hex crate: `<[u8; N]>::from_hex` is the witness of each length
    private static byte[] FromHex2(string hex) =>
        default(crt_Hex.Impl_Hex_FromHex_for_Array_2_u8).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(Str(hex));

    [Fact]
    public void FromHexChecksLength()
    {
        Assert.Equal([0x0a, 0xff], FromHex2("0aFf"));
        Assert.Throws<RustError<crt_Hex.mod_Error.s_FromHexError>>(() => default(crt_Hex.Impl_Hex_FromHex_for_Array_3_u8).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(Str("0aff")));
        Assert.Throws<RustError<crt_Hex.mod_Error.s_FromHexError>>(() => default(crt_Hex.Impl_Hex_FromHex_for_Array_1_u8).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(Str("0aff")));
        Assert.Throws<RustError<crt_Hex.mod_Error.s_FromHexError>>(() => FromHex2("0afg"));
        Assert.Throws<RustError<crt_Hex.mod_Error.s_FromHexError>>(() => FromHex2("0af"));
    }

    [Fact]
    public void HexEncodeIsLowercase()
    {
        var text = crt_Hex.m_Encode<byte[], crt_Core.mod_Array.Impl_Core_Convert_AsRef_Slice_T_for_Array_T<byte>>(new byte[] { 0x0a, 0xff, 0x10 });
        Assert.Equal("0aff10", text.ToString());
    }

    [Fact]
    public void UuidIsLowercaseHyphenated()
    {
        var text = crt_Uuid.s_Uuid.m_NewV4().ToString();
        Assert.Matches("^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$", text);
        Assert.NotEqual(text, crt_Uuid.s_Uuid.m_NewV4().ToString());
    }

    [Theory]
    [InlineData("https://Example.COM", "https://example.com/")]
    [InlineData("https://example.com/a b?q=a b", "https://example.com/a%20b?q=a%20b")]
    [InlineData("vcc://vpm/addRepo?url=https%3A%2F%2Fexample.com%2Findex.json&headers[]=a:b",
        "vcc://vpm/addRepo?url=https%3A%2F%2Fexample.com%2Findex.json&headers[]=a:b")]
    [InlineData("/relative/path", null)]
    [InlineData("C:\\Users\\a", null)]
    [InlineData("not a url", null)]
    public void UrlParse(string input, string? expected)
    {
        if (expected == null)
            Assert.Throws<RustError<crt_Url.mod_Parser.s_ParseError>>(() => System.Uri.m_Parse(Str(input)));
        else
            Assert.Equal(expected, System.Uri.m_Parse(Str(input)).m_AsStr().ToString());
    }

    [Fact]
    public void LoggingGoesToLogger()
    {
        var logs = new List<(Logging.Level, string)>();
        Logging.Logger = (level, message) => logs.Add((level, message));
        try
        {
            var name = "world";
            Logging.warn($"hello {name}");
        }
        finally
        {
            Logging.Logger = null;
        }
        Assert.Equal([(Logging.Level.Warn, "hello world")], logs);
    }

    [Fact]
    public void DisabledLogDoesNotEvaluateArguments()
    {
        var evaluated = 0;
        string Argument() { evaluated++; return "x"; }
        var logs = new List<(Logging.Level, string)>();

        // no logger
        Logging.debug($"a {Argument()}");
        Assert.Equal(0, evaluated);

        Logging.Logger = (level, message) => logs.Add((level, message));
        Logging.MaxLevel = Logging.Level.Info;
        try
        {
            Logging.debug($"b {Argument()}");
            Logging.trace($"c {Argument()}");
            Assert.Equal(0, evaluated);
            Logging.info($"d {Argument()}");
            Logging.error($"e {Argument()}");
            Assert.Equal(2, evaluated);
        }
        finally
        {
            Logging.Logger = null;
            Logging.MaxLevel = Logging.Level.Trace;
        }
        Assert.Equal([(Logging.Level.Info, "d x"), (Logging.Level.Error, "e x")], logs);
    }
}
