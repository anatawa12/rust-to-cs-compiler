using VrcGetVpm;

namespace r2CsRuntime.Tests;

public class HashTest
{
    private static ulong HashOf(Action<crt_Core.mod_Hash.t_Hasher> hash)
    {
        var hasher = crt_Std.mod_Hash.s_DefaultHasher.m_New();
        hash(hasher);
        return hasher.m_Finish();
    }

    [Fact]
    public void EmptyIsFnvOffsetBasis()
    {
        Assert.Equal(0xcbf29ce484222325UL, HashOf(_ => { }));
    }

    [Fact]
    public void Fnv1aKnownValue()
    {
        // FNV-1a 64 of "a"
        Assert.Equal(0xaf63dc4c8601ec8cUL, HashOf(h => h.m_Write(new byte[] { (byte)'a' }.m_Deref())));
    }

    [Fact]
    public void IntegersAreLittleEndian()
    {
        var expected = HashOf(h => h.m_Write(new byte[] { 0x04, 0x03, 0x02, 0x01 }.m_Deref()));
        Assert.Equal(expected, HashOf(h => 0x01020304u.m_Hash(h)));
    }

    [Fact]
    public void StrIsBytesThenFf()
    {
        var expected = HashOf(h => h.m_Write(new byte[] { (byte)'a', (byte)'b', 0xff }.m_Deref()));
        Assert.Equal(expected, HashOf(h => Helpers.Str("ab"u8).m_Hash(h)));
    }

    [Fact]
    public void StringHashesLikeStr()
    {
        var str = Helpers.Str("vpm"u8);
        crt_Alloc.mod_String.s_String owned = str.m_ToOwned();
        Assert.Equal(HashOf(h => str.m_Hash(h)), HashOf(h => owned.m_Hash(h)));
    }
}
