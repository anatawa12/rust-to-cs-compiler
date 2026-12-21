using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Text;
using r2CsRuntime;
using VrcGetVpm;
using AddPackageOperation = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.mod_AddPackage.s_AddPackageOperation;
using DefaultEnvironmentIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo;
using DefaultProjectIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo;
using Environment = VrcGetVpm.crt_VrcGetVpm.mod_Environment;
using Headers = VrcGetVpm.crt_Indexmap.mod_Map.s_IndexMap<VrcGetVpm.RustStr, VrcGetVpm.RustStr>;
// the witnesses of `Box<str>: Eq` and `Box<str>: PartialEq`, the bounds of the keys of the maps and sets
using BoxStrPartialEq = VrcGetVpm.crt_Alloc.mod_Boxed.Impl_Core_Cmp_PartialEq_for_Box_T<VrcGetVpm.RustStr, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_PartialEq_for_str>;
using BoxStrHash = VrcGetVpm.crt_Alloc.mod_Boxed.Impl_Core_Hash_Hash_for_Box_T<VrcGetVpm.RustStr, VrcGetVpm.crt_Core.mod_Hash.mod_Impls.Impl_Core_Hash_Hash_for_str>;
using BoxStrEq = VrcGetVpm.crt_Alloc.mod_Boxed.Impl_Core_Cmp_Eq_for_Box_T<VrcGetVpm.RustStr, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_Eq_for_str, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_PartialEq_for_str>;
using PackageChange = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.mod_PendingProjectChanges.s_PackageChange;
using PackageCollection = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageCollection.s_PackageCollection;
using PackageInfo = VrcGetVpm.crt_VrcGetVpm.s_PackageInfo;
using CollectionWitness = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageCollection.Impl_VrcGetVpm_Traits_PackageCollection_for_PackageCollection;
using PackageInstaller = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.s_PackageInstaller<VrcGetVpm.IHttpClient>;
using InstallerWitness = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_PackageInstaller.Impl_VrcGetVpm_Traits_PackageInstaller_for_PackageInstaller<VrcGetVpm.IHttpClient, VrcGetVpm.HttpClientWitness>;
using PartialUnityVersion = VrcGetVpm.crt_VrcGetVpm.mod_PackageManifest.mod_PartialUnityVersion.s_PartialUnityVersion;
using PendingRemoteRepo = VrcGetVpm.crt_VrcGetVpm.mod_Environment.s_PendingRemoteRepo;
using PrereleaseAcceptance = VrcGetVpm.crt_VrcGetVpm.mod_Version.mod_Range.s_PrereleaseAcceptance;
using RemoveReason = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.mod_PendingProjectChanges.s_RemoveReason;
using Settings = VrcGetVpm.crt_VrcGetVpm.mod_Environment.mod_Settings.s_Settings;
using UnityProject = VrcGetVpm.crt_VrcGetVpm.mod_UnityProject.s_UnityProject;
using UnityVersion = VrcGetVpm.crt_VrcGetVpm.mod_Version.mod_UnityVersion.s_UnityVersion;
using VersionRange = VrcGetVpm.crt_VrcGetVpm.mod_Version.mod_Range.s_VersionRange;
using VersionSelector = VrcGetVpm.crt_VrcGetVpm.mod_VersionSelector.s_VersionSelector;

[assembly: InternalsVisibleTo("Vpai.Tests")]

namespace Anatawa12.VpmPackageAutoInstaller
{
    internal enum Progress
    {
        LoadingConfigJson,
        LoadingVpmManifestJson,
        LoadingGlobalSettingsJson,
        DownloadingRepositories,
        DownloadingNewRepositories,
        ResolvingDependencies,
        Prompting,
        SavingRemoteRepositories,
        DownloadingAndExtractingPackages,
        SavingConfigChanges,
        RefreshingUnityPackageManger,
        Finish
    }

