using System.Globalization;
using System.Text;
using r2CsRuntime;
using r2CsRuntime.Tests;
using VrcGetVpm;
using s_Error = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using s_ErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using s_Path = VrcGetVpm.crt_Std.mod_Path.s_Path;
using s_String = VrcGetVpm.crt_Alloc.mod_String.s_String;
using DefaultEnvironmentIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo;
using IoWitness = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_IoTrait_for_T<VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo, VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_Tokio_TokioIoTraitImpl_for_DefaultEnvironmentIo>;
using DirEntryWitness = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.Impl_VrcGetVpm_Io_DirEntry_for_DirEntry;
using DirEntry = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DirEntry;
using ReadDir = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_ReadDir;
using FileStream = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_File;
using Json = VrcGetVpm.crt_VrcGetVpm.mod_Utils.mod_Json;
using JsonValue = VrcGetVpm.crt_VrcGetVpm.mod_Utils.mod_Json.s_JsonValue;
using JsonObject = VrcGetVpm.crt_VrcGetVpm.mod_Utils.mod_Json.s_JsonObject;
using JsonError = VrcGetVpm.crt_VrcGetVpm.mod_Utils.mod_Json.s_JsonError;

namespace r2CsNative.Tests;

public sealed class JsonTest : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "r2cs-json-" + Guid.NewGuid());
    private readonly DefaultEnvironmentIo _io;
    private static readonly string Nl = Environment.NewLine;

    public JsonTest()
    {
        Directory.CreateDirectory(_root);
        _io = DefaultEnvironmentIo.m_New(P(_root));
    }

    public void Dispose() => Directory.Delete(_root, true);

    private static s_Path P(string path) => s_Path.m_New(S(path));
    private static RustStr S(string text) => ((s_String)text).m_AsStr();
    private string Full(string path) => Path.Combine(_root, path);
    private static T Run<T>(Func<RustTask<T>> body) => TestTasks.Run(body);

    private static T Ok<T, E>(crt_Core.mod_Result.s_Result<T, E> result) => result.Value switch
    {
        crt_Core.mod_Result.s_Result<T, E>.v_Ok ok => ok.f_0,
        crt_Core.mod_Result.s_Result<T, E>.v_Err err => throw new Exception(err.f_0!.ToString()),
        _ => throw new InvalidOperationException(),
    };

    private static E Err<T, E>(crt_Core.mod_Result.s_Result<T, E> result) =>
        result.Value is crt_Core.mod_Result.s_Result<T, E>.v_Err err ? err.f_0 : throw new Exception("not an error");

    private static T? Some<T>(crt_Core.mod_Option.s_Option<T> option) where T : class =>
        option.Value is crt_Core.mod_Option.s_Option<T>.v_Some some ? some.f_0 : null;

    private static crt_Core.mod_Result.s_Result<JsonValue, JsonError> Identity(JsonValue value) =>
        crt_Core.mod_Result.s_Result<JsonValue, JsonError>.v_Ok.ctor(value);

    private static crt_Core.mod_Result.s_Result<JsonValue, s_Error> Parse(byte[] data) =>
        ParseFile(data, "test.json", Identity);

    // `parse_json_file` takes `impl Display` for the source
    private static crt_Core.mod_Result.s_Result<T, s_Error> ParseFile<T>(byte[] data, string source, Func<JsonValue, crt_Core.mod_Result.s_Result<T, JsonError>> parser) =>
        Json.m_ParseJsonFile<T, RustStr, crt_Core.mod_Fmt.Impl_Core_Fmt_Display_for_str>(data, Helpers.Str(source), parser);

    private static crt_Core.mod_Result.s_Result<JsonValue, s_Error> Parse(string text) => Parse(Encoding.UTF8.GetBytes(text));

    private static string Write(JsonValue value) => Encoding.UTF8.GetString(Ok(Json.m_ToVecPrettyOsEol(value)).m_Deref().ToArray());

    [Fact]
    public void RoundTripKeepsOrderAndValues()
    {
        var value = Ok(Parse("﻿{\"b\": 1, \"a\": [true, null, \"x\\u00e9\\n\", 1.5, 1e3], \"c\": {}, \"d\": []}"u8.ToArray()));

        Assert.Equal(
            $"{{{Nl}  \"b\": 1,{Nl}  \"a\": [{Nl}    true,{Nl}    null,{Nl}    \"xé\\u000a\",{Nl}    1.5,{Nl}    1000{Nl}  ],{Nl}  \"c\": {{}},{Nl}  \"d\": []{Nl}}}",
            Write(value));
    }

    [Fact]
    public void NumbersDoNotDependOnCulture()
    {
        var culture = CultureInfo.CurrentCulture;
        try
        {
            CultureInfo.CurrentCulture = new CultureInfo("de-DE");
            Assert.Equal("[1.5, 0.30000000000000004]".Replace(", ", $",{Nl}  ").Replace("[", $"[{Nl}  ").Replace("]", $"{Nl}]"),
                Write(Ok(Parse("[1.5, 0.30000000000000004]"))));
        }
        finally
        {
            CultureInfo.CurrentCulture = culture;
        }
    }

    [Fact]
    public void DuplicatedKeyKeepsLastValueAtFirstPosition() =>
        Assert.Equal($"{{{Nl}  \"a\": 2,{Nl}  \"b\": 0{Nl}}}", Write(Ok(Parse("{\"a\": 1, \"b\": 0, \"a\": 2}"))));

    [Theory]
    [InlineData("{")]
    [InlineData("{\"a\": 1,}")]
    [InlineData("[] []")]
    public void SyntaxErrorIsInvalidData(string text) =>
        Assert.True(Err(Parse(text)).m_Kind() == s_ErrorKind.v_InvalidData.instance);

    [Fact]
    public void InvalidUtf8IsInvalidData() =>
        Assert.True(Err(Parse(new byte[] { (byte)'"', 0xFF, (byte)'"' })).m_Kind() == s_ErrorKind.v_InvalidData.instance);

    [Fact]
    public void ParserErrorIsInvalidData()
    {
        var result = ParseFile(Encoding.UTF8.GetBytes("{\"a\": 1}"), "test.json",
            value => Ok(value.m_IntoObject()).m_GetReq(S("a")).m_AndThen(a => a.m_IntoString()));
        var error = Err(result);
        Assert.True(error.m_Kind() == s_ErrorKind.v_InvalidData.instance);
        Assert.Contains("test.json", error.f_message.ToString());
    }

    [Fact]
    public void ErrorsHaveThePath()
    {
        var root = Ok(Ok(Parse("{\"a\": {\"b\": [1, \"x\"]}}")).m_IntoObject());
        var array = Ok(Ok(Ok(root.m_GetReq(S("a"))).m_IntoObject()).m_GetReq(S("b"))).m_IntoArray();
        var elements = new List<JsonValue>();
        var iterator = Ok(array).m_IntoIter();
        while (iterator.MoveNext()) elements.Add(iterator.Current);

        Assert.Contains("a.b.0", Err(elements[0].m_IntoString()).ToString());
        Assert.Equal("x", Ok(elements[1].m_IntoString()).ToString());
        Assert.Contains("<root>", Err(root.m_GetReq(S("missing"))).ToString());
        Assert.True(root.m_GetOpt(S("missing")).m_Map(x => x).Value is crt_Core.mod_Option.s_Option<JsonValue>.v_None);
    }

    [Fact]
    public void CloneIsDeep()
    {
        var obj = Ok(Ok(Parse("{\"a\": {}}")).m_IntoObject());
        var clone = obj.m_Clone();
        Some(Some(clone.m_GetMut(S("a")))!.m_AsObjectMut())!.m_Insert((s_String)"x", crt_SerdeJson.mod_Value.s_Value.v_String.ctor((s_String)"y"));

        Assert.Equal($"{{{Nl}  \"a\": {{}}{Nl}}}", Write(JsonValue.m_From(obj)));
        Assert.Equal($"{{{Nl}  \"a\": {{{Nl}    \"x\": \"y\"{Nl}  }}{Nl}}}", Write(JsonValue.m_From(clone)));
    }

    [Fact]
    public void SerdeMapEditsAreVisibleInTheTree()
    {
        // upm_manifest.rs add_dependency / remove_dependency
        var obj = JsonObject.m_New();
        var deps = Some(obj.m_GetOrInsertMut(S("dependencies"), JsonValue.m_From(JsonObject.m_New())).m_AsObjectMut())!;
        deps.m_Insert((s_String)"a", crt_SerdeJson.mod_Value.s_Value.v_String.ctor((s_String)"1"));
        deps.m_Insert((s_String)"b", crt_SerdeJson.mod_Value.s_Value.v_String.ctor((s_String)"2"));
        deps.m_Insert((s_String)"c", crt_SerdeJson.mod_Value.s_Value.v_String.ctor((s_String)"3"));

        // the existing value is kept
        obj.m_GetOrInsertMut(S("dependencies"), JsonValue.m_From(JsonObject.m_New()));
        // serde_json removes with swap_remove: "c" moves to the position of "a"
        Some(Some(obj.m_GetMut(S("dependencies")))!.m_AsObjectMut())!.m_Remove(S("a"));

        Assert.Equal($"{{{Nl}  \"dependencies\": {{{Nl}    \"c\": \"3\",{Nl}    \"b\": \"2\"{Nl}  }}{Nl}}}", Write(JsonValue.m_From(obj)));
    }

    [Fact]
    public void TryLoadJsonReturnsNoneForMissingOrBlankFile()
    {
        Assert.True(Ok(Run(() => Json.m_TryLoadJson<JsonValue, DefaultEnvironmentIo, DirEntry, ReadDir, FileStream, IoWitness, DirEntryWitness>(_io, P("missing.json"), Identity))).Value is crt_Core.mod_Option.s_Option<JsonValue>.v_None);

        File.WriteAllBytes(Full("blank.json"), [(byte)' ', 0, 0, (byte)' ']);
        Assert.True(Ok(Run(() => Json.m_TryLoadJson<JsonValue, DefaultEnvironmentIo, DirEntry, ReadDir, FileStream, IoWitness, DirEntryWitness>(_io, P("blank.json"), Identity))).Value is crt_Core.mod_Option.s_Option<JsonValue>.v_None);

        File.WriteAllText(Full("broken.json"), "{");
        Assert.True(Err(Run(() => Json.m_TryLoadJson<JsonValue, DefaultEnvironmentIo, DirEntry, ReadDir, FileStream, IoWitness, DirEntryWitness>(_io, P("broken.json"), Identity))).m_Kind() == s_ErrorKind.v_InvalidData.instance);
    }

    [Fact]
    public void LoadJsonFailsForMissingFile() =>
        Assert.True(Err(Run(() => Json.m_LoadJson<JsonValue, DefaultEnvironmentIo, DirEntry, ReadDir, FileStream, IoWitness, DirEntryWitness>(_io, P("missing.json"), Identity))).m_Kind() == s_ErrorKind.v_NotFound.instance);

    [Fact]
    public void SaveJsonCreatesParentAndLoadsBack()
    {
        var value = Ok(Parse("{\"name\": \"x\", \"list\": [1, 2]}"));
        Ok(Run(() => Json.m_SaveJson<DefaultEnvironmentIo, DirEntry, ReadDir, FileStream, JsonValue, IoWitness, DirEntryWitness, crt_Core.mod_Borrow.Impl_Core_Borrow_Borrow_T_for_T<JsonValue>>(_io, P("dir/sub/test.json"), value)));

        Assert.Equal(Write(value), File.ReadAllText(Full("dir/sub/test.json")));
        Assert.Equal(Write(value), Write(Ok(Run(() => Json.m_LoadJson<JsonValue, DefaultEnvironmentIo, DirEntry, ReadDir, FileStream, IoWitness, DirEntryWitness>(_io, P("dir/sub/test.json"), Identity)))));
        // the file is closed after loading
        File.Delete(Full("dir/sub/test.json"));
    }
}

