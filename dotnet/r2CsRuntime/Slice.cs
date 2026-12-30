using System.Collections;
using VrcGetVpm;

namespace r2CsRuntime;

public partial struct Slice<T> : IEnumerable<T>
{
    private union Base(T[])
    {
        public static bool operator ==(Base a, Base b) => (a, b) switch
        {
            (T[] aReal, T[] bReal) => aReal == bReal,
            _ => false
        };
        public static bool operator !=(Base a, Base b) => !(a == b); 
    }

    private Base _base;
    private int _offset;
    private int _len;

    private Slice(Base @base, int offset, int len)
    {
        _base = @base;
        _offset = offset;
        _len = len;
    }

    public int Length => _len;
    public T this[Index index] => m_Get((nuint)index.ToIndex(Length)).m_Unwrap();
    // also used by list patterns, so this avoids m_Get's Option
    public T this[int index] => (uint)index < (uint)_len ? Array[_offset + index] : m_Get((nuint)index).m_Unwrap();

    public static Slice<T> Of(T[] list, int offset, int len) => new Slice<T>(list, offset, len);
    public static implicit operator Slice<T>(T[] list) => new Slice<T>(list, 0, list.Length);

    public bool m_IsEmpty() => _len == 0;
    public nuint m_Len() => (UIntPtr)_len;

    // `default(Slice<T>)` (e.g. `Box<str>::default()` as `default(RustStr)`) is the empty slice
    private T[] Array => _base switch
    {
        T[] ary => ary,
        _ => System.Array.Empty<T>(),
    };

    // the element at `index` without the bounds check of the Rust API
    internal T At(int index) => Array[_offset + index];
    public T[] ToArray()
    {
        var result = new T[_len];
        System.Array.Copy(Array, _offset, result, 0, _len);
        return result;
    }

    public (T[] array, int offset, int len) AsArrayWithOffsets() => (Array, _offset, _len);

    // the methods that compare the elements take the witness of `T: PartialEq`
    bool EqualAt<W_T_PartialEq>(int offset, Slice<T> other) where W_T_PartialEq : struct, VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T>
    {
        for (var i = 0; i < other.Length; i++)
            if (!default(W_T_PartialEq).m_Eq(At(offset + i), other.At(i))) return false;
        return true;
    }

    public crt_Core.mod_Option.s_Option<Slice<T>> m_StripPrefix<W_T_PartialEq>(Slice<T> prefix) where W_T_PartialEq : struct, VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T> =>
        prefix.Length <= Length && EqualAt<W_T_PartialEq>(0, prefix)
            ? crt_Core.mod_Option.s_Option<Slice<T>>.v_Some.ctor(Index(Range<nuint>.NewRangeFrom((nuint)prefix.Length)))
            : crt_Core.mod_Option.s_Option<Slice<T>>.v_None.instance;

    public crt_Core.mod_Option.s_Option<Slice<T>> m_StripSuffix<W_T_PartialEq>(Slice<T> suffix) where W_T_PartialEq : struct, VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T> =>
        suffix.Length <= Length && EqualAt<W_T_PartialEq>(Length - suffix.Length, suffix)
            ? crt_Core.mod_Option.s_Option<Slice<T>>.v_Some.ctor(Index(Range<nuint>.NewRangeTo((nuint)(Length - suffix.Length))))
            : crt_Core.mod_Option.s_Option<Slice<T>>.v_None.instance;

    // `split(|x| ..)`: the parts between the elements that match
    public IEnumerator<Slice<T>> m_Split(Func<T, bool> pred)
    {
        var start = 0;
        for (var i = 0; i < _len; i++)
        {
            if (!pred(At(i))) continue;
            yield return new Slice<T>(_base, _offset + start, i - start);
            start = i + 1;
        }
        yield return new Slice<T>(_base, _offset + start, _len - start);
    }

    public IEnumerator<T> GetEnumerator() => m_Iter();

    public IEnumerator<T> m_Iter() => new SliceIter<T>(Array, _offset, _len);
    // elements are returned by value; mutation of value-type elements is not reflected
    public IEnumerator<T> m_IterMut() => m_Iter();
    public crt_Core.mod_Option.s_Option<T> m_First() => this.m_Iter().m_Next();

    public crt_Core.mod_Option.s_Option<T> m_Last() => m_IsEmpty()
        ? crt_Core.mod_Option.s_Option<T>.v_None.instance
        : crt_Core.mod_Option.s_Option<T>.v_Some.ctor(this.Index(this.m_Len() - 1));

