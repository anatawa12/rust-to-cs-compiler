using System.IO.Compression;
using r2CsRuntime;

namespace VrcGetVpm;

public partial class crt_VrcGetVpm
{
    public partial class mod_Environment
    {
        public partial class mod_PackageInstaller
        {
            public static partial
                r2CsRuntime.RustTask<global::VrcGetVpm.crt_Core.mod_Option.s_Option<crt_VrcGetVpm.mod_Io.mod_Tokio.s_File>> m_TryLoadPackageCache(
                    global::VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo l_io_0,
                    crt_Std.mod_Path.s_Path l_zipPath_0, crt_Std.mod_Path.s_Path l_shaPath_0,
                    global::VrcGetVpm.crt_Core.mod_Option.s_Option<RustStr> l_sha256_0)
            {
                throw null;
            }

            public static partial
                r2CsRuntime.RustTask<crt_Core.mod_Result.s_Result<(crt_VrcGetVpm.mod_Io.mod_Tokio.s_File, byte[]),
                    crt_Core.mod_Io.mod_Error.s_Error>> m_DownloadPackageZip< /* implicit */ impl__2>(
                    crt_Core.mod_Option.s_Option< /* implicit */ impl__2> l_http_0,
                    crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo l_io_0,
                    crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> l_headers_0, crt_Std.mod_Path.s_Path l_zip_path_0,
                    crt_Std.mod_Path.s_Path l_sha_path_0, RustStr l_zip_file_name_0, System.Uri l_url_0)
                where /* implicit */ impl__2 : crt_VrcGetVpm.mod_Traits.t_HttpClient
            {
                throw null;
            }
        }
    }

    public partial class mod_Utils
    {
        public static partial class mod_ExtractZip
        {
            public static partial r2CsRuntime.RustTask<crt_Core.mod_Result.s_Result<global::System.ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_ExtractZip(mod_Io.t_FileStream l_zip_file_0, crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo l_io_0, crt_Std.mod_Path.s_Path l_dest_folder_0)
            {
                var zipArchive = new ZipArchive(new ReadStreamWrapper(l_zip_file_0));
                throw null;
            }

            private class ReadStreamWrapper : Stream
            {
                private crt_FuturesIo.mod_IfStd.t_AsyncRead _inner;

                public ReadStreamWrapper(crt_FuturesIo.mod_IfStd.t_AsyncRead inner) => _inner = inner;

                public override void Flush()
                {
                    throw new NotImplementedException();
                }

                public override int Read(byte[] buffer, int offset, int count)
                {
                    throw new NotImplementedException();
                }

                public override long Seek(long offset, SeekOrigin origin)
                {
                    throw new NotImplementedException();
                }

                public override void SetLength(long value)
                {
                    throw new NotImplementedException();
                }

                public override void Write(byte[] buffer, int offset, int count)
                {
                    throw new NotImplementedException();
                }

                public override bool CanRead => true;
                public override bool CanSeek => _inner is crt_FuturesIo.mod_IfStd.t_AsyncSeek;
                public override bool CanWrite { get; }
                public override long Length { get; }
                public override long Position { get; set; }
            }
        }

        public static partial crt_FuturesCore.mod_Stream.t_Stream<(crt_Std.mod_Path.s_PathBuf, P_IO_DirEntry)> m_WalkDirRelative<P_IO_DirEntry, P_IO_ReadDirStream, P_IO_FileStream>(crt_VrcGetVpm.mod_Io.t_IoTrait<P_IO_DirEntry, P_IO_ReadDirStream, P_IO_FileStream> l_io_0, System.Collections.Generic.IEnumerable<crt_Std.mod_Path.s_PathBuf> l_paths_0)
            where P_IO_DirEntry : crt_VrcGetVpm.mod_Io.t_DirEntry
            where P_IO_ReadDirStream : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<P_IO_DirEntry, crt_Core.mod_Io.mod_Error.s_Error>>
            where P_IO_FileStream : crt_VrcGetVpm.mod_Io.t_FileStream, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, crt_FuturesIo.mod_IfStd.t_AsyncRead
        {
            throw null;
        }

        public static partial class mod_Sha256AsyncWrite
        {
        }
    }

