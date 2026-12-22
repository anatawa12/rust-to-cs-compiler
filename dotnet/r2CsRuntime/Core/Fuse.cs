#nullable enable
using r2CsRuntime;

namespace VrcGetVpm;

// `core::iter::Fuse<I>` is the C# type of `I` (`m_Fuse` returns an enumerator that stops at its
// end), so the witnesses of its derived impls are those of `I`.

public static partial class crt_Core
{
    public static partial class mod_Iter
    {
        public static partial class mod_Adapters
        {
            public static partial class mod_Fuse
            {
                // `#[derive(Clone)]`
                public struct Impl_Core_Clone_Clone_for_Fuse_I<P_I, W_I_Clone> : crt_Core.mod_Clone.t_Clone<P_I>
                    where W_I_Clone : struct, crt_Core.mod_Clone.t_Clone<P_I>
                {
                    public P_I m_Clone(P_I self) => default(W_I_Clone).m_Clone(self);
                    public void m_CloneFrom(P_I self, P_I source) => default(W_I_Clone).m_CloneFrom(self, source);
                }

                // `#[derive(Debug)]`: of the iterator, not `Fuse { iter: Some(..) }`
                public struct Impl_Core_Fmt_Debug_for_Fuse_I<P_I, W_I_Debug> : crt_Core.mod_Fmt.t_Debug<P_I>
                    where W_I_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_I>
                {
                    public crt_Core.mod_Result.s_Result<global::System.ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(P_I self, crt_Core.mod_Fmt.s_Formatter f) =>
                        default(W_I_Debug).m_Fmt(self, f);
                }
            }
        }
    }
}
