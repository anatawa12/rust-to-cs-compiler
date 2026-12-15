using r2CsRuntime;
using Anatawa12.SimpleJson;
using System.Collections.Generic;

namespace VrcGetVpm;

using static crt_Core.mod_Result;
using static crt_Core.mod_Option;
using IoError = crt_Core.mod_Io.mod_Error.s_Error;
using t_Display = crt_Core.mod_Fmt.t_Display;

public partial class crt_VrcGetVpm
{
    public partial class mod_Utils
    {
        public partial class mod_Json
        {
            public static async RustTask<s_Result<s_Option<T>, IoError>> m_TryLoadJson<T, A_DirEntry, A_ReadDirStream, A_FileStream>(crt_VrcGetVpm.mod_Io.t_IoTrait<A_DirEntry, A_ReadDirStream, A_FileStream> impl,
                crt_Std.mod_Path.s_Path path, Func<s_JsonValue, s_Result<T, s_JsonError>> parser)
                where A_DirEntry : crt_VrcGetVpm.mod_Io.t_DirEntry
                where A_ReadDirStream : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<A_DirEntry, crt_Core.mod_Io.mod_Error.s_Error>>
                where A_FileStream : crt_VrcGetVpm.mod_Io.t_FileStream, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, crt_FuturesIo.mod_IfStd.t_AsyncRead
            {
                throw null;
            }

            public static async RustTask<s_Result<T, IoError>> m_LoadJson<T, A_DirEntry, A_ReadDirStream, A_FileStream>(crt_VrcGetVpm.mod_Io.t_IoTrait<A_DirEntry, A_ReadDirStream, A_FileStream> impl,
                crt_Std.mod_Path.s_Path path, Func<s_JsonValue, s_Result<T, s_JsonError>> parser)
                where A_DirEntry : crt_VrcGetVpm.mod_Io.t_DirEntry
                where A_ReadDirStream : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<A_DirEntry, crt_Core.mod_Io.mod_Error.s_Error>>
                where A_FileStream : crt_VrcGetVpm.mod_Io.t_FileStream, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, crt_FuturesIo.mod_IfStd.t_AsyncRead
            {
                throw null;
            }

            // JsonWriter.Write(json._json)
            public static crt_Core.mod_Result.s_Result<crt_Alloc.mod_Vec.s_Vec<byte>, IoError>
                m_ToVecPrettyOsEol(s_JsonValue json) => throw null;

            public static RustTask<s_Result<ValueTuple, IoError>> m_SaveJson<A_DirEntry, A_ReadDirStream, A_FileStream>(
                crt_VrcGetVpm.mod_Io.t_IoTrait<A_DirEntry, A_ReadDirStream, A_FileStream> io, RustStr path, s_JsonValue json)
                where A_DirEntry : crt_VrcGetVpm.mod_Io.t_DirEntry
                where A_ReadDirStream : crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<A_DirEntry, crt_Core.mod_Io.mod_Error.s_Error>>
                where A_FileStream : crt_VrcGetVpm.mod_Io.t_FileStream, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, crt_FuturesIo.mod_IfStd.t_AsyncRead => throw null;

            public static s_Result<T, IoError> m_ParseJsonFile<T>(Slice<byte> data, Uri path, Func<s_JsonValue, s_Result<T, s_JsonError>> json) => throw null;

            private const string RootPath = "<root>";

            public partial class s_JsonValue
            {
                internal readonly object? _json; // null | bool | double | string | List<object> | JsonObj
                private readonly string _path;

                public s_JsonValue(object? json, string path)
                {
                    _json = json;
                    _path = path;
                }

                public static s_JsonValue m_Default() => new(null, RootPath);

                public s_JsonValue m_Clone() => new(new JsonParser(JsonWriter.Write(_json)).Parse(JsonType.Any), _path);

                private string ObjectType =>
                    _json switch
                    {
                        null => "null",
                        string => "string",
                        double => "number",
                        bool => "bool",
                        List<object> => "array",
                        JsonObj => "array",
                        _ => throw new InvalidOperationException()
                    };

                public s_Option<s_JsonObject> m_AsObjectMut() => m_IntoObject().m_Ok();
                public s_Result<s_JsonObject, s_JsonError> m_IntoObject()
                    => _json is JsonObj obj
                        ? s_Result<s_JsonObject, s_JsonError>.v_Ok.ctor(new s_JsonObject(obj, _path))
                        : s_Result<s_JsonObject, s_JsonError>.v_Err.ctor(
                            new s_JsonError($"Expected object but was {ObjectType} at {_path}"));

                public s_Result<crt_Alloc.mod_String.s_String, s_JsonError> m_IntoString()
                    => _json is string str
                        ? s_Result<crt_Alloc.mod_String.s_String, s_JsonError>.v_Ok.ctor((crt_Alloc.mod_String.s_String)str)
                        : s_Result<crt_Alloc.mod_String.s_String, s_JsonError>.v_Err.ctor(
                            new s_JsonError($"Expected string but was {ObjectType} at {_path}"));

