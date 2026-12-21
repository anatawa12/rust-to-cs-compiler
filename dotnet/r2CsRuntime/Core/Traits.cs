#nullable enable
using System;
using System.Collections.Generic;
using r2CsRuntime;

namespace VrcGetVpm;

/// `Clone`, `PartialEq`, `Ord` and `PartialOrd` for builtin types, same as core's impls.
/// The transpiler does not emit impls for builtin types, so they are written here.
/// See `BuiltinHashExt` for `Hash`.
public static class BuiltinTraitsExt
{
    public static bool m_Clone(this bool self) => self;
    public static byte m_Clone(this byte self) => self;
    public static ushort m_Clone(this ushort self) => self;
    public static uint m_Clone(this uint self) => self;
    public static ulong m_Clone(this ulong self) => self;
    public static nuint m_Clone(this nuint self) => self;
    public static sbyte m_Clone(this sbyte self) => self;
    public static short m_Clone(this short self) => self;
    public static int m_Clone(this int self) => self;
    public static long m_Clone(this long self) => self;
    public static nint m_Clone(this nint self) => self;
    public static float m_Clone(this float self) => self;
    public static double m_Clone(this double self) => self;
    public static Rune m_Clone(this Rune self) => self;
    public static bool m_Eq(this bool self, bool other) => self == other;
    public static bool m_Eq(this byte self, byte other) => self == other;
    public static bool m_Eq(this ushort self, ushort other) => self == other;
    public static bool m_Eq(this uint self, uint other) => self == other;
    public static bool m_Eq(this ulong self, ulong other) => self == other;
    public static bool m_Eq(this nuint self, nuint other) => self == other;
    public static bool m_Eq(this sbyte self, sbyte other) => self == other;
    public static bool m_Eq(this short self, short other) => self == other;
    public static bool m_Eq(this int self, int other) => self == other;
    public static bool m_Eq(this long self, long other) => self == other;
    public static bool m_Eq(this nint self, nint other) => self == other;
    public static bool m_Eq(this Rune self, Rune other) => self.Equals(other);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this bool self, bool other) => OrderingHelper.FromInt(self.CompareTo(other));
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this byte self, byte other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this ushort self, ushort other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this uint self, uint other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this ulong self, ulong other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this nuint self, nuint other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this sbyte self, sbyte other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this short self, short other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this int self, int other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this long self, long other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this nint self, nint other) => OrderingHelper.FromInt(self < other ? -1 : self > other ? 1 : 0);
    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this Rune self, Rune other) => OrderingHelper.FromInt(self.Value.CompareTo(other.Value));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this bool self, bool other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this byte self, byte other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this ushort self, ushort other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this uint self, uint other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this ulong self, ulong other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this nuint self, nuint other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this sbyte self, sbyte other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this short self, short other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this int self, int other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this long self, long other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this nint self, nint other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(this Rune self, Rune other) => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(self.m_Cmp(other));
}

/// `Clone`, `PartialEq` and `Hash` for arrays (`[T; N]`), same as core's impls.
public static class ArrayTraitsExt
{
    public static T[] m_Clone<T>(this T[] self) => Array.ConvertAll(self, TraitHelper.Clone);

    public static bool m_Eq<T>(this T[] self, T[] other)
    {
        if (self.Length != other.Length) return false;
        for (var i = 0; i < self.Length; i++)
            if (!TraitHelper.Eq(self[i], other[i])) return false;
        return true;
    }

    public static void m_Hash<T>(this T[] self, crt_Core.mod_Hash.t_Hasher state)
    {
        state.m_WriteLengthPrefix((nuint)self.Length);
        if (self is byte[] bytes)
        {
            // core hashes `[u8]` with a single `write`
            state.m_Write(bytes.m_Deref());
            return;
        }
        foreach (var item in self) TraitHelper.Hash(item, state);
    }
}

internal static class OrderingHelper
{
    public static crt_Core.mod_Cmp.s_Ordering FromInt(int order) => order switch
    {
        < 0 => crt_Core.mod_Cmp.s_Ordering.v_Less.instance,
        0 => crt_Core.mod_Cmp.s_Ordering.v_Equal.instance,
        > 0 => crt_Core.mod_Cmp.s_Ordering.v_Greater.instance,
    };
}

