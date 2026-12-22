#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

// url crate: `url::Url` is `System.Uri` (see `ty.rs`).
// The string form is `AbsoluteUri`, which differs from the url crate in a few points:
// unreserved characters escaped in the input (`%7E`) are decoded, IDN hosts are kept in Unicode,
// and `\` is an error instead of `/`.
public static class crt_Url
{
    // `#[derive(Clone)]` of `Url`: immutable in C#
    public struct Impl_Core_Clone_Clone_for_Url : crt_Core.mod_Clone.t_Clone<System.Uri>
    {
        public System.Uri m_Clone(System.Uri self) => self;
        public void m_CloneFrom(System.Uri self, System.Uri source) =>
            crt_Core.mod_Clone.t_Clone<System.Uri>.Defaults<Impl_Core_Clone_Clone_for_Url>.m_CloneFrom(self, source);
    }

    // `impl PartialEq for Url`: compares the serializations
    public struct Impl_Core_Cmp_PartialEq_for_Url : crt_Core.mod_Cmp.t_PartialEq<System.Uri, System.Uri>
    {
        public bool m_Eq(System.Uri self, System.Uri other) => string.Equals(self.AbsoluteUri, other.AbsoluteUri, System.StringComparison.Ordinal);
        public bool m_Ne(System.Uri self, System.Uri other) => !m_Eq(self, other);
    }

    // `Display` of `Url` is its serialization (`System.Uri.ToString()` decodes the escaped characters)
    public struct Impl_Core_Fmt_Display_for_Url : crt_Core.mod_Fmt.t_Display<Uri>
    {
        public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(Uri self, crt_Core.mod_Fmt.s_Formatter f) =>
            DebugHelper.Write(f, self.AbsoluteUri);
    }

    // `Url("...")`-like in the url crate; the quoted serialization here
    public struct Impl_Core_Fmt_Debug_for_Url : crt_Core.mod_Fmt.t_Debug<Uri>
    {
        public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(Uri self, crt_Core.mod_Fmt.s_Formatter f) =>
            DebugHelper.Write(f, DebugHelper.Quote(self.AbsoluteUri, '"'));
    }

    // `impl FromStr for Url`
    public struct Impl_Core_Str_Traits_FromStr_for_Url : crt_Core.mod_Str.mod_Traits.t_FromStr<Uri, mod_Parser.s_ParseError>
    {
        public crt_Core.mod_Result.s_Result<Uri, mod_Parser.s_ParseError> m_FromStr(RustStr l_s_0) => Parse(l_s_0.ToString());
    }

    // `impl Serialize for Url` (url's serde feature): the string of the url
    public struct Impl_SerdeCore_Ser_Serialize_for_Url : crt_SerdeCore.mod_Ser.t_Serialize<Uri>
    {
        public crt_Core.mod_Result.s_Result<P_S_Ok, P_S_Error> m_Serialize<P_S, P_S_Ok, P_S_Error, P_S_SerializeSeq, P_S_SerializeTuple, P_S_SerializeTupleStruct, P_S_SerializeTupleVariant, P_S_SerializeMap, P_S_SerializeStruct, P_S_SerializeStructVariant, W_S_Serializer, W_S_Error_Error_1, W_S_Error_Error_2, W_S_Error_Debug, W_S_Error_Display, W_S_SerializeSeq_SerializeSeq, W_S_SerializeTuple_SerializeTuple, W_S_SerializeTupleStruct_SerializeTupleStruct, W_S_SerializeTupleVariant_SerializeTupleVariant, W_S_SerializeMap_SerializeMap, W_S_SerializeStruct_SerializeStruct, W_S_SerializeStructVariant_SerializeStructVariant>(Uri self, P_S l_serializer_0)
            where W_S_Serializer : struct, crt_SerdeCore.mod_Ser.t_Serializer<P_S, P_S_Ok, P_S_Error, P_S_SerializeSeq, P_S_SerializeTuple, P_S_SerializeTupleStruct, P_S_SerializeTupleVariant, P_S_SerializeMap, P_S_SerializeStruct, P_S_SerializeStructVariant>
            where W_S_Error_Error_1 : struct, crt_SerdeCore.mod_Ser.t_Error<P_S_Error>
            where W_S_Error_Error_2 : struct, crt_Core.mod_Error.t_Error<P_S_Error>
            where W_S_Error_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_S_Error>
            where W_S_Error_Display : struct, crt_Core.mod_Fmt.t_Display<P_S_Error>
            where W_S_SerializeSeq_SerializeSeq : struct, crt_SerdeCore.mod_Ser.t_SerializeSeq<P_S_SerializeSeq, P_S_Ok, P_S_Error>
            where W_S_SerializeTuple_SerializeTuple : struct, crt_SerdeCore.mod_Ser.t_SerializeTuple<P_S_SerializeTuple, P_S_Ok, P_S_Error>
            where W_S_SerializeTupleStruct_SerializeTupleStruct : struct, crt_SerdeCore.mod_Ser.t_SerializeTupleStruct<P_S_SerializeTupleStruct, P_S_Ok, P_S_Error>
            where W_S_SerializeTupleVariant_SerializeTupleVariant : struct, crt_SerdeCore.mod_Ser.t_SerializeTupleVariant<P_S_SerializeTupleVariant, P_S_Ok, P_S_Error>
            where W_S_SerializeMap_SerializeMap : struct, crt_SerdeCore.mod_Ser.t_SerializeMap<P_S_SerializeMap, P_S_Ok, P_S_Error>
            where W_S_SerializeStruct_SerializeStruct : struct, crt_SerdeCore.mod_Ser.t_SerializeStruct<P_S_SerializeStruct, P_S_Ok, P_S_Error>
            where W_S_SerializeStructVariant_SerializeStructVariant : struct, crt_SerdeCore.mod_Ser.t_SerializeStructVariant<P_S_SerializeStructVariant, P_S_Ok, P_S_Error> =>
            default(W_S_Serializer).m_SerializeStr(l_serializer_0, self.m_AsStr());
    }