    public crt_Core.mod_Option.s_Option<T> m_Get(nuint index) =>
        index < (nuint)_len
            ? crt_Core.mod_Option.s_Option<T>.v_Some.ctor(Array[_offset + (int)index])
            : crt_Core.mod_Option.s_Option<T>.v_None.instance;

    public crt_Core.mod_Option.s_Option<T> m_GetMut(nuint index) => m_Get(index);

    public crt_Core.mod_Option.s_Option<(T, Slice<T>)> m_SplitFirst() => _len == 0
        ? crt_Core.mod_Option.s_Option<(T, Slice<T>)>.v_None.instance
        : crt_Core.mod_Option.s_Option<(T, Slice<T>)>.v_Some.ctor((Array[_offset], new Slice<T>(_base, _offset + 1, _len - 1)));

    public crt_Core.mod_Option.s_Option<(T, Slice<T>)> m_SplitLast() => _len == 0
        ? crt_Core.mod_Option.s_Option<(T, Slice<T>)>.v_None.instance
        : crt_Core.mod_Option.s_Option<(T, Slice<T>)>.v_Some.ctor((Array[_offset + _len - 1], new Slice<T>(_base, _offset, _len - 1)));

    public crt_Core.mod_Option.s_Option<(T, Slice<T>)> m_SplitFirstMut() => m_SplitFirst();
    public crt_Core.mod_Option.s_Option<(T, Slice<T>)> m_SplitLastMut() => m_SplitLast();

    public void m_Reverse() => System.Array.Reverse(Array, _offset, _len);

    private static int OrderingToInt(crt_Core.mod_Cmp.s_Ordering ordering) => ordering.Value switch
    {
        crt_Core.mod_Cmp.s_Ordering.v_Less => -1,
        crt_Core.mod_Cmp.s_Ordering.v_Greater => 1,
        _ => 0,
    };

    // introsort: not stable, like `sort_unstable_by`
    public void m_SortUnstableBy(Func<T, T, crt_Core.mod_Cmp.s_Ordering> compare) =>
        System.Array.Sort(Array, _offset, _len, Comparer<T>.Create((a, b) => OrderingToInt(compare(a, b))));

    // `OrderBy` is stable
    public void m_SortBy(Func<T, T, crt_Core.mod_Cmp.s_Ordering> compare)
    {
        var comparer = Comparer<T>.Create((a, b) => OrderingToInt(compare(a, b)));
        var sorted = Array.Skip(_offset).Take(_len).OrderBy(x => x, comparer).ToArray();
        System.Array.Copy(sorted, 0, Array, _offset, _len);
    }

    public void m_CopyFromSlice(Slice<T> src)
    {
        if (src._len != _len)
            throw new PanicException($"source slice length ({src._len}) does not match destination slice length ({_len})");
        System.Array.Copy(src.Array, src._offset, Array, _offset, _len);
    }

    public (Slice<T>, Slice<T>) m_SplitAt(nuint index)
    {
        if (index > (nuint)_len) throw  new IndexOutOfRangeException();
        var asInt = (int)index;
        return (
            new Slice<T>(_base, _offset, asInt),
            new Slice<T>(_base, _offset + asInt, _len - asInt)
        );
    }

    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

    public Slice<T> Index(Range<nuint> range)
    {
        var (idx, end) = range.GetIndexRage(m_Len());
        return new(_base, _offset + (int)idx, (int)(end - idx));
    }

    // a place: `a[i] = v` assigns through it
    public ref T Index(nuint index)
    {
        if (index >= (nuint)_len)
            throw new PanicException($"index out of bounds: the len is {_len} but the index is {index}");
        return ref Array[_offset + (int)index];
    }
    
    // slices of `chunkSize`, the last one shorter
    public IEnumerator<Slice<T>> m_Chunks(nuint chunkSize)
    {
        if (chunkSize == 0) throw new PanicException("chunk size must be non-zero");
        var size = chunkSize > int.MaxValue ? int.MaxValue : (int)chunkSize;
        for (int i = 0; i < _len; i += size)
            yield return new (_base, _offset + i, Math.Min(size, _len - i));
    }

    public IEnumerator<Slice<T>> m_Windows(nuint windowLen)
    {
        if (windowLen > int.MaxValue) throw new PanicException("Size Exceeds");
        if (windowLen == 0) throw new PanicException("Window Len 0");
        var windowLenInt = (int)windowLen;

        for (int i = 0; i + windowLenInt <= _len; i++)
        {
            yield return new (_base, _offset + i, windowLenInt);
        }
    }