/// Calls trait methods on a value of a generic type, dispatching at runtime.
///
/// C# cannot put the bounds of a Rust impl (e.g. `T: Clone` of `impl<T: Clone> Clone for Foo<T>`)
/// on the type parameter of the class, so the transpiler calls these for such values.
public static partial class TraitHelper
{
    public static T Clone<T>(T value) => value switch
    {
        null => value,
        _ when CloneCache<T>.Clone is { } clone => clone(value),
        // immutable in C#, or Copy
        string or Uri or RustStr or Rune or ValueTuple => value,
        _ when typeof(T).IsPrimitive => value,
        byte[] bytes => (T)(object)bytes.m_Clone(),
        _ => throw new NotSupportedException($"Clone is not implemented for {value.GetType()}"),
    };

    public static bool Eq<T>(T self, T other) => self switch
    {
        crt_Core.mod_Cmp.t_PartialEq<T> eq => eq.m_Eq(other),
        _ => EqualityComparer<T>.Default.Equals(self, other),
    };

    public static crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> PartialCmp<T>(T self, T other) => self switch
    {
        crt_Core.mod_Cmp.t_PartialOrd<T> ord => ord.m_PartialCmp(other),
        _ => crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(Cmp(self, other)),
    };

    public static crt_Core.mod_Cmp.s_Ordering Cmp<T>(T self, T other) => OrderingHelper.FromInt(Comparer<T>.Default.Compare(self, other));

    public static void Hash<T>(T value, crt_Core.mod_Hash.t_Hasher state)
    {
        switch (value)
        {
            case crt_Core.mod_Hash.t_Hash hash: hash.m_Hash(state); break;
            case bool v: v.m_Hash(state); break;
            case byte v: v.m_Hash(state); break;
            case ushort v: v.m_Hash(state); break;
            case uint v: v.m_Hash(state); break;
            case ulong v: v.m_Hash(state); break;
            case nuint v: v.m_Hash(state); break;
            case sbyte v: v.m_Hash(state); break;
            case short v: v.m_Hash(state); break;
            case int v: v.m_Hash(state); break;
            case long v: v.m_Hash(state); break;
            case nint v: v.m_Hash(state); break;
            case Rune v: v.m_Hash(state); break;
            case RustStr v: v.m_Hash(state); break;
            default: throw new NotSupportedException($"Hash is not implemented for {value?.GetType()}");
        }
    }

    /// `T::default()`: calls the static `m_Default()` of the type, found by reflection once per type.
    public static T Default<T>() => DefaultCache<T>.Default();

    private static class DefaultCache<T>
    {
        public static readonly Func<T> Default = Create();

        private static Func<T> Create()
        {
            var method = typeof(T).GetMethod("m_Default", System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Static,
                null, Type.EmptyTypes, null);
            if (method != null && method.ReturnType == typeof(T))
                return (Func<T>)Delegate.CreateDelegate(typeof(Func<T>), method);
            // builtin types: zero, false, ()
            if (typeof(T).IsPrimitive || typeof(T) == typeof(ValueTuple)) return () => default!;
            if (typeof(T) == typeof(RustStr)) return () => (T)(object)Helpers.Str("");
            return () => throw new NotSupportedException($"Default is not implemented for {typeof(T)}");
        }
    }

    // `t_Clone<T>` requires `T : t_Clone<T>`, so `value is t_Clone<T>` cannot be written.
    // Look the impl up once per type with reflection instead.
    private static class CloneCache<T>
    {
        public static readonly Func<T, T>? Clone = Create();

        private static Func<T, T>? Create()
        {
            var implemented = Array.Exists(typeof(T).GetInterfaces(), i =>
                i.IsGenericType
                && i.GetGenericTypeDefinition() == typeof(crt_Core.mod_Clone.t_Clone<>)
                && i.GetGenericArguments()[0] == typeof(T));
            if (!implemented) return null;
            var method = typeof(CloneOf<>).MakeGenericType(typeof(T)).GetMethod(nameof(CloneOf<Dummy>.Clone))!;
            return (Func<T, T>)Delegate.CreateDelegate(typeof(Func<T, T>), method);
        }
    }

    private static class CloneOf<T> where T : crt_Core.mod_Clone.t_Clone<T>
    {
        public static T Clone(T value) => value.m_Clone();
    }

    private sealed class Dummy : crt_Core.mod_Clone.t_Clone<Dummy>
    {
        public Dummy m_Clone() => this;
    }
}

/// `Display` for builtin types that are formatted through a `Formatter` (e.g. `value.fmt(f)` in a Display impl).
/// `format!` arguments are interpolated directly and do not come here.
public static class BuiltinDisplayExt
{
    public static crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DisplayFmt(this ulong self, crt_Core.mod_Fmt.s_Formatter f) =>
        f.m_WriteStr(Helpers.Str(self.ToString(System.Globalization.CultureInfo.InvariantCulture)));
}
