using System.IO;
using System.Security.Cryptography;
using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using s_File = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_File;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;

namespace VrcGetVpm;

// vrc-get-vpm src/environment/package_installer.rs try_load_package_cache and download_package_zip.
// Sha256AsyncWrite is not needed: the hash is computed with SHA256 here.
public partial class crt_VrcGetVpm
{
    public partial class mod_Environment
    {
        public partial class mod_PackageInstaller
        {
            private const int Sha256Size = 256 / 8;

            // The cached zip if it matches its .sha256 file (and the hash in the repository if any)
            public static partial RustTask<crt_Core.mod_Option.s_Option<s_File>> m_TryLoadPackageCache(
                mod_Io.mod_Tokio.s_DefaultEnvironmentIo l_io_0, s_Path l_zip_path_0, s_Path l_sha_path_0, crt_Core.mod_Option.s_Option<RustStr> l_sha256_0) =>
                RustTask.New(async () =>
                {
                    var result = await IoTasks.Catch(async () =>
                    {
                        var cacheFile = IoTasks.Unwrap(await l_io_0.Tokio.m_Open(l_zip_path_0));
                        try
                        {
                            byte[]? hex;
                            using (var shaFile = IoTasks.Unwrap(await l_io_0.Tokio.m_Open(l_sha_path_0)))
                                hex = await IoTasks.Await(ct => ReadStoredHash(shaFile.AsStream(), ct));

                            // if stored sha doesn't match sha in repo: current cache is invalid
                            if (hex == null || RepositoryHash(l_sha256_0) is { } repoHash && !repoHash.m_Eq(hex))
                                return Dispose(cacheFile);

                            var stream = cacheFile.AsStream();
                            var hash = await IoTasks.Await(ct => Task.Run(() =>
                            {
                                using var sha256 = SHA256.Create();
                                return sha256.ComputeHash(stream);
                            }, ct));
                            if (!hash.m_Eq(hex)) return Dispose(cacheFile);

                            stream.Seek(0, SeekOrigin.Begin);
                            return cacheFile;
                        }
                        catch
                        {
                            cacheFile.Dispose();
                            throw;
                        }
                    });
                    return result.Value is crt_Core.mod_Result.s_Result<s_File?, s_Error>.v_Ok { f_0: { } file }
                        ? crt_Core.mod_Option.s_Option<s_File>.v_Some.ctor(file)
                        : crt_Core.mod_Option.s_Option<s_File>.v_None.instance;

                    static s_File? Dispose(s_File file)
                    {
                        file.Dispose();
                        return null;
                    }
                });

            // read_exact of the first 64 bytes, decoded from hex; null if not
            private static async Task<byte[]?> ReadStoredHash(Stream stream, CancellationToken ct)
            {
                var buffer = new byte[Sha256Size * 2];
                for (var read = 0; read < buffer.Length;)
                {
                    var n = await stream.ReadAsync(buffer, read, buffer.Length - read, ct).ConfigureAwait(false);
                    if (n == 0) return null;
                    read += n;
                }
                return default(crt_Hex.Impl_Hex_FromHex_for_Array_32_u8).m_FromHex<Slice<byte>, crt_Core.mod_Convert.Impl_Core_Convert_AsRef_Slice_T_for_Slice_T<byte>>(buffer).Value
                    is crt_Core.mod_Result.s_Result<byte[], crt_Hex.mod_Error.s_FromHexError>.v_Ok { f_0: var hash } ? hash : null;
            }

            private static byte[]? RepositoryHash(crt_Core.mod_Option.s_Option<RustStr> sha256) =>
                sha256.Value is crt_Core.mod_Option.s_Option<RustStr>.v_Some { f_0: var hex }
                && default(crt_Hex.Impl_Hex_FromHex_for_Array_32_u8).m_FromHex<RustStr, crt_Core.mod_Str.Impl_Core_Convert_AsRef_Slice_u8_for_str>(hex).Value is crt_Core.mod_Result.s_Result<byte[], crt_Hex.mod_Error.s_FromHexError>.v_Ok { f_0: var hash }
                    ? hash
                    : null;

            // Downloads to zip_path, hashing while writing, and writes "{hash} {zip_file_name}\n" to sha_path
            public static partial RustTask<crt_Core.mod_Result.s_Result<(s_File, byte[]), s_Error>> m_DownloadPackageZip</* implicit */ impl__10, W_impl__10_HttpClient>(
                crt_Core.mod_Option.s_Option<impl__10> l_http_0, mod_Io.mod_Tokio.s_DefaultEnvironmentIo l_io_0, crt_Indexmap.mod_Map.s_IndexMap<RustStr, RustStr> l_headers_0,
                s_Path l_zip_path_0, s_Path l_sha_path_0, RustStr l_zip_file_name_0, Uri l_url_0)
                where W_impl__10_HttpClient : struct, mod_Traits.t_HttpClient<impl__10> =>
                IoTasks.Catch(async () =>
                {
                    if (l_http_0.Value is not crt_Core.mod_Option.s_Option<impl__10>.v_Some { f_0: var http })
                        throw new IoErrorException(s_ErrorKind.v_NotFound.instance, "Offline mode");

                    // file not found: err
                    var cacheFile = IoTasks.Unwrap(await l_io_0.Tokio.m_Create(l_zip_path_0));
                    try
                    {
                        Logging.debug($"Download started for {l_url_0.AbsoluteUri}");
                        var response = IoTasks.Unwrap(await default(W_impl__10_HttpClient).m_Get(http, l_url_0, l_headers_0));
                        byte[] hash;
                        using (response)
                            hash = await IoTasks.Await(ct => CopyWithHash(response.AsStream(), cacheFile.AsStream(), ct));
                        Logging.debug($"finished downloading {l_url_0.AbsoluteUri}");

                        cacheFile.AsStream().Seek(0, SeekOrigin.Begin);

                        // write sha file
                        var shaContent = (crt_Alloc.mod_String.s_String)$"{crt_Hex.m_Encode<byte[], crt_Core.mod_Array.Impl_Core_Convert_AsRef_Slice_T_for_Array_T<byte>>(hash)} {l_zip_file_name_0}\n";
                        IoTasks.Unwrap(await l_io_0.Tokio.m_Write(l_sha_path_0, shaContent.m_AsStr().m_AsBytes()));

                        return (cacheFile, hash);
                    }
                    catch
                    {
                        cacheFile.Dispose();
                        throw;
                    }
                });

            private static async Task<byte[]> CopyWithHash(Stream source, Stream destination, CancellationToken ct)
            {
                using var sha256 = SHA256.Create();
                var buffer = new byte[64 * 1024];
                int read;
                while ((read = await source.ReadAsync(buffer, 0, buffer.Length, ct).ConfigureAwait(false)) != 0)
                {
                    await destination.WriteAsync(buffer, 0, read, ct).ConfigureAwait(false);
                    sha256.TransformBlock(buffer, 0, read, null, 0);
                }
                sha256.TransformFinalBlock(buffer, 0, 0);
                await destination.FlushAsync(ct).ConfigureAwait(false);
                return sha256.Hash!;
            }
        }
    }
}
