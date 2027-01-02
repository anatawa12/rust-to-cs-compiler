using System.Collections.Generic;
using System.Text.Json.Nodes;
using r2CsRuntime;
using r2CsRuntime.Tests;
using VrcGetVpm;
using static r2CsNative.Tests.NetHttpClientTest;
using Headers = VrcGetVpm.crt_Indexmap.mod_Map.s_IndexMap<string, string>;
using DefaultEnvironmentIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo;
using DefaultProjectIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo;
using Environment = VrcGetVpm.crt_VrcGetVpm.mod_Environment;
using PackageCollection = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageCollection.s_PackageCollection;
using PackageInstaller = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.s_PackageInstaller<VrcGetVpm.IHttpClient>;
using CollectionWitness = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageCollection.Impl_VrcGetVpm_Traits_PackageCollection_for_PackageCollection;
using InstallerWitness = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.Impl_VrcGetVpm_Traits_PackageInstaller_for_PackageInstaller_T<VrcGetVpm.IHttpClient, VrcGetVpm.HttpClientWitness>;
using Settings = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_Settings.s_Settings;
using UnityProject = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.s_UnityProject;
using PackageInfo = VrcGetVpm.crt_VrcGetVpm.s_PackageInfo;
using PendingProjectChanges = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.mod_PendingProjectChanges.s_PendingProjectChanges;
using AddPackageOperation = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.mod_AddPackage.s_AddPackageOperation;
using AddPackageErr = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.mod_AddPackage.s_AddPackageErr;
using AddRepositoryErr = VrcGetVpm.crt_VrcGetVpm.mod_Environment.s_AddRepositoryErr;
using VersionSelector = VrcGetVpm.crt_VrcGetVpm.mod_VersionSelector.s_VersionSelector;
using Version = VrcGetVpm.crt_VrcGetVpm.mod_Version.mod_Version_.s_Version;

namespace r2CsNative.Tests;

