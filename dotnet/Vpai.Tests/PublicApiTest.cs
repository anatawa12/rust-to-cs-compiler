using Anatawa12.VpmPackageAutoInstaller;

namespace Vpai.Tests;

public sealed class PublicApiTest
{
    // PostProcess leaves only VPAI's entry points public in the DLL
    [Fact]
    public void OnlyVpaiIsPublic()
    {
        var types = typeof(VpmPackageAutoInstaller).Assembly.GetExportedTypes().Select(x => x.FullName).OrderBy(x => x, StringComparer.Ordinal);
        Assert.Equal(["Anatawa12.VpmPackageAutoInstaller.BurstPatch", "Anatawa12.VpmPackageAutoInstaller.VpmPackageAutoInstaller"], types);
    }
}
