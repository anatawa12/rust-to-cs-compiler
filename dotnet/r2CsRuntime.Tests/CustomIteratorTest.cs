using System.Collections.Generic;
using VrcGetVpm;
using static r2CsRuntime.Helpers;
using PathMod = VrcGetVpm.crt_Std.mod_Path;

namespace r2CsRuntime.Tests;

// `impl Iterator for X` gets MoveNext/Current generated over the transpiled m_Next.
// Components (exstd/exstd/src/path.rs) is the transpiled custom iterator used here.
public class CustomIteratorTest
{
    private static IEnumerator<PathMod.s_Component> Components(string path) =>
        crt_Std_mod_Path_s_Path_Ext.m_Components(path);

    private static string Describe(PathMod.s_Component component) => component.Value switch
    {
        PathMod.s_Component.v_Normal { f_0: var name } => name,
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
}

#if !R2CS_CS_LISTS
public class SliceSplitnTest
{
    private static List<string> Pieces(IEnumerator<Slice<byte>> iter)
    {
        var list = new List<string>();
        while (iter.MoveNext()) list.Add(System.Text.Encoding.UTF8.GetString(iter.Current.ToArray()));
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
        Assert.Equal(expected, Pieces(Bytes(input).m_Splitn((usize)n, b => b == '/')));

    [Theory]
    [InlineData("a/b/c", 2, new[] { "c", "a/b" })]
    [InlineData("a/b/c", 1, new[] { "a/b/c" })]
    [InlineData("a/b/c", 5, new[] { "c", "b", "a" })]
    [InlineData("abc", 2, new[] { "abc" })]
    [InlineData("/a", 2, new[] { "a", "" })]
    public void Rsplitn(string input, int n, string[] expected) =>
        Assert.Equal(expected, Pieces(Bytes(input).m_Rsplitn((usize)n, b => b == '/')));
}
#endif
