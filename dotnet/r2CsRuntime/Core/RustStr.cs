using System.Text;
using r2CsRuntime;

namespace VrcGetVpm;

public partial struct RustStr
{
    private Slice<byte> _slice;

    // the bytes; the transpiler matches string literal patterns as `RustStr{Inner:[99, ...]}`
    public Slice<byte> Inner => _slice;

    private RustStr(Slice<byte> data) => _slice = data;
    // takes the array without copying it: the caller must not change it afterwards
    public RustStr(byte[] data) => _slice = data;

    internal static RustStr FromUtf8Unsafe(Slice<byte> data) => new(data);

    public nuint m_Len() => _slice.m_Len();
    public bool m_IsEmpty() => _slice.m_IsEmpty();
    public IEnumerator<byte> m_Bytes() => _slice.m_Iter();
    public Slice<byte> m_AsBytes() => _slice;
    public RustStr m_Trim() => new(TrimStart(TrimEnd(_slice)));
    public RustStr m_TrimStart() => new(TrimStart(_slice));

    private static Slice<byte> TrimStart(Slice<byte> s)
    {
        while (true)
        {
            int len = s switch
            {
                [0x20 or (>= 0x09 and <= 0x0D), ..] => 1,                               // U+0020, U+0009-000D
                [0xC2, 0x85 or 0xA0, ..] => 2,                                          // U+0085, U+00A0
                [0xE1, 0x9A, 0x80, ..] => 3,                                            // U+1680
                [0xE2, 0x80, (>= 0x80 and <= 0x8A) or 0xA8 or 0xA9 or 0xAF, ..] => 3,   // U+2000-200A, U+2028, U+2029, U+202F
                [0xE2, 0x81, 0x9F, ..] => 3,                                            // U+205F
                [0xE3, 0x80, 0x80, ..] => 3,                                            // U+3000
                _ => 0,
            };
            if (len == 0) return s;
            s = s.Index(Range<nuint>.NewRangeFrom((nuint)len));
        }
    }

    private static Slice<byte> TrimEnd(Slice<byte> s)
    {
        while (true)
        {
            int len = s switch
            {
                [.., 0x20 or (>= 0x09 and <= 0x0D)] => 1,                               // U+0020, U+0009-000D
                [.., 0xC2, 0x85 or 0xA0] => 2,                                          // U+0085, U+00A0
                [.., 0xE1, 0x9A, 0x80] => 3,                                            // U+1680
                [.., 0xE2, 0x80, (>= 0x80 and <= 0x8A) or 0xA8 or 0xA9 or 0xAF] => 3,   // U+2000-200A, U+2028, U+2029, U+202F
                [.., 0xE2, 0x81, 0x9F] => 3,                                            // U+205F
                [.., 0xE3, 0x80, 0x80] => 3,                                            // U+3000
                _ => 0,
            };
            if (len == 0) return s;
            s = s.Index(Range<nuint>.NewRangeTo(s.m_Len() - (nuint)len));
        }
    }

    public crt_Core.mod_Option.s_Option<RustStr> m_StripPrefix(RustStr prefix) =>
        this.m_Len() >= prefix.m_Len() && this._slice.Index(Range<nuint>.NewRange(0, prefix.m_Len())).SequenceEqual(prefix._slice)
            ? crt_Core.mod_Option.s_Option<RustStr>.v_Some.ctor(new RustStr(this._slice.Index(Range<nuint>.NewRangeFrom(prefix.m_Len()))))
            : crt_Core.mod_Option.s_Option<RustStr>.v_None.instance;

    public crt_Core.mod_Option.s_Option<(RustStr, RustStr)> m_SplitOnce(Rune separator) => SplitOnceImpl(separator.ToBytes());
    public crt_Core.mod_Option.s_Option<(RustStr, RustStr)> m_SplitOnce(RustStr separator) => SplitOnceImpl(separator._slice);
    // `split_once([a, b])`: at the first of any of the chars
    public crt_Core.mod_Option.s_Option<(RustStr, RustStr)> m_SplitOnce(Rune[] separators)
    {
        if (m_Find(separators) is not crt_Core.mod_Option.s_Option<nuint>.v_Some { f_0: var index })
            return crt_Core.mod_Option.s_Option<(RustStr, RustStr)>.v_None.instance;
        var length = SeparatorLength(index);
        return crt_Core.mod_Option.s_Option<(RustStr, RustStr)>.v_Some.ctor((
            new RustStr(_slice.Index(Range<nuint>.NewRangeTo(index))),
            new RustStr(_slice.Index(Range<nuint>.NewRangeFrom(index + (nuint)length)))));
    }

