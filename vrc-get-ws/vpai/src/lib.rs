//! VPAI's config.json and its install flow on vrc-get-vpm.
//!
//! The dialogs and the progress bar are the C# side's (`InstallerUi`, Unity's EditorUtility in the
//! editor).

use std::collections::HashSet;
use std::path::Path;

use indexmap::IndexMap;
use serde::Deserialize;
use url::Url;
use vrc_get_vpm::environment::{
    PackageCollection, PackageInstaller, PendingRemoteRepo, Settings, download_remote_repo,
    save_pending_repo,
};
use vrc_get_vpm::io::{DefaultEnvironmentIo, DefaultProjectIo};
use vrc_get_vpm::unity_project::AddPackageOperation;
use vrc_get_vpm::unity_project::PendingProjectChanges;
use vrc_get_vpm::unity_project::pending_project_changes::{ConflictInfo, RemoveReason};
use vrc_get_vpm::version::{PrereleaseAcceptance, UnityVersion, Version, VersionRange};
use vrc_get_vpm::{
    HttpClient, PackageCollection as _, PackageInfo, PartialUnityVersion, UnityProject,
    VersionSelector,
};

/// The dialogs and the progress bar of the installer.
pub trait InstallerUi {
    /// `ratio` is the progress, from 0 to 1.
    fn show_progress(&self, message: &str, ratio: f32);

    /// An error shown even without prompts (VPM_PACKAGE_AUTO_INSTALLER_NO_PROMPT).
    fn fatal(&self, message: &str);

    /// An error shown only with prompts; always logged.
    fn error(&self, message: &str);

    fn nothing_to_do(&self);

    /// True to install. Not asked without prompts.
    fn confirm(&self, message: &str) -> bool;
}

/// The steps of the progress bar: the C# side shows loading config.json (0), refreshing Unity
/// Package Manager (10) and the end (11).
const STEPS: f32 = 11.0;

/// config.json of VPAI.
pub struct VpaiConfig {
    /// The URLs and the headers.
    repositories: Vec<(Box<str>, IndexMap<Box<str>, Box<str>>)>,
    include_prerelease: bool,
    silent_if_installed: bool,
    minimum_unity: Option<PartialUnityVersion>,
    dependencies: Vec<VpaiDependency>,
}

struct VpaiDependency {
    name: Box<str>,
    range: VersionRange,
    /// A plain version such as "1.2.3" (not "^1.2.3" or "1.2.3-beta"): VPAI downgrades a newer
    /// installed version to it.
    exact: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawConfig {
    #[serde(default)]
    vpm_repositories: Vec<RawRepository>,
    #[serde(default)]
    include_prerelease: bool,
    #[serde(default)]
    silent_if_installed: bool,
    #[serde(default)]
    minimum_unity: Option<PartialUnityVersion>,
    #[serde(default)]
    vpm_dependencies: IndexMap<Box<str>, Box<str>>,
}

/// A repository of config.json: its URL, or an object with the URL and the headers.
///
/// Read by hand rather than as `#[serde(untagged)]`, whose buffer (serde's `Content`) the transpiled
/// serde does not have with its input fixed to JSON (`--serde-json` of the transpiler).
enum RawRepository {
    Url(Box<str>),
    WithHeaders {
        url: Box<str>,
        headers: IndexMap<Box<str>, Box<str>>,
    },
}

impl<'de> Deserialize<'de> for RawRepository {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{Error, IgnoredAny, MapAccess, Visitor};
        use std::fmt;

        struct RepositoryVisitor;

        impl<'de> Visitor<'de> for RepositoryVisitor {
            type Value = RawRepository;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a repository url or an object with `url` and `headers`")
            }

