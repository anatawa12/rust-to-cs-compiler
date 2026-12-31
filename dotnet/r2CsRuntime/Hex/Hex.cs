#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

// The hand-written part of the hex crate (the rest is transpiled to Generated.cs)
public static partial class crt_Hex
{
    // `decode_to_slice` writes the bytes through `iter_mut()` (`*byte = ..` of a `&mut u8`)
#if R2CS_CS_LISTS
    public static partial void m_DecodeToSlice<P_T, W_T_AsRef_Slice_u8>(P_T l_data_0, IReadOnlyList<byte> l_out_0)
#else
    public static partial void m_DecodeToSlice<P_T, W_T_AsRef_Slice_u8>(P_T l_data_0, Slice<byte> l_out_0)
#endif
#if R2CS_CS_LISTS
        where W_T_AsRef_Slice_u8 : struct, crt_Core.mod_Convert.t_AsRef<P_T, IReadOnlyList<byte>>
#else
        where W_T_AsRef_Slice_u8 : struct, crt_Core.mod_Convert.t_AsRef<P_T, Slice<byte>>
#endif
    {
        var data = default(W_T_AsRef_Slice_u8).m_AsRef(l_data_0);
        if (data.Length % 2 != 0)
            throw new RustError<mod_Error.s_FromHexError>(mod_Error.s_FromHexError.v_OddLength.instance);
        if (data.Length / 2 != l_out_0.Length)
            throw new RustError<mod_Error.s_FromHexError>(mod_Error.s_FromHexError.v_InvalidStringLength.instance);
        for (var i = 0; i < l_out_0.Length; i++)
        {
            var high = m_Val(data[2 * i], (nuint)(2 * i));
            var low = m_Val(data[2 * i + 1], (nuint)(2 * i + 1));
#if R2CS_CS_LISTS
            ((IList<byte>)l_out_0)[i] = (byte)(high << 4 | low);
#else
            l_out_0.Index((nuint)i) = (byte)(high << 4 | low);
#endif
        }
    }
}