    // the length in UTF-8 of the char at the index
    private int SeparatorLength(nuint index) => _slice[(int)index] switch
    {
        < 0x80 => 1,
        < 0xE0 => 2,
        < 0xF0 => 3,
        _ => 4,
    };

    // `str::from_utf8` (the inherent function; `core::str::from_utf8` is in Core.cs)
    public static crt_Core.mod_Result.s_Result<RustStr, crt_Core.mod_Str.mod_Error.s_Utf8Error> m_FromUtf8(Slice<byte> v) =>
        crt_Core.mod_Str.mod_Converts.m_FromUtf8(v);
    private crt_Core.mod_Option.s_Option<(RustStr, RustStr)> SplitOnceImpl(Slice<byte> separator)
    {
        var index = ByteSlice.IndexOf(_slice, separator);
        if (index < 0) return crt_Core.mod_Option.s_Option<(RustStr, RustStr)>.v_None.instance;
        return crt_Core.mod_Option.s_Option<(RustStr, RustStr)>.v_Some.ctor((
            new RustStr(_slice.Index(Range<nuint>.NewRangeTo((nuint)index))), 
            new RustStr(_slice.Index(Range<nuint>.NewRangeFrom((nuint)(index + separator.Length))))));
    }

    public System.Collections.Generic.IEnumerator<RustStr> m_Split(Rune separator) => SplitImpl(separator.ToBytes());
    public System.Collections.Generic.IEnumerator<RustStr> m_Split(RustStr separator) => SplitImpl(separator._slice);
    private System.Collections.Generic.IEnumerator<RustStr> SplitImpl(Slice<byte> separator, bool inclusive = false)
    {
        var begin = 0;
        for(;;)
        {
            var index = ByteSlice.IndexOf(_slice, separator, begin);
            if (index < 0) break;
            var end = index + (inclusive ? separator.Length : 0);
            yield return new RustStr(_slice.Index(Range<nuint>.NewRange((nuint)begin, (nuint)end)));
            begin = index + separator.Length;
        }
        yield return new RustStr(_slice.Index(Range<nuint>.NewRangeFrom((nuint)begin)));
    }

    public (RustStr, RustStr) m_SplitAt(nuint at)
    {
        if (at != m_Len() && !IsUtf8StartByte(_slice.At((int)at))) throw new PanicException("Begin Not At Char Boundary.");
        var (first, second) = _slice.m_SplitAt(at);
        return (new RustStr(first), new RustStr(second));
    }

    public RustStr Index(Range<nuint> range)
    {
        var (begin, end) = range.GetIndexRage(m_Len());
        if (begin != m_Len() && !IsUtf8StartByte(_slice.At((int)begin))) throw new PanicException("Begin Not At Char Boundary.");
        if (end != m_Len() && !IsUtf8StartByte(_slice.At((int)end))) throw new PanicException("End Not At Char Boundary.");
        return new RustStr(_slice.Index(range));
    }

    public IEnumerator<Rune> m_Chars() => CharsWithIndex().m_Map(x => x.Item2);

    internal IEnumerator<(int index, Rune rune)> CharsWithIndex()
    {
        for (int i = 0; (nuint)i < m_Len(); )
        {
            yield return (i, Utf8Utility.GetRune(_slice, ref i));
        }
    }

    private static bool IsUtf8StartByte(byte b) => (sbyte)b >= -64;

    // Box<RustStr>
    public RustStr m_Clone() => this;
    public bool m_StartsWith(RustStr prefix) => m_StripPrefix(prefix) is crt_Core.mod_Option.s_Option<RustStr>.v_Some;
    public bool m_StartsWith(Rune prefix) => m_StartsWith(new RustStr(prefix.ToBytes()));
    public bool m_EndsWith(Rune suffix) => m_EndsWith(new RustStr(suffix.ToBytes()));
    public bool m_EndsWith(RustStr suffix) =>
        m_Len() >= suffix.m_Len() && _slice.Index(Range<nuint>.NewRangeFrom(m_Len() - suffix.m_Len())).SequenceEqual(suffix._slice);
    public RustStr m_IntoBoxedStr() => this;

