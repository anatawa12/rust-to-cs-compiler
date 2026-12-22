#nullable enable
using r2CsRuntime;

namespace VrcGetVpm;

// `Cow<'_, B>` is the C# type of `B` (see `map_std_type` of the transpiler): the witnesses of the
// impls for `Cow` in `alloc::borrow` work on `B`. The type parameters are those of the real impls
// (`B`, the associated type `Owned` of `ToOwned`, and the witnesses).
public static partial class crt_Alloc
{
    public static partial class mod_Borrow
    {
        // `impl<B: ?Sized + ToOwned> Clone for Cow<'_, B>`: the borrowed value is shared
        public struct Impl_Core_Clone_Clone_for_Cow_B<P_B, A_B_Owned, W_B_ToOwned, W_B_Owned_Borrow>
            : crt_Core.mod_Clone.t_Clone<P_B>
        {
            public P_B m_Clone(P_B self) => self;

            public void m_CloneFrom(P_B self, P_B source) =>
                crt_Core.mod_Clone.t_Clone<P_B>.Defaults<Impl_Core_Clone_Clone_for_Cow_B<P_B, A_B_Owned, W_B_ToOwned, W_B_Owned_Borrow>>.m_CloneFrom(self, source);
        }

        // `impl<B: ?Sized + Debug + ToOwned<Owned: Debug>> Debug for Cow<'_, B>`
        public struct Impl_Core_Fmt_Debug_for_Cow_B<P_B, A_B_Owned, W_B_Debug, W_B_ToOwned, W_B_Owned_Debug, W_B_Owned_Borrow>
            : crt_Core.mod_Fmt.t_Debug<P_B>
            where W_B_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_B>
        {
            public crt_Core.mod_Result.s_Result<System.ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(P_B self, crt_Core.mod_Fmt.s_Formatter f) =>
                default(W_B_Debug).m_Fmt(self, f);
        }
    }
}
