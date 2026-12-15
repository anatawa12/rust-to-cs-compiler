using VrcGetVpm;
using static r2CsRuntime.Helpers;
using PathMod = VrcGetVpm.crt_Std.mod_Path;

namespace r2CsRuntime.Tests;

// `impl Iterator for X` gets MoveNext/Current generated over the transpiled m_Next.
// Components (exstd/exstd/src/path.rs) is the transpiled custom iterator used here.
public class CustomIteratorTest
{
    private static IEnumerator<PathMod.s_Component> Components(string path) =>
        PathMod.s_Path.m_New(Str(System.Text.Encoding.UTF8.GetBytes(path))).m_Components();

    private static string Describe(PathMod.s_Component component) => component.Value switch
    {
        PathMod.s_Component.v_Normal { f_0: var name } => System.Text.Encoding.UTF8.GetString(name.f_0.AsSpan()),
        PathMod.s_Component.v_ParentDir => "..",
        PathMod.s_Component.v_CurDir => ".",
        PathMod.s_Component.v_RootDir => "/",
        _ => "prefix",
    };

    [Fact]
    public void ForeachUsesGeneratedMoveNext()
    {
        var names = new List<string>();
        foreach (var component in Components("a/../b")) names.Add(Describe(component));
        Assert.Equal(new[] { "a", "..", "b" }, names);
    }

    [Fact]
    public void AdaptersAndNextWorkOnCustomIterator()
    {
        var iter = Components("a/b/c");
        Assert.True(iter.m_Next().m_IsSome());
        var rest = new List<string>();
        foreach (var name in iter.m_Map(Describe)) rest.Add(name);
        Assert.Equal(new[] { "b", "c" }, rest);
        Assert.True(iter.m_Next().m_IsNone());
    }

    [Fact]
    public void NextBackYieldsComponentsFromTheEnd()
    {
        var iter = (PathMod.s_Components)Components("a/../b");
        var names = new List<string>();
        while (iter.m_NextBack().Value is crt_Core.mod_Option.s_Option<PathMod.s_Component>.v_Some some) names.Add(Describe(some.f_0));
        Assert.Equal(new[] { "b", "..", "a" }, names);
    }
}

public class SliceSplitnTest
{
    private static List<string> Pieces(IEnumerator<Slice<byte>> iter)
    {
        var list = new List<string>();
        while (iter.MoveNext()) list.Add(System.Text.Encoding.UTF8.GetString(iter.Current.AsSpan()));
        return list;
    }

    private static Slice<byte> Bytes(string s) => System.Text.Encoding.UTF8.GetBytes(s);

    [Theory]
    [InlineData("a/b/c", 2, new[] { "a", "b/c" })]
    [InlineData("a/b/c", 1, new[] { "a/b/c" })]
    [InlineData("a/b/c", 5, new[] { "a", "b", "c" })]
    [InlineData("abc", 2, new[] { "abc" })]
    [InlineData("a/", 2, new[] { "a", "" })]
    public void Splitn(string input, int n, string[] expected) =>
        Assert.Equal(expected, Pieces(Bytes(input).m_Splitn((nuint)n, b => b == '/')));

    [Theory]
    [InlineData("a/b/c", 2, new[] { "c", "a/b" })]
    [InlineData("a/b/c", 1, new[] { "a/b/c" })]
    [InlineData("a/b/c", 5, new[] { "c", "b", "a" })]
    [InlineData("abc", 2, new[] { "abc" })]
    [InlineData("/a", 2, new[] { "a", "" })]
    public void Rsplitn(string input, int n, string[] expected) =>
        Assert.Equal(expected, Pieces(Bytes(input).m_Rsplitn((nuint)n, b => b == '/')));
}
