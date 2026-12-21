#nullable enable
using r2CsRuntime;

namespace VrcGetVpm;

public static class HashHelper
{
    /// Implementation of `GetHashCode` for types implementing Rust's `Hash`, with its witness `W`.
    public static int HashCode<T, W>(T value) where W : struct, crt_Core.mod_Hash.t_Hash<T>
    {
        var hasher = crt_Std.mod_Hash.mod_Random.s_DefaultHasher.m_New();
        default(W).m_Hash<crt_Std.mod_Hash.mod_Random.s_DefaultHasher, crt_Std.mod_Hash.mod_Random.Impl_Core_Hash_Hasher_for_DefaultHasher>(value, hasher);
        var result = default(crt_Std.mod_Hash.mod_Random.Impl_Core_Hash_Hasher_for_DefaultHasher).m_Finish(hasher);
        return (int)(result ^ (result >> 32));
    }
}

// Native parts of exstd/excore/src/hash.rs
public static partial class crt_Core
{
    public static partial class mod_Hash
    {
        public static partial class mod_Impls
        {
            public static partial uint m_CharCode(Rune l_c_0) => (uint)l_c_0.Value;
        }
    }
}

// The witnesses of std's impls of `Hash` and `Borrow` that cannot be written in exstd, in the
// modules of the impls in std (see `--dump-impls core::hash::Hash` of the transpiler).

public static partial class crt_Core
{
    public static partial class mod_Num
    {
        public static partial class mod_Nonzero
        {
            // `impl<T: ZeroablePrimitive + Hash> Hash for NonZero<T>`: hashes the value, which only
            // the inner type of u8 has for now
            public struct Impl_Core_Hash_Hash_for_NonZero_T<P_T, A_T_NonZeroInner, W_T_Hash, W_A_T_NonZeroInner_Clone>
                : crt_Core.mod_Hash.t_Hash<s_NonZero<P_T, A_T_NonZeroInner>>
                where W_T_Hash : struct, crt_Core.mod_Hash.t_Hash<P_T>
            {
                public void m_Hash<P_H, W_H_Hasher>(s_NonZero<P_T, A_T_NonZeroInner> self, P_H state)
                    where W_H_Hasher : struct, crt_Core.mod_Hash.t_Hasher<P_H>
                {
                    if (self.inner is not mod_NicheTypes.s_NonZeroU8Inner inner)
                        throw new System.NotSupportedException($"Hash for NonZero<{typeof(P_T)}>");
                    default(W_T_Hash).m_Hash<P_H, W_H_Hasher>((P_T)(object)inner.inner, state);
                }

                public void m_HashSlice<P_H, W_H_Hasher>(Slice<s_NonZero<P_T, A_T_NonZeroInner>> data, P_H state)
                    where W_H_Hasher : struct, crt_Core.mod_Hash.t_Hasher<P_H>
                {
                    foreach (var value in data) m_Hash<P_H, W_H_Hasher>(value, state);
                }
            }
        }
    }
}

public static partial class crt_Alloc
{
    public static partial class mod_Boxed
    {
        // `Box<T>` is `T` in C#
        public struct Impl_Core_Hash_Hash_for_Box_T<P_T, W_T_Hash> : crt_Core.mod_Hash.t_Hash<P_T>
            where W_T_Hash : struct, crt_Core.mod_Hash.t_Hash<P_T>
        {
            public void m_Hash<P_H, W_H_Hasher>(P_T self, P_H state)
                where W_H_Hasher : struct, crt_Core.mod_Hash.t_Hasher<P_H>
                => default(W_T_Hash).m_Hash<P_H, W_H_Hasher>(self, state);

            // the default method: `Box<T>` hashes each element
            public void m_HashSlice<P_H, W_H_Hasher>(Slice<P_T> data, P_H state)
                where W_H_Hasher : struct, crt_Core.mod_Hash.t_Hasher<P_H>
            {
                foreach (var value in data) default(W_T_Hash).m_Hash<P_H, W_H_Hasher>(value, state);
            }
        }

        public struct Impl_Core_Borrow_Borrow_T_for_Box_T<P_T> : crt_Core.mod_Borrow.t_Borrow<P_T, P_T>
        {
            public P_T m_Borrow(P_T self) => self;
        }
    }
}
