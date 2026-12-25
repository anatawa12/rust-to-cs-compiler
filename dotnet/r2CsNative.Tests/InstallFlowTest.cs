using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.Json.Nodes;
using VrcGetVpm;
using static r2CsNative.Tests.NetHttpClientTest;
using static r2CsNative.Tests.VpmFlow;
using AddPackageErr = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.mod_AddPackage.s_AddPackageErr;
using AddPackageOperation = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.mod_AddPackage.s_AddPackageOperation;
using Environment = VrcGetVpm.crt_VrcGetVpm.mod_Environment;
using PackageCollection = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageCollection.s_PackageCollection;
using CollectionWitness = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageCollection.Impl_VrcGetVpm_Traits_PackageCollection_for_PackageCollection;
using InstallerWitness = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.Impl_VrcGetVpm_Traits_PackageInstaller_for_PackageInstaller_T<VrcGetVpm.IHttpClient, VrcGetVpm.HttpClientWitness>;
using Settings = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_Settings.s_Settings;

namespace r2CsNative.Tests;

// The install flow (see VpmFlow) with a repository on a local HTTP server.
public sealed class InstallFlowTest : IDisposable
{
    private readonly LocalHttpServer _server = new();
    private readonly VpmFlow _flow = new();

    public void Dispose()
    {
        _server.Dispose();
        _flow.Dispose();
    }

    private string Env => _flow.Env;
    private string Project => _flow.Project;
    private void AddRepository(params (string name, string value)[] headers) => _flow.AddRepository(_server.Url("vpm.json"), headers);
    private void Install(string name, string? version = null) => _flow.Install(name, version);
    private string ProjectFile(string path) => _flow.ProjectFile(path);
    private bool ProjectExists(string path) => _flow.ProjectExists(path);
    private JsonNode VpmManifest() => _flow.VpmManifest();

    private sealed record Package(string Name, string Version, Dictionary<string, string> Files, Dictionary<string, string>? Dependencies = null)
    {
        public JsonObject Manifest()
        {
            var manifest = new JsonObject { ["name"] = Name, ["version"] = Version, ["displayName"] = Name };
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
                foreach (var (name, content) in Files.Append(new("package.json", Manifest().ToJsonString())))
                {
                    using var writer = new StreamWriter(archive.CreateEntry(name).Open());
                    writer.Write(content);
                }
            }
            return memory.ToArray();
        }

