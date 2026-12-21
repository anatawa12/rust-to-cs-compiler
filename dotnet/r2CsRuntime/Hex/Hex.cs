#nullable enable
using System;
using r2CsRuntime;
using static r2CsRuntime.Helpers;

namespace VrcGetVpm;

// hex crate
public static class crt_Hex
{
    public struct Impl_Core_Fmt_Display_for_FromHexError : crt_Core.mod_Fmt.t_Display<s_FromHexError>
    {
        public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_FromHexError self, crt_Core.mod_Fmt.s_Formatter f) =>
            DebugHelper.Write(f, self.ToString());
    }

    public sealed class s_FromHexError
    {
        private readonly string _message;
        private s_FromHexError(string message) => _message = message;

        public static s_FromHexError InvalidHexCharacter(char c, int index) =>
            new($"Invalid character {c} at position {index}");
        public static readonly s_FromHexError OddLength = new("Odd number of digits");
        public static readonly s_FromHexError InvalidStringLength = new("Invalid string length");

        public override string ToString() => _message;
    }

    // decodes exactly `length` bytes, like `<[u8; N] as FromHex>::from_hex`
    internal static crt_Core.mod_Result.s_Result<byte[], s_FromHexError> Decode(Slice<byte> hex, nuint? length)
    {
        if (hex.Length % 2 != 0)
            return crt_Core.mod_Result.s_Result<byte[], s_FromHexError>.v_Err.ctor(s_FromHexError.OddLength);
        if (length is { } n && (nuint)hex.Length != n * 2)
            return crt_Core.mod_Result.s_Result<byte[], s_FromHexError>.v_Err.ctor(s_FromHexError.InvalidStringLength);

        var result = new byte[hex.Length / 2];
        for (var i = 0; i < hex.Length; i++)
        {
            var value = Digit(hex.At(i));
            if (value < 0)
                return crt_Core.mod_Result.s_Result<byte[], s_FromHexError>.v_Err.ctor(
                    s_FromHexError.InvalidHexCharacter((char)hex.At(i), i));
            result[i / 2] |= (byte)(i % 2 == 0 ? value << 4 : value);
        }
        return crt_Core.mod_Result.s_Result<byte[], s_FromHexError>.v_Ok.ctor(result);
    }

    // hex::encode: lower case
    public static crt_Alloc.mod_String.s_String m_Encode(Slice<byte> data)
    {
        var builder = new System.Text.StringBuilder(data.Length * 2);
        foreach (var b in data) builder.Append(b.ToString("x2"));
        return (crt_Alloc.mod_String.s_String)builder.ToString();
    }

    private static int Digit(byte c) => c switch
    {
        >= (byte)'0' and <= (byte)'9' => c - '0',
        >= (byte)'a' and <= (byte)'f' => c - 'a' + 10,
        >= (byte)'A' and <= (byte)'F' => c - 'A' + 10,
        _ => -1,
    };
}

public static class HexArrayExt
{
    // `impl<const N: usize> FromHex for [u8; N]`
    public static crt_Core.mod_Result.s_Result<byte[], crt_Hex.s_FromHexError> m_FromHex<T, W_T_AsRef>(this ArrayType<byte> self, T hex)
        where W_T_AsRef : struct, crt_Core.mod_Convert.t_AsRef<T, Slice<byte>> =>
        crt_Hex.Decode(default(W_T_AsRef).m_AsRef(hex), self.Length);
}