    // `impl Deserialize for Url` (url's serde feature): a string, parsed. url deserializes a str with
    // a visitor; this takes a String, which the deserializers vrc-get-vpm uses give for a str too
    public struct Impl_SerdeCore_De_Deserialize_for_Url : crt_SerdeCore.mod_De.t_Deserialize<Uri>
    {
        public crt_Core.mod_Result.s_Result<Uri, P_D_Error> m_Deserialize<P_D, P_D_Error, W_D_Deserializer_D, W_D_Error_Error_1, W_D_Error_Error_2, W_D_Error_Debug, W_D_Error_Display>(P_D l_deserializer_0)
            where W_D_Deserializer_D : struct, crt_SerdeCore.mod_De.t_Deserializer<P_D, P_D_Error>
            where W_D_Error_Error_1 : struct, crt_SerdeCore.mod_De.t_Error<P_D_Error>
            where W_D_Error_Error_2 : struct, crt_Core.mod_Error.t_Error<P_D_Error>
            where W_D_Error_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_D_Error>
            where W_D_Error_Display : struct, crt_Core.mod_Fmt.t_Display<P_D_Error>
        {
            var str = default(crt_SerdeCore.mod_De.mod_Impls.Impl_SerdeCore_De_Deserialize_for_String)
                .m_Deserialize<P_D, P_D_Error, W_D_Deserializer_D, W_D_Error_Error_1, W_D_Error_Error_2, W_D_Error_Debug, W_D_Error_Display>(l_deserializer_0);
            switch (str)
            {
                case crt_Core.mod_Result.s_Result<crt_Alloc.mod_String.s_String, P_D_Error>.v_Err { f_0: var error }:
                    return crt_Core.mod_Result.s_Result<Uri, P_D_Error>.v_Err.ctor(error);
                case crt_Core.mod_Result.s_Result<crt_Alloc.mod_String.s_String, P_D_Error>.v_Ok { f_0: var s }:
                    switch (Parse(s.ToString()))
                    {
                        case crt_Core.mod_Result.s_Result<Uri, mod_Parser.s_ParseError>.v_Ok { f_0: var url }:
                            return crt_Core.mod_Result.s_Result<Uri, P_D_Error>.v_Ok.ctor(url);
                        case crt_Core.mod_Result.s_Result<Uri, mod_Parser.s_ParseError>.v_Err { f_0: var parseError }:
                            // url's message: `Error::invalid_value(Unexpected::Str(s), &"{err}: {s:?}")`
                            var message = (crt_Alloc.mod_String.s_String)
                                $"invalid value: string {DebugHelper.Quote(s.ToString(), '"')}, expected {parseError}: {DebugHelper.Quote(s.ToString(), '"')}";
                            return crt_Core.mod_Result.s_Result<Uri, P_D_Error>.v_Err.ctor(
                                default(W_D_Error_Error_1).m_Custom<crt_Alloc.mod_String.s_String, crt_Alloc.mod_String.Impl_Core_Fmt_Display_for_String>(message));
                    }
                    break;
            }
            throw new InvalidOperationException("unreachable");
        }

