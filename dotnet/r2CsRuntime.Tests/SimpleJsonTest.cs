using System.Collections.Generic;
using Anatawa12.SimpleJson;
using Xunit;

namespace r2CsRuntime.Tests;

public class SimpleJsonTest
{
    [Theory]
    [InlineData("null", "null")]
    [InlineData(" [ 1 , -2 , 0.5 , true , false , \"x\" ] ", "[1,-2,0.5,true,false,\"x\"]")]
    [InlineData("{\"b\": {}, \"a\": [], \"c\": [{}]}", "{\"b\":{},\"a\":[],\"c\":[{}]}")]
    [InlineData("\"\\u00e9\\ud83d\\ude00\\\"\\\\\\/\\n\\u0001\"", "\"é😀\\\"\\\\/\\u000a\\u0001\"")]
    // the integers that a `long` cannot have are floats, and a float stays one
    [InlineData("[9223372036854775807, -9223372036854775808, 1.0, 1e3]",
        "[9223372036854775807,-9223372036854775808,1.0,1000.0]")]
    public void ReadAndWrite(string input, string expected)
    {
        Assert.Equal(expected, JsonWriter.Write(JsonParser.Parse(input)));
        Assert.Equal(expected, JsonWriter.Write(JsonParser.Parse(expected)));
    }

    [Theory]
    [InlineData("")]
    [InlineData("tru")]
    [InlineData("[1,]")]
    [InlineData("[1")]
    [InlineData("{\"a\" 1}")]
    [InlineData("{\"a\": 1,}")]
    [InlineData("{a: 1}")]
    [InlineData("\"a")]
    [InlineData("1 2")]
    [InlineData("]")]
    [InlineData("-")]
    [InlineData("\"\\x\"")]
    [InlineData("\"\\u12\"")]
    public void SyntaxErrors(string input) => Assert.Throws<JsonException>(() => JsonParser.Parse(input));

    [Theory]
    [InlineData(1e300)]
    [InlineData(0.1)]
    [InlineData(-1.7976931348623157E+308)]
    [InlineData(5e-324)]
    [InlineData(1e16)]
    public void FloatsRoundTrip(double value) =>
        Assert.Equal(value, JsonParser.Parse(JsonWriter.Write(value)));

    [Fact]
    public void Pretty()
    {
        var value = JsonParser.Parse("{\"a\": [1, {\"b\": null}], \"c\": {}, \"d\": []}");
        Assert.Equal(
            "{\r\n  \"a\": [\r\n    1,\r\n    {\r\n      \"b\": null\r\n    }\r\n  ],\r\n  \"c\": {},\r\n  \"d\": []\r\n}",
            JsonWriter.WritePretty(value, "\r\n"));
    }

    [Fact]
    public void Edit()
    {
        var obj = (JsonObj)JsonParser.Parse("{\"a\": 1, \"b\": 2, \"c\": 3}");
        Assert.True(obj.Put("a", 4L, out var old));
        Assert.Equal(1L, old);
        Assert.False(obj.Put("d", 5L, out _));
        Assert.True(obj.Remove("b", out old));
        Assert.Equal(2L, old);
        Assert.False(obj.Remove("b", out _));
        Assert.Equal(4L, obj.GetOrPut("a", () => throw new KeyNotFoundException()));
        Assert.Equal(6L, obj.GetOrPut("e", () => 6L));
        Assert.Equal("{\"a\":4,\"c\":3,\"d\":5,\"e\":6}", JsonWriter.Write(obj));
    }

    [Fact]
    public void CloneAndSame()
    {
        var value = JsonParser.Parse("{\"a\": [1, {\"b\": \"c\"}], \"d\": null}");
        var clone = JsonValue.Clone(value);
        Assert.True(JsonValue.Same(value, clone));
        Assert.True(JsonValue.Same(clone, JsonParser.Parse("{\"d\": null, \"a\": [1, {\"b\": \"c\"}]}")));
        ((JsonObj)value).TryGet("a", out var list);
        ((List<object>)list).Add(true);
        Assert.False(JsonValue.Same(value, clone));
        Assert.Equal("{\"a\":[1,{\"b\":\"c\"}],\"d\":null}", JsonWriter.Write(clone));
    }
}
