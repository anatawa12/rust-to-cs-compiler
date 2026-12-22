using System;
using System.Collections.Generic;
using System.Linq;
using Anatawa12.SimpleJson;
using VrcGetVpm;
using PartialUnityVersion = VrcGetVpm.crt_VrcGetVpm.mod_PackageManifest.mod_PartialUnityVersion.s_PartialUnityVersion;
using VersionRange = VrcGetVpm.crt_VrcGetVpm.mod_Version.mod_Range.s_VersionRange;

namespace Anatawa12.VpmPackageAutoInstaller
{
    // config.json of VPAI
    internal sealed class VpaiConfig
    {
        public readonly VpaiRepository[] VpmRepositories;
        public readonly bool IncludePrerelease;
        public readonly bool SilentIfInstalled;
        public readonly PartialUnityVersion? MinimumUnity;
        public readonly List<VpaiDependency> VpmDependencies;

        public VpaiConfig(string json) : this(new JsonParser(json).Parse(JsonType.Obj))
        {
        }

        public VpaiConfig(JsonObj json)
        {
            VpmRepositories = json.Get("vpmRepositories", JsonType.List, true)?.Select(v => new VpaiRepository(v)).ToArray()
                              ?? Array.Empty<VpaiRepository>();
            IncludePrerelease = json.Get("includePrerelease", JsonType.Bool, true);
            SilentIfInstalled = json.Get("silentIfInstalled", JsonType.Bool, true);
            VpmDependencies = json.Get("vpmDependencies", JsonType.Obj, true)
                                  ?.Select(x => new VpaiDependency(x.Item1, (string)x.Item2))
                                  .ToList()
                              ?? new List<VpaiDependency>();
            var unityVersion = json.Get("minimumUnity", JsonType.String, true);
            MinimumUnity = unityVersion != null
                ? ParsePartialUnityVersion((string)unityVersion) ?? throw new Exception("invalid minimumUnity")
                : null;
        }

        // `major` or `major.minor`, as the `Deserialize` of `PartialUnityVersion` (vrc-get-vpm has no
        // `FromStr` of it)
        private static PartialUnityVersion? ParsePartialUnityVersion(string text)
        {
            var dot = text.IndexOf('.');
            var major = dot < 0 ? text : text.Substring(0, dot);
            var minor = dot < 0 ? "0" : text.Substring(dot + 1);
            return ushort.TryParse(major.Trim(), System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out var maj)
                   && byte.TryParse(minor.Trim(), System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out var min)
                ? PartialUnityVersion.ctor(maj, min)
                : null;
        }

        internal static RustStr S(string text) => ((crt_Alloc.mod_String.s_String)text).m_AsStr();

        internal static T Parse<T, TE>(crt_Core.mod_Result.s_Result<T, TE> result, string what) =>
            result.Value is crt_Core.mod_Result.s_Result<T, TE>.v_Ok ok ? ok.f_0 : throw new Exception($"invalid {what}");
    }

    internal sealed class VpaiDependency
    {
        public readonly string Name;
        public readonly VersionRange Range;

        // a plain version such as "1.2.3" (not "^1.2.3" or "1.2.3-beta"): VPAI downgrades a newer installed version to it
        public readonly bool Exact;

        public VpaiDependency(string name, string range)
        {
            Name = name;
            Range = VpaiConfig.Parse(default(crt_VrcGetVpm.mod_Version.mod_Range.Impl_Core_Str_Traits_FromStr_for_VersionRange).m_FromStr(VpaiConfig.S(range)), $"version range of {name}: {range}");
            Exact = Version.TryParse(range, out _);
        }
    }

    internal sealed class VpaiRepository
    {
        public readonly string Url;
        public readonly Dictionary<string, string> Headers;

        public VpaiRepository(object obj)
        {
            switch (obj)
            {
                case string s:
                    Url = s;
                    Headers = new Dictionary<string, string>();
                    break;
                case JsonObj json:
                    Url = json.Get("url", JsonType.String);
                    Headers = json.Get("headers", JsonType.Obj, true)
                                  ?.ToDictionary(x => x.Item1, x => (string)x.Item2)
                              ?? new Dictionary<string, string>();
                    break;
                default:
                    throw new Exception($"invalid repository: {obj}");
            }
        }
    }
}