                public s_Result<bool, s_JsonError> m_IntoBool()
                    => _json is bool value
                        ? s_Result<bool, s_JsonError>.v_Ok.ctor(value)
                        : s_Result<bool, s_JsonError>.v_Err.ctor(
                            new s_JsonError($"Expected string but was {ObjectType} at {_path}"));

                public s_Result<s_JsonArray, s_JsonError> m_IntoArray()
                    => _json is List<object> array
                        ? s_Result<s_JsonArray, s_JsonError>.v_Ok.ctor(new s_JsonArray(array, _path))
                        : s_Result<s_JsonArray, s_JsonError>.v_Err.ctor(
                            new s_JsonError($"Expected array but was {ObjectType} at {_path}"));

                public s_Result<s_Option<T>, E> m_TryMap<T, E>(Func<s_JsonValue, s_Result<T, E>> map)
                    => _json is null
                        ? s_Result<s_Option<T>, E>.v_Ok.ctor(s_Option<T>.v_None.instance)
                        : map(this) switch
                        {
                            s_Result<T, E>.v_Ok { f_0: var value } => s_Result<s_Option<T>, E>.v_Ok.ctor(
                                s_Option<T>.v_Some.ctor(value)),
                            s_Result<T, E>.v_Err { f_0: var err } => s_Result<s_Option<T>, E>.v_Err.ctor(err),
                            null => throw new NullReferenceException(),
                        };

                public static s_JsonValue m_From(s_JsonObject obj) => new s_JsonValue(obj._json, obj._path);

                public s_Result<s_Option<T>, s_JsonError> m_ParseOpt<T, E>(Func<crt_Alloc.mod_String.s_String, s_Result<T, E>> parser)
                    where E : t_Display
                    => m_TryMap(x => x.m_ParseReq(parser));

                public s_Result<s_Option<T>, s_JsonError> m_ParseOpt<T>(Func<crt_Alloc.mod_String.s_String, s_Result<T, string>> parser)
                    => m_TryMap(x => x.m_ParseReq(parser));

                public s_Result<T, s_JsonError> m_ParseReq<T, E>(Func<crt_Alloc.mod_String.s_String, s_Result<T, E>> parser)
                    where E : t_Display
                    => m_IntoString().m_AndThen(value =>
                        parser(value).m_MapErr(x => new s_JsonError($"Invalid value {x.m_ToString()} at {_path}")));

                public s_Result<T, s_JsonError> m_ParseReq<T>(Func<crt_Alloc.mod_String.s_String, s_Result<T, string>> parser)
                    => m_IntoString().m_AndThen(value =>
                        parser(value).m_MapErr(x => new s_JsonError($"Invalid value {x.m_ToString()} at {_path}")));


                public s_JsonError m_UnexpectedTypeError(RustStr expectyed) =>
                    new($"Expected {expectyed} but was {ObjectType} at {_path}");
            }

            public partial class s_JsonObject
            {
                internal readonly JsonObj _json;
                internal readonly string _path;

                public static s_JsonObject m_New() => new s_JsonObject(new JsonObj(), RootPath);
                public static s_JsonObject m_Default() => m_New();

                public s_JsonObject m_Clone() => new(new JsonParser(JsonWriter.Write(_json)).Parse(JsonType.Obj), _path);

                public bool m_IsEmpty() => _json.Obj.Count == 0;
                private string SubPath(string key) => _path == RootPath ? key : $"{_path}.{key}";

                internal s_JsonObject(JsonObj json, string path)
                {
                    _json = json;
                    _path = path;
                }

                public s_JsonValue m_GetOpt(RustStr key) =>
                    new(_json.Get(key.ToString(), JsonType.Any, optional: true), SubPath(key.ToString()));

                public s_Result<s_JsonValue, s_JsonError> m_GetReq(RustStr key) =>
                    _json.TryGet(key.ToString(), JsonType.Any, out var value)
                        ? s_Result<s_JsonValue, s_JsonError>.v_Ok.ctor(new(value, SubPath(key.ToString())))
                        : s_Result<s_JsonValue, s_JsonError>.v_Err.ctor(new($"Key {key} not found at {_path}"));

                public s_Option<s_JsonValue> m_Remove(RustStr key) => throw null;

