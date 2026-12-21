using System.IO;
using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;
using s_PathBuf = VrcGetVpm.crt_Std.mod_Path.s_PathBuf;

namespace VrcGetVpm;

// vrc-get-vpm src/io/tokio.rs.
// The blanket `impl<T: TokioIoTraitImpl> IoTrait for T` is not transpiled: its witness
// Impl_VrcGetVpm_Io_IoTrait_for_T runs TokioIo, on System.IO, with the paths resolved by the
// TokioIoTraitImpl of T. Blocking calls run on the thread pool (IoTasks.Run) like tokio::fs does.
public partial class crt_VrcGetVpm
{
    public partial class mod_Io
    {
        public static partial class mod_Tokio
        {
            public partial class s_DefaultEnvironmentIo
            {
                // IoTrait for the hand-written code
                internal TokioIo Tokio => new(Resolve);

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
                // IoTrait for the hand-written code
                internal TokioIo Tokio => new(Resolve);

                internal string Resolve(s_Path path) =>
                    PathString(IoTasks.Unwrap(default(Impl_VrcGetVpm_Io_Tokio_TokioIoTraitImpl_for_DefaultProjectIo).m_Resolve(this, path)));
            }

            public partial struct Impl_VrcGetVpm_Io_IoTrait_for_T<P_T, W_T_TokioIoTraitImpl> : t_IoTrait<P_T, s_DirEntry, s_ReadDir, s_File>
                where W_T_TokioIoTraitImpl : struct, t_TokioIoTraitImpl<P_T>
            {
                private static TokioIo Io(P_T self) =>
                    new(path => PathString(IoTasks.Unwrap(default(W_T_TokioIoTraitImpl).m_Resolve(self, path))));

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_CreateDirAll(P_T self, s_Path path) => Io(self).m_CreateDirAll(path);
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_Write(P_T self, s_Path path, Slice<byte> content) => Io(self).m_Write(path, content);
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_WriteSync(P_T self, s_Path path, Slice<byte> content) => Io(self).m_WriteSync(path, content);
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_WriteAtomic(P_T self, s_Path path, Slice<byte> content) => Io(self).m_WriteAtomic(path, content);
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_RemoveFile(P_T self, s_Path path) => Io(self).m_RemoveFile(path);
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_RemoveDir(P_T self, s_Path path) => Io(self).m_RemoveDir(path);
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_RemoveDirAll(P_T self, s_Path path) => Io(self).m_RemoveDirAll(path);
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_Rename(P_T self, s_Path from, s_Path to) => Io(self).m_Rename(from, to);
                public RustTask<crt_Core.mod_Result.s_Result<s_Metadata, s_Error>> m_Metadata(P_T self, s_Path path) => Io(self).m_Metadata(path);
                public RustTask<crt_Core.mod_Result.s_Result<s_ReadDir, s_Error>> m_ReadDir(P_T self, s_Path path) => Io(self).m_ReadDir(path);
                public RustTask<crt_Core.mod_Result.s_Result<s_File, s_Error>> m_CreateNew(P_T self, s_Path path) => Io(self).m_CreateNew(path);
                public RustTask<crt_Core.mod_Result.s_Result<s_File, s_Error>> m_Create(P_T self, s_Path path) => Io(self).m_Create(path);
                public RustTask<crt_Core.mod_Result.s_Result<s_File, s_Error>> m_Open(P_T self, s_Path path) => Io(self).m_Open(path);

                public RustTask<bool> m_IsFile(P_T self, s_Path path) =>
                    t_IoTrait<P_T, s_DirEntry, s_ReadDir, s_File>.Defaults<Impl_VrcGetVpm_Io_IoTrait_for_T<P_T, W_T_TokioIoTraitImpl>, Impl_VrcGetVpm_Io_DirEntry_for_DirEntry>.m_IsFile(self, path);

                public RustTask<bool> m_IsDir(P_T self, s_Path path) =>
                    t_IoTrait<P_T, s_DirEntry, s_ReadDir, s_File>.Defaults<Impl_VrcGetVpm_Io_IoTrait_for_T<P_T, W_T_TokioIoTraitImpl>, Impl_VrcGetVpm_Io_DirEntry_for_DirEntry>.m_IsDir(self, path);
            }