    public crt_Core.mod_Option.s_Option<nuint> m_Rfind(RustStr pattern) => ToIndex(ByteSlice.LastIndexOf(_slice, pattern._slice));
    public crt_Core.mod_Option.s_Option<nuint> m_Rfind(Rune c) => ToIndex(ByteSlice.LastIndexOf(_slice, c.ToBytes()));

    private static crt_Core.mod_Option.s_Option<nuint> ToIndex(int index) => index >= 0
        ? crt_Core.mod_Option.s_Option<nuint>.v_Some.ctor((nuint)index)
        : crt_Core.mod_Option.s_Option<nuint>.v_None.instance;

    public bool m_IsCharBoundary(nuint index) =>
        index == 0 || index == m_Len() || (index < m_Len() && IsUtf8StartByte(_slice.At((int)index)));

    // `Cow::<str>::into_owned`: `Cow<str>` is `str` in C#. The witnesses are those of the impl
    // `impl<B: ?Sized + ToOwned> Cow<'_, B>`.
    public crt_Alloc.mod_String.s_String m_IntoOwned<W_B_ToOwned, W_B_Owned_Borrow>() => default(crt_Alloc.mod_String.Impl_Core_Convert_From_Ref_str_for_String).m_From(this);

    public bool m_Contains(Rune c) => ByteSlice.IndexOf(_slice, c.ToBytes()) >= 0;
    // `contains([a, b])`: any of the chars
    public bool m_Contains(Rune[] c) => m_Find(c) is crt_Core.mod_Option.s_Option<nuint>.v_Some;
    public crt_Core.mod_Option.s_Option<nuint> m_Find(Func<Rune, bool> cond) =>
        CharsWithIndex()
            .m_FilterMap(c => cond(c.rune) ? crt_Core.mod_Option.s_Option<nuint>.v_Some.ctor((nuint)c.index) : crt_Core.mod_Option.s_Option<nuint>.v_None.instance)
            .m_Next();
    public crt_Core.mod_Option.s_Option<nuint> m_Find(Rune[] c)
    {
        var index = -1;
        foreach (var rune in c)
        {
            var thisFound = ByteSlice.IndexOf(_slice, rune.ToBytes());
            // the first position of any of the chars
            if (thisFound >= 0 && (index < 0 || thisFound < index)) index = thisFound;
        }

        return index >= 0
            ? crt_Core.mod_Option.s_Option<nuint>.v_Some.ctor((nuint)index)
            : crt_Core.mod_Option.s_Option<nuint>.v_None.instance;
    }

    public bool m_Eq(RustStr p_0) => this == p_0;
    public override bool Equals(object? obj) => obj is RustStr other && this == other;

    public crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering> m_PartialCmp(RustStr other) =>
        crt_Core.mod_Option.s_Option<crt_Core.mod_Cmp.s_Ordering>.v_Some.ctor(m_Cmp(other));

    public crt_Core.mod_Cmp.s_Ordering m_Cmp(RustStr p_0) => ByteSlice.Compare(_slice, p_0._slice) switch
    {
        < 0 => crt_Core.mod_Cmp.s_Ordering.v_Less.instance,
        0 => crt_Core.mod_Cmp.s_Ordering.v_Equal.instance,
        > 0 => crt_Core.mod_Cmp.s_Ordering.v_Greater.instance,
    };

    // like Rust's lines: split at "\n" or "\r\n", without a last empty line
    public IEnumerator<RustStr> m_Lines()
    {
        var begin = 0;
        while (begin < _slice.Length)
        {
            var index = ByteSlice.IndexOf(_slice, new[] { (byte)'\n' }, begin);
            var next = index < 0 ? _slice.Length : index + 1;
            var end = index < 0 ? _slice.Length : index;
            if (index >= 0 && end > begin && _slice.At(end - 1) == (byte)'\r') end--;
            yield return new RustStr(_slice.Index(Range<nuint>.NewRange((nuint)begin, (nuint)end)));
            begin = next;
        }
    }

