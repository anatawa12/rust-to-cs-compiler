using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_PathBuf = VrcGetVpm.crt_Std.mod_Path.s_PathBuf;

namespace VrcGetVpm;

// vrc-get-vpm src/utils/mod.rs walk_dir_relative: the same structure as the Rust code.
// Directories are read concurrently on a TaskSet, and the entries are given as they are read.
public partial class crt_VrcGetVpm
{
    public partial class mod_Utils
    {
        public static partial crt_FuturesCore.mod_Stream.t_Stream<(s_PathBuf, P_IO_DirEntry)> m_WalkDirRelative<P_IO, P_IO_DirEntry, P_IO_ReadDirStream, P_IO_FileStream, W_IO_IoTrait, W_IO_DirEntry_DirEntry>(
            P_IO l_io_0, IEnumerator<s_PathBuf> l_paths_0)
            where P_IO_ReadDirStream : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<P_IO_DirEntry, s_Error>>
            where P_IO_FileStream : crt_FuturesIo.mod_IfStd.t_AsyncRead, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, mod_Io.t_FileStream
            where W_IO_IoTrait : struct, mod_Io.t_IoTrait<P_IO, P_IO_DirEntry, P_IO_ReadDirStream, P_IO_FileStream>
            where W_IO_DirEntry_DirEntry : struct, mod_Io.t_DirEntry<P_IO_DirEntry>
        {
            var paths = new List<s_PathBuf>();
            while (l_paths_0.MoveNext()) paths.Add(l_paths_0.Current);
            return new WalkDir<P_IO, P_IO_DirEntry, P_IO_ReadDirStream, P_IO_FileStream, W_IO_IoTrait, W_IO_DirEntry_DirEntry>(l_io_0, paths);
        }

        private sealed class WalkDir<IO, D, R, F, WIo, WD>(IO io, List<s_PathBuf> paths) : crt_FuturesCore.mod_Stream.t_Stream<(s_PathBuf, D)>
            where R : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<D, s_Error>>
            where F : crt_FuturesIo.mod_IfStd.t_AsyncRead, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, mod_Io.t_FileStream
            where WIo : struct, mod_Io.t_IoTrait<IO, D, R, F>
            where WD : struct, mod_Io.t_DirEntry<D>
        {
            // read_dir_phase gives ReadDir, next_phase gives Entry (or neither at the end of a directory)
            private sealed class Step(s_PathBuf relative, R? readDir, D? entry, s_Error? error)
            {
                public s_PathBuf Relative => relative;
                public R? ReadDir => readDir;
                public D? Entry => entry;
                public s_Error? Error => error;
            }

            private readonly TaskSet _futures = new();
            private bool _started;

            private async RustTask<Step> ReadDirPhase(s_PathBuf relative) =>
                (await default(WIo).m_ReadDir(io, relative.m_Deref())).Value switch
                {
                    crt_Core.mod_Result.s_Result<R, s_Error>.v_Ok { f_0: var readDir } => new Step(relative, readDir, default, null),
                    crt_Core.mod_Result.s_Result<R, s_Error>.v_Err { f_0: var error } => new Step(relative, default, default, error),
                    _ => throw new InvalidOperationException(),
                };

            private static async RustTask<Step> NextPhase(R readDir, s_PathBuf relative) =>
                (await readDir.m_TryNext()).Value switch
                {
                    crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<D>, s_Error>.v_Ok { f_0: var entry } =>
                        entry.Value is crt_Core.mod_Option.s_Option<D>.v_Some { f_0: var e } ? new Step(relative, readDir, e, null) : new Step(relative, default, default, null),
                    crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<D>, s_Error>.v_Err { f_0: var error } => new Step(relative, default, default, error),
                    _ => throw new InvalidOperationException(),
                };

            public async RustTask<crt_Core.mod_Option.s_Option<(s_PathBuf, D)>> m_Next()
            {
                if (!_started)
                {
                    _started = true;
                    foreach (var path in paths) _futures.Add(ReadDirPhase(path));
                }

                while (await _futures.NextCompleted() is { } completed)
                {
                    var step = await (RustTask<Step>)completed;
                    if (step.Error is { } error)
                    {
                        Logging.warn($"error reading directory \"{step.Relative.m_Deref().m_ToStringLossy()}\": {error.f_message}");
                        continue;
                    }
                    if (step.ReadDir is not { } readDir) continue; // end of a directory

                    if (step.Entry is not { } entry)
                    {
                        _futures.Add(NextPhase(readDir, step.Relative));
                        continue;
                    }

                    var newRelativePath = step.Relative.m_Deref().m_Join<crt_Std.mod_Ffi.mod_OsStr.s_OsString, crt_Std.mod_Path.Impl_Core_Convert_AsRef_Path_for_OsString>(default(WD).m_FileName(entry));
                    // now_or_never: a file type not known right away is checked by reading it as a directory
                    var fileType = default(WD).m_FileType(entry);
                    var awaiter = fileType.GetAwaiter();
                    var knownFile = awaiter.IsCompleted && awaiter.GetResult().Value is crt_Core.mod_Result.s_Result<mod_Io.s_FileType, s_Error>.v_Ok { f_0: var type } && !type.m_IsDir();
                    if (!awaiter.IsCompleted) fileType.Cancel();
                    // the caller gets its own PathBuf, which it may change
                    if (!knownFile) _futures.Add(ReadDirPhase(default(crt_Std.mod_Path.Impl_Core_Clone_Clone_for_PathBuf).m_Clone(newRelativePath)));
                    _futures.Add(NextPhase(readDir, step.Relative));
                    return crt_Core.mod_Option.s_Option<(s_PathBuf, D)>.v_Some.ctor((newRelativePath, entry));
                }

                return crt_Core.mod_Option.s_Option<(s_PathBuf, D)>.v_None.instance;
            }
        }
    }
}