    public crt_Core.mod_Option.s_Option<(nuint f_start, nuint f_end)> m_SubsliceRange(Slice<T> subslice)
    {
        if (subslice._base != this._base)
            return crt_Core.mod_Option.s_Option<(nuint f_start, nuint f_end)>.v_None.instance;
        // return None if the subslice is larger than me
        if (subslice._offset < this._offset) return crt_Core.mod_Option.s_Option<(nuint f_start, nuint f_end)>.v_None.instance;
        var subsliceEnd = subslice._offset + subslice._len;
        var thisEnd = this._offset + this._len;
        if (thisEnd < subsliceEnd) return crt_Core.mod_Option.s_Option<(nuint f_start, nuint f_end)>.v_None.instance;
        return crt_Core.mod_Option.s_Option<(nuint f_start, nuint f_end)>.v_Some.ctor((
            (nuint)(subslice._offset - this._offset), (nuint)(subsliceEnd - this._offset)));
    }

    public bool m_Contains<W_T_PartialEq>(T x) where W_T_PartialEq : struct, VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T>
    {
        for (var i = 0; i < Length; i++)
        {
            if (default(W_T_PartialEq).m_Eq(x, At(i))) return true;
        }
        return false;
    }

    public bool m_StartsWith<W_T_PartialEq>(Slice<T> slice) where W_T_PartialEq : struct, VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T> =>
        slice.Length <= Length && EqualAt<W_T_PartialEq>(0, slice);

    public bool m_EndsWith<W_T_PartialEq>(Slice<T> slice) where W_T_PartialEq : struct, VrcGetVpm.crt_Core.mod_Cmp.t_PartialEq<T, T> =>
        slice.Length <= Length && EqualAt<W_T_PartialEq>(Length - slice.Length, slice);

    // like Rust's splitn: at most maxCount pieces, the last one holds the rest
    public IEnumerator<Slice<T>> m_Splitn(nuint maxCount, Func<T, bool> func)
    {
        if (maxCount == 0) yield break;
        int before = 0;
        nuint count = 1;
        for (int i = 0; i < Length && count < maxCount; i++)
        {
            if (func(this[i]))
            {
                yield return Index(Range<nuint>.NewRange((nuint)before, (nuint)i));
                before = i + 1;
                count++;
            }
        }
        yield return Index(Range<nuint>.NewRangeFrom((nuint)before));
    }

    // like Rust's rsplitn: pieces from the end, the last one holds the rest
    public IEnumerator<Slice<T>> m_Rsplitn(nuint maxCount, Func<T, bool> func)
    {
        if (maxCount == 0) yield break;
        int end = Length;
        nuint count = 1;
        for (int i = Length - 1; i >= 0 && count < maxCount; i--)
        {
            if (func(this[i]))
            {
                yield return Index(Range<nuint>.NewRange((nuint)(i + 1), (nuint)end));
                end = i;
                count++;
            }
        }
        yield return Index(Range<nuint>.NewRangeTo((nuint)end));
    }
}

public partial struct Slice<T>
{
    // `Cow::Owned` of `Cow<[T]>`, which is `[T]` in C# (as `RustStr.v_Owned` for `Cow<str>`)
    public static class v_Owned
    {
        public static Slice<T> ctor(crt_Alloc.mod_Vec.s_Vec<T> data) => data.m_AsSlice();
    }
}

// The transpiler matches byte string literal patterns (`b"abc"`) as `{ByteChars:"abc"}`: a char per
// byte, so the strings are equal exactly when the bytes are. RustStr.ByteChars is the same for `str` patterns.
public static class ByteStringPattern
{
    extension(Slice<byte> self)
    {
        public string ByteChars
        {
            get
            {
                var (array, offset, len) = self.AsArrayWithOffsets();
                return ToByteChars(array, offset, len);
            }
        }
    }

    extension(byte[] self)
    {
        public string ByteChars => ToByteChars(self, 0, self.Length);
    }

    // (Encoding.Latin1 maps bytes to chars the same way, but is not in netstandard2.0)
    private static string ToByteChars(byte[] array, int offset, int len)
    {
        var chars = new char[len];
        for (var i = 0; i < len; i++) chars[i] = (char)array[offset + i];
        return new string(chars);
    }
}
