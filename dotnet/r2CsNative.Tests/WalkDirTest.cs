using r2CsRuntime.Tests;
using VrcGetVpm;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;
using s_PathBuf = VrcGetVpm.crt_Std.mod_Path.s_PathBuf;
using DefaultProjectIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo;
using DirEntry = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DirEntry;
using IoWitness = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_IoTrait_for_T<VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo, VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_Tokio_TokioIoTraitImpl_for_DefaultProjectIo>;
using DirEntryWitness = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_DirEntry_for_DirEntry;
using ReadDir = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_ReadDir;
using FileStream = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_File;

namespace r2CsNative.Tests;

public sealed class WalkDirTest : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "r2cs-walk-" + Guid.NewGuid());

    public void Dispose() => Directory.Delete(_root, true);

    private static s_PathBuf P(string path) => default(crt_Std.mod_Path.Impl_Core_Convert_From_Ref_T_for_PathBuf<RustStr, crt_Std.mod_Ffi.mod_OsStr.Impl_Core_Convert_AsRef_OsStr_for_str>).m_From(((crt_Alloc.mod_String.s_String)path).m_AsStr());

    [Fact]
    public void WalksAllEntries()
    {
        foreach (var dir in new[] { "Assets/a/b", "Assets/c", "Other" }) Directory.CreateDirectory(Path.Combine(_root, dir));
        foreach (var file in new[] { "Assets/x.txt", "Assets/a/y.txt", "Assets/a/b/z.txt", "Other/o.txt" }) File.WriteAllText(Path.Combine(_root, file), "");

        var warnings = new List<string>();
        Logging.Logger = (level, message) => { if (level == Logging.Level.Warn) lock (warnings) warnings.Add(message); };
        try
        {
            var io = DefaultProjectIo.m_New(s_Path.Of(((crt_Alloc.mod_String.s_String)_root).m_AsStr()));
            var stream = crt_VrcGetVpm.mod_Utils.m_WalkDirRelative<DefaultProjectIo, DirEntry, ReadDir, FileStream, IoWitness, DirEntryWitness>(io, new[] { P("Assets"), P("Missing") }.AsEnumerable().GetEnumerator());
            var found = TestTasks.Run(async () =>
            {
                var result = new List<(string, bool)>();
                while ((await stream.m_Next()).Value is crt_Core.mod_Option.s_Option<(s_PathBuf, DirEntry)>.v_Some { f_0: var (path, entry) })
                {
                    // the caller may change the path it gets
                    var text = path.m_Deref().m_ToStringLossy().ToString();
                    path.m_SetExtension<RustStr, crt_Std.mod_Ffi.mod_OsStr.Impl_Core_Convert_AsRef_OsStr_for_str>(Str("changed"));
                    var meta = await entry.m_Metadata();
                    result.Add((text.Replace('\\', '/'), meta.Value is crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_Io.s_Metadata, crt_Core.mod_Io.mod_Error.s_Error>.v_Ok { f_0: var m } && m.m_IsDir()));
                }
                return result;
            });

            Assert.Equal([
                ("Assets/a", true), ("Assets/a/b", true), ("Assets/a/b/z.txt", false), ("Assets/a/y.txt", false),
                ("Assets/c", true), ("Assets/x.txt", false),
            ], found.OrderBy(x => x.Item1, StringComparer.Ordinal));
            Assert.Single(warnings);
            Assert.Contains("Missing", warnings[0]);
        }
        finally
        {
            Logging.Logger = null;
        }
    }

    private static RustStr Str(string text) => r2CsRuntime.Helpers.Str(text);
}