            // The operations of IoTrait on the paths given by resolve
            internal sealed class TokioIo(Func<s_Path, string> resolve)
            {
                private string Resolve(s_Path path) => resolve(path);

                // Resolves the path here and runs the blocking operation on the thread pool
                private RustTask<crt_Core.mod_Result.s_Result<T, s_Error>> Run<T>(s_Path path, Func<string, T> action) =>
                    IoTasks.Catch(() =>
                    {
                        var resolved = Resolve(path);
                        return IoTasks.Await(ct => Task.Run(() => action(resolved), ct));
                    });

                private RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> Run(s_Path path, Action<string> action) =>
                    Run(path, resolved =>
                    {
                        action(resolved);
                        return default(ValueTuple);
                    });

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_CreateDirAll(s_Path path) =>
                    Run(path, resolved => { Directory.CreateDirectory(resolved); });

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_Write(s_Path path, Slice<byte> content)
                {
                    var bytes = content.ToArray();
                    return Run(path, resolved => File.WriteAllBytes(resolved, bytes));
                }

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_WriteSync(s_Path path, Slice<byte> content)
                {
                    var bytes = content.ToArray();
                    return Run(path, resolved =>
                    {
                        using var stream = OpenFileStream(resolved, FileMode.Create);
                        stream.Write(bytes, 0, bytes.Length);
                        stream.Flush(true);
                    });
                }

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_WriteAtomic(s_Path path, Slice<byte> content)
                {
                    var bytes = content.ToArray();
                    return Run(path, resolved =>
                    {
                        var (tempPath, temp) = MakeTemp(resolved);
                        try
                        {
                            using (temp)
                            {
                                temp.Write(bytes, 0, bytes.Length);
                                temp.Flush(true);
                            }
                        }
                        catch
                        {
                            try { File.Delete(tempPath); } catch { /* ignore errors */ }
                            throw;
                        }
                        Rename(tempPath, resolved);
                    });

                    static (string, FileStream) MakeTemp(string path)
                    {
                        var dir = Path.GetDirectoryName(path);
                        if (string.IsNullOrEmpty(dir))
                            throw new IoErrorException(s_ErrorKind.v_IsADirectory.instance, "RootDir");
                        var fileName = Path.GetFileName(path);
                        for (uint i = 0; ; i++)
                        {
                            var tempPath = Path.Combine(dir, $"{fileName}.temp.{i}");
                            try
                            {
                                return (tempPath, CreateNew(tempPath));
                            }
                            catch (IoErrorException e) when (e.Error.m_Kind() == s_ErrorKind.v_AlreadyExists.instance)
                            {
                                if (i == uint.MaxValue) throw new PanicException("almost infinite loop");
                            }
                        }
                    }
                }

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_RemoveFile(s_Path path) =>
                    Run(path, resolved =>
                    {
                        // File.Delete does nothing for a missing file
                        if (!File.Exists(resolved))
                        {
                            if (Directory.Exists(resolved))
                                throw new IoErrorException(s_ErrorKind.v_IsADirectory.instance, $"Is a directory: {resolved}");
                            throw new IoErrorException(s_ErrorKind.v_NotFound.instance, $"No such file: {resolved}");
                        }
                        File.Delete(resolved);
                    });

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_RemoveDir(s_Path path) =>
                    Run(path, resolved => Directory.Delete(resolved, false));

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_RemoveDirAll(s_Path path) =>
                    Run(path, resolved => Directory.Delete(resolved, true));

                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_Rename(s_Path from, s_Path to) =>
                    IoTasks.Catch(() =>
                    {
                        var (resolvedFrom, resolvedTo) = (Resolve(from), Resolve(to));
                        return IoTasks.Await(ct => Task.Run(() => Rename(resolvedFrom, resolvedTo), ct));
                    });

