using r2CsRuntime;
using r2CsRuntime.Tests;
using VrcGetVpm;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;
using DefaultProjectIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo;
using IoWitness = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_IoTrait_for_T<VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultProjectIo, VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_Tokio_TokioIoTraitImpl_for_DefaultProjectIo>;
using DefaultEnvironmentIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo;

namespace r2CsNative.Tests;

public sealed class IoTest : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "r2cs-io-" + Guid.NewGuid());
    private readonly DefaultProjectIo _io;

    public IoTest()
    {
        Directory.CreateDirectory(_root);
        _io = DefaultProjectIo.m_New(P(_root));
    }

    public void Dispose() => Directory.Delete(_root, true);

    private static s_Path P(string path) => s_Path.m_New(((crt_Alloc.mod_String.s_String)path).m_AsStr());
    private string Full(string path) => Path.Combine(_root, path);
    private static byte[] Bytes(string text) => System.Text.Encoding.UTF8.GetBytes(text);

    private static T Run<T>(Func<RustTask<T>> body) => TestTasks.Run(body);

    private static T Ok<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) => result.Value switch
    {
        crt_Core.mod_Result.s_Result<T, s_Error>.v_Ok ok => ok.f_0,
        crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err => throw new Exception(err.f_0.f_message.ToString()),
        _ => throw new InvalidOperationException(),
    };

    private static s_ErrorKind ErrKind<T>(crt_Core.mod_Result.s_Result<T, s_Error> result) =>
        result.Value is crt_Core.mod_Result.s_Result<T, s_Error>.v_Err err ? err.f_0.m_Kind() : throw new Exception("not an error");

    [Fact]
    public void WriteAndMetadata()
    {
        Ok(Run(() => default(IoWitness).m_CreateDirAll(_io, P("a/b"))));
        Ok(Run(() => default(IoWitness).m_Write(_io, P("a/b/file.txt"), Bytes("hello"))));
        Assert.Equal("hello", File.ReadAllText(Full("a/b/file.txt")));

        Assert.True(Ok(Run(() => default(IoWitness).m_Metadata(_io, P("a/b/file.txt")))).m_IsFile());
        Assert.True(Ok(Run(() => default(IoWitness).m_Metadata(_io, P("a/b")))).m_IsDir());
        Assert.True(ErrKind(Run(() => default(IoWitness).m_Metadata(_io, P("missing")))) == s_ErrorKind.v_NotFound.instance);
        Assert.True(Run(() => default(IoWitness).m_IsFile(_io, P("a/b/file.txt"))));
        Assert.False(Run(() => default(IoWitness).m_IsDir(_io, P("a/b/file.txt"))));
        Assert.True(Run(() => default(IoWitness).m_IsDir(_io, P("a"))));
        Assert.False(Run(() => default(IoWitness).m_IsFile(_io, P("missing"))));
    }

    [Fact]
    public void ProjectIoRejectsAbsolutePath()
    {
        Assert.True(ErrKind(Run(() => default(IoWitness).m_Write(_io, P(Full("x")), Bytes("x")))) == s_ErrorKind.v_InvalidInput.instance);
        Assert.False(File.Exists(Full("x")));
    }

    [Fact]
    public void WriteSyncAndAtomicReplace()
    {
        File.WriteAllText(Full("f"), "old content");
        Ok(Run(() => default(IoWitness).m_WriteSync(_io, P("f"), Bytes("new"))));
        Assert.Equal("new", File.ReadAllText(Full("f")));

        File.WriteAllText(Full("f.temp.0"), "someone else's");
        Ok(Run(() => default(IoWitness).m_WriteAtomic(_io, P("f"), Bytes("atomic"))));
        Assert.Equal("atomic", File.ReadAllText(Full("f")));
        Assert.Equal("someone else's", File.ReadAllText(Full("f.temp.0")));
        Assert.Equal(["f", "f.temp.0"], Directory.GetFileSystemEntries(_root).Select(Path.GetFileName).Order());
    }

    [Fact]
    public void Remove()
    {
        Directory.CreateDirectory(Full("d/e"));
        File.WriteAllText(Full("d/e/f"), "");
        Assert.True(ErrKind(Run(() => default(IoWitness).m_RemoveFile(_io, P("missing")))) == s_ErrorKind.v_NotFound.instance);
        Assert.True(ErrKind(Run(() => default(IoWitness).m_RemoveDir(_io, P("missing")))) == s_ErrorKind.v_NotFound.instance);
        Assert.True(ErrKind(Run(() => default(IoWitness).m_RemoveDir(_io, P("d")))) == s_ErrorKind.v_Other.instance); // not empty
        Ok(Run(() => default(IoWitness).m_RemoveFile(_io, P("d/e/f"))));
        Assert.False(File.Exists(Full("d/e/f")));
        Ok(Run(() => default(IoWitness).m_RemoveDir(_io, P("d/e"))));
        File.WriteAllText(Full("d/g"), "");
        Ok(Run(() => default(IoWitness).m_RemoveDirAll(_io, P("d"))));
        Assert.False(Directory.Exists(Full("d")));
    }

    [Fact]
    public void Rename()
    {
        File.WriteAllText(Full("from"), "from");
        File.WriteAllText(Full("to"), "to");
        Ok(Run(() => default(IoWitness).m_Rename(_io, P("from"), P("to"))));
        Assert.False(File.Exists(Full("from")));
        Assert.Equal("from", File.ReadAllText(Full("to")));

        Ok(Run(() => default(IoWitness).m_Rename(_io, P("to"), P("new"))));
        Assert.Equal("from", File.ReadAllText(Full("new")));

        Directory.CreateDirectory(Full("dir"));
        Ok(Run(() => default(IoWitness).m_Rename(_io, P("dir"), P("dir2"))));
        Assert.True(Directory.Exists(Full("dir2")));

        Assert.True(ErrKind(Run(() => default(IoWitness).m_Rename(_io, P("missing"), P("x")))) == s_ErrorKind.v_NotFound.instance);
    }

    [Fact]
    public void ReadDir()
    {
        Directory.CreateDirectory(Full("dir/sub"));
        File.WriteAllText(Full("dir/file"), "");
        var entries = Run(async () =>
        {
            var readDir = Ok(await default(IoWitness).m_ReadDir(_io, P("dir")));
            var result = new List<(string, bool, bool, bool)>();
            while (Ok(await readDir.m_TryNext()).Value is crt_Core.mod_Option.s_Option<crt_VrcGetVpm.mod_Io.mod_Tokio.s_DirEntry>.v_Some { f_0: var entry })
            {
                var fileType = Ok(await entry.m_FileType());
                result.Add((entry.m_FileName().m_Deref().m_ToStringLossy().ToString(), fileType.m_IsFile(), fileType.m_IsDir(), Ok(await entry.m_Metadata()).m_IsDir()));
            }
            return result;
        });
        Assert.Equal([("file", true, false, false), ("sub", false, true, true)], entries.Order());
        Assert.True(ErrKind(Run(() => default(IoWitness).m_ReadDir(_io, P("missing")))) == s_ErrorKind.v_NotFound.instance);
    }

    [Fact]
    public void Files()
    {
        Assert.True(ErrKind(Run(() => default(IoWitness).m_Open(_io, P("missing")))) == s_ErrorKind.v_NotFound.instance);

        var content = Run(async () =>
        {
            var file = Ok(await default(IoWitness).m_CreateNew(_io, P("new")));
            Ok(await file.m_WriteAll(Bytes("line1\nline2")));
            Ok(await file.m_Flush());
            crt_Core.mod_Mem.m_Drop(file);

            var buf = crt_Alloc.mod_String.s_String.m_New();
            Ok(await Ok(await default(IoWitness).m_Open(_io, P("new"))).m_ReadToString(buf));
            return buf.ToString();
        });
        Assert.Equal("line1\nline2", content);
        Assert.True(ErrKind(Run(() => default(IoWitness).m_CreateNew(_io, P("new")))) == s_ErrorKind.v_AlreadyExists.instance);

        // create truncates
        var file = Ok(Run(() => default(IoWitness).m_Create(_io, P("new"))));
        Ok(Run(() => file.m_WriteAll(Bytes("x"))));
        file.Dispose();
        Assert.Equal("x", File.ReadAllText(Full("new")));
    }

    [Fact]
    public void CopyBetweenFiles()
    {
        var content = new byte[100000];
        new Random(1).NextBytes(content);
        File.WriteAllBytes(Full("src"), content);
        var copied = Run(async () =>
        {
            var src = Ok(await default(IoWitness).m_Open(_io, P("src")));
            var dst = Ok(await default(IoWitness).m_CreateNew(_io, P("dst")));
            // left open as the transpiled code does not dispose them
            return Ok(await crt_FuturesUtil.mod_Io.mod_Copy.m_Copy(src, dst));
        });
        Assert.Equal(100000ul, copied);
        Assert.Equal(content, File.ReadAllBytes(Full("dst")));
    }

    [Fact]
    public void LocalConfigFolder()
    {
        if (Cfg.IsWindows()) return;
        var previous = Environment.GetEnvironmentVariable("XDG_DATA_HOME");
        try
        {
            Environment.SetEnvironmentVariable("XDG_DATA_HOME", "/xdg/data");
            Assert.Equal("/xdg/data", DefaultEnvironmentIo.m_GetLocalConfigFolder().m_Deref().m_ToStringLossy().ToString());
            Environment.SetEnvironmentVariable("XDG_DATA_HOME", null);
            Assert.Equal(Environment.GetEnvironmentVariable("HOME") + "/.local/share", DefaultEnvironmentIo.m_GetLocalConfigFolder().m_Deref().m_ToStringLossy().ToString());
        }
        finally
        {
            Environment.SetEnvironmentVariable("XDG_DATA_HOME", previous);
        }
    }
}
