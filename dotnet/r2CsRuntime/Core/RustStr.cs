using System.Text;
using r2CsRuntime;

namespace VrcGetVpm;

public partial struct RustStr
{
    private Slice<byte> _slice;

    public Slice<byte> Inner => _slice;

    // the transpiler matches string literal patterns as `RustStr{ByteChars:"abc"}` (the UTF-8 bytes, a
    // char per byte), so that C# switches on them by the hash of the string (not a test per byte as a
    // list pattern of the bytes). ASCII, as most patterns are, is the same as the UTF-16 string.
    public string ByteChars => _slice.ByteChars;

    private RustStr(Slice<byte> data) => _slice = data;
    // takes the array without copying it: the caller must not change it afterwards
    public RustStr(byte[] data) => _slice = data;

    internal static RustStr FromUtf8Unsafe(Slice<byte> data) => new(data);
    // the string literals of the transpiled code (`Literals`): slices of one array of their bytes
    public static RustStr Literal(byte[] bytes, int offset, int len) => new(Slice<byte>.Of(bytes, offset, len));

    public nuint m_Len() => _slice.m_Len();
    public bool m_IsEmpty() => _slice.m_IsEmpty();
    public IEnumerator<byte> m_Bytes() => _slice.m_Iter();
    public Slice<byte> m_AsBytes() => _slice;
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

    // `split([a, b])`: at any of the chars
    public IEnumerator<RustStr> m_Split(Rune[] separators)
    {
        var rest = this;
        while (rest.m_SplitOnce(separators) is crt_Core.mod_Option.s_Option<(RustStr, RustStr)>.v_Some { f_0: var (part, next) })
        {
            yield return part;
            rest = next;
        }
        yield return rest;
    }

    // `strip_prefix([a, b])`: any of the chars
    public crt_Core.mod_Option.s_Option<RustStr> m_StripPrefix(Rune[] prefixes) =>
        m_Find(prefixes) is crt_Core.mod_Option.s_Option<nuint>.v_Some { f_0: 0 }
            ? crt_Core.mod_Option.s_Option<RustStr>.v_Some.ctor(Index(Range<nuint>.NewRangeFrom((nuint)SeparatorLength(0))))
            : crt_Core.mod_Option.s_Option<RustStr>.v_None.instance;

    // the length in UTF-8 of the char at the index
    private int SeparatorLength(nuint index) => _slice[(int)index] switch
    {
        < 0x80 => 1,
        < 0xE0 => 2,
        < 0xF0 => 3,
        _ => 4,
    };

    // `str::from_utf8` (the inherent function; `core::str::from_utf8` is in Core.cs)
    public static RustStr m_FromUtf8(Slice<byte> v) =>
        crt_Core.mod_Str.mod_Converts.m_FromUtf8(v);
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
    public RustStr m_IntoBoxedStr() => this;

    // `Cow::<str>::into_owned`: `Cow<str>` is `str` in C#. The witnesses are those of the impl
    // `impl<B: ?Sized + ToOwned> Cow<'_, B>`.
    public crt_Alloc.mod_String.s_String m_IntoOwned<W_B_ToOwned, W_B_Owned_Borrow>() => default(crt_Alloc.mod_String.Impl_Core_Convert_From_Ref_str_for_String).m_From(this);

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
