using VrcGetVpm;

namespace r2CsRuntime.Tests;

public class HashTest
{
    private static ulong HashOf(Action<DefaultHasher> hash)
    {
        var hasher = crt_Std.mod_Hash.mod_Random.s_DefaultHasher.m_New();
        hash(hasher);
        return default(DefaultHasherHasher).m_Finish(hasher);
    }

    private static void Write(DefaultHasher hasher, params byte[] bytes) =>
        default(DefaultHasherHasher).m_Write(hasher, bytes.m_Deref());

    private static void Hash<T, W>(T value, DefaultHasher hasher) where W : struct, crt_Core.mod_Hash.t_Hash<T> =>
        default(W).m_Hash<DefaultHasher, DefaultHasherHasher>(value, hasher);

    [Fact]
    public void EmptyIsFnvOffsetBasis()
    {
        Assert.Equal(0xcbf29ce484222325UL, HashOf(_ => { }));
    }

    [Fact]
    public void Fnv1aKnownValue()
    {
        // FNV-1a 64 of "a"
        Assert.Equal(0xaf63dc4c8601ec8cUL, HashOf(h => Write(h, (byte)'a')));
    }

    [Fact]
    public void IntegersAreLittleEndian()
    {
        var expected = HashOf(h => Write(h, 0x04, 0x03, 0x02, 0x01));
        Assert.Equal(expected, HashOf(h => Hash<uint, U32Hash>(0x01020304u, h)));
    }

    [Fact]
    public void EqualStringsHashEqually()
    {
        // not the same object
        var other = new string(['a', 'b']);
        Assert.Equal(HashOf(h => Hash<string, StrHash>("ab", h)), HashOf(h => Hash<string, StrHash>(other, h)));
        Assert.NotEqual(HashOf(h => Hash<string, StrHash>("ab", h)), HashOf(h => Hash<string, StrHash>("ba", h)));
    }

    [Fact]
    public void StringHashesLikeStr()
    {
        var str = "vpm";
        string owned = default(crt_Alloc.mod_Str.Impl_Alloc_Borrow_ToOwned_for_str).m_ToOwned(str);
        Assert.Equal(HashOf(h => Hash<string, StrHash>(str, h)), HashOf(h => Hash<string, StringHash>(owned, h)));
    }
}
