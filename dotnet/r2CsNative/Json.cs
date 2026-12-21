using System.IO;
using System.Text;
using Anatawa12.SimpleJson;
using r2CsRuntime;
using IoError = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_Error;
using IoErrorKind = VrcGetVpm.crt_Core.mod_Io.mod_Error.s_ErrorKind;
using s_String = VrcGetVpm.crt_Alloc.mod_String.s_String;

namespace VrcGetVpm;

using static crt_Core.mod_Result;
using static crt_Core.mod_Option;

// vrc-get-vpm src/utils/json.rs (the module is r2cs_native), on top of SimpleJson.
//
// Differences from Rust:
// - Values are SimpleJson values (null | bool | double | string | List<object> | JsonObj).
//   Numbers are double, so `1.0` is written back as `1`.
// - Getting a value (get_opt, get_req, iteration) shares the value with the parent instead of cloning it.
//   vrc-get-vpm only mutates objects it built or parsed itself, and clones explicitly before keeping a copy
//   (`raw.clone()`), so m_Clone deep-copies.
// - Error messages are not the same as Rust's.
public partial class crt_VrcGetVpm
{
    public partial class mod_Utils
    {
        public partial class mod_Json
        {
            private const string RootPath = "<root>";
            private static readonly UTF8Encoding StrictUtf8 = new(false, true);

            private static string JoinPath(string parent, string name) => parent == RootPath ? name : $"{parent}.{name}";

            private static object? DeepClone(object? json)
            {
                switch (json)
                {
                    case JsonObj obj:
                    {
                        var result = new JsonObj();
                        foreach (var (key, value) in obj)
                            result.Add(key, DeepClone(value));
                        return result;
                    }
                    case List<object> list:
                        return list.Select(DeepClone).ToList();
                    default:
                        // null, bool, double and string are immutable
                        return json;
                }
            }

            private static string TypeName(object? json) => json switch
            {
                null => "null",
                bool => "bool",
                double => "number",
                string => "string",
                List<object> => "array",
                JsonObj => "object",
                _ => throw new InvalidOperationException($"not a json value: {json.GetType()}"),
            };

            // returns true when no data stored in the file
            // typical case is filled with '0' when system crashes, but user may manually reset the file
            private static bool IsBlank(byte[] buf) => buf.All(b => b is (byte)' ' or 0);

            private static async RustTask<s_Result<byte[], IoError>> ReadToEnd<A_FileStream>(A_FileStream file)
                where A_FileStream : crt_FuturesIo.mod_IfStd.t_AsyncRead
            {
                try
                {
                    return await IoTasks.Catch(async () =>
                    {
                        var stream = file.AsStream();
                        var buffer = new MemoryStream();
                        await IoTasks.Await(ct => stream.CopyToAsync(buffer, 81920, ct));
                        return buffer.ToArray();
                    });
                }
                finally
                {
                    (file as IDisposable)?.Dispose();
                }
            }

            public static async RustTask<s_Result<T, IoError>> m_LoadJson<T, P_IO, A_DirEntry, A_ReadDirStream, A_FileStream, W_IO_IoTrait, W_IO_DirEntry_DirEntry>(
                P_IO io,
                crt_Std.mod_Path.s_Path path, Func<s_JsonValue, s_Result<T, s_JsonError>> parser)
                where A_ReadDirStream : crt_FuturesCore.mod_Stream.t_Stream<s_Result<A_DirEntry, IoError>>
                where A_FileStream : crt_VrcGetVpm.mod_Io.t_FileStream, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, crt_FuturesIo.mod_IfStd.t_AsyncRead
                where W_IO_IoTrait : struct, crt_VrcGetVpm.mod_Io.t_IoTrait<P_IO, A_DirEntry, A_ReadDirStream, A_FileStream>
                where W_IO_DirEntry_DirEntry : struct, crt_VrcGetVpm.mod_Io.t_DirEntry<A_DirEntry>
            {
                switch ((await default(W_IO_IoTrait).m_Open(io, path)).Value)
                {
                    case s_Result<A_FileStream, IoError>.v_Err { f_0: var error }:
                        return s_Result<T, IoError>.v_Err.ctor(error);
                    case s_Result<A_FileStream, IoError>.v_Ok { f_0: var file }:
                        return (await ReadToEnd(file)).m_AndThen(data => m_ParseJsonFile<T, crt_Std.mod_Path.s_Display, crt_Std.mod_Path.Impl_Core_Fmt_Display_for_Display>(data, path.m_Display(), parser));
                    default:
                        throw new InvalidOperationException();
                }
            }

