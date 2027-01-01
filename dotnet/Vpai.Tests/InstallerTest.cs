using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.Json.Nodes;
using Anatawa12.VpmPackageAutoInstaller;
using r2CsNative.Tests;
using r2CsRuntime.Tests;
using VrcGetVpm;

namespace Vpai.Tests;

// VPAI's install flow (Installer) on a temporary environment and Unity project, with a repository on a local HTTP server.
public sealed class InstallerTest : IDisposable
{
    private readonly LocalHttpServer _server = new();
    private readonly string _root = Path.Combine(Path.GetTempPath(), "vpai-test-" + Guid.NewGuid());
    private readonly HttpClient _client = NetHttpClient.CreateDefaultClient("vpai-test");
    private readonly Ui _ui = new();

    private string Env => Path.Combine(_root, "env");
    private string Project => Path.Combine(_root, "project");

    public InstallerTest()
    {
        // VRChat's repositories are not reachable from the tests
        WriteJson(Path.Combine(Env, "vrc-get/settings.json"),
            new JsonObject { ["ignoreOfficialRepository"] = true, ["ignoreCuratedRepository"] = true });
        WriteJson(Path.Combine(Project, "Packages/vpm-manifest.json"),
            new JsonObject { ["dependencies"] = new JsonObject(), ["locked"] = new JsonObject() });
        WriteJson(Path.Combine(Project, "Packages/manifest.json"), new JsonObject { ["dependencies"] = new JsonObject() });
        Directory.CreateDirectory(Path.Combine(Project, "ProjectSettings"));
        File.WriteAllText(Path.Combine(Project, "ProjectSettings/ProjectVersion.txt"),
            "m_EditorVersion: 2022.3.22f1\nm_EditorVersionWithRevision: 2022.3.22f1 (887be4894c44)\n");
    }

    public void Dispose()
    {
        _server.Dispose();
        _client.Dispose();
        Directory.Delete(_root, true);
    }

    private sealed class Ui : IInstallerUi
    {
        public bool Answer = true;
        public readonly List<string> Fatals = new();
        public readonly List<string> Errors = new();
        public readonly List<string> Confirms = new();
        public int NothingToDoCount;

        public void ShowProgress(string message, float ratio) { }
        public void Fatal(string message) => Fatals.Add(message);
        public void Error(string message) => Errors.Add(message);
        public void NothingToDo() => NothingToDoCount++;

        public bool Confirm(string message)
        {
            Confirms.Add(message);
            return Answer;
        }
    }