            fn visit_str<E: Error>(self, v: &str) -> Result<RawRepository, E> {
                Ok(RawRepository::Url(v.into()))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<RawRepository, A::Error> {
                let mut url = None;
                let mut headers = None;
                while let Some(key) = map.next_key::<Box<str>>()? {
                    match &*key {
                        "url" if url.is_some() => return Err(A::Error::duplicate_field("url")),
                        "url" => url = Some(map.next_value()?),
                        "headers" if headers.is_some() => return Err(A::Error::duplicate_field("headers")),
                        "headers" => headers = Some(map.next_value()?),
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(RawRepository::WithHeaders {
                    url: url.ok_or_else(|| A::Error::missing_field("url"))?,
                    headers: headers.unwrap_or_default(),
                })
            }
        }

        deserializer.deserialize_any(RepositoryVisitor)
    }
}

impl VpaiConfig {
    pub fn parse(json: &str) -> Result<VpaiConfig, String> {
        let raw: RawConfig = match serde_json::from_str(json) {
            Ok(raw) => raw,
            Err(e) => return Err(format!("invalid config.json: {e}")),
        };
        let mut dependencies = Vec::new();
        for (name, range) in raw.vpm_dependencies {
            let parsed: Result<VersionRange, _> = range.parse();
            match parsed {
                Ok(parsed) => dependencies.push(VpaiDependency {
                    exact: is_exact(&range),
                    name,
                    range: parsed,
                }),
                Err(_) => return Err(format!("invalid version range of {name}: {range}")),
            }
        }
        let mut repositories = Vec::new();
        for repository in raw.vpm_repositories {
            match repository {
                RawRepository::Url(url) => repositories.push((url, IndexMap::new())),
                RawRepository::WithHeaders { url, headers } => repositories.push((url, headers)),
            }
        }
        Ok(VpaiConfig {
            repositories,
            include_prerelease: raw.include_prerelease,
            silent_if_installed: raw.silent_if_installed,
            minimum_unity: raw.minimum_unity,
            dependencies,
        })
    }
}

/// Whether the range is a plain version, as `System.Version.TryParse` of the C# VPAI: two to four
/// numbers.
pub fn is_exact(range: &str) -> bool {
    let count = range.split('.').count();
    count >= 2
        && count <= 4
        && range
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

/// Installs the dependencies of the config to the Unity project. False if nothing is installed.
pub async fn install<H: HttpClient, U: InstallerUi>(
    config: &VpaiConfig,
    editor_unity_version: Option<&str>,
    env_io: &DefaultEnvironmentIo,
    http: &H,
    project_dir: &str,
    ui: &U,
) -> Result<bool, String> {
    if let Some(minimum) = &config.minimum_unity {
        if let Some(editor) = editor_unity_version {
            if let Some(editor) = UnityVersion::parse(editor) {
                if is_older_than(editor.major(), editor.minor(), minimum) {
                    ui.fatal(&minimum_unity_version_message(minimum));
                    return Ok(false);
                }
            }
        }
    }

    ui.show_progress("Loading Packages/vpm-manifest.json...", 1.0 / STEPS);
    let project_io = DefaultProjectIo::new(Path::new(project_dir).into());
    let mut project = match UnityProject::load(project_io).await {
        Ok(project) => project,
        Err(e) => return Err(e.to_string()),
    };
    ui.show_progress("Loading settings.json...", 2.0 / STEPS);
    let mut settings = match Settings::load(env_io).await {
        Ok(settings) => settings,
        Err(e) => return Err(e.to_string()),
    };

    ui.show_progress("Downloading package information...", 3.0 / STEPS);
    let mut collection = load_collection(&mut settings, env_io, http).await?;

    ui.show_progress("Downloading new repositories...", 4.0 / STEPS);
    let mut pending_repos: Vec<PendingRemoteRepo> = Vec::new();
    for (url, headers) in &config.repositories {
        let url = match Url::parse(url) {
            Ok(url) => url,
            Err(e) => return Err(format!("invalid repository url {url}: {e}")),
        };
        let pending = match download_remote_repo(url, None, headers.clone(), http).await {
            Ok(pending) => pending,
            Err(e) => return Err(e.to_string()),
        };
        // already added repositories are allowed
        if !settings.can_add_remote_repo(pending.url(), pending.repo().repo()) {
            continue;
        }
        if pending_repos.iter().any(|x| x.url() == pending.url()) {
            continue;
        }
        collection.add_pending_repo(&pending);
        pending_repos.push(pending);
    }

    ui.show_progress("Resolving dependencies...", 5.0 / STEPS);
    let unity = project.unity_version();
    let acceptance = if config.include_prerelease {
        PrereleaseAcceptance::Allow
    } else {
        PrereleaseAcceptance::Minimum
    };
    let mut unity_incompatibles: Vec<&VpaiDependency> = Vec::new();
    let mut packages: Vec<PackageInfo> = Vec::new();
    let mut exact_packages: HashSet<Box<str>> = HashSet::new();
    for dependency in &config.dependencies {
        let selector = VersionSelector::range_for(Some(unity), &dependency.range, acceptance);
        let mut package = match collection.find_package_by_name(&dependency.name, selector) {
            Some(package) => package,
            None => {
                let selector = VersionSelector::range_for(None, &dependency.range, acceptance);
                if collection
                    .find_package_by_name(&dependency.name, selector)
                    .is_none()
                {
                    return Err(format!(
                        "package not found: {} version {}",
                        dependency.name, dependency.range
                    ));
                }
                unity_incompatibles.push(dependency);
                continue;
            }
        };

        if let Some(satisfied) = satisfied_version(&project, dependency, package) {
            // keep the installed version, but request it so that vrc-get-vpm installs it and its
            // dependencies again if they are missing from Packages
            let selector = VersionSelector::specific_version(satisfied);
            match collection.find_package_by_name(&dependency.name, selector) {
                Some(installed) => package = installed,
                None => continue,
            }
        }
        packages.push(package);
        if dependency.exact {
            exact_packages.insert(dependency.name.clone());
        }
    }

    if !unity_incompatibles.is_empty() {
        ui.error(&unity_incompatible_message(
            &collection,
            &unity_incompatibles,
            acceptance,
            editor_unity_version,
        ));
        return Ok(false);
    }

    if packages.is_empty() {
        if !config.silent_if_installed {
            ui.nothing_to_do();
        }
        return Ok(false);
    }

    let operation = AddPackageOperation::InstallToDependenciesWithExact { exact_packages };
    let changes = match project
        .add_package_request(&collection, &packages, operation, config.include_prerelease)
        .await
    {
        Ok(changes) => changes,
        Err(e) => {
            ui.error(&format!(
                "Installing package failed:\n{e}\n\nPlease see console for more details"
            ));
            return Ok(false);
        }
    };

    let mut unity_conflicts: Vec<&str> = Vec::new();
    let mut package_conflicts: Vec<(&str, &ConflictInfo)> = Vec::new();
    for (name, conflict) in changes.conflicts() {
        if conflict.conflicts_with_unity() {
            unity_conflicts.push(name);
        }
        if !conflict.conflicting_packages().is_empty() {
            package_conflicts.push((name, conflict));
        }
    }
    unity_conflicts.sort_by(|a, b| a.cmp(b));
    package_conflicts.sort_by(|a, b| a.0.cmp(b.0));

    if !unity_conflicts.is_empty() {
        let mut message =
            String::from("The following packages are incompatible with current unity!\n");
        for name in &unity_conflicts {
            message.push_str(&format!("- {name}\n"));
        }
        message.push_str("\nPlease change unity version before installing packages!");
        ui.error(&message);
        return Ok(false);
    }

    if !package_conflicts.is_empty() {
        let mut message = String::from("Installing package failed due to conflicts:");
        for (name, conflict) in &package_conflicts {
            let mut conflicting: Vec<&str> = Vec::new();
            for package in conflict.conflicting_packages() {
                conflicting.push(package);
            }
            message.push_str(&format!(
                "\n- {name} conflicts with {}",
                conflicting.join(", ")
            ));
        }
        message.push_str("\n\nPlease see console for more details");
        ui.error(&message);
        return Ok(false);
    }

    let mut installs: Vec<(&str, String)> = Vec::new();
    for change in changes.package_changes().values() {
        if let Some(install) = change.as_install() {
            if let Some(package) = install.install_package() {
                installs.push((package.name(), package.version().to_string()));
            }
        }
    }
    installs.sort_by(|a, b| a.0.cmp(b.0));
    if installs.is_empty() {
        if !config.silent_if_installed {
            ui.nothing_to_do();
        }
        return Ok(false);
    }

    ui.show_progress("Prompting to user...", 6.0 / STEPS);
    if !ui.confirm(&confirm_message(&changes, &installs, &pending_repos)) {
        return Ok(false);
    }

    // user confirm got. now, edit settings

    ui.show_progress("Saving remote repositories...", 7.0 / STEPS);
    for pending in pending_repos {
        if let Err(e) = save_pending_repo(&mut settings, pending, env_io).await {
            return Err(e.to_string());
        }
    }
    if let Err(e) = settings.save(env_io).await {
        return Err(e.to_string());
    }

    // the changes to Packages/vpm-manifest.json and manifest.json are saved by apply_pending_changes
    ui.show_progress("Downloading & Extracting packages...", 8.0 / STEPS);
    let installer = PackageInstaller::new(env_io, Some(http));
    if let Err(e) = project.apply_pending_changes(&installer, changes).await {
        return Err(e.to_string());
    }

    Ok(true)
}

/// vrc-get's load_collection: load with updating the caches, and remove repositories with the same
/// id.
async fn load_collection<H: HttpClient>(
    settings: &mut Settings,
    io: &DefaultEnvironmentIo,
    http: &H,
) -> Result<PackageCollection, String> {
    let mut collection = match PackageCollection::load(settings, io, Some(http)).await {
        Ok(collection) => collection,
        Err(e) => return Err(e.to_string()),
    };
    let updated = settings.update_id(&collection);
    let removed = settings.remove_id_duplication();
    if !removed.is_empty() {
        collection.remove_repositories(&removed, io).await;
    }
    if updated || !removed.is_empty() {
        if let Err(e) = settings.save(io).await {
            return Err(e.to_string());
        }
    }
    Ok(collection)
}

/// VPAI does not change a dependency that is listed in the dependencies and locked at a version
/// satisfying the config: an exact one at the version, or a range one at a version in the range.
/// Returns the locked version then.
fn satisfied_version<'p>(
    project: &'p UnityProject,
    dependency: &VpaiDependency,
    package: PackageInfo,
) -> Option<&'p Version> {
    if !project.dependencies().any(|x| x == &*dependency.name) {
        return None;
    }
    let locked = project.get_locked(&dependency.name)?;
    let satisfied = if dependency.exact {
        locked.version() == package.version()
    } else {
        dependency.range.matches(locked.version())
    };
    if satisfied {
        Some(locked.version())
    } else {
        None
    }
}

fn confirm_message(
    changes: &PendingProjectChanges,
    installs: &[(&str, String)],
    pending_repos: &[PendingRemoteRepo],
) -> String {
    let mut message = String::from("You're installing the following packages:");
    for (name, version) in installs {
        message.push_str(&format!("\n{name} version {version}"));
    }

    if !pending_repos.is_empty() {
        message.push_str("\n\nThis will add following repositories:");
        for repo in pending_repos {
            message.push_str(&format!("\n{}", repo.url()));
        }
    }

    let mut legacy_paths: Vec<&Path> = Vec::new();
    for (path, _) in changes.remove_legacy_folders() {
        legacy_paths.push(path);
    }
    for (path, _) in changes.remove_legacy_files() {
        legacy_paths.push(path);
    }
    if !legacy_paths.is_empty() {
        message.push_str("\n\nYou're also deleting the following files/folders:");
        for path in legacy_paths {
            message.push_str(&format!("\n{}", path.display()));
        }
    }

    let mut legacy_packages: Vec<&str> = Vec::new();
    for (name, change) in changes.package_changes() {
        if let Some(remove) = change.as_remove() {
            if remove.reason() == RemoveReason::Legacy {
                legacy_packages.push(name);
            }
        }
    }
    legacy_packages.sort_by(|a, b| a.cmp(b));
    if !legacy_packages.is_empty() {
        message.push_str("\n\nYou're also deleting the following legacy Packages:");
        for name in legacy_packages {
            message.push_str(&format!("\n- {name}"));
        }
    }

    message
}

fn unity_incompatible_message(
    collection: &PackageCollection,
    unity_incompatibles: &[&VpaiDependency],
    acceptance: PrereleaseAcceptance,
    editor_unity_version: Option<&str>,
) -> String {
    let vrchat_sdk = [
        "com.vrchat.avatars",
        "com.vrchat.worlds",
        "com.vrchat.base",
        "com.vrchat.core.vpm-resolver",
    ];
    if unity_incompatibles
        .iter()
        .any(|x| vrchat_sdk.iter().any(|sdk| *sdk == &*x.name))
    {
        // VRCSDK has both upper and lower limit. it might hit upper limit
        if let Some(editor) = editor_unity_version {
            if !editor.starts_with("2019.") {
                // it's not unity 2019 so the tool looks requires 2019.x SDK but not 2019.x
                return String::from(
                    "You're installing tools that require VRCSDK for Unity 2019.x \
                     but you're using other versions of VRCSDK!\n\
                     Please use older VRCSDK or wait for tool updates!",
                );
            }
        }
    }

    // otherwise, Upgrade Unity is required: the newest of the oldest Unity of each package
    let mut minimum: Option<&PartialUnityVersion> = None;
    for dependency in unity_incompatibles {
        if let Some(unity) = minimum_unity_for_package(collection, dependency, acceptance) {
            let newer = match minimum {
                Some(minimum) => is_older_than(minimum.major(), minimum.minor(), unity),
                None => true,
            };
            if newer {
                minimum = Some(unity);
            }
        }
    }

    match minimum {
        Some(minimum) => minimum_unity_version_message(minimum),
        None => String::from("You're installing packages incompatible with your unity!"),
    }
}

/// The oldest Unity that a version of the package in the range supports.
fn minimum_unity_for_package<'c>(
    collection: &'c PackageCollection,
    dependency: &VpaiDependency,
    acceptance: PrereleaseAcceptance,
) -> Option<&'c PartialUnityVersion> {
    let mut minimum: Option<&PartialUnityVersion> = None;
    for package in collection.find_packages(&dependency.name) {
        if !dependency.range.match_pre(package.version(), acceptance) {
            continue;
        }
        if let Some(unity) = package.package_json().unity() {
            let older = match minimum {
                Some(minimum) => is_older_than(unity.major(), unity.minor(), minimum),
                None => true,
            };
            if older {
                minimum = Some(unity);
            }
        }
    }
    minimum
}

fn is_older_than(major: u16, minor: u8, minimum: &PartialUnityVersion) -> bool {
    major < minimum.major() || (major == minimum.major() && minor < minimum.minor())
}

pub fn minimum_unity_version_message(minimum: &PartialUnityVersion) -> String {
    let major = minimum.major();
    let minor = minimum.minor();
    format!(
        "You're installing packages requires unity {major}.{minor} or later! \n\
         Please upgrade your unity to {major}.{minor} or later!"
    )
}