        public crt_Core.mod_Result.s_Result<ValueTuple, P_D_Error> m_DeserializeInPlace<P_D, P_D_Error, W_D_Deserializer_D, W_D_Error_Error_1, W_D_Error_Error_2, W_D_Error_Debug, W_D_Error_Display>(P_D l_deserializer_0, Uri l_place_0)
            where W_D_Deserializer_D : struct, crt_SerdeCore.mod_De.t_Deserializer<P_D, P_D_Error>
            where W_D_Error_Error_1 : struct, crt_SerdeCore.mod_De.t_Error<P_D_Error>
            where W_D_Error_Error_2 : struct, crt_Core.mod_Error.t_Error<P_D_Error>
            where W_D_Error_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_D_Error>
            where W_D_Error_Display : struct, crt_Core.mod_Fmt.t_Display<P_D_Error> =>
            crt_SerdeCore.mod_De.t_Deserialize<Uri>.Defaults<Impl_SerdeCore_De_Deserialize_for_Url>
                .m_DeserializeInPlace<P_D, P_D_Error, W_D_Deserializer_D, W_D_Error_Error_1, W_D_Error_Error_2, W_D_Error_Debug, W_D_Error_Display>(l_deserializer_0, l_place_0);
    }

    // `url::ParseError` is defined in `url::parser` and re-exported at the crate root
    public static class mod_Parser
    {
        public sealed class s_ParseError
        {
            private readonly string _message;
            internal s_ParseError(string message) => _message = message;

            public override string ToString() => _message;
        }

        public struct Impl_Core_Fmt_Display_for_ParseError : crt_Core.mod_Fmt.t_Display<s_ParseError>
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_ParseError self, crt_Core.mod_Fmt.s_Formatter f) =>
                DebugHelper.Write(f, self.ToString());
        }

        public struct Impl_Core_Fmt_Debug_for_ParseError : crt_Core.mod_Fmt.t_Debug<s_ParseError>
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_ParseError self, crt_Core.mod_Fmt.s_Formatter f) =>
                DebugHelper.Write(f, self.ToString());
        }

        public struct Impl_Core_Error_Error_for_ParseError : crt_Core.mod_Error.t_Error<s_ParseError>
        {
            public crt_Core.mod_Option.s_Option<crt_Core.mod_Error.d_Error> m_Source(s_ParseError self) =>
                crt_Core.mod_Option.s_Option<crt_Core.mod_Error.d_Error>.v_None.instance;
                public RustStr m_Description(s_ParseError self) => r2CsRuntime.Helpers.Str("description() is deprecated; use Display");
                public crt_Core.mod_Option.s_Option<crt_Core.mod_Error.d_Error> m_Cause(s_ParseError self) => m_Source(self);
        }
    }

    internal static crt_Core.mod_Result.s_Result<Uri, mod_Parser.s_ParseError> Parse(string input)
    {
        // `Uri` takes a path without scheme (`/a`, `C:\a`) as a file path; the url crate does not
        if (!HasScheme(input) || !Uri.TryCreate(input, UriKind.Absolute, out var uri))
            return crt_Core.mod_Result.s_Result<Uri, mod_Parser.s_ParseError>.v_Err.ctor(new mod_Parser.s_ParseError("invalid URL"));
        return crt_Core.mod_Result.s_Result<Uri, mod_Parser.s_ParseError>.v_Ok.ctor(uri);
    }

    // scheme = ALPHA *( ALPHA / DIGIT / "+" / "-" / "." ) ":", and not a drive letter
    private static bool HasScheme(string input)
    {
        var colon = input.IndexOf(':');
        if (colon < 2 || !IsAsciiLetter(input[0])) return false;
        for (var i = 1; i < colon; i++)
        {
            var c = input[i];
            if (!(IsAsciiLetter(c) || c is >= '0' and <= '9' or '+' or '-' or '.')) return false;
        }
        return true;
    }

    private static bool IsAsciiLetter(char c) => c is >= 'a' and <= 'z' or >= 'A' and <= 'Z';
}

public static class UrlExt
{
    extension(Uri self)
    {
        public static crt_Core.mod_Result.s_Result<Uri, crt_Url.mod_Parser.s_ParseError> m_Parse(RustStr input) =>
            crt_Url.Parse(input.ToString());

        public RustStr m_AsStr() => ((crt_Alloc.mod_String.s_String)self.AbsoluteUri).m_AsStr();
        public crt_Alloc.mod_String.s_String m_ToString() => (crt_Alloc.mod_String.s_String)self.AbsoluteUri;
        public RustStr m_Scheme() => ((crt_Alloc.mod_String.s_String)self.Scheme).m_AsStr();
        public Uri m_Clone() => self;
    }
}