    private static void WriteJson(string path, JsonNode json)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, json.ToJsonString());
    }

    private static JsonNode ReadJson(string path) => JsonNode.Parse(File.ReadAllText(path))!;

    private sealed record Package(string Name, string Version, Dictionary<string, string>? Dependencies = null, string? Unity = null)
    {
        public JsonObject Manifest()
        {
            var manifest = new JsonObject { ["name"] = Name, ["version"] = Version, ["displayName"] = Name };
            if (Unity != null) manifest["unity"] = Unity;
            if (Dependencies != null)
            {
                var dependencies = new JsonObject();
                foreach (var (name, range) in Dependencies) dependencies[name] = range;
                manifest["vpmDependencies"] = dependencies;
            }
            return manifest;
        }

        public byte[] Zip()
        {
            var memory = new MemoryStream();
            using (var archive = new ZipArchive(memory, ZipArchiveMode.Create, true))
            {
                foreach (var (name, content) in new[] { ("version.txt", Version), ("package.json", Manifest().ToJsonString()) })
                {
                    using var writer = new StreamWriter(archive.CreateEntry(name).Open());
                    writer.Write(content);
                }
            }
            return memory.ToArray();
        }

        public string ZipPath => $"/zips/{Name}-{Version}.zip";
    }

    private static readonly Package A = new("com.example.a", "1.0.0", new() { ["com.example.b"] = "^1.0.0" });
    private static readonly Package A200 = new("com.example.a", "2.0.0");
    private static readonly Package B100 = new("com.example.b", "1.0.0");
    private static readonly Package B110 = new("com.example.b", "1.1.0");
    private static readonly Package Future = new("com.example.future", "1.0.0", Unity: "2099.1");

    private void ServeRepository(string? requiredHeader = null)
    {
        var packagesJson = new JsonObject();
        foreach (var package in new[] { A, A200, B100, B110, Future })
        {
            var zip = package.Zip();
            _server.Route(package.ZipPath, LocalHttpServer.Response.Ok(zip));
            var manifest = package.Manifest();
            manifest["url"] = _server.Url(package.ZipPath.TrimStart('/')).ToString();
            manifest["zipSHA256"] = Convert.ToHexString(SHA256.HashData(zip)).ToLowerInvariant();
            if (packagesJson[package.Name] is not JsonObject entry)
                packagesJson[package.Name] = entry = new JsonObject { ["versions"] = new JsonObject() };
            entry["versions"]![package.Version] = manifest;
        }

        var repo = new JsonObject
        {
            ["name"] = "Example Repository",
            ["id"] = "com.example.repo",
            ["url"] = RepoUrl,
            ["author"] = "example",
            ["packages"] = packagesJson,
        }.ToJsonString();
        _server.Route("/vpm.json", request =>
            requiredHeader == null || request.Headers["X-Token"] == requiredHeader
                ? LocalHttpServer.Response.Ok(repo)
                : LocalHttpServer.Response.Error(403));
    }

    private string RepoUrl => _server.Url("vpm.json").ToString();

    // config.json. The tests use only the API of VPAI's namespace: PostProcess renames the transpiled code in Release.
    private string Config(string dependencies, string? extra = null) =>
        $$"""{ "vpmRepositories": ["{{RepoUrl}}"], "vpmDependencies": {{{dependencies}}} {{extra}} }""";

    private bool Install(string config, string? editorUnity = "2022.3.22f1")
    {
        var installer = new Installer(Env, new NetHttpClient(_client), Project, _ui);
        var parsed = Installer.ParseConfig(config);
        return TestTasks.Run(() => installer.Install(parsed, editorUnity));
    }

    private string? Installed(string name) =>
        File.Exists(Path.Combine(Project, $"Packages/{name}/version.txt"))
            ? File.ReadAllText(Path.Combine(Project, $"Packages/{name}/version.txt"))
            : null;

    private JsonNode VpmManifest() => ReadJson(Path.Combine(Project, "Packages/vpm-manifest.json"));

    private string[] RepoCacheFiles() =>
        Directory.Exists(Path.Combine(Env, "Repos")) ? Directory.GetFiles(Path.Combine(Env, "Repos"), "*.json") : [];

    [Fact]
    public void InstallsWithNewRepository()
    {
        ServeRepository();
        Assert.True(Install(Config("""  "com.example.a": "^1.0.0" """)));

        Assert.Equal("1.0.0", Installed("com.example.a"));
        Assert.Equal("1.1.0", Installed("com.example.b"));
        Assert.Equal("1.0.0", (string?)VpmManifest()["dependencies"]!["com.example.a"]!["version"]);

        var confirm = Assert.Single(_ui.Confirms);
        Assert.Contains("com.example.a version 1.0.0", confirm);
        Assert.Contains("com.example.b version 1.1.0", confirm);
        Assert.Contains("This will add following repositories:\n" + RepoUrl, confirm);

        // the repository is saved after the confirmation
        Assert.Equal("com.example.repo.json", Path.GetFileName(Assert.Single(RepoCacheFiles())));
        Assert.Contains(RepoUrl, File.ReadAllText(Path.Combine(Env, "settings.json")));
        Assert.Empty(_ui.Errors);
    }

    [Fact]
    public void CancelWritesNothing()
    {
        ServeRepository();
        _ui.Answer = false;
        Assert.False(Install(Config("""  "com.example.a": "^1.0.0" """)));

        Assert.Null(Installed("com.example.a"));
        Assert.Null(VpmManifest()["dependencies"]!["com.example.a"]);
        Assert.Empty(RepoCacheFiles());
        Assert.False(File.Exists(Path.Combine(Env, "settings.json")));
    }

    [Fact]
    public void AlreadyInstalledIsNothingToDo()
    {
        ServeRepository();
        Assert.True(Install(Config("""  "com.example.a": "^1.0.0" """)));
        // the repository is already added on the second run
        Assert.False(Install(Config("""  "com.example.a": "^1.0.0" """)));
        Assert.Equal(1, _ui.NothingToDoCount);
        Assert.Single(_ui.Confirms);
    }

    [Fact]
    public void ReinstallsMissingPackage()
    {
        ServeRepository();
        Assert.True(Install(Config("""  "com.example.a": "^1.0.0" """)));
        // locked in vpm-manifest.json but removed from Packages
        Directory.Delete(Path.Combine(Project, "Packages/com.example.a"), true);

        Assert.True(Install(Config("""  "com.example.a": "^1.0.0" """)));
        Assert.Equal("1.0.0", Installed("com.example.a"));
        Assert.Contains("com.example.a version 1.0.0", _ui.Confirms.Last());
    }

    [Fact]
    public void ReinstallsMissingDependency()
    {
        ServeRepository();
        Assert.True(Install(Config("""  "com.example.a": "^1.0.0" """)));
        Directory.Delete(Path.Combine(Project, "Packages/com.example.b"), true);

        Assert.True(Install(Config("""  "com.example.a": "^1.0.0" """)));
        Assert.Equal("1.0.0", Installed("com.example.a"));
        Assert.Equal("1.1.0", Installed("com.example.b"));
        Assert.Contains("com.example.b version 1.1.0", _ui.Confirms.Last());
        Assert.DoesNotContain("com.example.a version", _ui.Confirms.Last());
    }

    [Fact]
    public void SilentIfInstalled()
    {
        ServeRepository();
        Assert.True(Install(Config("""  "com.example.a": "^1.0.0" """)));
        Assert.False(Install(Config("""  "com.example.a": "^1.0.0" """, """, "silentIfInstalled": true """)));
        Assert.Equal(0, _ui.NothingToDoCount);
    }

    [Fact]
    public void ExactVersionDowngrades()
    {
        ServeRepository();
        Assert.True(Install(Config("""  "com.example.b": "^1.0.0" """)));
        Assert.Equal("1.1.0", Installed("com.example.b"));

        // a plain version matches only that version, and VPAI downgrades to it
        Assert.True(Install(Config("""  "com.example.b": "1.0.0" """)));
        Assert.Equal("1.0.0", Installed("com.example.b"));
        Assert.Equal("1.0.0", (string?)VpmManifest()["locked"]!["com.example.b"]!["version"]);
        Assert.Equal("1.0.0", (string?)VpmManifest()["dependencies"]!["com.example.b"]!["version"]);
    }

    [Fact]
    public void UpdateKeepsDependencyNoLongerRequired()
    {
        ServeRepository();
        Assert.True(Install(Config("""  "com.example.a": "^1.0.0" """)));

        Assert.True(Install(Config("""  "com.example.a": "^2.0.0" """)));
        Assert.Equal("2.0.0", Installed("com.example.a"));
        Assert.Equal("1.1.0", Installed("com.example.b"));
        Assert.Equal("1.1.0", (string?)VpmManifest()["locked"]!["com.example.b"]!["version"]);
    }

    [Fact]
    public void RangeDoesNotDowngrade()
    {
        ServeRepository();
        Assert.True(Install(Config("""  "com.example.b": "^1.0.0" """)));

        // "=1.0.0" also matches only 1.0.0 but is not a plain version, so the newer 1.1.0 is kept
        Assert.False(Install(Config("""  "com.example.b": "=1.0.0" """)));
        Assert.Equal("1.1.0", Installed("com.example.b"));
        Assert.Equal(1, _ui.NothingToDoCount);
    }

    [Fact]
    public void UnityIncompatible()
    {
        ServeRepository();
        Assert.False(Install(Config("""  "com.example.future": "^1.0.0" """)));
        Assert.Contains("requires unity 2099.1 or later", Assert.Single(_ui.Errors));
        Assert.Null(Installed("com.example.future"));
    }

    [Fact]
    public void MinimumUnity()
    {
        ServeRepository();
        Assert.False(Install(Config("""  "com.example.a": "^1.0.0" """, """, "minimumUnity": "2099.1" """)));
        Assert.Contains("requires unity 2099.1 or later", Assert.Single(_ui.Fatals));
        Assert.Empty(_ui.Confirms);
    }

    [Fact]
    public void PackageNotFound()
    {
        ServeRepository();
        var error = Assert.ThrowsAny<Exception>(() => Install(Config("""  "com.example.nonexistent": "^1.0.0" """)));
        Assert.Contains("package not found: com.example.nonexistent", error.Message);
    }

    [Fact]
    public void RepositoryHeaders()
    {
        ServeRepository(requiredHeader: "secret");
        var config = $$"""
            { "vpmRepositories": [{ "url": "{{RepoUrl}}", "headers": { "X-Token": "secret" } }],
              "vpmDependencies": { "com.example.a": "^1.0.0" } }
            """;
        Assert.True(Install(config));
        Assert.Equal("1.0.0", Installed("com.example.a"));
        Assert.All(_server.Requests.Where(x => x.Path == "/vpm.json"), x => Assert.Equal("secret", x.Headers["X-Token"]));
    }

    [Theory]
    [InlineData("1.2.3", true)]
    [InlineData("1.2", true)]
    [InlineData("^1.2.3", false)]
    [InlineData(">=1.2.3", false)]
    [InlineData("1.2.3-beta.1", false)]
    public void Exact(string range, bool exact) => Assert.Equal(exact, Installer.IsExact(range));
}