                public void m_Insert(RustStr key, crt_SerdeJson.mod_Value.s_Value value) => _json.Put(key.ToString(), value.Value, JsonType.Any);
                public void m_Insert(RustStr key, s_JsonValue value) => _json.Put(key.ToString(), value._json, JsonType.Any);
                public void m_Insert(RustStr key, s_JsonArray value) => _json.Put(key.ToString(), value._array, JsonType.Any);
                public void m_Insert(RustStr key, s_JsonObject value) => _json.Put(key.ToString(), value._json, JsonType.Obj);
                public void m_Insert(RustStr key, RustStr value) => _json.Put(key.ToString(), value.ToString(), JsonType.String);
                public void m_Insert(RustStr key, crt_Alloc.mod_String.s_String value) => _json.Put(key.ToString(), value.ToString(), JsonType.String);
                public void m_Insert(crt_Alloc.mod_String.s_String key, crt_SerdeJson.mod_Value.s_Value value) => _json.Put(key.ToString(), value.Value, JsonType.Any);
                public void m_Insert(RustStr key, bool value) => _json.Put(key.ToString(), value, JsonType.Bool);

                public void m_Insert(RustStr key, s_Option<RustStr> value) => _json.Put(key.ToString(), value.m_Map(x => x.ToString()).m_UnwrapOr(null!), JsonType.String);

                public void m_Insert(RustStr key, Slice<RustStr> value)
                {
                    var array = new List<object>(value.Length);
                    foreach (var element in value)
                        array.Add(element.ToString());
                    _json.Put(key.ToString(), array, JsonType.List);
                }

                public IEnumerator<s_Result<(T, s_JsonValue), s_JsonError>> m_IntoKeysParsed<T, E>(Func<crt_Alloc.mod_String.s_String, s_Result<T, E>> parser)
                    where E: t_Display
                {
                    foreach (var (key, value) in _json.Obj)
                    {
                        yield return parser((crt_Alloc.mod_String.s_String)key) switch
                        {
                            s_Result<T, E>.v_Ok{ f_0: var parsed } => s_Result<(T, s_JsonValue), s_JsonError>.v_Ok.ctor((parsed, new s_JsonValue(value, SubPath(key)))),
                            s_Result<T, E>.v_Err{ f_0: var err } => s_Result<(T, s_JsonValue), s_JsonError>.v_Err.ctor(new s_JsonError($"invalid value: {err.m_ToString()}, in: {SubPath(key)}")),
                        };
                    }
                }

                public IEnumerator<(crt_Alloc.mod_String.s_String, s_JsonValue)> m_IntoIter()
                {
                    foreach (var (key, value) in _json.Obj)
                    {
                        yield return ((crt_Alloc.mod_String.s_String)key, new s_JsonValue(value, SubPath(key)));
                    }
                }

                public static s_JsonObject m_FromIter(IEnumerator<(string, string)> value) => throw null;
                public static s_JsonObject m_FromIter(IEnumerator<(RustStr, crt_Alloc.mod_String.s_String)> value) => throw null;
                public static s_JsonObject m_FromIter(IEnumerator<(RustStr, RustStr)> value) => throw null;
                public static s_JsonObject m_FromIter(IEnumerator<(crt_Alloc.mod_String.s_String, crt_Alloc.mod_String.s_String)> value) => throw null;
                public static s_JsonObject m_FromIter(IEnumerator<(string, s_JsonValue)> value) => throw null;
                public static s_JsonObject m_FromIter(IEnumerator<(crt_Alloc.mod_String.s_String, s_JsonValue)> value) => throw null;
                public s_JsonValue m_GetOrInsertMut(RustStr key,  s_JsonValue value) => throw null;
                public s_Option<s_JsonValue> m_GetMut(RustStr key) => throw null;
            }

            public partial class s_JsonArray
            {
                internal List<object?> _array;
                private string _path;

                public s_JsonArray(List<object?> array, string path)
                {
                    _array = array;
                    _path = path;
                }

                private string SubPath(int key) => _path == RootPath ? key.ToString() : $"{_path}.{key}";

                public static s_JsonArray m_FromIter(
                    System.Collections.Generic.IEnumerator<string> strings)
                {
                    var list = new List<object?>();
                    foreach (var element in strings)
                        list.Add(element);
                    return new s_JsonArray(list, RootPath);
                }

                public static s_JsonArray m_FromIter(
                    System.Collections.Generic.IEnumerator<RustStr> strings)
                {
                    var list = new List<object?>();
                    foreach (var element in strings)
                        list.Add(element.ToString());
                    return new s_JsonArray(list, RootPath);
                }

                public static s_JsonArray m_FromIter(
                    System.Collections.Generic.IEnumerator<s_JsonValue> strings)
                {
                    var list = new List<object?>();
                    foreach (var element in strings)
                        list.Add(element._json);
                    return new s_JsonArray(list, RootPath);
                }

                public static s_JsonArray m_FromIter(IEnumerable<string> strings) =>
                    new(strings.Cast<object?>().ToList(), RootPath);

                public IEnumerator<s_JsonValue> m_IntoIter()
                {
                    for (var i = 0; i < _array.Count; i++)
                    {
                        yield return new s_JsonValue(_array[i], SubPath(i));
                    }
                }
            }

            public partial class s_JsonError(string message)
            {
                public override string ToString() => message;
            }
        }
    }
}