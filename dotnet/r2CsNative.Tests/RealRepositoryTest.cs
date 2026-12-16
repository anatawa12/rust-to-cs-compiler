using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.Json.Nodes;

namespace r2CsNative.Tests;

// The install flow (see VpmFlow) with anatawa12's repository on the internet: TLS, the real
// repository JSON, redirects of package zips to GitHub release assets and the server's ETag.
// Run without network with `dotnet test --filter Category!=Network`.
[Trait("Category", "Network")]
public sealed class RealRepositoryTest : IDisposable
{
    private static readonly Uri RepositoryUrl = new("https://vpm.anatawa12.com/vpm.json");

    private readonly VpmFlow _flow = new();

    public void Dispose() => _flow.Dispose();

    [Fact]
    public void InstallWithDependency()
    {
        _flow.AddRepository(RepositoryUrl);
        // animator-controller-as-a-code 0.2.12 depends on custom-localization-for-editor-extension ^1.0.0
        _flow.Install("com.anatawa12.animator-controller-as-a-code", "0.2.12");

        var package = VpmFlow.ReadJson(Path.Combine(_flow.Project, "Packages/com.anatawa12.animator-controller-as-a-code/package.json"));
        Assert.Equal("0.2.12", (string?)package["version"]);
        var dependency = VpmFlow.ReadJson(Path.Combine(_flow.Project, "Packages/com.anatawa12.custom-localization-for-editor-extension/package.json"));
        Assert.StartsWith("1.", (string?)dependency["version"]);

        var manifest = _flow.VpmManifest();
        Assert.Equal("0.2.12", (string?)manifest["dependencies"]!["com.anatawa12.animator-controller-as-a-code"]!["version"]);
        Assert.Equal((string?)dependency["version"],
            (string?)manifest["locked"]!["com.anatawa12.custom-localization-for-editor-extension"]!["version"]);

        // the files are those of the zip, whose SHA256 the installer checked against the repository
        var zipPath = Path.Combine(_flow.Env, "Repos/com.anatawa12.animator-controller-as-a-code/vrc-get-com.anatawa12.animator-controller-as-a-code-0.2.12.zip");
        var repository = VpmFlow.ReadJson(Assert.Single(Directory.GetFiles(Path.Combine(_flow.Env, "Repos"), "*.json")));
        var expectedHash = (string?)repository["repo"]!["packages"]!["com.anatawa12.animator-controller-as-a-code"]!["versions"]!["0.2.12"]!["zipSHA256"];
        Assert.Equal(expectedHash, Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(zipPath))).ToLowerInvariant());
        using var zip = ZipFile.OpenRead(zipPath);
        foreach (var entry in zip.Entries.Where(x => !x.FullName.EndsWith('/')))
        {
            var installed = Path.Combine(_flow.Project, "Packages/com.anatawa12.animator-controller-as-a-code", entry.FullName);
            using var stream = entry.Open();
            var memory = new MemoryStream();
            stream.CopyTo(memory);
            Assert.Equal(memory.ToArray(), File.ReadAllBytes(installed));
        }
    }

    [Fact]
    public void RepositoryCacheWithEtag()
    {
        _flow.AddRepository(RepositoryUrl);
        var cache = VpmFlow.ReadJson(Assert.Single(Directory.GetFiles(Path.Combine(_flow.Env, "Repos"), "*.json")));
        var etag = (string?)cache["vrc-get"]?["etag"];
        Assert.False(string.IsNullOrEmpty(etag));

        // the next load sends the etag and finds the cache up to date
        _flow.LoadCollection();
        var request = Assert.Single(_flow.Http.Requests, x => x.Url == RepositoryUrl && x.Etag != null);
        Assert.Equal(etag, request.Etag);
        Assert.True(request.NotModified);
    }

    [Fact]
    public void ResolveDownloadsMissingPackages()
    {
        _flow.AddRepository(RepositoryUrl);
        _flow.Install("com.anatawa12.gists", "0.25.3");
        Directory.Delete(Path.Combine(_flow.Project, "Packages/com.anatawa12.gists"), true);
        // the package cache is gone too: resolve downloads it again
        Directory.Delete(Path.Combine(_flow.Env, "Repos/com.anatawa12.gists"), true);

        _flow.Resolve();
        var package = VpmFlow.ReadJson(Path.Combine(_flow.Project, "Packages/com.anatawa12.gists/package.json"));
        Assert.Equal("0.25.3", (string?)package["version"]);
    }
}