    public partial class mod_Io
    {
        public static partial class mod_Tokio {
            public partial class s_DefaultEnvironmentIo : t_IoTrait<s_DirEntry, s_ReadDir, s_File>
            {
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_CreateDirAll(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_Write(crt_Std.mod_Path.s_Path l_path_0, Slice<byte> l_content_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_WriteSync(crt_Std.mod_Path.s_Path l_path_0, Slice<byte> l_content_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_WriteAtomic(crt_Std.mod_Path.s_Path l_path_0, Slice<byte> l_content_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveFile(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveDir(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveDirAll(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_Rename(crt_Std.mod_Path.s_Path l_from_0, crt_Std.mod_Path.s_Path l_to_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_Metadata, crt_Core.mod_Io.mod_Error.s_Error>> m_Metadata(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<bool> m_IsFile(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<bool> m_IsDir(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_ReadDir, crt_Core.mod_Io.mod_Error.s_Error>> m_ReadDir(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_File, crt_Core.mod_Io.mod_Error.s_Error>> m_CreateNew(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_File, crt_Core.mod_Io.mod_Error.s_Error>> m_Create(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_File, crt_Core.mod_Io.mod_Error.s_Error>> m_Open(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public static partial crt_Std.mod_Path.s_PathBuf m_GetLocalConfigFolder() => throw new NotImplementedException();
            }

            public partial class s_DefaultProjectIo : t_IoTrait<s_DirEntry, s_ReadDir, s_File>
            {
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_CreateDirAll(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_Write(crt_Std.mod_Path.s_Path l_path_0, Slice<byte> l_content_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_WriteSync(crt_Std.mod_Path.s_Path l_path_0, Slice<byte> l_content_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_WriteAtomic(crt_Std.mod_Path.s_Path l_path_0, Slice<byte> l_content_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveFile(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveDir(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveDirAll(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_Rename(crt_Std.mod_Path.s_Path l_from_0, crt_Std.mod_Path.s_Path l_to_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_Metadata, crt_Core.mod_Io.mod_Error.s_Error>> m_Metadata(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<bool> m_IsFile(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<bool> m_IsDir(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_ReadDir, crt_Core.mod_Io.mod_Error.s_Error>> m_ReadDir(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_File, crt_Core.mod_Io.mod_Error.s_Error>> m_CreateNew(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_File, crt_Core.mod_Io.mod_Error.s_Error>> m_Create(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
                public RustTask<crt_Core.mod_Result.s_Result<s_File, crt_Core.mod_Io.mod_Error.s_Error>> m_Open(crt_Std.mod_Path.s_Path l_path_0) => throw new NotImplementedException();
            }

            public partial class s_ReadDir : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<s_DirEntry, crt_Core.mod_Io.mod_Error.s_Error>>, crt_Core.mod_Marker.t_Send, crt_Core.mod_Marker.t_Unpin
            {
                // method on crt_VrcGetVpm.mod_Io.mod_Tokio.s_ReadDir
                public static crt_VrcGetVpm.mod_Io.mod_Tokio.s_ReadDir m_New(string[] l_inner_0)
                {
                    throw null;
                }

                // Alias Item = crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_Io.t_DirEntry, crt_Core.mod_Io.mod_Error.s_Error>
                // method on crt_VrcGetVpm.mod_Io.mod_Tokio.s_ReadDir
                public crt_Core.mod_Task.mod_Poll.s_Poll<crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<s_DirEntry, crt_Core.mod_Io.mod_Error.s_Error>>> m_PollNext(crt_Core.mod_Task.mod_Wake.s_Context l_cx_0)
                {
                    throw null;
                }

            }

            public partial class s_DirEntry : crt_VrcGetVpm.mod_Io.t_DirEntry
            {
                // method on crt_VrcGetVpm.mod_Io.t_DirEntry
                public static crt_VrcGetVpm.mod_Io.t_DirEntry m_New(string path)
                {
                    throw null;
                }

                // method on crt_VrcGetVpm.mod_Io.t_DirEntry
                public crt_Std.mod_Ffi.mod_OsStr.s_OsString m_FileName()
                {
                    throw null;
                }

                // method on crt_VrcGetVpm.mod_Io.t_DirEntry
                public async r2CsRuntime.RustTask<crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_Io.s_FileType, crt_Core.mod_Io.mod_Error.s_Error>> m_FileType()
                {
                    throw null;
                }

                // method on crt_VrcGetVpm.mod_Io.t_DirEntry
                public async r2CsRuntime.RustTask<crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_Io.s_Metadata, crt_Core.mod_Io.mod_Error.s_Error>> m_Metadata()
                {
                    throw null;
                }

            }

            public partial class s_File : crt_FuturesIo.mod_IfStd.t_AsyncRead, crt_FuturesIo.mod_IfStd.t_AsyncWrite, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_VrcGetVpm.mod_Io.t_FileStream
            {
            }
        }
    }
}

/*
public static class TokioIoTraitImplExt {
    extension(crt_VrcGetVpm.mod_Io.mod_Tokio.t_TokioIoTraitImpl self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_Io.t_FileStream, crt_Core.mod_Io.mod_Error.s_Error>> m_Open(crt_Std.mod_Path.s_Path path) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_Io.t_FileStream, crt_Core.mod_Io.mod_Error.s_Error>> m_Create(crt_Std.mod_Path.s_Path path) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_Io.t_FileStream, crt_Core.mod_Io.mod_Error.s_Error>> m_CreateNew(crt_Std.mod_Path.s_Path path) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_Rename(crt_Std.mod_Path.s_Path src, crt_Std.mod_Path.s_Path dst) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_CreateDirAll(crt_Std.mod_Path.s_Path path) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveDirAll(crt_Std.mod_Path.s_Path path) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveDir(crt_Std.mod_Path.s_Path path) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_RemoveFile(crt_Std.mod_Path.s_Path path) => throw null;
        //public RustTask<crt_Core.mod_Result.s_Result<crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<DirectoryEntry, crt_Core.mod_Io.mod_Error.s_Error>>, crt_Core.mod_Io.mod_Error.s_Error>> m_ReadDir(crt_Std.mod_Path.s_Path path) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<crt_VrcGetVpm.mod_Io.mod_Tokio.s_ReadDir, crt_Core.mod_Io.mod_Error.s_Error>> m_ReadDir(crt_Std.mod_Path.s_Path path) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_WriteAtomic(crt_Std.mod_Path.s_Path path, List<byte> data) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_WriteSync(crt_Std.mod_Path.s_Path path, Slice<byte> data) => throw null;
        public RustTask<bool> m_IsFile(crt_Std.mod_Path.s_Path path) => throw null;
    }

    public class DirectoryEntry
    {
    }
}
// */