    // The dialogs and the progress bar of the installer; Unity's EditorUtility in the editor.
    internal interface IInstallerUi
    {
        void ShowProgress(string message, Progress progress);

        // an error shown even without prompts (VPM_PACKAGE_AUTO_INSTALLER_NO_PROMPT)
        void Fatal(string message);

        // an error shown only with prompts; always logged
        void Error(string message);

        void NothingToDo();

        // true to install. Not asked without prompts.
        bool Confirm(string message);
    }

    // The install flow of VPAI on the transpiled vrc-get-vpm, without Unity APIs.
    internal sealed class Installer
    {
        private readonly DefaultEnvironmentIo _envIo;
        private readonly IHttpClient _http;
        private readonly string _projectDir;
        private readonly IInstallerUi _ui;

        public Installer(DefaultEnvironmentIo envIo, IHttpClient http, string projectDir, IInstallerUi ui)
        {
            _envIo = envIo;
            _http = http;
            _projectDir = projectDir;
            _ui = ui;
        }

        private static RustStr S(string text) => ((crt_Alloc.mod_String.s_String)text).m_AsStr();

        private static T Ok<T, TE>(crt_Core.mod_Result.s_Result<T, TE> result) => result.Value switch
        {
            crt_Core.mod_Result.s_Result<T, TE>.v_Ok ok => ok.f_0,
            crt_Core.mod_Result.s_Result<T, TE>.v_Err err => throw new Exception(err.f_0?.ToString()),
            _ => throw new InvalidOperationException(),
        };

        private static T? Some<T>(crt_Core.mod_Option.s_Option<T> option) where T : class =>
            option.Value is crt_Core.mod_Option.s_Option<T>.v_Some some ? some.f_0 : null;


        // the transpiled Rust iterators are IEnumerator
        private static IEnumerable<T> Seq<T>(IEnumerator<T> iterator)
        {
            while (iterator.MoveNext()) yield return iterator.Current;
        }

        private static PrereleaseAcceptance Acceptance(bool includePrerelease) => includePrerelease
            ? PrereleaseAcceptance.v_Allow.instance
            : PrereleaseAcceptance.v_Minimum.instance;

        public static bool IsOlderThan(UnityVersion unity, PartialUnityVersion minimum) =>
            (unity.m_Major(), unity.m_Minor()).CompareTo((minimum.m_Major(), minimum.m_Minor())) < 0;