            public static async RustTask<s_Result<s_Option<T>, IoError>> m_TryLoadJson<T, P_IO, A_DirEntry, A_ReadDirStream, A_FileStream, W_IO_IoTrait, W_IO_DirEntry_DirEntry>(
                P_IO io,
                crt_Std.mod_Path.s_Path path, Func<s_JsonValue, s_Result<T, s_JsonError>> parser)
                where A_ReadDirStream : crt_FuturesCore.mod_Stream.t_Stream<s_Result<A_DirEntry, IoError>>
                where A_FileStream : crt_VrcGetVpm.mod_Io.t_FileStream, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, crt_FuturesIo.mod_IfStd.t_AsyncRead
                where W_IO_IoTrait : struct, crt_VrcGetVpm.mod_Io.t_IoTrait<P_IO, A_DirEntry, A_ReadDirStream, A_FileStream>
                where W_IO_DirEntry_DirEntry : struct, crt_VrcGetVpm.mod_Io.t_DirEntry<A_DirEntry>
            {
                switch ((await default(W_IO_IoTrait).m_Open(io, path)).Value)
                {
                    case s_Result<A_FileStream, IoError>.v_Err { f_0: var error }:
                        return error.m_Kind() == IoErrorKind.v_NotFound.instance
                            ? s_Result<s_Option<T>, IoError>.v_Ok.ctor(s_Option<T>.v_None.instance)
                            : s_Result<s_Option<T>, IoError>.v_Err.ctor(error);
                    case s_Result<A_FileStream, IoError>.v_Ok { f_0: var file }:
                        switch ((await ReadToEnd(file)).Value)
                        {
                            case s_Result<byte[], IoError>.v_Err { f_0: var error }:
                                return s_Result<s_Option<T>, IoError>.v_Err.ctor(error);
                            case s_Result<byte[], IoError>.v_Ok { f_0: var data }:
                                if (IsBlank(data))
                                    return s_Result<s_Option<T>, IoError>.v_Ok.ctor(s_Option<T>.v_None.instance);
                                return m_ParseJsonFile<T, crt_Std.mod_Path.s_Display, crt_Std.mod_Path.Impl_Core_Fmt_Display_for_Display>(data, path.m_Display(), parser).m_Map(s_Option<T>.v_Some.ctor);
                            default:
                                throw new InvalidOperationException();
                        }
                    default:
                        throw new InvalidOperationException();
                }
            }

            public static s_Result<T, IoError> m_ParseJsonFile<T, P_Source, W_Source_Display>(Slice<byte> data, P_Source l_source_0, Func<s_JsonValue, s_Result<T, s_JsonError>> parser)
                where W_Source_Display : struct, crt_Core.mod_Fmt.t_Display<P_Source>
            {
                var source = FmtHelper.Display<P_Source, W_Source_Display>(l_source_0);
                var (array, offset, length) = data.AsArrayWithOffsets();
                if (length >= 3 && array[offset] == 0xEF && array[offset + 1] == 0xBB && array[offset + 2] == 0xBF)
                {
                    offset += 3;
                    length -= 3;
                }

                object? json;
                try
                {
                    json = new JsonParser(StrictUtf8.GetString(array, offset, length)).Parse(JsonType.Any);
                }
                catch (Exception e) when (e is InvalidOperationException or DecoderFallbackException)
                {
                    return s_Result<T, IoError>.v_Err.ctor(IoError.New(IoErrorKind.v_InvalidData.instance, $"syntax error loading {source}: {e.Message}"));
                }

                return parser(new s_JsonValue(json, RootPath)).m_MapErr(e =>
                    IoError.New(IoErrorKind.v_InvalidData.instance, $"syntax error loading {source}: {e}"));
            }

