#if R2CS_CS_LISTS
// The methods of slices, which are `IReadOnlyList<T>` (an array or a `Vec`). No part of one can be
// taken (see the transpiler, `--cs-lists`).
using VrcGetVpm;
using Ordering = VrcGetVpm.crt_Core.mod_Cmp.s_Ordering;
using PartialEq = VrcGetVpm.crt_Core.mod_Cmp;

namespace r2CsRuntime;

public static class ListExtensions
{
    extension<T>(IReadOnlyList<T> self)
    {
        public int Length => self.Count;
        public bool m_IsEmpty() => self.Count == 0;
        public nuint m_Len() => (nuint)self.Count;
        public IReadOnlyList<T> m_Deref() => self;
        public IReadOnlyList<T> m_AsSlice() => self;

        public (T[] array, int offset, int len) AsArrayWithOffsets() => (self as T[] ?? self.ToArray(), 0, self.Count);

        // `a[..]`: the only range (see the transpiler)
        public IReadOnlyList<T> Index(Range<nuint> range)
        {
            var (start, end) = range.GetIndexRage((nuint)self.Count);
            if (start != 0 || end != (nuint)self.Count) throw new NotSupportedException("a part of a slice");
            return self;
        }

        public crt_Core.mod_Option.s_Option<T> m_Get(nuint index) =>
            index < (nuint)self.Count
                ? crt_Core.mod_Option.s_Option<T>.Some(self[(int)index])
                : crt_Core.mod_Option.s_Option<T>.None;

        public crt_Core.mod_Option.s_Option<T> m_GetMut(nuint index) => self.m_Get(index);
        public crt_Core.mod_Option.s_Option<T> m_First() => self.m_Get(0);
        public crt_Core.mod_Option.s_Option<T> m_Last() =>
            self.Count == 0 ? crt_Core.mod_Option.s_Option<T>.None : self.m_Get((nuint)(self.Count - 1));

        // the slices that are written to are arrays or `Vec`s
        public void m_Reverse()
        {
            if (self is List<T> list) list.Reverse();
            else Array.Reverse((T[])self);
        }

        // introsort: not stable, like `sort_unstable_by`
        public void m_SortUnstableBy(Func<T, T, Ordering> compare)
        {
            var comparer = Comparer<T>.Create((a, b) => OrderingToInt(compare(a, b)));
            if (self is List<T> list) list.Sort(comparer);
            else Array.Sort((T[])self, comparer);
        }

        // `OrderBy` is stable
        public void m_SortBy(Func<T, T, Ordering> compare)
        {
            var comparer = Comparer<T>.Create((a, b) => OrderingToInt(compare(a, b)));
            var sorted = self.OrderBy(x => x, comparer).ToArray();
            var into = (IList<T>)self;
            for (var i = 0; i < sorted.Length; i++) into[i] = sorted[i];
        }

        public void m_CopyFromSlice(IReadOnlyList<T> src)
        {
            if (src.Count != self.Count)
                throw new PanicException($"source slice length ({src.Count}) does not match destination slice length ({self.Count})");
            var into = (IList<T>)self;
            for (var i = 0; i < src.Count; i++) into[i] = src[i];
        }

        public List<T> m_ToVec() => new(self);
    }

    // `<[S]>::join` with a `&str` separator (`impl<S: Borrow<str>> Join<&str> for [S]`), for `String`
    // and `&str`
    public static string m_Join(this IReadOnlyList<string> self, string separator) => string.Join(separator, self.ToArray());

    // the methods that compare the elements take the witness of `T: PartialEq`. (Not in the
    // extension block, whose methods cannot be called with explicit type arguments.)
    public static bool m_Contains<T, W_T_PartialEq>(this IReadOnlyList<T> self, T x) where W_T_PartialEq : struct, PartialEq.t_PartialEq<T, T>
    {
        for (var i = 0; i < self.Count; i++)
            if (default(W_T_PartialEq).m_Eq(x, self[i])) return true;
        return false;
    }

    public static bool m_StartsWith<T, W_T_PartialEq>(this IReadOnlyList<T> self, IReadOnlyList<T> slice) where W_T_PartialEq : struct, PartialEq.t_PartialEq<T, T> =>
        slice.Count <= self.Count && EqualAt<T, W_T_PartialEq>(self, 0, slice);

    public static bool m_EndsWith<T, W_T_PartialEq>(this IReadOnlyList<T> self, IReadOnlyList<T> slice) where W_T_PartialEq : struct, PartialEq.t_PartialEq<T, T> =>
        slice.Count <= self.Count && EqualAt<T, W_T_PartialEq>(self, self.Count - slice.Count, slice);

    private static bool EqualAt<T, W_T_PartialEq>(IReadOnlyList<T> self, int offset, IReadOnlyList<T> other)
        where W_T_PartialEq : struct, PartialEq.t_PartialEq<T, T>
    {
        for (var i = 0; i < other.Count; i++)
            if (!default(W_T_PartialEq).m_Eq(self[offset + i], other[i])) return false;
        return true;
    }

    private static int OrderingToInt(Ordering ordering) => ordering.Value switch
    {
        Ordering.v_Less => -1,
        Ordering.v_Greater => 1,
        _ => 0,
    };
}

// The transpiler matches byte string literal patterns (`b"abc"`) as `{ByteChars:"abc"}`: a char per
// byte, so the strings are equal exactly when the bytes are.
public static class ByteStringPattern
{
    extension(IReadOnlyList<byte> self)
    {
        public string ByteChars
        {
            get
            {
                var chars = new char[self.Count];
                for (var i = 0; i < chars.Length; i++) chars[i] = (char)self[i];
                return new string(chars);
            }
        }
    }
}
#endif