        // false if nothing is installed
        public async RustTask<bool> Install(VpaiConfig config, string? editorUnityVersion)
        {
            var editorUnity = editorUnityVersion == null ? null : Some(UnityVersion.m_Parse(S(editorUnityVersion)));
            if (editorUnity is not null && config.MinimumUnity is not null && IsOlderThan(editorUnity, config.MinimumUnity))
            {
                _ui.Fatal(MinimumUnityVersionMessage(config.MinimumUnity));
                return false;
            }

            _ui.ShowProgress("Loading Packages/vpm-manifest.json...", Progress.LoadingVpmManifestJson);
            var project = Ok(await UnityProject.m_Load(DefaultProjectIo.m_New(crt_Std.mod_Path.s_Path.m_New(S(_projectDir)))));
            _ui.ShowProgress("Loading settings.json...", Progress.LoadingGlobalSettingsJson);
            var settings = Ok(await Settings.m_Load(_envIo));

            _ui.ShowProgress("Downloading package information...", Progress.DownloadingRepositories);
            var collection = await LoadCollection(settings);

            _ui.ShowProgress("Downloading new repositories...", Progress.DownloadingNewRepositories);
            var pendingRepos = new List<PendingRemoteRepo>();
            foreach (var repo in config.VpmRepositories)
            {
                var headers = Headers.m_New();
                foreach (var header in repo.Headers) headers.m_Insert<BoxStrHash, BoxStrEq, BoxStrPartialEq>(S(header.Key), S(header.Value));
                var pending = Ok(await Environment.m_DownloadRemoteRepo<IHttpClient, HttpClientWitness>(new Uri(repo.Url),
                    crt_Core.mod_Option.s_Option<RustStr>.v_None.instance, headers, _http));
                // already added repositories are allowed
                if (!settings.m_CanAddRemoteRepo(pending.m_Url(), pending.m_Repo().m_Repo())) continue;
                if (pendingRepos.Any(x => x.m_Url() == pending.m_Url())) continue;
                collection.m_AddPendingRepo(pending);
                pendingRepos.Add(pending);
            }

            _ui.ShowProgress("Resolving dependencies...", Progress.ResolvingDependencies);
            var unity = project.m_UnityVersion();
            var acceptance = Acceptance(config.IncludePrerelease);
            var unityIncompatibles = new Dictionary<string, VersionRange>();
            var packages = new List<PackageInfo>();
            var exactPackages = crt_Std.mod_Collections.mod_Hash.mod_Set.s_HashSet<RustStr>.m_New();
            foreach (var dependency in config.VpmDependencies)
            {
                var package = Some(default(CollectionWitness).m_FindPackageByName(collection, S(dependency.Name),
                    VersionSelector.m_RangeFor(crt_Core.mod_Option.s_Option<UnityVersion>.v_Some.ctor(unity), dependency.Range, acceptance)));
                if (package is null)
                {
                    var withoutUnity = Some(default(CollectionWitness).m_FindPackageByName(collection, S(dependency.Name),
                        VersionSelector.m_RangeFor(crt_Core.mod_Option.s_Option<UnityVersion>.v_None.instance, dependency.Range, acceptance)));
                    if (withoutUnity is null)
                        throw new Exception($"package not found: {dependency.Name} version {dependency.Range}");
                    unityIncompatibles[dependency.Name] = dependency.Range;
                    continue;
                }

                if (SatisfiedVersion(project, dependency, package) is { } satisfied)
                {
                    // keep the installed version, but request it so that vrc-get-vpm installs it and its
                    // dependencies again if they are missing from Packages
                    var installed = Some(default(CollectionWitness).m_FindPackageByName(collection, S(dependency.Name), VersionSelector.m_SpecificVersion(satisfied)));
                    if (installed is null) continue;
                    package = installed;
                }
                packages.Add(package);
                if (dependency.Exact) exactPackages.m_Insert<BoxStrEq, BoxStrPartialEq, BoxStrHash>(S(dependency.Name));
            }

            if (unityIncompatibles.Count != 0)
            {
                _ui.Error(UnityIncompatibleMessage(collection, unityIncompatibles, acceptance, editorUnityVersion));
                return false;
            }

            if (packages.Count == 0)
            {
                if (!config.SilentIfInstalled) _ui.NothingToDo();
                return false;
            }

            var operation = new AddPackageOperation(new AddPackageOperation.v_InstallToDependenciesWithExact { f_exactPackages = exactPackages });
            var requested = await project.m_AddPackageRequest<PackageCollection, CollectionWitness>(collection, packages.ToArray(), operation, config.IncludePrerelease);
            if (requested.Value is crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_UnityProject.mod_PendingProjectChanges.s_PendingProjectChanges, crt_VrcGetVpm.mod_UnityProject.mod_AddPackage.s_AddPackageErr>.v_Err addError)
            {
                _ui.Error("Installing package failed:\n" + addError.f_0 + "\n\nPlease see console for more details");
                return false;
            }
            var changes = Ok(requested);

            var conflicts = changes.m_Conflicts().ToList();
            var unityConflicts = conflicts.Where(x => x.Item2.m_ConflictsWithUnity()).Select(x => x.Item1.ToString()).ToList();
            if (unityConflicts.Count != 0)
            {
                var message = new StringBuilder("The following packages are incompatible with current unity!\n");
                foreach (var conflict in unityConflicts) message.Append("- ").Append(conflict).Append('\n');
                message.Append("\nPlease change unity version before installing packages!");
                _ui.Error(message.ToString());
                return false;
            }

            var packageConflicts = conflicts.Where(x => x.Item2.m_ConflictingPackages().Length != 0).ToList();
            if (packageConflicts.Count != 0)
            {
                var message = new StringBuilder("Installing package failed due to conflicts:");
                foreach (var (name, conflict) in packageConflicts)
                    message.Append("\n- ").Append(name).Append(" conflicts with ")
                        .Append(string.Join(", ", conflict.m_ConflictingPackages().ToArray().Select(x => x.ToString())));
                message.Append("\n\nPlease see console for more details");
                _ui.Error(message.ToString());
                return false;
            }

            var installs = changes.m_PackageChanges()
                .Select(x => x.Item2.Value is PackageChange.v_Install install ? Some(install.f_0.m_InstallPackage()) : null)
                .Where(x => x is not null)
                .Select(x => (Name: x!.m_Name().ToString(), Version: x.m_Version().ToString()))
                .OrderBy(x => x.Name, StringComparer.Ordinal)
                .ToList();
            if (installs.Count == 0)
            {
                if (!config.SilentIfInstalled) _ui.NothingToDo();
                return false;
            }

            _ui.ShowProgress("Prompting to user...", Progress.Prompting);
            if (!_ui.Confirm(ConfirmMessage(changes, installs, pendingRepos)))
                return false;

            // user confirm got. now, edit settings

            _ui.ShowProgress("Saving remote repositories...", Progress.SavingRemoteRepositories);
            foreach (var pending in pendingRepos)
                Ok(await Environment.m_SavePendingRepo(settings, pending, _envIo));
            Ok(await settings.m_Save(_envIo));

            // the changes to Packages/vpm-manifest.json and manifest.json are saved by apply_pending_changes
            _ui.ShowProgress("Downloading & Extracting packages...", Progress.DownloadingAndExtractingPackages);
            var installer = PackageInstaller.m_New<HttpClientWitness>(_envIo, crt_Core.mod_Option.s_Option<IHttpClient>.v_Some.ctor(_http));
            Ok(await project.m_ApplyPendingChanges<PackageInstaller, InstallerWitness>(installer, changes));

            return true;
        }

