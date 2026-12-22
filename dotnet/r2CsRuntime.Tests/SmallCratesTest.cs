using VrcGetVpm;
using static r2CsRuntime.Helpers;

namespace r2CsRuntime.Tests;

public class SmallCratesTest
{
    [Fact]
    public void FromHexChecksLength()
    {
        var ok = new ArrayType<byte>(2).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(Str("0aFf"));
        Assert.True(ok.Value is crt_Core.mod_Result.s_Result<byte[], crt_Hex.mod_Error.s_FromHexError>.v_Ok { f_0: [0x0a, 0xff] });
        Assert.True(new ArrayType<byte>(3).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(Str("0aff")).m_IsErr());
        Assert.True(new ArrayType<byte>(1).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(Str("0aff")).m_IsErr());
        Assert.True(new ArrayType<byte>(2).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(Str("0afg")).m_IsErr());
        Assert.True(new ArrayType<byte>(2).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(Str("0af")).m_IsErr());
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
        var result = System.Uri.m_Parse(Str(input));
        if (expected == null)
        {
            Assert.True(result.m_IsErr());
        }
        else
        {
            Assert.True(result.Value is crt_Core.mod_Result.s_Result<System.Uri, crt_Url.mod_Parser.s_ParseError>.v_Ok ok
                        && ok.f_0.m_AsStr().ToString() == expected);
        }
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