            public static s_Result<crt_Alloc.mod_Vec.s_Vec<byte>, IoError> m_ToVecPrettyOsEol(s_JsonValue value) =>
                s_Result<crt_Alloc.mod_Vec.s_Vec<byte>, IoError>.v_Ok.ctor(
                    new crt_Alloc.mod_Vec.s_Vec<byte>(StrictUtf8.GetBytes(JsonWriter.Write(value._json))));

            public static async RustTask<s_Result<ValueTuple, IoError>> m_SaveJson<P_IO, A_DirEntry, A_ReadDirStream, A_FileStream, P_Data, W_IO_IoTrait, W_IO_DirEntry_DirEntry, W_Data_Borrow>(
                P_IO io, crt_Std.mod_Path.s_Path path, P_Data data)
                where A_ReadDirStream : crt_FuturesCore.mod_Stream.t_Stream<s_Result<A_DirEntry, IoError>>
                where A_FileStream : crt_VrcGetVpm.mod_Io.t_FileStream, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_FuturesIo.mod_IfStd.t_AsyncWrite, crt_FuturesIo.mod_IfStd.t_AsyncRead
                where W_IO_IoTrait : struct, crt_VrcGetVpm.mod_Io.t_IoTrait<P_IO, A_DirEntry, A_ReadDirStream, A_FileStream>
                where W_IO_DirEntry_DirEntry : struct, crt_VrcGetVpm.mod_Io.t_DirEntry<A_DirEntry>
                where W_Data_Borrow : struct, crt_Core.mod_Borrow.t_Borrow<P_Data, s_JsonValue>
            {
                var parent = path.m_Parent().m_UnwrapOr(Helpers.Str(""));
                if ((await default(W_IO_IoTrait).m_CreateDirAll(io, parent)).Value is s_Result<ValueTuple, IoError>.v_Err { f_0: var createError })
                    return s_Result<ValueTuple, IoError>.v_Err.ctor(createError);
                switch (m_ToVecPrettyOsEol(default(W_Data_Borrow).m_Borrow(data)).Value)
                {
                    case s_Result<crt_Alloc.mod_Vec.s_Vec<byte>, IoError>.v_Err { f_0: var error }:
                        return s_Result<ValueTuple, IoError>.v_Err.ctor(error);
                    case s_Result<crt_Alloc.mod_Vec.s_Vec<byte>, IoError>.v_Ok { f_0: var bytes }:
                        return await default(W_IO_IoTrait).m_WriteAtomic(io, path, bytes.m_Deref());
                    default:
                        throw new InvalidOperationException();
                }
            }

            // the witnesses of `#[derive(Clone)]` of the types
            public struct Impl_Core_Clone_Clone_for_JsonValue : crt_Core.mod_Clone.t_Clone<s_JsonValue>
            {
                public s_JsonValue m_Clone(s_JsonValue self) => self.m_Clone();
                public void m_CloneFrom(s_JsonValue self, s_JsonValue source) =>
                    crt_Core.mod_Clone.t_Clone<s_JsonValue>.Defaults<Impl_Core_Clone_Clone_for_JsonValue>.m_CloneFrom(self, source);
            }

            // `#[derive(Default)]` of the types
            public struct Impl_Core_Default_Default_for_JsonValue : crt_Core.mod_Default.t_Default<s_JsonValue>
            {
                public s_JsonValue m_Default() => s_JsonValue.m_Default();
            }

            public struct Impl_Core_Default_Default_for_JsonObject : crt_Core.mod_Default.t_Default<s_JsonObject>
            {
                public s_JsonObject m_Default() => s_JsonObject.m_Default();
            }

            // `impl From<JsonObject> for JsonValue`
            public struct Impl_Core_Convert_From_JsonObject_for_JsonValue : crt_Core.mod_Convert.t_From<s_JsonValue, s_JsonObject>
            {
                public s_JsonValue m_From(s_JsonObject value) => s_JsonValue.m_From(value);
            }

            // `impl From<&str> for JsonValue`
            public struct Impl_Core_Convert_From_Ref_str_for_JsonValue : crt_Core.mod_Convert.t_From<s_JsonValue, RustStr>
            {
                public s_JsonValue m_From(RustStr value) => s_JsonValue.m_From(value);
            }

