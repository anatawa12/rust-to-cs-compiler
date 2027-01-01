using Anatawa12.SimpleJson;
using VrcGetVpm;
using Deserializer = VrcGetVpm.crt_R2csJson.s_Deserializer;
using Loose = VrcGetVpm.crt_VrcGetVpm.mod_PackageManifest.Impl_SerdeCore_De_Deserialize_for_LooseManifest;

namespace r2CsNative.Tests;

// The manifest of a user package (`LooseManifest`): the strict one read leniently.
public sealed class LooseManifestTest
{
    private static VrcGetVpm.crt_VrcGetVpm.mod_PackageManifest.s_PackageManifest Load(string json) =>
        default(Loose).m_Deserialize(Deserializer.m_OfValue(JsonParser.Parse(json))).f_0;

    [Fact]
    public void BadOptionalFieldsAreDefaults()
    {
        var manifest = Load("""
            {"name": "a.b", "version": "1.2.3", "displayName": 1, "unity": "x", "url": "not a url",
             "changelogUrl": "nope", "documentationUrl": "https://example.com/d", "keywords": [1],
             "legacyFolders": [], "vrc-get": {"yanked": true, "aliases": 1}}
            """);
        Assert.Equal("a.b", manifest.f_name);
        Assert.False(manifest.f_displayName.has);
        Assert.False(manifest.f_unity.has);
        Assert.False(manifest.f_url.has);
        Assert.False(manifest.f_changelogUrl.has);
        Assert.True(manifest.f_documentationUrl.has);
        Assert.Empty(manifest.f_keywords);
        Assert.Empty(manifest.f_vrcGet.f_aliases);
    }

    [Fact]
    public void BadRequiredFieldIsAnError()
    {
        Assert.Throws<JsonException>(() => Load("""{"name": "a.b", "version": "x"}"""));
        Assert.Throws<JsonException>(() => Load("""{"version": "1.0.0"}"""));
    }
}
