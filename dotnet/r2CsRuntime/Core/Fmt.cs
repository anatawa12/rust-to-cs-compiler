#nullable enable
using System;
using System.Globalization;
using System.Text;
using VrcGetVpm;

namespace r2CsRuntime
{
    using FmtResult = crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error>;
    using Formatter = crt_Core.mod_Fmt.s_Formatter;

    /// Formatting by the `Display` / `Debug` witnesses, for the holes of format strings
    /// (`{x}` is `FmtHelper.Display<T, W>(x)`) and for the hand-written C# code.
    public static class FmtHelper
    {
        public static string Display<T, W>(T value) where W : struct, crt_Core.mod_Fmt.t_Display<T> =>
            // not `ToString()` of the `String`, which is this function (`emit_cmp_operators`)
            DisplayString<T, W>(value).m_AsStr().ToString();

        public static string Debug<T, W>(T value) where W : struct, crt_Core.mod_Fmt.t_Debug<T> =>
            DebugString<T, W>(value).m_AsStr().ToString();

        /// `value.to_string()`.
        public static crt_Alloc.mod_String.s_String DisplayString<T, W>(T value) where W : struct, crt_Core.mod_Fmt.t_Display<T> =>
            FormatterToString(f => default(W).m_Fmt(value, f));

        /// `format!("{:?}", value)`.
        public static crt_Alloc.mod_String.s_String DebugString<T, W>(T value) where W : struct, crt_Core.mod_Fmt.t_Debug<T> =>
            FormatterToString(f => default(W).m_Fmt(value, f));

        /// The string written by `fmt` to a formatter. A failing `fmt` is a bug, as in Rust's `to_string`.
        public static crt_Alloc.mod_String.s_String FormatterToString(Func<Formatter, FmtResult> fmt)
        {
            var builder = crt_Alloc.mod_String.s_String.m_New();
            var result = fmt(crt_Core.mod_Fmt.s_Formatter.m_New(
                new crt_Core.mod_Fmt.d_Write.Of<crt_Alloc.mod_String.s_String, crt_Alloc.mod_String.Impl_Core_Fmt_Write_for_String>(builder)));
            if (!result.m_IsOk()) throw new PanicException("a Display implementation returned an error unexpectedly");
            return builder;
        }
    }
}

namespace VrcGetVpm
{
    using FmtResult = crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error>;
    using Formatter = crt_Core.mod_Fmt.s_Formatter;

    // the native functions of excore's fmt (the impls of the primitives)
    public static partial class crt_Core
    {
        public static partial class mod_Result
        {
            public static partial P_R m_UnwrapFailed<P_R>(RustStr l__msg_0, mod_Fmt.d_Debug l__error_0) =>
                throw new r2CsRuntime.PanicException($"{l__msg_0}: {r2CsRuntime.FmtHelper.Debug<mod_Fmt.d_Debug, mod_Fmt.Impl_Debug_for_Dyn_Debug>(l__error_0)}");
        }

        public static partial class mod_Fmt
        {
            public partial interface t_Write<P_Self>
            {
                public static partial class Defaults<W_Self_Write>
                {
                    public static partial FmtResult m_WriteChar(P_Self self, Rune l_c_0) =>
                        default(W_Self_Write).m_WriteStr(self, l_c_0.EncodeUtf8());

                    // `Arguments` is the formatted `String`
                    public static partial FmtResult m_WriteFmt(P_Self self, crt_Alloc.mod_String.s_String l_args_0) =>
                        default(W_Self_Write).m_WriteStr(self, l_args_0.m_AsStr());
                }
            }

            public static partial FmtResult m_DisplayChar(Rune l__value_0, Formatter l__f_0) =>
                l__f_0.m_WriteChar(l__value_0);

            public static partial FmtResult m_DebugChar(Rune l__value_0, Formatter l__f_0) =>
                DebugHelper.Write(l__f_0, DebugHelper.Quote(char.ConvertFromUtf32(l__value_0.Value), '\''));

            public static partial FmtResult m_DebugStr(RustStr l__value_0, Formatter l__f_0) =>
                DebugHelper.Write(l__f_0, DebugHelper.Quote(l__value_0.ToString(), '"'));

            public static partial class mod_Num
            {
                public static partial FmtResult m_DisplayI128(r2CsRuntime.I128 l__value_0, Formatter l__f_0) =>
                    DebugHelper.Write(l__f_0, l__value_0.ToString());

                public static partial FmtResult m_DisplayU128(r2CsRuntime.U128 l__value_0, Formatter l__f_0) =>
                    DebugHelper.Write(l__f_0, l__value_0.ToString());

                public static partial class mod_Imp
                {
                    public static partial FmtResult m_DisplaySigned(long l__value_0, Formatter l__f_0) =>
                        DebugHelper.Write(l__f_0, l__value_0.ToString(CultureInfo.InvariantCulture));

                    public static partial FmtResult m_DisplayUnsigned(ulong l__value_0, Formatter l__f_0) =>
                        DebugHelper.Write(l__f_0, l__value_0.ToString(CultureInfo.InvariantCulture));
                }
            }

            public static partial class mod_Float
            {
                public static partial FmtResult m_DisplayF32(float l__value_0, Formatter l__f_0) =>
                    DebugHelper.Write(l__f_0, DisplayFloat(l__value_0, l__value_0.ToString("R", CultureInfo.InvariantCulture)));

                public static partial FmtResult m_DisplayF64(double l__value_0, Formatter l__f_0) =>
                    DebugHelper.Write(l__f_0, DisplayFloat(l__value_0, l__value_0.ToString("R", CultureInfo.InvariantCulture)));

                public static partial FmtResult m_DebugF32(float l__value_0, Formatter l__f_0) =>
                    DebugHelper.Write(l__f_0, DebugHelper.Float(l__value_0, l__value_0.ToString("R", CultureInfo.InvariantCulture)));

                public static partial FmtResult m_DebugF64(double l__value_0, Formatter l__f_0) =>
                    DebugHelper.Write(l__f_0, DebugHelper.Float(l__value_0, l__value_0.ToString("R", CultureInfo.InvariantCulture)));

                /// The Display form of a float from its round-trip C# form: no exponent, and no `.0`
                /// for integers (`1`, `0.1`, `100000000000000000000`, `NaN`, `inf`).
                internal static string DisplayFloat(double value, string roundTrip)
                {
                    if (double.IsNaN(value)) return "NaN";
                    if (double.IsPositiveInfinity(value)) return "inf";
                    if (double.IsNegativeInfinity(value)) return "-inf";
                    var e = roundTrip.IndexOf('E');
                    if (e < 0) return roundTrip;
                    // `1.5E+20` / `1.5E-07` to the digits without the exponent
                    var exponent = int.Parse(roundTrip.Substring(e + 1), CultureInfo.InvariantCulture);
                    var mantissa = roundTrip.Substring(0, e);
                    var negative = mantissa.StartsWith("-", StringComparison.Ordinal);
                    if (negative) mantissa = mantissa.Substring(1);
                    var dot = mantissa.IndexOf('.');
                    var digits = dot < 0 ? mantissa : mantissa.Remove(dot, 1);
                    // the position of the decimal point in `digits`
                    var point = (dot < 0 ? mantissa.Length : dot) + exponent;
                    string result;
                    if (point <= 0) result = "0." + new string('0', -point) + digits;
                    else if (point >= digits.Length) result = digits + new string('0', point - digits.Length);
                    else result = digits.Substring(0, point) + "." + digits.Substring(point);
                    return negative ? "-" + result : result;
                }
            }
        }
    }
}
