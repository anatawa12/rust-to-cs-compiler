using System.IO;
using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;
using s_PathBuf = VrcGetVpm.crt_Std.mod_Path.s_PathBuf;

namespace VrcGetVpm;

// vrc-get-vpm src/io/tokio.rs: the streams, whose poll_* are not transpiled, on the .NET types of
// tokio::fs::File and ReadDir (exstd/extokio), and get_local_config_folder (cfg_select! of the OS).
public partial class crt_VrcGetVpm
{
    public partial class mod_Io
    {
        public static partial class mod_Tokio
        {
            public partial class s_DefaultEnvironmentIo
            {
                internal string Resolve(s_Path path) =>
                    PathString(IoTasks.Unwrap(default(Impl_VrcGetVpm_Io_Tokio_TokioIoTraitImpl_for_DefaultEnvironmentIo).m_Resolve(this, path)));

                public static partial s_PathBuf m_GetLocalConfigFolder()
                {
                    if (Cfg.IsWindows())
                        return PathBuf(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData));

                    var dataHome = Environment.GetEnvironmentVariable("XDG_DATA_HOME");
                    if (dataHome != null) return PathBuf(dataHome);

                    var home = Environment.GetEnvironmentVariable("HOME");
                    if (home != null) return PathBuf(Path.Combine(home, ".local/share"));

                    throw new PanicException("no XDG_DATA_HOME nor HOME are set!");
                }
            }

            public partial class s_DefaultProjectIo
            {
                internal string Resolve(s_Path path) =>
                    PathString(IoTasks.Unwrap(default(Impl_VrcGetVpm_Io_Tokio_TokioIoTraitImpl_for_DefaultProjectIo).m_Resolve(this, path)));
            }

            public partial class s_File : t_FileStream, IDisposable
            {
                private readonly FileStream _stream;

                private s_File(FileStream stream) => _stream = stream;

                public static s_File m_New(FileStream file) => new(file);

                public Stream AsStream() => _stream;

                public void Dispose() => _stream.Dispose();
            }

            public partial class s_ReadDir : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<s_DirEntry, s_Error>>, crt_Core.mod_Marker.t_Send, crt_Core.mod_Marker.t_Unpin
            {
                // Read at once by DirectoryInfo.GetFileSystemInfos, unlike tokio
                private readonly FileSystemInfo[] _entries;
                private int _index;

                private s_ReadDir(FileSystemInfo[] entries) => _entries = entries;

                public static s_ReadDir m_New(FileSystemInfo[] inner) => new(inner);

                public RustTask<crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<s_DirEntry, s_Error>>> m_Next() =>
                    Ready(_index < _entries.Length
                        ? crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<s_DirEntry, s_Error>>.v_Some.ctor(
                            crt_Core.mod_Result.s_Result<s_DirEntry, s_Error>.v_Ok.ctor(new s_DirEntry(_entries[_index++])))
                        : crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<s_DirEntry, s_Error>>.v_None.instance);
            }

            public partial class s_DirEntry
            {
                private readonly FileSystemInfo _info;

                internal s_DirEntry(FileSystemInfo info) => _info = info;

                public crt_Std.mod_Ffi.mod_OsStr.s_OsString m_FileName() =>
                    default(crt_Std.mod_Ffi.mod_OsStr.Impl_Alloc_Borrow_ToOwned_for_OsStr).m_ToOwned(
                        crt_Std.mod_Ffi.mod_OsStr.s_OsStr.Of(((crt_Alloc.mod_String.s_String)_info.Name).m_AsStr()));

                // Like DirEntry::file_type, a symbolic link is neither a file nor a directory
                public RustTask<crt_Core.mod_Result.s_Result<s_FileType, s_Error>> m_FileType() =>
                    Ready(crt_Core.mod_Result.s_Result<s_FileType, s_Error>.v_Ok.ctor(
                        (_info.Attributes & FileAttributes.ReparsePoint) != 0 ? new s_FileType { f_isFile = false, f_isDir = false }
                        : _info is DirectoryInfo ? s_FileType.m_Dir()
                        : s_FileType.m_File()));

                // Like DirEntry::metadata (tokio), follows a symbolic link
                public async RustTask<crt_Core.mod_Result.s_Result<s_Metadata, s_Error>> m_Metadata() =>
                    (await crt_Tokio.mod_Fs.mod_Metadata.m_Metadata<RustStr, crt_Std.mod_Path.Impl_Core_Convert_AsRef_Path_for_str>(((crt_Alloc.mod_String.s_String)_info.FullName).m_AsStr()))
                    .m_Map(metadata => default(Impl_Core_Convert_From_Metadata_for_Metadata).m_From(metadata));
            }

            private static RustTask<T> Ready<T>(T value) => crt_Core.mod_Future.mod_Ready.m_Ready(value);

            private static s_PathBuf PathBuf(string path) =>
                s_Path.Of(((crt_Alloc.mod_String.s_String)path).m_AsStr()).m_ToPathBuf();

            private static string PathString(s_Path path) => path.m_ToStringLossy().ToString();
        }
    }
}