        // vrc-get's load_collection: load with updating the caches, and remove repositories with the same id
        private async RustTask<PackageCollection> LoadCollection(Settings settings)
        {
            var collection = Ok(await PackageCollection.m_Load<IHttpClient, HttpClientWitness>(settings, _envIo, crt_Core.mod_Option.s_Option<IHttpClient>.v_Some.ctor(_http)));
            var updated = settings.m_UpdateId(collection);
            var removed = settings.m_RemoveIdDuplication();
            if (removed.m_Len() != 0) await collection.m_RemoveRepositories(removed.m_AsSlice(), _envIo);
            if (updated || removed.m_Len() != 0) Ok(await settings.m_Save(_envIo));
            return collection;
        }

        // VPAI does not change a dependency that is listed in the dependencies and locked at a version
        // satisfying the config: an exact one at the version, or a range one at a version in the range.
        // Returns the locked version then.
        private static crt_VrcGetVpm.mod_Version.mod_Version_.s_Version? SatisfiedVersion(UnityProject project, VpaiDependency dependency, PackageInfo package)
        {
            if (!Seq(project.m_Dependencies()).Any(x => x.ToString() == dependency.Name)) return null;
            var locked = project.m_GetLocked(S(dependency.Name)).Value is crt_Core.mod_Option.s_Option<crt_VrcGetVpm.mod_UnityProject.s_LockedDependencyInfo>.v_Some some
                ? some.f_0
                : null;
            if (locked is null) return null;
            var satisfied = dependency.Exact
                ? locked.m_Version().Equals(package.m_Version())
                : dependency.Range.m_Matches(locked.m_Version());
            return satisfied ? locked.m_Version() : null;
        }

