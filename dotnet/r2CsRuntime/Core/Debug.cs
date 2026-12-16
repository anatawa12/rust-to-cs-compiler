#nullable enable
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;
using r2CsRuntime;

namespace VrcGetVpm;

using FmtResult = crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error>;
using Formatter = crt_Core.mod_Fmt.s_Formatter;

/// `Debug` (`{:?}`) for builtin types, close to core's impls. The output is for logs and error
/// messages, so it does not have to be identical to Rust (`{:#?}` is not supported).
/// The transpiler does not emit impls for builtin types, so they are written here.
public static class BuiltinDebugExt
{
    public static FmtResult DebugFmt(this bool self, Formatter f) => DebugHelper.Write(f, self ? "true" : "false");
    public static FmtResult DebugFmt(this byte self, Formatter f) => DebugHelper.Write(f, self.ToString(CultureInfo.InvariantCulture));
    public static FmtResult DebugFmt(this ushort self, Formatter f) => DebugHelper.Write(f, self.ToString(CultureInfo.InvariantCulture));
    public static FmtResult DebugFmt(this uint self, Formatter f) => DebugHelper.Write(f, self.ToString(CultureInfo.InvariantCulture));
    public static FmtResult DebugFmt(this ulong self, Formatter f) => DebugHelper.Write(f, self.ToString(CultureInfo.InvariantCulture));
    public static FmtResult DebugFmt(this nuint self, Formatter f) => ((ulong)self).DebugFmt(f);
    public static FmtResult DebugFmt(this sbyte self, Formatter f) => DebugHelper.Write(f, self.ToString(CultureInfo.InvariantCulture));
    public static FmtResult DebugFmt(this short self, Formatter f) => DebugHelper.Write(f, self.ToString(CultureInfo.InvariantCulture));
    public static FmtResult DebugFmt(this int self, Formatter f) => DebugHelper.Write(f, self.ToString(CultureInfo.InvariantCulture));
    public static FmtResult DebugFmt(this long self, Formatter f) => DebugHelper.Write(f, self.ToString(CultureInfo.InvariantCulture));
    public static FmtResult DebugFmt(this nint self, Formatter f) => ((long)self).DebugFmt(f);
    public static FmtResult DebugFmt(this float self, Formatter f) => DebugHelper.Write(f, DebugHelper.Float(self, self.ToString("R", CultureInfo.InvariantCulture)));
    public static FmtResult DebugFmt(this double self, Formatter f) => DebugHelper.Write(f, DebugHelper.Float(self, self.ToString("R", CultureInfo.InvariantCulture)));
    public static FmtResult DebugFmt(this Rune self, Formatter f) => DebugHelper.Write(f, DebugHelper.Quote(char.ConvertFromUtf32(self.Value), '\''));
    // `url::Url`
    public static FmtResult DebugFmt(this Uri self, Formatter f) => DebugHelper.Write(f, DebugHelper.Quote(self.AbsoluteUri, '"'));

    // `{:?}` in format strings
    public static crt_Alloc.mod_String.s_String DebugStr(this bool self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this byte self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this ushort self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this uint self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this ulong self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this nuint self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this sbyte self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this short self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this int self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this long self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this nint self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this float self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this double self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this Rune self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
    public static crt_Alloc.mod_String.s_String DebugStr(this Uri self) => DebugDisplayExt.FormatterToString(f => self.DebugFmt(f));
}

public static class DebugHelper
{
    /// `format!("{:?}", value)` of a value of any type.
    public static crt_Alloc.mod_String.s_String ToDebugString<T>(T value) =>
        DebugDisplayExt.FormatterToString(f => TraitHelper.Debug(value, f));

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
    public static FmtResult List<T>(Formatter f, IEnumerable<T> items) => Sequence(f, "[", "]", items, (item, f) => TraitHelper.Debug(item, f));

    /// `{a, b}`, like `Formatter::debug_set`.
    public static FmtResult Set<T>(Formatter f, IEnumerable<T> items) => Sequence(f, "{", "}", items, (item, f) => TraitHelper.Debug(item, f));

    /// `{k: v, k2: v2}`, like `Formatter::debug_map`.
    public static FmtResult Map<K, V>(Formatter f, IEnumerable<(K, V)> entries) => Sequence(f, "{", "}", entries, (entry, f) =>
    {
        var result = TraitHelper.Debug(entry.Item1, f);
        if (result.m_IsErr()) return result;
        result = Write(f, ": ");
        if (result.m_IsErr()) return result;
        return TraitHelper.Debug(entry.Item2, f);
    });

    /// Whether `value` is a Rust tuple (C# `ValueTuple`) or unit.
    public static bool IsTuple(object value)
    {
        var type = value.GetType();
        return type == typeof(ValueTuple)
            || type.IsGenericType && type.FullName!.StartsWith("System.ValueTuple`", StringComparison.Ordinal);
    }

    /// `(a, b)` for tuples, `()` for unit.
    public static FmtResult Tuple(Formatter f, object tuple)
    {
        var items = new List<object?>();
        AddTupleItems(tuple, items);
        // a 1-tuple is `(a,)` in Rust
        var close = items.Count == 1 ? ",)" : ")";
        return Sequence(f, "(", close, items, (item, f) => TraitHelper.Debug(item, f));
    }

    private static void AddTupleItems(object tuple, List<object?> items)
    {
        // Item1..Item7, then Rest for 8 or more
        foreach (var field in tuple.GetType().GetFields())
        {
            if (field.Name == "Rest") AddTupleItems(field.GetValue(tuple)!, items);
            else items.Add(field.GetValue(tuple));
        }
    }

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

public static partial class TraitHelper
{
    /// `Debug::fmt` on a value of a generic type, dispatching at runtime.
    /// A type without Debug is written by `ToString()`, so that a log does not fail.
    public static FmtResult Debug<T>(T value, Formatter f) => value switch
    {
        crt_Core.mod_Fmt.t_Debug debug => debug.DebugFmt(f),
        null => DebugHelper.Write(f, "null"),
        bool v => v.DebugFmt(f),
        byte v => v.DebugFmt(f),
        ushort v => v.DebugFmt(f),
        uint v => v.DebugFmt(f),
        ulong v => v.DebugFmt(f),
        nuint v => v.DebugFmt(f),
        sbyte v => v.DebugFmt(f),
        short v => v.DebugFmt(f),
        int v => v.DebugFmt(f),
        long v => v.DebugFmt(f),
        nint v => v.DebugFmt(f),
        float v => v.DebugFmt(f),
        double v => v.DebugFmt(f),
        Rune v => v.DebugFmt(f),
        Uri v => v.DebugFmt(f),
        string v => DebugHelper.Write(f, DebugHelper.Quote(v, '"')),
        _ when DebugHelper.IsTuple(value) => DebugHelper.Tuple(f, value),
        System.Collections.IEnumerable v => DebugHelper.List(f, System.Linq.Enumerable.Cast<object?>(v)),
        _ => DebugHelper.Write(f, value.ToString() ?? ""),
    };
}
