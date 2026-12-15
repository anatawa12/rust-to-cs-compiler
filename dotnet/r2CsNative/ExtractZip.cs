using System.IO;
using System.IO.Compression;
using r2CsRuntime;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;

namespace VrcGetVpm;

// vrc-get-vpm src/utils/extract_zip.rs extract_zip.
// The whole zip is extracted on a thread pool thread with ZipArchive and System.IO, instead of
// awaiting IoTrait for each entry; the checks of the entries are the same as the Rust code.
public partial class crt_VrcGetVpm
{
    public partial class mod_Utils
    {
        public static partial class mod_ExtractZip
        {
            public static partial RustTask<crt_Core.mod_Result.s_Result<ValueTuple, s_Error>> m_ExtractZip(
                mod_Io.t_FileStream l_zip_file_0, mod_Io.mod_Tokio.s_DefaultProjectIo l_io_0, s_Path l_dest_folder_0) =>
                IoTasks.Catch(async () =>
                {
                    // the zip file is taken by value and dropped at the end
                    using var zipFile = l_zip_file_0 as IDisposable;
                    var destFolder = l_io_0.Resolve(l_dest_folder_0);
                    return await IoTasks.Await(ct => Task.Run(() =>
                    {
                        Extract(l_zip_file_0.AsStream(), destFolder, ct);
                        return default(ValueTuple);
                    }, ct));
                });

            private static void Extract(Stream zipStream, string destFolder, CancellationToken ct)
            {
                zipStream.Seek(0, SeekOrigin.Begin);
                // the file is unbuffered (see Io.cs); ZipArchive reads the headers in small pieces
                using var archive = new ZipArchive(new BufferedStream(zipStream, 64 * 1024), ZipArchiveMode.Read, leaveOpen: true);
                foreach (var entry in archive.Entries)
                {
                    ct.ThrowIfCancellationRequested();
                    // ZipArchive decodes the names; a name that is not UTF-8 cannot be detected as Rust does
                    var filename = m_FixPathSeparator(ToRustStr(entry.FullName)).ToString();
                    if (!m_IsCompleteRelative(s_Path.m_New(ToRustStr(filename))))
                        throw new IoErrorException(s_ErrorKind.v_InvalidData.instance, $"directory traversal detected: {filename}");

                    var path = Path.Combine(destFolder, filename);
                    if (filename.EndsWith("/"))
                    {
                        // if it's directory, just create directory
                        Directory.CreateDirectory(path);
                    }
                    else
                    {
                        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
                        using var dest = new FileStream(path, FileMode.Create, FileAccess.ReadWrite, FileShare.ReadWrite | FileShare.Delete);
                        using var source = entry.Open();
                        source.CopyTo(dest);
                    }
                }
            }

            private static RustStr ToRustStr(string value) => ((crt_Alloc.mod_String.s_String)value).m_AsStr();
        }
    }
}