        public string ZipPath => $"/zips/{Name}-{Version}.zip";
    }

    private static readonly Package A = new("com.example.a", "1.0.0", new() { ["a.txt"] = "a" },
        new() { ["com.example.b"] = "^1.0.0" });
    private static readonly Package B100 = new("com.example.b", "1.0.0",
        new() { ["b.txt"] = "1.0.0", ["Editor/old.txt"] = "only in 1.0.0" });
    private static readonly Package B110 = new("com.example.b", "1.1.0", new() { ["b.txt"] = "1.1.0" });
    private static readonly Package B200 = new("com.example.b", "2.0.0", new() { ["b.txt"] = "2.0.0" });
    private static readonly Package Tool = new("com.example.tool", "1.0.0", new() { ["tool.txt"] = "tool" },
        new() { ["com.example.b"] = "^2.0.0" });
    private static readonly Package NeedsNonexistent = new("com.example.needs-nonexistent", "1.0.0", new() { ["n.txt"] = "n" },
        new() { ["com.example.nonexistent"] = "^1.0.0" });
    private static readonly Package Broken = new("com.example.broken", "1.0.0", new() { ["c.txt"] = "c" });
    private static readonly Package Missing = new("com.example.missing", "1.0.0", new() { ["d.txt"] = "d" });
    private static readonly Package Unreadable = new("com.example.b", "1.2.0", new() { ["b.txt"] = "1.2.0" });

    // Serves the repository at /vpm.json and the zips. Broken has a wrong zipSHA256; Missing has no
    // zip; the manifest of Unreadable cannot be read (its name is not a string).
    private void ServeRepository(string etag = "\"r1\"", params Package[] packages)
    {
        if (packages.Length == 0) packages = [A, B100, B110, B200, Tool, NeedsNonexistent, Broken, Missing];
        var packagesJson = new JsonObject();
        foreach (var package in packages)
        {
            var zip = package.Zip();
            if (package != Missing) _server.Route(package.ZipPath, LocalHttpServer.Response.Ok(zip));
            var manifest = package.Manifest();
            manifest["url"] = _server.Url(package.ZipPath.TrimStart('/')).ToString();
            manifest["zipSHA256"] = package == Broken
                ? new string('0', 64)
                : Convert.ToHexString(SHA256.HashData(zip)).ToLowerInvariant();
            if (package == Unreadable) manifest["name"] = 42;
            if (packagesJson[package.Name] is not JsonObject entry)
                packagesJson[package.Name] = entry = new JsonObject { ["versions"] = new JsonObject() };
            entry["versions"]![package.Version] = manifest;
        }

        var repo = new JsonObject
        {
            ["name"] = "Example Repository",
            ["id"] = "com.example.repo",
            ["url"] = _server.Url("vpm.json").ToString(),
            ["author"] = "example",
            ["packages"] = packagesJson,
        };
        _server.RouteWithEtag("/vpm.json", repo.ToJsonString(), etag);
    }


    [Fact]
    public void InstallWithDependency()
    {
        ServeRepository();
        AddRepository();
        Install("com.example.a");

        // the latest B matching ^1.0.0
        Assert.Equal("a", ProjectFile("Packages/com.example.a/a.txt"));
        Assert.Equal("1.1.0", ProjectFile("Packages/com.example.b/b.txt"));
        Assert.False(ProjectExists("Packages/com.example.b/Editor/old.txt"));

        var manifest = VpmManifest();
        Assert.Equal("1.0.0", (string?)manifest["dependencies"]!["com.example.a"]!["version"]);
        Assert.Null(manifest["dependencies"]!["com.example.b"]);
        Assert.Equal("1.0.0", (string?)manifest["locked"]!["com.example.a"]!["version"]);
        Assert.Equal("^1.0.0", (string?)manifest["locked"]!["com.example.a"]!["dependencies"]!["com.example.b"]);
        Assert.Equal("1.1.0", (string?)manifest["locked"]!["com.example.b"]!["version"]);

        // the repository and the zips are cached in the environment
        var repoCache = Assert.Single(Directory.GetFiles(Path.Combine(Env, "Repos"), "*.json"));
        Assert.Equal("com.example.repo", (string?)ReadJson(repoCache)["repo"]!["id"]);
        Assert.True(File.Exists(Path.Combine(Env, "Repos/com.example.a/vrc-get-com.example.a-1.0.0.zip")));
        Assert.True(File.Exists(Path.Combine(Env, "Repos/com.example.b/vrc-get-com.example.b-1.1.0.zip")));
        Assert.Contains("com.example.repo", File.ReadAllText(Path.Combine(Env, "settings.json")));
    }

    [Fact]
    public void SkipUnreadableManifest()
    {
        ServeRepository(packages: [A, B100, B110, Unreadable]);
        AddRepository();
        Install("com.example.a");

        // B 1.2.0 is left out of the repository, and the others of it are read
        Assert.Equal("1.1.0", ProjectFile("Packages/com.example.b/b.txt"));
        Assert.Equal("1.1.0", (string?)VpmManifest()["locked"]!["com.example.b"]!["version"]);
    }

    [Fact]
    public void ResolveUsesCache()
    {
        ServeRepository();
        AddRepository();
        Install("com.example.a");

        // the packages are gone but locked, as after cloning a project without Packages
        Directory.Delete(Path.Combine(Project, "Packages/com.example.a"), true);
        Directory.Delete(Path.Combine(Project, "Packages/com.example.b"), true);
        var before = _server.Requests.Count;

        _flow.Resolve();

        Assert.Equal("a", ProjectFile("Packages/com.example.a/a.txt"));
        Assert.Equal("1.1.0", ProjectFile("Packages/com.example.b/b.txt"));
        // only the repository is checked (304 by the etag); the zips come from the cache
        var after = _server.Requests.Skip(before).ToList();
        var request = Assert.Single(after);
        Assert.Equal("/vpm.json", request.Path);
        Assert.Equal("\"r1\"", request.Headers["If-None-Match"]);
    }

    [Fact]
    public void Upgrade()
    {
        ServeRepository();
        AddRepository();
        Install("com.example.b", "1.0.0");
        Assert.Equal("1.0.0", ProjectFile("Packages/com.example.b/b.txt"));
        Assert.True(ProjectExists("Packages/com.example.b/Editor/old.txt"));

        Install("com.example.b", "1.1.0");
        Assert.Equal("1.1.0", ProjectFile("Packages/com.example.b/b.txt"));
        // the old folder is replaced, not overwritten
        Assert.False(ProjectExists("Packages/com.example.b/Editor/old.txt"));
        Assert.Equal("1.1.0", (string?)VpmManifest()["locked"]!["com.example.b"]!["version"]);
        Assert.Equal("1.1.0", (string?)VpmManifest()["dependencies"]!["com.example.b"]!["version"]);
    }

    [Fact]
    public void InstallRestoresMissingPackages()
    {
        ServeRepository();
        AddRepository();
        Install("com.example.a");
        // locked but removed from Packages, as in a broken project
        Directory.Delete(Path.Combine(Project, "Packages/com.example.a"), true);
        Directory.Delete(Path.Combine(Project, "Packages/com.example.b"), true);

        Install("com.example.a");
        Assert.Equal("a", ProjectFile("Packages/com.example.a/a.txt"));
        Assert.Equal("1.1.0", ProjectFile("Packages/com.example.b/b.txt"));
        Assert.Equal("1.1.0", (string?)VpmManifest()["locked"]!["com.example.b"]!["version"]);
    }

    [Fact]
    public void Remove()
    {
        ServeRepository();
        AddRepository();
        Install("com.example.a");

        _flow.Remove("com.example.a");

        Assert.False(ProjectExists("Packages/com.example.a"));
        var manifest = VpmManifest();
        Assert.Null(manifest["dependencies"]!["com.example.a"]);
        Assert.Null(manifest["locked"]!["com.example.a"]);
        // B was only a dependency of A: removed as unused (transitive_unused_remove in vrc-get-vpm tests)
        Assert.False(ProjectExists("Packages/com.example.b"));
        Assert.Null(manifest["locked"]!["com.example.b"]);
    }

    [Fact]
    public void RepositoryHeadersAreSent()
    {
        ServeRepository();
        AddRepository(("Authorization", "Bearer secret"));
        Install("com.example.a");

        foreach (var request in _server.Requests)
            Assert.Equal("Bearer secret", request.Headers["Authorization"]);
        Assert.Contains(_server.Requests, x => x.Path == A.ZipPath);
    }

    [Fact]
    public void RepositoryUpdate()
    {
        ServeRepository("\"r1\"", A, B100);
        AddRepository();
        Install("com.example.a");
        Assert.Equal("1.0.0", ProjectFile("Packages/com.example.b/b.txt"));

        // a new version with a new etag is picked up by the next load
        ServeRepository("\"r2\"", A, B100, B110);
        Install("com.example.b", "1.1.0");
        Assert.Equal("1.1.0", ProjectFile("Packages/com.example.b/b.txt"));
    }

    [Fact]
    public void RepositoryUnreachableUsesCache()
    {
        ServeRepository();
        AddRepository();
        // the repository cannot be updated, but packages still install from the cached repository
        _server.Route("/vpm.json", LocalHttpServer.Response.Error(500));
        Install("com.example.a");
        Assert.Equal("a", ProjectFile("Packages/com.example.a/a.txt"));
    }

    [Fact]
    public void AddRepositoryErrors()
    {
        var error = ErrOf(_flow.TryAddRepository(_server.Url("vpm.json")));
        Assert.IsType<crt_VrcGetVpm.mod_Environment.s_AddRepositoryErr.v_Io>(error.Value);

        ServeRepository();
        AddRepository();
        error = ErrOf(_flow.TryAddRepository(_server.Url("vpm.json")));
        Assert.IsType<crt_VrcGetVpm.mod_Environment.s_AddRepositoryErr.v_AlreadyAdded>(error.Value);
    }

    [Theory]
    [InlineData("com.example.broken")]
    [InlineData("com.example.missing")]
    public void DownloadErrors(string name)
    {
        ServeRepository();
        AddRepository();
        var collection = _flow.LoadCollection();
        var project = _flow.LoadProject();
        var changes = OkOf(AddRequest(project, collection, Find(collection, name)));
        var error = ErrOf(Run(() => project.m_ApplyPendingChanges<VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.s_PackageInstaller<IHttpClient>, InstallerWitness>(_flow.Installer(), changes)));
        Assert.NotEmpty(error.f_message.ToString());
        Assert.False(ProjectExists($"Packages/{name}"));
        Assert.Null(VpmManifest()["dependencies"]![name]);
    }

    [Fact]
    public void ConflictingDependency()
    {
        ServeRepository();
        AddRepository();
        Install("com.example.a");

        // Tool needs B ^2.0.0 while the locked A needs B ^1.0.0: B 2.0.0 is installed with a conflict
        var collection = _flow.LoadCollection();
        var project = _flow.LoadProject();
        var changes = OkOf(AddRequest(project, collection, Find(collection, "com.example.tool")));
        var conflicts = changes.m_Conflicts();
        Assert.Equal(1, (int)conflicts.m_Len());
        var conflict = conflicts.m_Get<RustStr, StrEq, StrHash, StrBorrowStr, StrHash, StrEq>(S("com.example.b")).Value is crt_Core.mod_Option.s_Option<crt_VrcGetVpm.mod_UnityProject.mod_PendingProjectChanges.s_ConflictInfo>.v_Some some
            ? some.f_0
            : throw new Exception("no conflict for com.example.b");
        Assert.Equal(["com.example.a"], conflict.m_ConflictingPackages().ToArray().Select(x => x.ToString()));

        OkOf(Run(() => project.m_ApplyPendingChanges<VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.s_PackageInstaller<IHttpClient>, InstallerWitness>(_flow.Installer(), changes)));
        Assert.Equal("2.0.0", ProjectFile("Packages/com.example.b/b.txt"));
    }

    [Fact]
    public void DependencyNotFound()
    {
        ServeRepository();
        AddRepository();
        var collection = _flow.LoadCollection();
        var project = _flow.LoadProject();
        var error = ErrOf(AddRequest(project, collection, Find(collection, "com.example.needs-nonexistent")));
        var notFound = Assert.IsType<AddPackageErr.v_DependenciesNotFound>(error.Value);
        var (name, _) = Assert.Single(notFound.f_dependencies.m_AsSlice().ToArray());
        Assert.Equal("com.example.nonexistent", name.ToString());
    }

    private string[] RepoCacheFiles() =>
        Directory.Exists(Path.Combine(Env, "Repos")) ? Directory.GetFiles(Path.Combine(Env, "Repos"), "*.json") : [];

    private Environment.s_PendingRemoteRepo DownloadPending() =>
        OkOf(Run(() => Environment.m_DownloadRemoteRepo<IHttpClient, HttpClientWitness>(_server.Url("vpm.json"),
            crt_Core.mod_Option.s_Option<RustStr>.v_None.instance, H(), _flow.Http)));

    // VPAI: a repository is used before the user confirms, and saved only after that
    [Fact]
    public void PendingRepository()
    {
        ServeRepository();
        var settings = OkOf(Run(() => Settings.m_Load(_flow.EnvIo)));
        var pending = DownloadPending();
        Assert.True(settings.m_CanAddRemoteRepo(pending.m_Url(), pending.m_Repo().m_Repo()));

        var collection = OkOf(Run(() => PackageCollection.m_Load<IHttpClient, HttpClientWitness>(settings, _flow.EnvIo,
            crt_Core.mod_Option.s_Option<IHttpClient>.v_Some.ctor(_flow.Http))));
        collection.m_AddPendingRepo(pending);
        var project = _flow.LoadProject();
        var changes = OkOf(AddRequest(project, collection, Find(collection, "com.example.a")));
        // nothing is written for the repository until it is saved
        Assert.Empty(RepoCacheFiles());
        Assert.False(File.Exists(Path.Combine(Env, "settings.json")));

        OkOf(Run(() => Environment.m_SavePendingRepo(settings, pending, _flow.EnvIo)));
        OkOf(Run(() => settings.m_Save(_flow.EnvIo)));
        OkOf(Run(() => project.m_ApplyPendingChanges<VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.s_PackageInstaller<IHttpClient>, InstallerWitness>(_flow.Installer(), changes)));
        Assert.Equal("1.1.0", ProjectFile("Packages/com.example.b/b.txt"));

        // saved as a normal repository, named by its id
        var repoCache = Assert.Single(RepoCacheFiles());
        Assert.Equal("com.example.repo.json", Path.GetFileName(repoCache));
        Assert.Contains("com.example.repo", File.ReadAllText(Path.Combine(Env, "settings.json")));
        Find(_flow.LoadCollection(), "com.example.a");
    }

    [Fact]
    public void PendingRepositoryAlreadyAdded()
    {
        ServeRepository();
        AddRepository();
        var settings = OkOf(Run(() => Settings.m_Load(_flow.EnvIo)));
        var pending = DownloadPending();
        Assert.False(settings.m_CanAddRemoteRepo(pending.m_Url(), pending.m_Repo().m_Repo()));
        var error = ErrOf(Run(() => Environment.m_SavePendingRepo(settings, pending, _flow.EnvIo)));
        Assert.IsType<Environment.s_AddRepositoryErr.v_AlreadyAdded>(error.Value);
        Assert.Single(RepoCacheFiles());
    }

    private void InstallWithExact(string name, string version, params string[] exact)
    {
        var exactPackages = crt_Std.mod_Collections.mod_Hash.mod_Set.s_HashSet<RustStr>.m_New();
        foreach (var package in exact) exactPackages.m_Insert<StrEq, StrHash>(S(package));
        var collection = _flow.LoadCollection();
        var project = _flow.LoadProject();
        var operation = new AddPackageOperation(new AddPackageOperation.v_InstallToDependenciesWithExact { f_exactPackages = exactPackages });
        var changes = OkOf(Run(() => project.m_AddPackageRequest<PackageCollection, CollectionWitness>(collection, new[] { Find(collection, name, version) }, operation, false)));
        OkOf(Run(() => project.m_ApplyPendingChanges<VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.s_PackageInstaller<IHttpClient>, InstallerWitness>(_flow.Installer(), changes)));
    }

    [Fact]
    public void ExactDowngrades()
    {
        ServeRepository();
        AddRepository();
        Install("com.example.b", "1.1.0");

        InstallWithExact("com.example.b", "1.0.0", "com.example.b");
        Assert.Equal("1.0.0", ProjectFile("Packages/com.example.b/b.txt"));
        Assert.Equal("1.0.0", (string?)VpmManifest()["locked"]!["com.example.b"]!["version"]);
        Assert.Equal("1.0.0", (string?)VpmManifest()["dependencies"]!["com.example.b"]!["version"]);
    }

    [Fact]
    public void NotExactKeepsNewer()
    {
        ServeRepository();
        AddRepository();
        Install("com.example.b", "1.1.0");

        InstallWithExact("com.example.b", "1.0.0");
        Assert.Equal("1.1.0", ProjectFile("Packages/com.example.b/b.txt"));
        Assert.Equal("1.1.0", (string?)VpmManifest()["locked"]!["com.example.b"]!["version"]);
        Assert.Equal("1.1.0", (string?)VpmManifest()["dependencies"]!["com.example.b"]!["version"]);
    }

    [Fact]
    public void ExactInstallsNew()
    {
        ServeRepository();
        AddRepository();
        InstallWithExact("com.example.b", "1.0.0", "com.example.b");
        Assert.Equal("1.0.0", ProjectFile("Packages/com.example.b/b.txt"));
        Assert.Equal("1.0.0", (string?)VpmManifest()["dependencies"]!["com.example.b"]!["version"]);
    }
}
