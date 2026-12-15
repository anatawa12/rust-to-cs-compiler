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

        public static partial crt_FuturesCore.mod_Stream.t_Stream<(crt_Std.mod_Path.s_PathBuf, P_IO_DirEntry)> m_WalkDirRelative<P_IO_DirEntry, P_IO_ReadDirStream, P_IO_FileStream>(crt_VrcGetVpm.mod_Io.t_IoTrait<P_IO_DirEntry, P_IO_ReadDirStream, P_IO_FileStream> l_io_0, System.Collections.Generic.IEnumerator<crt_Std.mod_Path.s_PathBuf> l_paths_0)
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
}
