using r2CsRuntime;
using s_Guid = VrcGetVpm.crt_VrcGetVpm.mod_Utils.mod_TraverseAssets.s_Guid;

namespace VrcGetVpm;

// vrc-get-vpm src/unity_project/find_legacy_assets.rs find_legacy_assets_by_guid and check_guid.
// The GUIDs are looked up in Unity's AssetDatabase, as the C# port of vrc-get in VPAI did, instead
// of reading the .meta files. Like vrc-get, only the assets under Assets are taken, and the kind
// (file or folder) must match the one the package defines.
public partial class crt_VrcGetVpm
{
    public static partial class mod_UnityProject
    {
        public static partial class mod_FindLegacyAssets
        {
            public static partial RustTask<ValueTuple> m_FindLegacyAssetsByGuid(
                mod_Io.mod_Tokio.s_DefaultProjectIo l_io_0,
                crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<s_Guid, (string, bool)> l_find_guids_0,
                crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<string, string> l_found_files_0,
                crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<string, string> l_found_folders_0)
            {
                foreach (var (guid, (packageName, isFile)) in l_find_guids_0)
                {
                    var assetPath = UnityEditor.AssetDatabase.GUIDToAssetPath(GuidString(guid));
                    if (string.IsNullOrEmpty(assetPath) || !assetPath.StartsWith("Assets/")) continue;

                    var path = assetPath;
                    var resolved = l_io_0.Resolve(path);
                    if (isFile ? !File.Exists(resolved) : !Directory.Exists(resolved)) continue;

                    (isFile ? l_found_files_0 : l_found_folders_0).InsertPath(path, packageName);
                }
                return crt_Core.mod_Future.mod_Ready.m_Ready(default(ValueTuple));
            }

            // for paths other than UdonSharp, the GUID is not checked. Unity returns an empty string
            // for an asset it doesn't know, which is accepted like a .meta without a GUID.
            public static partial RustTask<bool> m_CheckGuid(
                mod_Io.mod_Tokio.s_DefaultProjectIo l_io_0,
                string l_path_0,
                crt_Core.mod_Option.s_Option<s_Guid> l_guid_0)
            {
                var matches = true;
                if (l_path_0 == "Assets/UdonSharp" && l_guid_0 is { has: true, f_0: var guid })
                {
                    var actual = UnityEditor.AssetDatabase.AssetPathToGUID(l_path_0);
                    matches = string.IsNullOrEmpty(actual) || actual == GuidString(guid);
                }
                return crt_Core.mod_Future.mod_Ready.m_Ready(matches);
            }

            // the GUID of Unity: the 16 bytes in lowercase hex, as in the .meta files
            private static string GuidString(s_Guid guid)
            {
                var builder = new System.Text.StringBuilder(32);
                foreach (var b in guid.f_0) builder.Append(b.ToString("x2"));
                return builder.ToString();
            }
        }
    }
}