public sealed class RepositoryJsonTest
{
    private static RustStr S(string text) => ((crt_Alloc.mod_String.s_String)text).m_AsStr();

    // the transpiled RemoteRepository::from_json_value / to_json_value on top of the hand-written json module
    [Fact]
    public void RemoteRepositoryRoundTrip()
    {
        const string json = """
            {
              "name": "Example",
              "id": "com.example.repo",
              "url": "https://example.com/index.json",
              "extra": 1.5,
              "packages": {
                "com.example.pkg": {
                  "versions": {
                    "1.0.0": {
                      "name": "com.example.pkg",
                      "version": "1.0.0",
                      "displayName": "Pkg あ",
                      "url": "https://example.com/pkg-1.0.0.zip",
                      "vpmDependencies": { "com.example.dep": ">=1.0.0" }
                    }
                  }
                }
              }
            }
            """;
        var repo = Unwrap(crt_VrcGetVpm.mod_Utils.mod_Json.m_ParseJsonFile<crt_VrcGetVpm.mod_Repository.mod_Remote.s_RemoteRepository, RustStr, crt_Core.mod_Fmt.Impl_Core_Fmt_Display_for_str>(
            Encoding.UTF8.GetBytes(json), Helpers.Str("repo"),
            crt_VrcGetVpm.mod_Repository.mod_Remote.s_RemoteRepository.m_FromJsonValue));

        Assert.True(repo.f_id.Value is crt_Core.mod_Option.s_Option<RustStr>.v_Some { f_0: var id } && id.ToString() == "com.example.repo");
        Assert.True(repo.f_name.Value is crt_Core.mod_Option.s_Option<RustStr>.v_Some { f_0: var name } && name.ToString() == "Example");
        Assert.True(repo.f_url.Value is crt_Core.mod_Option.s_Option<System.Uri>.v_Some { f_0: var url } && url.ToString() == "https://example.com/index.json");
        Assert.True(repo.f_packages.m_Len() == 1);

        var written = Encoding.UTF8.GetString(Unwrap(crt_VrcGetVpm.mod_Utils.mod_Json.m_ToVecPrettyOsEol(repo.m_ToJsonValue())).m_Deref().ToArray());
        Assert.Contains("\"extra\": 1.5", written);
        Assert.Contains("Pkg あ", written);
        Assert.Contains("\"com.example.dep\": \">=1.0.0\"", written);
    }

    private static T Unwrap<T, E>(crt_Core.mod_Result.s_Result<T, E> result) => result.Value switch
    {
        crt_Core.mod_Result.s_Result<T, E>.v_Ok ok => ok.f_0,
        crt_Core.mod_Result.s_Result<T, E>.v_Err err => throw new Exception(err.f_0!.ToString()),
        _ => throw new InvalidOperationException(),
    };
}
