using r2CsRuntime;
using s_Guid = VrcGetVpm.crt_VrcGetVpm.mod_Utils.mod_TraverseAssets.s_Guid;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;

namespace VrcGetVpm;

// vrc-get-vpm src/unity_project/find_legacy_assets.rs find_legacy_assets_by_guid.
// The GUIDs are looked up in Unity's AssetDatabase, as the C# port of vrc-get in VPAI did, instead
// of reading every .meta under Assets. Like vrc-get, only the assets under Assets are taken, and the
// kind (file or folder) must match the one the package defines.
public partial class crt_VrcGetVpm
{
    public static partial class mod_UnityProject
    {
        public static partial class mod_FindLegacyAssets
        {
            public static partial RustTask<ValueTuple> m_FindLegacyAssetsByGuid(
                mod_Io.mod_Tokio.s_DefaultProjectIo l_io_0,
                crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<s_Guid, (RustStr, bool)> l_find_guids_0,
                crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<s_Path, RustStr> l_found_files_0,
                crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<s_Path, RustStr> l_found_folders_0)
            {
                foreach (var (guid, (packageName, isFile)) in l_find_guids_0)
                {
                    var assetPath = UnityEditor.AssetDatabase.GUIDToAssetPath(GuidString(guid));
                    if (string.IsNullOrEmpty(assetPath) || !assetPath.StartsWith("Assets/")) continue;

                    var path = s_Path.Of(((crt_Alloc.mod_String.s_String)assetPath).m_AsStr());
                    var resolved = l_io_0.Resolve(path);
                    if (isFile ? !File.Exists(resolved) : !Directory.Exists(resolved)) continue;

                    (isFile ? l_found_files_0 : l_found_folders_0).m_Insert<
                        crt_Alloc.mod_Boxed.Impl_Core_Cmp_Eq_for_Box_T<s_Path, crt_Std.mod_Path.Impl_Core_Cmp_Eq_for_Path, crt_Std.mod_Path.Impl_Core_Cmp_PartialEq_for_Path>,
                        crt_Alloc.mod_Boxed.Impl_Core_Cmp_PartialEq_for_Box_T<s_Path, crt_Std.mod_Path.Impl_Core_Cmp_PartialEq_for_Path>,
                        crt_Alloc.mod_Boxed.Impl_Core_Hash_Hash_for_Box_T<s_Path, crt_Std.mod_Path.Impl_Core_Hash_Hash_for_Path>>(path, packageName);
                }
                return crt_Core.mod_Future.mod_Ready.m_Ready(default(ValueTuple));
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