        private static string ConfirmMessage(crt_VrcGetVpm.mod_UnityProject.mod_PendingProjectChanges.s_PendingProjectChanges changes,
            List<(string Name, string Version)> installs, List<PendingRemoteRepo> pendingRepos)
        {
            var message = new StringBuilder("You're installing the following packages:");
            foreach (var (name, version) in installs)
                message.Append('\n').Append(name).Append(" version ").Append(version);

            if (pendingRepos.Count != 0)
            {
                message.Append("\n\nThis will add following repositories:");
                foreach (var repo in pendingRepos)
                    message.Append('\n').Append(repo.m_Url());
            }

            var legacyPaths = changes.m_RemoveLegacyFolders().ToArray().Concat(changes.m_RemoveLegacyFiles().ToArray()).ToList();
            if (legacyPaths.Count != 0)
            {
                message.Append("\n\nYou're also deleting the following files/folders:");
                foreach (var (path, _) in legacyPaths)
                    message.Append('\n').Append(path.m_ToStringLossy());
            }

            var legacyPackages = changes.m_PackageChanges()
                .Where(x => x.Item2.Value is PackageChange.v_Remove remove && remove.f_0.m_Reason().Value is RemoveReason.v_Legacy)
                .Select(x => x.Item1.ToString())
                .OrderBy(x => x, StringComparer.Ordinal)
                .ToList();
            if (legacyPackages.Count != 0)
            {
                message.Append("\n\nYou're also deleting the following legacy Packages:");
                foreach (var name in legacyPackages)
                    message.Append("\n- ").Append(name);
            }

            return message.ToString();
        }

        private static string UnityIncompatibleMessage(PackageCollection collection,
            Dictionary<string, VersionRange> unityIncompatibles, PrereleaseAcceptance acceptance, string? editorUnityVersion)
        {
            if (unityIncompatibles.ContainsKey("com.vrchat.avatars")
                || unityIncompatibles.ContainsKey("com.vrchat.worlds")
                || unityIncompatibles.ContainsKey("com.vrchat.base")
                || unityIncompatibles.ContainsKey("com.vrchat.core.vpm-resolver"))
            {
                // VRCSDK has both upper and lower limit. it might hit upper limit
                if (editorUnityVersion != null && !editorUnityVersion.StartsWith("2019.", StringComparison.Ordinal))
                {
                    // it's not unity 2019 so the tool looks requires 2019.x SDK but not 2019.x
                    return "You're installing tools that require VRCSDK for Unity 2019.x " +
                           "but you're using other versions of VRCSDK!\n" +
                           "Please use older VRCSDK or wait for tool updates!";
                }
            }

            // otherwise, Upgrade Unity is required.
            var minimumVersion = unityIncompatibles
                .Select(p => MinimumUnityVersionForPackage(p.Key, p.Value))
                .Where(x => x is not null)
                .OrderBy(x => (x!.m_Major(), x.m_Minor()))
                .LastOrDefault();

            return minimumVersion is null
                ? "You're installing packages incompatible with your unity!"
                : MinimumUnityVersionMessage(minimumVersion);

            PartialUnityVersion? MinimumUnityVersionForPackage(string package, VersionRange range)
            {
                return Seq(default(CollectionWitness).m_FindPackages(collection, S(package)))
                    .Where(x => range.m_MatchPre(x.m_Version(), acceptance))
                    .Select(x => Some(x.m_PackageJson().m_Unity()))
                    .Where(x => x is not null)
                    .OrderBy(x => (x!.m_Major(), x.m_Minor()))
                    .FirstOrDefault();
            }
        }

        public static string MinimumUnityVersionMessage(PartialUnityVersion minimum) =>
            $"You're installing packages requires unity {minimum.m_Major()}.{minimum.m_Minor()} or later! \n" +
            $"Please upgrade your unity to {minimum.m_Major()}.{minimum.m_Minor()} or later!";
    }
}
