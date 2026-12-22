#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

// The hand-written part of the hex crate (the rest is transpiled to Generated.cs)
public static partial class crt_Hex
{
    // `decode_to_slice` writes the bytes through `iter_mut()` (`*byte = ..` of a `&mut u8`)
    public static partial crt_Core.mod_Result.s_Result<ValueTuple, mod_Error.s_FromHexError> m_DecodeToSlice<P_T, W_T_AsRef_Slice_u8>(P_T l_data_0, Slice<byte> l_out_0)
        where W_T_AsRef_Slice_u8 : struct, crt_Core.mod_Convert.t_AsRef<P_T, Slice<byte>>
    {
        var data = default(W_T_AsRef_Slice_u8).m_AsRef(l_data_0);
        if (data.Length % 2 != 0)
            return crt_Core.mod_Result.s_Result<ValueTuple, mod_Error.s_FromHexError>.v_Err.ctor(mod_Error.s_FromHexError.v_OddLength.instance);
        if (data.Length / 2 != l_out_0.Length)
            return crt_Core.mod_Result.s_Result<ValueTuple, mod_Error.s_FromHexError>.v_Err.ctor(mod_Error.s_FromHexError.v_InvalidStringLength.instance);
        for (var i = 0; i < l_out_0.Length; i++)
        {
            byte high, low;
            switch (m_Val(data[2 * i], (nuint)(2 * i)))
            {
                case crt_Core.mod_Result.s_Result<byte, mod_Error.s_FromHexError>.v_Ok { f_0: var value }: high = value; break;
                case crt_Core.mod_Result.s_Result<byte, mod_Error.s_FromHexError>.v_Err { f_0: var error }:
                    return crt_Core.mod_Result.s_Result<ValueTuple, mod_Error.s_FromHexError>.v_Err.ctor(error);
                default: throw new InvalidOperationException();
            }
            switch (m_Val(data[2 * i + 1], (nuint)(2 * i + 1)))
            {
                case crt_Core.mod_Result.s_Result<byte, mod_Error.s_FromHexError>.v_Ok { f_0: var value }: low = value; break;
                case crt_Core.mod_Result.s_Result<byte, mod_Error.s_FromHexError>.v_Err { f_0: var error }:
                    return crt_Core.mod_Result.s_Result<ValueTuple, mod_Error.s_FromHexError>.v_Err.ctor(error);
                default: throw new InvalidOperationException();
            }
            l_out_0.Index((nuint)i) = (byte)(high << 4 | low);
        }
        return crt_Core.mod_Result.s_Result<ValueTuple, mod_Error.s_FromHexError>.v_Ok.ctor(default);
    }
}