            public struct Impl_Core_Clone_Clone_for_JsonObject : crt_Core.mod_Clone.t_Clone<s_JsonObject>
            {
                public s_JsonObject m_Clone(s_JsonObject self) => self.m_Clone();
                public void m_CloneFrom(s_JsonObject self, s_JsonObject source) =>
                    crt_Core.mod_Clone.t_Clone<s_JsonObject>.Defaults<Impl_Core_Clone_Clone_for_JsonObject>.m_CloneFrom(self, source);
            }

            // the JSON text, unlike the `Object {..}` form of serde_json
            public struct Impl_Core_Fmt_Debug_for_JsonValue : crt_Core.mod_Fmt.t_Debug<s_JsonValue>
            {
                public s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_JsonValue self, crt_Core.mod_Fmt.s_Formatter f) =>
                    DebugHelper.Write(f, JsonWriter.Write(self._json));
            }

            public struct Impl_Core_Fmt_Debug_for_JsonObject : crt_Core.mod_Fmt.t_Debug<s_JsonObject>
            {
                public s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_JsonObject self, crt_Core.mod_Fmt.s_Formatter f) =>
                    DebugHelper.Write(f, JsonWriter.Write(self._json));
            }

            public struct Impl_Core_Fmt_Display_for_JsonError : crt_Core.mod_Fmt.t_Display<s_JsonError>
            {
                public s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_JsonError self, crt_Core.mod_Fmt.s_Formatter f) =>
                    DebugHelper.Write(f, self.ToString());
            }

            public sealed partial class s_JsonValue
            {
                internal readonly object? _json;
                internal readonly string _path;

                internal s_JsonValue(object? json, string path)
                {
                    _json = json;
                    _path = path;
                }

                public static s_JsonValue m_Default() => new(null, RootPath);
                public s_JsonValue m_Clone() => new(DeepClone(_json), _path);

                public static s_JsonValue m_From(s_JsonObject obj) => new(obj._json, obj._path);
                public static s_JsonValue m_From(RustStr value) => new(value.ToString(), RootPath);

                public s_Option<T> m_Map<T>(Func<s_JsonValue, T> f) =>
                    _json is null ? s_Option<T>.v_None.instance : s_Option<T>.v_Some.ctor(f(this));

                public s_Result<s_Option<T>, E> m_TryMap<T, E>(Func<s_JsonValue, s_Result<T, E>> f) =>
                    _json is null
                        ? s_Result<s_Option<T>, E>.v_Ok.ctor(s_Option<T>.v_None.instance)
                        : f(this).m_Map(s_Option<T>.v_Some.ctor);

                public s_Result<s_JsonObject, s_JsonError> m_IntoObject() =>
                    _json is JsonObj obj
                        ? s_Result<s_JsonObject, s_JsonError>.v_Ok.ctor(new s_JsonObject(obj, _path))
                        : s_Result<s_JsonObject, s_JsonError>.v_Err.ctor(Unexpected("Object"));

                public s_Result<s_String, s_JsonError> m_IntoString() =>
                    _json is string str
                        ? s_Result<s_String, s_JsonError>.v_Ok.ctor((s_String)str)
                        : s_Result<s_String, s_JsonError>.v_Err.ctor(Unexpected("string"));

                public s_Result<s_Option<T>, s_JsonError> m_ParseOpt<T, E, W_E_Display>(Func<s_String, s_Result<T, E>> parser)
                    where W_E_Display : struct, crt_Core.mod_Fmt.t_Display<E>
                    => m_TryMap(x => x.m_ParseReq<T, E, W_E_Display>(parser));

                public s_Result<T, s_JsonError> m_ParseReq<T, E, W_E_Display>(Func<s_String, s_Result<T, E>> parser)
                    where W_E_Display : struct, crt_Core.mod_Fmt.t_Display<E>
                    => m_IntoString().m_AndThen(value =>
                        parser(value).m_MapErr(x => s_JsonError.InvalidValue(FmtHelper.Display<E, W_E_Display>(x), _path)));

                public s_Result<s_JsonArray, s_JsonError> m_IntoArray() =>
                    _json is List<object> array
                        ? s_Result<s_JsonArray, s_JsonError>.v_Ok.ctor(new s_JsonArray(array, _path))
                        : s_Result<s_JsonArray, s_JsonError>.v_Err.ctor(Unexpected("array"));

                public s_Result<bool, s_JsonError> m_IntoBool() =>
                    _json is bool value
                        ? s_Result<bool, s_JsonError>.v_Ok.ctor(value)
                        : s_Result<bool, s_JsonError>.v_Err.ctor(Unexpected("bool"));

                public s_JsonError m_UnexpectedTypeError(RustStr expected) => Unexpected(expected.ToString());

                private s_JsonError Unexpected(string expected) =>
                    new($"unexpected value: {TypeName(_json)}, expected: {expected}, in: {_path}");
            }

            public sealed partial class s_JsonObject
            {
                internal readonly JsonObj _json;
                internal readonly string _path;

                internal s_JsonObject(JsonObj json, string path)
                {
                    _json = json;
                    _path = path;
                }

                public static s_JsonObject m_New() => new(new JsonObj(), RootPath);
                public static s_JsonObject m_Default() => m_New();
                public s_JsonObject m_Clone() => new((JsonObj)DeepClone(_json)!, _path);

                public bool m_IsEmpty() => _json.Count == 0;

                public s_JsonValue m_GetOpt(RustStr key) =>
                    new(_json.TryGet(key.ToString(), JsonType.Any, out var value) ? value : null, JoinPath(_path, key.ToString()));

                public s_Result<s_JsonValue, s_JsonError> m_GetReq(RustStr key) =>
                    _json.TryGet(key.ToString(), JsonType.Any, out var value)
                        ? s_Result<s_JsonValue, s_JsonError>.v_Ok.ctor(new(value, JoinPath(_path, key.ToString())))
                        : s_Result<s_JsonValue, s_JsonError>.v_Err.ctor(new($"missing value: {key}, at: {_path}"));

                public crt_SerdeJson.mod_Value.s_Value m_GetOrInsertMut(RustStr key, s_JsonValue value) =>
                    new(_json.GetOrPut(key.ToString(), () => value._json, JsonType.Any));

                public s_Option<crt_SerdeJson.mod_Value.s_Value> m_GetMut(RustStr key) =>
                    _json.TryGet(key.ToString(), JsonType.Any, out var value)
                        ? s_Option<crt_SerdeJson.mod_Value.s_Value>.v_Some.ctor(new(value))
                        : s_Option<crt_SerdeJson.mod_Value.s_Value>.v_None.instance;

                // IntoJsonValue impls
                public void m_Insert(RustStr key, s_JsonValue value) => Put(key, value._json);
                public void m_Insert(RustStr key, s_JsonObject value) => Put(key, value._json);
                public void m_Insert(RustStr key, s_JsonArray value) => Put(key, value._array);
                public void m_Insert(RustStr key, bool value) => Put(key, value);
                public void m_Insert(RustStr key, RustStr value) => Put(key, value.ToString());
                public void m_Insert(RustStr key, s_String value) => Put(key, value.ToString());
                public void m_Insert(RustStr key, s_Option<RustStr> value) => Put(key, value.m_Map(x => x.ToString()).m_UnwrapOr(null!));
                public void m_Insert(RustStr key, Slice<RustStr> value) => Put(key, value.Select(x => (object)x.ToString()).ToList());

                private void Put(RustStr key, object? value) => _json.Put(key.ToString(), value, JsonType.Any);

                public void m_Remove(RustStr key) => _json.SwapRemove(key.ToString(), out _);

                public IEnumerator<s_Result<(T, s_JsonValue), s_JsonError>> m_IntoKeysParsed<T, E, W_E_Display>(Func<s_String, s_Result<T, E>> parser)
                    where W_E_Display : struct, crt_Core.mod_Fmt.t_Display<E>
                {
                    foreach (var (key, value) in _json)
                    {
                        var path = JoinPath(_path, key);
                        yield return parser((s_String)key).Value switch
                        {
                            s_Result<T, E>.v_Ok { f_0: var parsed } => s_Result<(T, s_JsonValue), s_JsonError>.v_Ok.ctor((parsed, new s_JsonValue(value, path))),
                            s_Result<T, E>.v_Err { f_0: var err } => s_Result<(T, s_JsonValue), s_JsonError>.v_Err.ctor(s_JsonError.InvalidValue(FmtHelper.Display<E, W_E_Display>(err), path)),
                            _ => throw new InvalidOperationException(),
                        };
                    }
                }

                public IEnumerator<(s_String, s_JsonValue)> m_IntoIter()
                {
                    foreach (var (key, value) in _json)
                        yield return ((s_String)key, new s_JsonValue(value, JoinPath(_path, key)));
                }

                // FromIterator<(K: Into<String>, V: IntoJsonValue)>
                private static s_JsonObject FromPairs<K, V>(IEnumerator<(K, V)> iterator, Func<K, string> key, Func<V, object?> value)
                {
                    var obj = new JsonObj();
                    while (iterator.MoveNext())
                        obj.Put(key(iterator.Current.Item1), value(iterator.Current.Item2), JsonType.Any);
                    return new s_JsonObject(obj, RootPath);
                }

                internal static s_JsonObject FromIter<K, V, W_K_Into>(IEnumerator<(K, V)> iterator)
                    where W_K_Into : struct, crt_Core.mod_Convert.t_Into<K, s_String> =>
                    FromPairs(iterator, k => default(W_K_Into).m_Into(k).ToString(), v => JsonOf(v));

                // the values of `IntoJsonValue` (a trait of this r2cs_native module, so not a witness)
                internal static object? JsonOf<T>(T value) => value switch
                {
                    s_JsonValue json => json._json,
                    RustStr or s_String => value.ToString(),
                    _ => throw new NotSupportedException($"IntoJsonValue is not implemented for {typeof(T)}"),
                };
            }

            // `impl<K: Into<String>, V: IntoJsonValue> FromIterator<(K, V)> for JsonObject`
            public partial struct Impl_Core_Iter_Traits_Collect_FromIterator_Tuple_K_V_for_JsonObject<P_K, P_V, W_K_Into>
                : crt_Core.mod_Iter.mod_Traits.mod_Collect.t_FromIterator<s_JsonObject, (P_K, P_V)>
                where W_K_Into : struct, crt_Core.mod_Convert.t_Into<P_K, s_String>
            {
                public s_JsonObject m_FromIter(IEnumerator<(P_K, P_V)> iter) => s_JsonObject.FromIter<P_K, P_V, W_K_Into>(iter);
            }

            // `impl<T: IntoJsonValue> FromIterator<T> for JsonArray`
            public partial struct Impl_Core_Iter_Traits_Collect_FromIterator_T_for_JsonArray<P_T>
                : crt_Core.mod_Iter.mod_Traits.mod_Collect.t_FromIterator<s_JsonArray, P_T>
            {
                public s_JsonArray m_FromIter(IEnumerator<P_T> iter) => s_JsonArray.FromIter(iter);
            }

            public sealed partial class s_JsonArray
            {
                internal readonly List<object> _array;
                private readonly string _path;

                internal s_JsonArray(List<object> array, string path)
                {
                    _array = array;
                    _path = path;
                }

                public IEnumerator<s_JsonValue> m_IntoIter()
                {
                    for (var i = 0; i < _array.Count; i++)
                        yield return new s_JsonValue(_array[i], JoinPath(_path, i.ToString()));
                }

                // FromIterator<T: IntoJsonValue>
                private static s_JsonArray FromValues<T>(IEnumerator<T> iterator, Func<T, object?> value)
                {
                    var list = new List<object>();
                    while (iterator.MoveNext())
                        list.Add(value(iterator.Current)!);
                    return new s_JsonArray(list, RootPath);
                }

                internal static s_JsonArray FromIter<T>(IEnumerator<T> iterator) => FromValues(iterator, s_JsonObject.JsonOf);
            }

            public sealed partial class s_JsonError(string message)
            {
                internal static s_JsonError InvalidValue(string description, string at) => new($"invalid value: {description}, in: {at}");

                public override string ToString() => message;
            }
        }
    }
}
