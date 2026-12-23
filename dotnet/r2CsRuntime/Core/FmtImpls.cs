#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

using FmtResult = crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error>;
using Formatter = crt_Core.mod_Fmt.s_Formatter;

// The witnesses of `Display` / `Debug` that cannot be written in exstd: `Box`, `Arguments`,
// `NonZero`. Those of the primitives are in excore's fmt (with `Core/Fmt.cs`).
public static partial class crt_Core
{
    public static partial class mod_Fmt
    {
        // `Arguments` is the formatted `String` in C#
        public struct Impl_Core_Fmt_Display_for_Arguments : t_Display<crt_Alloc.mod_String.s_String>
        {
            public FmtResult m_Fmt(crt_Alloc.mod_String.s_String self, Formatter f) => f.m_WriteStr(self.m_AsStr());
        }

        public struct Impl_Core_Fmt_Debug_for_Arguments : t_Debug<crt_Alloc.mod_String.s_String>
        {
            public FmtResult m_Fmt(crt_Alloc.mod_String.s_String self, Formatter f) => f.m_WriteStr(self.m_AsStr());
        }
    }

    public static partial class mod_Num
    {
        public static partial class mod_Nonzero
        {
            public struct Impl_Core_Fmt_Debug_for_NonZero_T<P_T, A_T_NonZeroInner, W_T_Debug, W_A_T_NonZeroInner_Clone>
                : mod_Fmt.t_Debug<s_NonZero<P_T, A_T_NonZeroInner>>
                where W_T_Debug : struct, mod_Fmt.t_Debug<P_T>
            {
                public FmtResult m_Fmt(s_NonZero<P_T, A_T_NonZeroInner> self, Formatter f) =>
                    self.inner is mod_NicheTypes.s_NonZeroU8Inner inner
                        ? default(mod_Fmt.mod_Num.Impl_Core_Fmt_Debug_for_u8).m_Fmt(inner.inner, f)
                        : throw new NotSupportedException($"Debug for NonZero<{typeof(P_T)}>");
            }

            public struct Impl_Core_Fmt_Display_for_NonZero_T<P_T, A_T_NonZeroInner, W_T_Display, W_A_T_NonZeroInner_Clone>
                : mod_Fmt.t_Display<s_NonZero<P_T, A_T_NonZeroInner>>
                where W_T_Display : struct, mod_Fmt.t_Display<P_T>
            {
                public FmtResult m_Fmt(s_NonZero<P_T, A_T_NonZeroInner> self, Formatter f) =>
                    self.inner is mod_NicheTypes.s_NonZeroU8Inner inner
                        ? default(mod_Fmt.mod_Num.mod_Imp.Impl_Core_Fmt_Display_for_u8).m_Fmt(inner.inner, f)
                        : throw new NotSupportedException($"Display for NonZero<{typeof(P_T)}>");
            }
        }
    }
}

public static partial class crt_Alloc
{
    public static partial class mod_Boxed
    {
        // `Box<T>` is `T` in C#
        public struct Impl_Core_Fmt_Debug_for_Box_T<P_T, W_T_Debug> : crt_Core.mod_Fmt.t_Debug<P_T>
            where W_T_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_T>
        {
            public FmtResult m_Fmt(P_T self, Formatter f) => default(W_T_Debug).m_Fmt(self, f);
        }

        public struct Impl_Core_Fmt_Display_for_Box_T<P_T, W_T_Display> : crt_Core.mod_Fmt.t_Display<P_T>
            where W_T_Display : struct, crt_Core.mod_Fmt.t_Display<P_T>
        {
            public FmtResult m_Fmt(P_T self, Formatter f) => default(W_T_Display).m_Fmt(self, f);
        }

        // `impl<T: Error> Error for Box<T>`
        public struct Impl_Core_Error_Error_for_Box_T<P_T, W_T_Error> : crt_Core.mod_Error.t_Error<P_T>
            where W_T_Error : struct, crt_Core.mod_Error.t_Error<P_T>, crt_Core.mod_Fmt.t_Debug<P_T>, crt_Core.mod_Fmt.t_Display<P_T>
        {
            public crt_Core.mod_Option.s_Option<crt_Core.mod_Error.d_Error> m_Source(P_T self) => default(W_T_Error).m_Source(self);
            public RustStr m_Description(P_T self) => default(W_T_Error).m_Description(self);
            public crt_Core.mod_Option.s_Option<crt_Core.mod_Error.d_Error> m_Cause(P_T self) => default(W_T_Error).m_Cause(self);
        }
    }
}
