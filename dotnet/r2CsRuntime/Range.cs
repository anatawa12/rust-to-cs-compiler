namespace r2CsRuntime;

public struct Range<T>
{
    private readonly T? _lower;
    private readonly T? _upper;
    private readonly byte _bounds;

    public Bound LowerBound => (Bound)(_bounds & 0xF);
    public T Lower => LowerBound != Bound.Unbounded ? _lower! : ThrowUnbounded("lower");

    public Bound UpperBound => (Bound)((_bounds >> 4) & 0xF);
    public T Upper => UpperBound != Bound.Unbounded ? _upper! : ThrowUnbounded("upper");

    static T ThrowUnbounded(string lower) => throw new Exception($"{lower} is unbounded");

    public enum Bound : byte
    {
        Unbounded,
        Inclusive,
        Exclusive,
    }

    private Range(T? lower, Bound lowerBound, T? upper, Bound upperBound)
    {
        _lower = lower;
        _upper = upper;
        _bounds = (byte)((int)lowerBound | (int)upperBound << 4);
    }

    // start..end
    public static Range<T> NewRange(T start, T end) => new(start, Bound.Inclusive, end, Bound.Exclusive);
    // start..=end
    public static Range<T> NewRangeInclusive(T start, T end) => new(start, Bound.Inclusive, end, Bound.Inclusive);
    // start..
    public static Range<T> NewRangeFrom(T start) => new(start, Bound.Inclusive, default, Bound.Unbounded);
    // ..end
    public static Range<T> NewRangeTo(T end) => new(default, Bound.Unbounded, end, Bound.Exclusive);
    // ..=end
    public static Range<T> NewRangeToInclusive(T end) => new (default, Bound.Unbounded, end, Bound.Inclusive);

    public static implicit operator Range<T>(RangeFull full) => new(default, Bound.Unbounded, default, Bound.Unbounded);
}

public struct RangeFull
{
    // ..
    public static RangeFull NewRangeFull() => default;
}

public static class RangeExt
{
    // `for i in a..b` and friends, and the iterator of a range; `a..` runs until the counter would
    // overflow, like Rust (which panics there)
    private static IEnumerator<T> Iterate<T>(Range<T> self, Func<T, T, bool> less, Func<T, T> next, T min, T max)
    {
        T i;
        switch (self.LowerBound)
        {
            case Range<T>.Bound.Inclusive:
                i = self.Lower;
                break;
            case Range<T>.Bound.Exclusive:
                if (!less(self.Lower, max)) yield break;
                i = next(self.Lower);
                break;
            default:
                i = min;
                break;
        }
        while (true)
        {
            switch (self.UpperBound)
            {
                case Range<T>.Bound.Exclusive when !less(i, self.Upper):
                case Range<T>.Bound.Inclusive when less(self.Upper, i):
                    yield break;
            }
            yield return i;
            if (!less(i, max)) yield break;
            i = next(i);
        }
    }

    extension(Range<sbyte> self)
    {
        public IEnumerator<sbyte> GetEnumerator() => Iterate(self, (a, b) => a < b, x => (sbyte)(x + 1), sbyte.MinValue, sbyte.MaxValue);
    }

    extension(Range<byte> self)
    {
        public IEnumerator<byte> GetEnumerator() => Iterate(self, (a, b) => a < b, x => (byte)(x + 1), byte.MinValue, byte.MaxValue);
    }

    extension(Range<short> self)
    {
        public IEnumerator<short> GetEnumerator() => Iterate(self, (a, b) => a < b, x => (short)(x + 1), short.MinValue, short.MaxValue);
    }

    extension(Range<ushort> self)
    {
        public IEnumerator<ushort> GetEnumerator() => Iterate(self, (a, b) => a < b, x => (ushort)(x + 1), ushort.MinValue, ushort.MaxValue);
    }

    extension(Range<int> self)
    {
        public IEnumerator<int> GetEnumerator() => Iterate(self, (a, b) => a < b, x => x + 1, int.MinValue, int.MaxValue);
    }

    extension(Range<uint> self)
    {
        public IEnumerator<uint> GetEnumerator() => Iterate(self, (a, b) => a < b, x => x + 1, uint.MinValue, uint.MaxValue);
    }

    extension(Range<long> self)
    {
        public IEnumerator<long> GetEnumerator() => Iterate(self, (a, b) => a < b, x => x + 1, long.MinValue, long.MaxValue);
    }

    extension(Range<ulong> self)
    {
        public IEnumerator<ulong> GetEnumerator() => Iterate(self, (a, b) => a < b, x => x + 1, ulong.MinValue, ulong.MaxValue);
    }

    extension(Range<nuint> self)
    {
        public IEnumerator<nuint> GetEnumerator() => Iterate<nuint>(self, (a, b) => a < b, x => x + 1, 0, unchecked((nuint)(-1)));

        internal (nuint begin, nuint end) GetIndexRage(nuint len)
        {
            nuint lower;
            switch (self.LowerBound)
            {
                case Range<nuint>.Bound.Unbounded:
                    lower = 0;
                    break;
                case Range<nuint>.Bound.Inclusive:
                    lower = self.Lower;
                    break;
                case Range<nuint>.Bound.Exclusive:
                    lower = self.Lower + 1;
                    break;
                default:
                    throw new ArgumentOutOfRangeException();
            }
            nuint upper;
            switch (self.UpperBound)
            {
                case Range<nuint>.Bound.Unbounded:
                    upper = len;
                    break;
                case Range<nuint>.Bound.Inclusive:
                    upper = self.Upper + 1;
                    break;
                case Range<nuint>.Bound.Exclusive:
                    upper = self.Upper;
                    break;
                default:
                    throw new ArgumentOutOfRangeException();
            }
            if (lower > len || upper > len) throw new IndexOutOfRangeException();
            if (upper < lower) throw new PanicException("Index inverse.");

            return (lower, upper);
        }
    }
}
