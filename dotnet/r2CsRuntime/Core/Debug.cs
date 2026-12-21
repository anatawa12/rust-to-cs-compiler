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

    /// `[a, b]`, like `Formatter::debug_list`.
    public static FmtResult List<T, W_T_Debug>(Formatter f, IEnumerable<T> items)
        where W_T_Debug : struct, crt_Core.mod_Fmt.t_Debug<T> =>
        Sequence(f, "[", "]", items, (item, f) => default(W_T_Debug).m_Fmt(item, f));

    /// `{a, b}`, like `Formatter::debug_set`.
    public static FmtResult Set<T, W_T_Debug>(Formatter f, IEnumerable<T> items)
        where W_T_Debug : struct, crt_Core.mod_Fmt.t_Debug<T> =>
        Sequence(f, "{", "}", items, (item, f) => default(W_T_Debug).m_Fmt(item, f));

    /// `{k: v, k2: v2}`, like `Formatter::debug_map`.
    public static FmtResult Map<K, V, W_K_Debug, W_V_Debug>(Formatter f, IEnumerable<(K, V)> entries)
        where W_K_Debug : struct, crt_Core.mod_Fmt.t_Debug<K>
        where W_V_Debug : struct, crt_Core.mod_Fmt.t_Debug<V> =>
        Sequence(f, "{", "}", entries, (entry, f) =>
        {
            var result = default(W_K_Debug).m_Fmt(entry.Item1, f);
            if (result.m_IsErr()) return result;
            result = Write(f, ": ");
            if (result.m_IsErr()) return result;
            return default(W_V_Debug).m_Fmt(entry.Item2, f);
        });

    private static FmtResult Sequence<T>(Formatter f, string open, string close, IEnumerable<T> items, Func<T, Formatter, FmtResult> debug)
    {
        var result = Write(f, open);
        var first = true;
        foreach (var item in items)
        {
            if (result.m_IsErr()) return result;
            if (!first)
            {
                result = Write(f, ", ");
                if (result.m_IsErr()) return result;
            }
            first = false;
            result = debug(item, f);
        }
        if (result.m_IsErr()) return result;
        return Write(f, close);
    }
}
