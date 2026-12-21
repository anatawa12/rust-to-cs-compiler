using Anatawa12.SimpleJson;
using r2CsRuntime;

namespace VrcGetVpm;

// The part of serde_json that vrc-get-vpm uses outside its (hand-written) utils::json module.
// Values are SimpleJson values (null | bool | double | string | List<object> | JsonObj), shared by reference
// with the JSON tree they come from, so `&mut Value` / `&mut Map` edits are visible in that tree.
public static class crt_SerdeJson
{
    public static class mod_Map
    {
        // serde_json::Map<String, Value> with preserve_order
        public sealed class s_Map<K, V>
        {
            internal readonly JsonObj Json;

            internal s_Map(JsonObj json) => Json = json;

            public crt_Core.mod_Option.s_Option<mod_Value.s_Value> m_Insert(crt_Alloc.mod_String.s_String key, mod_Value.s_Value value)
            {
                var name = key.ToString();
                var old = Json.TryGet(name, JsonType.Any, out var oldValue)
                    ? crt_Core.mod_Option.s_Option<mod_Value.s_Value>.v_Some.ctor(new mod_Value.s_Value(oldValue))
                    : crt_Core.mod_Option.s_Option<mod_Value.s_Value>.v_None.instance;
                Json.Put(name, value.Json, JsonType.Any);
                return old;
            }

            public crt_Core.mod_Option.s_Option<mod_Value.s_Value> m_Remove(RustStr key) =>
                Json.SwapRemove(key.ToString(), out var value)
                    ? crt_Core.mod_Option.s_Option<mod_Value.s_Value>.v_Some.ctor(new mod_Value.s_Value(value))
                    : crt_Core.mod_Option.s_Option<mod_Value.s_Value>.v_None.instance;

            // `fn remove<Q>(&mut self, key: &Q) where String: Borrow<Q>, Q: ?Sized + Ord + Eq + Hash`
            public crt_Core.mod_Option.s_Option<mod_Value.s_Value> m_Remove<P_Q, W_String_Borrow_Q, W_Q_Ord, W_Q_Eq, W_Q_PartialEq, W_Q_PartialOrd, W_Q_Hash>(P_Q key) =>
                key is RustStr str ? m_Remove(str) : throw new NotSupportedException($"Borrow<{typeof(P_Q)}> of String");
        }
    }

    public static class mod_Value
    {
        // serde_json::Value. Not a union wrapper: only constructors and accessors are needed.
        public sealed class s_Value
        {
            internal readonly object? Json;

            internal s_Value(object? json) => Json = json;

            public static class v_String
            {
                public static s_Value ctor(crt_Alloc.mod_String.s_String f_0) => new(f_0.ToString());
            }

            public crt_Core.mod_Option.s_Option<mod_Map.s_Map<crt_Alloc.mod_String.s_String, s_Value>> m_AsObjectMut() =>
                Json is JsonObj obj
                    ? crt_Core.mod_Option.s_Option<mod_Map.s_Map<crt_Alloc.mod_String.s_String, s_Value>>.v_Some.ctor(new(obj))
                    : crt_Core.mod_Option.s_Option<mod_Map.s_Map<crt_Alloc.mod_String.s_String, s_Value>>.v_None.instance;
        }
    }

    public static class mod_Error
    {
        // serde_json::Error. vrc-get-vpm only converts it to io::Error.
        public sealed class s_Error(string message)
        {
            public override string ToString() => message;
        }

        public struct Impl_Core_Fmt_Display_for_Error : crt_Core.mod_Fmt.t_Display<s_Error>
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_Error self, crt_Core.mod_Fmt.s_Formatter f) =>
                DebugHelper.Write(f, self.ToString());
        }

        // `impl From<Error> for io::Error`
        public struct Impl_Core_Convert_From_Error_for_Error : crt_Core.mod_Convert.t_From<crt_Core.mod_Io.mod_Error.s_Error, s_Error>
        {
            public crt_Core.mod_Io.mod_Error.s_Error m_From(s_Error value) =>
                crt_Core.mod_Io.mod_Error.s_Error.New(crt_Core.mod_Io.mod_Error.s_ErrorKind.v_InvalidData.instance, value.ToString());
        }
    }
}
