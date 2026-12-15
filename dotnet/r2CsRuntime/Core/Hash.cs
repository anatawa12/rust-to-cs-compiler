#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

/// `Hash` for builtin types, same as core's impls.
/// The transpiler does not emit impls for builtin types, so they are written here
/// instead of `exstd/excore/src/hash.rs`.
public static class BuiltinHashExt
{
    public static void m_Hash(this bool self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteU8(self ? (byte)1 : (byte)0);
    public static void m_Hash(this byte self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteU8(self);
    public static void m_Hash(this ushort self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteU16(self);
    public static void m_Hash(this uint self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteU32(self);
    public static void m_Hash(this ulong self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteU64(self);
    public static void m_Hash(this nuint self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteUsize(self);
    public static void m_Hash(this sbyte self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteI8(self);
    public static void m_Hash(this short self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteI16(self);
    public static void m_Hash(this int self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteI32(self);
    public static void m_Hash(this long self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteI64(self);
    public static void m_Hash(this nint self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteIsize(self);
    public static void m_Hash(this Rune self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteU32((uint)self.Value);
    public static void m_Hash(this RustStr self, crt_Core.mod_Hash.t_Hasher state) => state.m_WriteStr(self);
    public static void m_Hash(this ValueTuple self, crt_Core.mod_Hash.t_Hasher state) { }
}

public static class HashHelper
{
    /// Implementation of `GetHashCode` for types implementing Rust's `Hash`.
    public static int HashCode(crt_Core.mod_Hash.t_Hash hash)
    {
        var hasher = crt_Std.mod_Hash.s_DefaultHasher.m_New();
        hash.m_Hash(hasher);
        var result = hasher.m_Finish();
        return (int)(result ^ (result >> 32));
    }
}
