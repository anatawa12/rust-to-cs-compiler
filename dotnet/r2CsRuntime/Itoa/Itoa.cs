#nullable enable
using System.Globalization;
using System.Text;
using r2CsRuntime;

namespace VrcGetVpm;

// The itoa crate (formats integers; serde_path_to_error uses it), hand-written: it has unsafe code
// and `MaybeUninit`. `Buffer::format` is the C# `ToString` of the integer.

public static partial class crt_Itoa
{
    public partial class s_Buffer
    {
        public static s_Buffer m_New() => new s_Buffer();

        public RustStr m_Format<P_I, A_I_Buffer, W_I_Integer>(P_I i)
            where W_I_Integer : struct, t_Integer<P_I>, mod_Private.t_Sealed<P_I, A_I_Buffer> =>
            new RustStr(Encoding.UTF8.GetBytes(string.Format(CultureInfo.InvariantCulture, "{0}", i)));
    }

    public partial interface t_Integer<P_Self> { }

    // the bundle of `Integer: Sealed` (see witness.rs)
    public struct w_Integer<P_Self, A_Buffer, W_Self_Integer, W_Self_Sealed> : t_Integer<P_Self>, mod_Private.t_Sealed<P_Self, A_Buffer> { }

    public static partial class mod_Private
    {
        public partial interface t_Sealed<P_Self, A_Buffer> { }
    }

    // the impls for the integers (none for `usize` / `isize`: they are of the pointer width)
    public struct Impl_Itoa_Integer_for_i8 : t_Integer<sbyte> { }
    public struct Impl_Itoa_Private_Sealed_for_i8 : mod_Private.t_Sealed<sbyte, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_u8 : t_Integer<byte> { }
    public struct Impl_Itoa_Private_Sealed_for_u8 : mod_Private.t_Sealed<byte, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_i16 : t_Integer<short> { }
    public struct Impl_Itoa_Private_Sealed_for_i16 : mod_Private.t_Sealed<short, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_u16 : t_Integer<ushort> { }
    public struct Impl_Itoa_Private_Sealed_for_u16 : mod_Private.t_Sealed<ushort, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_i32 : t_Integer<int> { }
    public struct Impl_Itoa_Private_Sealed_for_i32 : mod_Private.t_Sealed<int, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_u32 : t_Integer<uint> { }
    public struct Impl_Itoa_Private_Sealed_for_u32 : mod_Private.t_Sealed<uint, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_i64 : t_Integer<long> { }
    public struct Impl_Itoa_Private_Sealed_for_i64 : mod_Private.t_Sealed<long, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_u64 : t_Integer<ulong> { }
    public struct Impl_Itoa_Private_Sealed_for_u64 : mod_Private.t_Sealed<ulong, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_i128 : t_Integer<r2CsRuntime.I128> { }
    public struct Impl_Itoa_Private_Sealed_for_i128 : mod_Private.t_Sealed<r2CsRuntime.I128, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
    public struct Impl_Itoa_Integer_for_u128 : t_Integer<r2CsRuntime.U128> { }
    public struct Impl_Itoa_Private_Sealed_for_u128 : mod_Private.t_Sealed<r2CsRuntime.U128, crt_Core.mod_Mem.mod_MaybeUninit.s_MaybeUninit<byte>[]> { }
}