// The flow of vrc-get's commands (vrc-get/vrc-get/src/commands.rs: load_collection, Install,
// Resolve, Remove) on the transpiled vrc-get-vpm, with a temporary environment and Unity project.
public sealed class VpmFlow : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "r2cs-flow-" + Guid.NewGuid());
    private readonly HttpClient _client = NetHttpClient.CreateDefaultClient("r2cs-test");

    public RecordingHttpClient Http { get; }
    public DefaultEnvironmentIo EnvIo { get; }
    public string Env => Path.Combine(_root, "env");
    public string Project => Path.Combine(_root, "project");

    public VpmFlow()
    {
        Http = new RecordingHttpClient(new NetHttpClient(_client));
        Directory.CreateDirectory(Env);
        EnvIo = DefaultEnvironmentIo.m_New(P(Env));
        // VRChat's repositories are not reachable from the tests
        WriteJson(Path.Combine(Env, "vrc-get/settings.json"),
            new JsonObject { ["ignoreOfficialRepository"] = true, ["ignoreCuratedRepository"] = true });
        CreateProject(Project);
    }

    public void Dispose()
    {
        _client.Dispose();
        Directory.Delete(_root, true);
    }

    public static string P(string path) => path;

    public static T Run<T>(Func<RustTask<T>> body) => TestTasks.Run(body);

    public static void WriteJson(string path, JsonNode json)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, json.ToJsonString());
    }

    public static JsonNode ReadJson(string path) => JsonNode.Parse(File.ReadAllText(path))!;

    private static void CreateProject(string project)
    {
        WriteJson(Path.Combine(project, "Packages/vpm-manifest.json"),
            new JsonObject { ["dependencies"] = new JsonObject(), ["locked"] = new JsonObject() });
        WriteJson(Path.Combine(project, "Packages/manifest.json"), new JsonObject { ["dependencies"] = new JsonObject() });
        Directory.CreateDirectory(Path.Combine(project, "ProjectSettings"));
        File.WriteAllText(Path.Combine(project, "ProjectSettings/ProjectVersion.txt"),
            "m_EditorVersion: 2022.3.22f1\nm_EditorVersionWithRevision: 2022.3.22f1 (887be4894c44)\n");
    }

    public void AddRepository(Uri url, params (string name, string value)[] headers)
    {
        var settings = Run(() => Settings.m_Load(EnvIo));
        Run(() => Environment.m_AddRemoteRepo<IHttpClient, HttpClientWitness>(settings, url,
            crt_Core.mod_Option.s_Option<string>.None, H(headers), EnvIo, Http));
        Run(() => settings.m_Save(EnvIo));
    }

    // load_collection
    public PackageCollection LoadCollection()
    {
        var settings = Run(() => Settings.m_Load(EnvIo));
        var collection = Run(() => PackageCollection.m_Load<IHttpClient, HttpClientWitness>(settings, EnvIo,
            crt_Core.mod_Option.s_Option<IHttpClient>.Some(Http)));
        settings.m_UpdateId(collection);
        var removed = settings.m_RemoveIdDuplication();
        Run(() => collection.m_RemoveRepositories(removed.m_AsSlice(), EnvIo));
        Run(() => settings.m_Save(EnvIo));
        return collection;
    }

    public UnityProject LoadProject() => Run(() => UnityProject.m_Load(DefaultProjectIo.m_New(P(Project))));

    public PackageInstaller Installer() =>
        PackageInstaller.m_New<HttpClientWitness>(EnvIo, crt_Core.mod_Option.s_Option<IHttpClient>.Some(Http));

    public static PackageInfo Find(PackageCollection collection, string name, string? version = null)
    {
        var selector = version == null
            ? VersionSelector.m_LatestFor(crt_Core.mod_Option.s_Option<crt_VrcGetVpm.mod_Version.mod_UnityVersion.s_UnityVersion>.None, false)
            : VersionSelector.m_SpecificVersion(default(crt_VrcGetVpm.mod_Version.mod_Version_.Impl_Core_Str_Traits_FromStr_for_Version).m_FromStr(version));
        return default(CollectionWitness).m_FindPackageByName(collection, name, selector) is { has: true } some
            ? some.f_0
            : throw new Exception($"package not found: {name}");
    }

    public static PendingProjectChanges AddRequest(
        UnityProject project, PackageCollection collection, params PackageInfo[] packages) =>
        Run(() => project.m_AddPackageRequest<PackageCollection, CollectionWitness>(collection, packages, InstallOperation(), false));

    // InstallToDependenciesWithExact without exact packages: the other operations are not transpiled
    public static AddPackageOperation InstallOperation(params string[] exact)
    {
        var exactPackages = crt_Std.mod_Collections.mod_Hash.mod_Set.s_HashSet<string>.m_New();
#if R2CS_DEFAULT_KEYS
        foreach (var package in exact) exactPackages.m_Insert(package);
#else
        foreach (var package in exact) exactPackages.m_Insert<StrEq, StrHash>(package);
#endif
        return new AddPackageOperation(new AddPackageOperation.v_InstallToDependenciesWithExact { f_exactPackages = exactPackages });
    }

    // Install
    public void Install(string name, string? version = null)
    {
        var collection = LoadCollection();
        var project = LoadProject();
        var changes = AddRequest(project, collection, Find(collection, name, version));
        Run(() => project.m_ApplyPendingChanges<PackageInstaller, InstallerWitness>(Installer(), changes));
    }

    // Resolve
    public void Resolve()
    {
        var collection = LoadCollection();
        var project = LoadProject();
        var changes = Run(() => project.m_ResolveRequest<PackageCollection, CollectionWitness>(collection));
        Run(() => project.m_ApplyPendingChanges<PackageInstaller, InstallerWitness>(Installer(), changes));
    }

    // Remove
    public void Remove(params string[] names)
    {
        var project = LoadProject();
        var changes = Run(() => project.m_RemoveRequest(names));
        Run(() => project.m_ApplyPendingChanges<PackageInstaller, InstallerWitness>(Installer(), changes));
    }

    public string ProjectFile(string path) => File.ReadAllText(Path.Combine(Project, path));
    public bool ProjectExists(string path) => Path.Exists(Path.Combine(Project, path));
    public JsonNode VpmManifest() => ReadJson(Path.Combine(Project, "Packages/vpm-manifest.json"));
}

// Records the requests vrc-get-vpm makes, and whether get_with_etag found the cache up to date
public sealed class RecordingHttpClient(IHttpClient inner) : IHttpClient
{
    public sealed record Request(Uri Url, string? Etag, bool NotModified);

    private readonly List<Request> _requests = new();

    public IReadOnlyList<Request> Requests
    {
        get
        {
            lock (_requests) return _requests.ToArray();
        }
    }

    private void Record(Request request)
    {
        lock (_requests) _requests.Add(request);
    }

    public RustTask<NetworkBody> m_Get(Uri url, Headers headers)
    {
        Record(new Request(url, null, false));
        return inner.m_Get(url, headers);
    }

    public async RustTask<crt_Core.mod_Option.s_Option<(NetworkBody, crt_Core.mod_Option.s_Option<string>)>> m_GetWithEtag(
        Uri url, Headers headers, crt_Core.mod_Option.s_Option<string> etag)
    {
        var result = await inner.m_GetWithEtag(url, headers, etag);
        var notModified = result is { has: false };
        Record(new Request(url, etag is { has: true } some ? some.f_0 : null, notModified));
        return result;
    }
}