    public override string ToString()
    {
        var (array, offset, len) = _slice.AsArrayWithOffsets();
        return Encoding.UTF8.GetString(array, offset, len);
    }


    public static bool operator==(RustStr a, RustStr b) => ByteSlice.Equal(a._slice, b._slice);
    public static bool operator !=(RustStr a, RustStr b) => !(a == b);
    public static bool operator <(RustStr a, RustStr b) => ByteSlice.Compare(a._slice, b._slice) < 0;
    public static bool operator >(RustStr a, RustStr b) => ByteSlice.Compare(a._slice, b._slice) > 0;
    public static bool operator <=(RustStr a, RustStr b) => ByteSlice.Compare(a._slice, b._slice) <= 0;
    public static bool operator >=(RustStr a, RustStr b) => ByteSlice.Compare(a._slice, b._slice) >= 0;

    public crt_Core.mod_Option.s_Option<(nuint f_start, nuint f_end)> m_SubstrRange(RustStr substr) => m_AsBytes().m_SubsliceRange(substr.m_AsBytes());
}

public partial struct RustStr
{
    // Cow::Owned support. This is fake type
    public static class v_Owned
    {
        public static RustStr ctor(crt_Alloc.mod_String.s_String data) => data.m_AsStr();
    }
}

static class Utf8Utility
{
    public static Rune GetRune(Slice<byte> slice, ref int index)
    {
        var i = index;
        var len = Utf8Len(slice.At(i));
        int Byte(int offset) => slice.At(i + offset);
        var result = len switch
        {
            1 => Rune.Of(Byte(0)),
            2 => Rune.Of(((Byte(0) & 0x1F) << 6) | ((Byte(1) & 0x3F) << 0)),
            3 => Rune.Of(((Byte(0) & 0x0F) << 12) | ((Byte(1) & 0x3F) << 6) | ((Byte(2) & 0x3F) << 0)),
            4 => Rune.Of(((Byte(0) & 0x07) << 18) | ((Byte(1) & 0x3F) << 12) | ((Byte(2) & 0x3F) << 6) | ((Byte(3) & 0x3F) << 0)),
        };
        index += len;
        return result;
    }

    public static int Utf8Len(byte first) => first switch
    {
        < 0x80 => 1,
        < 0xE0 => 2,
        < 0xF0 => 3,
        _ => 4
    };
}

// byte string operations on slices (`[u8]` / `str`)
static class ByteSlice
{
    // the first index of `needle` in `hay` at or after `from`, or -1
    public static int IndexOf(Slice<byte> hay, Slice<byte> needle, int from = 0)
    {
        var (h, hOffset, hLength) = hay.AsArrayWithOffsets();
        var (n, nOffset, nLength) = needle.AsArrayWithOffsets();
        for (var i = from; i + nLength <= hLength; i++)
        {
            var j = 0;
            while (j < nLength && h[hOffset + i + j] == n[nOffset + j]) j++;
            if (j == nLength) return i;
        }
        return -1;
    }

    // the last index of `needle` in `hay`, or -1
    public static int LastIndexOf(Slice<byte> hay, Slice<byte> needle)
    {
        var (h, hOffset, hLength) = hay.AsArrayWithOffsets();
        var (n, nOffset, nLength) = needle.AsArrayWithOffsets();
        for (var i = hLength - nLength; i >= 0; i--)
        {
            var j = 0;
            while (j < nLength && h[hOffset + i + j] == n[nOffset + j]) j++;
            if (j == nLength) return i;
        }
        return -1;
    }

    public static bool Equal(Slice<byte> a, Slice<byte> b) => a.Length == b.Length && Compare(a, b) == 0;

    // lexicographic, like `Ord for [u8]`
    public static int Compare(Slice<byte> a, Slice<byte> b)
    {
        var length = Math.Min(a.Length, b.Length);
        for (var i = 0; i < length; i++)
        {
            var diff = a.At(i).CompareTo(b.At(i));
            if (diff != 0) return diff;
        }
        return a.Length.CompareTo(b.Length);
    }
}