                // Like std::fs::rename, replaces the destination file
                private static void Rename(string from, string to)
                {
                    if (File.Exists(from))
                    {
                        if (File.Exists(to)) File.Replace(from, to, null);
                        else File.Move(from, to);
                    }
                    else
                    {
                        Directory.Move(from, to);
                    }
                }

                public RustTask<crt_Core.mod_Result.s_Result<s_Metadata, s_Error>> m_Metadata(s_Path path) =>
                    Run(path, MetadataOf);

                internal static s_Metadata MetadataOf(string path)
                {
                    if (File.Exists(path)) return s_Metadata.m_File();
                    if (Directory.Exists(path)) return s_Metadata.m_Dir();
                    throw new IoErrorException(s_ErrorKind.v_NotFound.instance, $"No such file or directory: {path}");
                }

                public RustTask<crt_Core.mod_Result.s_Result<s_ReadDir, s_Error>> m_ReadDir(s_Path path) =>
                    Run(path, resolved => new s_ReadDir(new DirectoryInfo(resolved).GetFileSystemInfos()));

                public RustTask<crt_Core.mod_Result.s_Result<s_File, s_Error>> m_CreateNew(s_Path path) =>
                    Run(path, resolved => new s_File(CreateNew(resolved)));

                public RustTask<crt_Core.mod_Result.s_Result<s_File, s_Error>> m_Create(s_Path path) =>
                    Run(path, resolved => new s_File(OpenFileStream(resolved, FileMode.Create)));

                public RustTask<crt_Core.mod_Result.s_Result<s_File, s_Error>> m_Open(s_Path path) =>
                    Run(path, resolved => new s_File(OpenFileStream(resolved, FileMode.Open, FileAccess.Read)));

                private static FileStream CreateNew(string path)
                {
                    try
                    {
                        return OpenFileStream(path, FileMode.CreateNew);
                    }
                    catch (IOException) when (File.Exists(path) || Directory.Exists(path))
                    {
                        // The exception type does not tell this, and HResult differs between runtimes
                        throw new IoErrorException(s_ErrorKind.v_AlreadyExists.instance, $"File exists: {path}");
                    }
                }

                // Shares like Rust does on Windows so that other opens, renames and deletes are not blocked.
                // No buffering in FileStream: the transpiled code does not dispose a file when it is dropped,
                // so a buffer could be left unwritten.
                private static FileStream OpenFileStream(string path, FileMode mode, FileAccess access = FileAccess.ReadWrite) =>
                    new(path, mode, access, FileShare.ReadWrite | FileShare.Delete, bufferSize: 1, useAsync: true);
            }

            public partial class s_File : t_FileStream, IDisposable
            {
                private readonly FileStream _stream;

                internal s_File(FileStream stream) => _stream = stream;

                public Stream AsStream() => _stream;

                public void Dispose() => _stream.Dispose();
            }

            public partial class s_ReadDir : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<s_DirEntry, s_Error>>, crt_Core.mod_Marker.t_Send, crt_Core.mod_Marker.t_Unpin
            {
                // Read at once by DirectoryInfo.GetFileSystemInfos, unlike tokio
                private readonly FileSystemInfo[] _entries;
                private int _index;

                internal s_ReadDir(FileSystemInfo[] entries) => _entries = entries;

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
                public RustTask<crt_Core.mod_Result.s_Result<s_Metadata, s_Error>> m_Metadata() =>
                    IoTasks.Run(() => TokioIo.MetadataOf(_info.FullName));
            }

            private static RustTask<T> Ready<T>(T value) => crt_Core.mod_Future.mod_Ready.m_Ready(value);

            private static s_PathBuf PathBuf(string path) =>
                s_Path.Of(((crt_Alloc.mod_String.s_String)path).m_AsStr()).m_ToPathBuf();

            private static string PathString(s_Path path) => path.m_ToStringLossy().ToString();
        }
    }
}
