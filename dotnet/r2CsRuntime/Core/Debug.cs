#nullable enable
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;
using r2CsRuntime;

namespace VrcGetVpm;

using FmtResult = crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error>;
using Formatter = crt_Core.mod_Fmt.s_Formatter;

public static class DebugHelper
{
    /// Writes a C# string to the formatter.
    public static FmtResult Write(Formatter f, string value) => f.m_WriteStr(new RustStr(Encoding.UTF8.GetBytes(value)));

    /// `value` quoted by `quote` (`"` for strings, `'` for chars), escaped like `char::escape_debug`.
    public static string Quote(string value, char quote)
    {
        var builder = new StringBuilder(value.Length + 2);
        builder.Append(quote);
        foreach (var c in value)
        {
            switch (c)
            {
                case '\t': builder.Append("\\t"); break;
                case '\r': builder.Append("\\r"); break;
                case '\n': builder.Append("\\n"); break;
                case '\\': builder.Append("\\\\"); break;
                case '\0': builder.Append("\\0"); break;
                case var _ when c == quote: builder.Append('\\').Append(quote); break;
                case var _ when char.IsControl(c): builder.Append($"\\u{{{(int)c:x}}}"); break;
                // surrogate pairs are kept as is
                default: builder.Append(c); break;
            }
        }
        builder.Append(quote);
        return builder.ToString();
    }

    /// The Debug form of a float from its round-trip C# form: `1.0`, `0.1`, `1e20`, `NaN`, `inf`.
    public static string Float(double value, string roundTrip)
    {
        if (double.IsNaN(value)) return "NaN";
        if (double.IsPositiveInfinity(value)) return "inf";
        if (double.IsNegativeInfinity(value)) return "-inf";
        var e = roundTrip.IndexOf('E');
        if (e >= 0)
        {
            // `1E+20` / `1E-07` to `1e20` / `1e-7`
            var exponent = int.Parse(roundTrip.Substring(e + 1), CultureInfo.InvariantCulture);
            return roundTrip.Substring(0, e) + "e" + exponent.ToString(CultureInfo.InvariantCulture);
        }
        return roundTrip.IndexOf('.') >= 0 ? roundTrip : roundTrip + ".0";
    }
}
