#nullable enable
using System;
using System.Collections.Generic;
using r2CsRuntime;

namespace VrcGetVpm;

// Rust iterators are `IEnumerator<T>` (Iterator is always trait-first) and `IntoIterator` is
// `IEnumerable<T>`. The methods of `Iterator` are extension methods here.
//
// Like Rust, consumers that may stop early (`next`, `find`, `any`, `position`, ...) leave the
// iterator advanced and usable. Adapters dispose their source only once it is exhausted.

/// `IntoIterator` for `IEnumerable`, and `foreach` over iterators.
public static class IterableExt
{
    public static IEnumerator<T> m_Iter<T>(this IEnumerable<T> self) => self.GetEnumerator();
    public static IEnumerator<T> m_IntoIter<T>(this IEnumerable<T> self) => self.GetEnumerator();

    /// Makes `foreach` work over an iterator.
    public static IEnumerator<T> GetEnumerator<T>(this IEnumerator<T> iterator) => iterator;
}

public static class IteratorExt
{
    extension<T>(IEnumerator<T> self)
    {
        public IEnumerator<T> m_IntoIter() => self;

        // `DoubleEndedIterator` / `ExactSizeIterator`: of the iterators of slices and `Vec`s only
        public crt_Core.mod_Option.s_Option<T> m_NextBack() => self is SliceIter<T> slice
            ? slice.NextBack()
            : throw new NotSupportedException($"next_back of {self.GetType()}");

        public nuint m_Len() => self is SliceIter<T> slice
            ? slice.Len
            : throw new NotSupportedException($"len of {self.GetType()}");

        public (nuint, crt_Core.mod_Option.s_Option<nuint>) m_SizeHint() =>
            (0, crt_Core.mod_Option.s_Option<nuint>.v_None.instance);

        public crt_Core.mod_Option.s_Option<T> m_Next() => self.MoveNext()
            ? crt_Core.mod_Option.s_Option<T>.v_Some.ctor(self.Current)
            : crt_Core.mod_Option.s_Option<T>.v_None.instance;

        // the iterator itself, as an `IEnumerator` is a reference, but not disposed by the adapters
        // and loops that consume it
        public IEnumerator<T> m_ByRef() => IterHelper.Borrowed(self);

        public nuint m_Count()
        {
            nuint count = 0;
            while (self.MoveNext()) count++;
            return count;
        }

        // adapters

        public IEnumerator<T> m_Skip(nuint n)
        {
            using var inner = self;
            for (nuint i = 0; i < n; i++)
                if (!inner.MoveNext())
                    yield break;
            while (inner.MoveNext()) yield return inner.Current;
        }

        // the first item, then every `step`-th one
        public IEnumerator<T> m_StepBy(nuint step)
        {
            if (step == 0) throw new PanicException("assertion failed: step != 0");
            using var inner = self;
            if (!inner.MoveNext()) yield break;
            yield return inner.Current;
            while (true)
            {
                for (nuint i = 0; i < step; i++)
                    if (!inner.MoveNext())
                        yield break;
                yield return inner.Current;
            }
        }

        public IEnumerator<(T, U)> m_Zip<U>(IEnumerator<U> other)
        {
            using var inner = self;
            using var second = other;
            while (inner.MoveNext() && second.MoveNext())
                yield return (inner.Current, second.Current);
        }

        // takes no more than `n` from the iterator, as the rest may be used by `by_ref`
        public IEnumerator<T> m_Take(nuint n)
        {
            using var inner = self;
            for (nuint i = 0; i < n && inner.MoveNext(); i++)
                yield return inner.Current;
        }

        // `try_for_each` for `R: Try<Output = ()>`: `Result`
        public crt_Core.mod_Result.s_Result<ValueTuple, E> m_TryForEach<E>(Func<T, crt_Core.mod_Result.s_Result<ValueTuple, E>> f)
        {
            while (self.MoveNext())
            {
                var result = f(self.Current);
                if (result is not crt_Core.mod_Result.s_Result<ValueTuple, E>.v_Ok)
                    return result;
            }
            return crt_Core.mod_Result.s_Result<ValueTuple, E>.v_Ok.ctor(default);
        }

        // `try_fold` for `R: Try<Output = B>` (`Try` is unstable, without a witness): `Option` and
        // `Result`
        public crt_Core.mod_Option.s_Option<B> m_TryFold<B>(B init, Func<B, T, crt_Core.mod_Option.s_Option<B>> f)
        {
            var acc = init;
            while (self.MoveNext())
            {
                if (f(acc, self.Current) is crt_Core.mod_Option.s_Option<B>.v_Some { f_0: var next })
                    acc = next;
                else
                    return crt_Core.mod_Option.s_Option<B>.v_None.instance;
            }
            return crt_Core.mod_Option.s_Option<B>.v_Some.ctor(acc);
        }

        public crt_Core.mod_Result.s_Result<B, E> m_TryFold<B, E>(B init, Func<B, T, crt_Core.mod_Result.s_Result<B, E>> f)
        {
            var acc = init;
            while (self.MoveNext())
            {
                switch (f(acc, self.Current))
                {
                    case crt_Core.mod_Result.s_Result<B, E>.v_Ok { f_0: var next }:
                        acc = next;
                        break;
                    case var error:
                        return error;
                }
            }
            return crt_Core.mod_Result.s_Result<B, E>.v_Ok.ctor(acc);
        }

        public void m_ForEach(Action<T> f)
        {
            using var inner = self;
            while (inner.MoveNext()) f(inner.Current);
        }

        public IEnumerator<R> m_Map<R>(Func<T, R> map)
        {
            using var inner = self;
            while (inner.MoveNext()) yield return map(inner.Current);
        }

        // the C# enumerators keep returning `false` from `MoveNext` at the end
        // a C# iterator returns `false` after its end, though the bridge of a transpiled Rust
        // iterator calls `next` again
        public IEnumerator<T> m_Fuse()
        {
            using var inner = self;
            while (inner.MoveNext()) yield return inner.Current;
        }

        public IEnumerator<(nuint, T)> m_Enumerate()
        {
            nuint index = 0;
            while (self.MoveNext()) yield return (index++, self.Current);
        }

        public crt_Core.mod_Option.s_Option<R> m_FindMap<R>(Func<T, crt_Core.mod_Option.s_Option<R>> f)
        {
            while (self.MoveNext())
                if (f(self.Current) is crt_Core.mod_Option.s_Option<R>.v_Some some) return some;
            return crt_Core.mod_Option.s_Option<R>.v_None.instance;
        }

        // the last of the greatest, as Rust's `max_by`
        public crt_Core.mod_Option.s_Option<T> m_MaxBy(Func<T, T, crt_Core.mod_Cmp.s_Ordering> compare)
        {
            if (!self.MoveNext()) return crt_Core.mod_Option.s_Option<T>.v_None.instance;
            var max = self.Current;
            while (self.MoveNext())
                if (compare(max, self.Current) is not crt_Core.mod_Cmp.s_Ordering.v_Greater) max = self.Current;
            return crt_Core.mod_Option.s_Option<T>.v_Some.ctor(max);
        }

        public IEnumerator<T> m_Filter(Func<T, bool> filter)
        {
            using var inner = self;
            while (inner.MoveNext())
                if (filter(inner.Current))
                    yield return inner.Current;
        }

        public IEnumerator<R> m_FilterMap<R>(Func<T, crt_Core.mod_Option.s_Option<R>> map)
        {
            using var inner = self;
            while (inner.MoveNext())
                if (map(inner.Current) is crt_Core.mod_Option.s_Option<R>.v_Some { f_0: var value })
                    yield return value;
        }

        public IEnumerator<R> m_FlatMap<R>(Func<T, IEnumerator<R>> map)
        {
            using var inner = self;
            while (inner.MoveNext())
            {
                using var items = map(inner.Current);
                while (items.MoveNext()) yield return items.Current;
            }
        }

        // `IntoIterator` results, including `Option`
        public IEnumerator<R> m_FlatMap<R>(Func<T, IEnumerable<R>> map) =>
            self.m_FlatMap(x => map(x).GetEnumerator());

        public IEnumerator<T> m_Chain(IEnumerator<T> other)
        {
            using (var first = self)
                while (first.MoveNext()) yield return first.Current;
            using (var second = other)
                while (second.MoveNext()) yield return second.Current;
        }

        public IEnumerator<T> m_Chain(IEnumerable<T> other) => self.m_Chain(other.GetEnumerator());

        public IEnumerator<T> m_Copied() => self;


        // consumers

        public crt_Core.mod_Option.s_Option<T> m_Find(Func<T, bool> predicate)
        {
            while (self.MoveNext())
                if (predicate(self.Current))
                    return crt_Core.mod_Option.s_Option<T>.v_Some.ctor(self.Current);
            return crt_Core.mod_Option.s_Option<T>.v_None.instance;
        }

        public crt_Core.mod_Option.s_Option<nuint> m_Position(Func<T, bool> predicate)
        {
            nuint index = 0;
            while (self.MoveNext())
            {
                if (predicate(self.Current))
                    return crt_Core.mod_Option.s_Option<nuint>.v_Some.ctor(index);
                index++;
            }
            return crt_Core.mod_Option.s_Option<nuint>.v_None.instance;
        }

        public bool m_Any(Func<T, bool> predicate)
        {
            while (self.MoveNext())
                if (predicate(self.Current))
                    return true;
            return false;
        }

        public bool m_All(Func<T, bool> predicate)
        {
            while (self.MoveNext())
                if (!predicate(self.Current))
                    return false;
            return true;
        }

        public crt_Core.mod_Option.s_Option<T> m_Last()
        {
            if (!self.MoveNext()) return crt_Core.mod_Option.s_Option<T>.v_None.instance;
            var value = self.Current;
            while (self.MoveNext()) value = self.Current;
            return crt_Core.mod_Option.s_Option<T>.v_Some.ctor(value);
        }

        public crt_Core.mod_Option.s_Option<T> m_Reduce(Func<T, T, T> reducer)
        {
            if (!self.MoveNext()) return crt_Core.mod_Option.s_Option<T>.v_None.instance;
            var cursor = self.Current;
            while (self.MoveNext())
                cursor = reducer(cursor, self.Current);
            return crt_Core.mod_Option.s_Option<T>.v_Some.ctor(cursor);
        }
    }

    extension<T>(IEnumerator<IEnumerator<T>> self)
    {
        public IEnumerator<T> m_Flatten() => self.m_FlatMap(x => x);
    }

    // `IntoIterator` items, including `Option`
    extension<T>(IEnumerator<IEnumerable<T>> self)
    {
        public IEnumerator<T> m_Flatten() => self.m_FlatMap(x => x.GetEnumerator());
    }

    extension<T>(IEnumerator<crt_Core.mod_Option.s_Option<T>> self)
    {
        public IEnumerator<T> m_Flatten() => self.m_FlatMap(x => x.GetEnumerator());
    }
}

/// `Iterator::sum` / `product` of the primitive numbers (`impl Sum<T> for T` and `Sum<&T>`, which is
/// the same C# type). The result type is not in the call (`sum::<S>()` is emitted as `m_Sum()`), so it
/// is the element type, as for every numeric `Sum` impl. Overflow wraps (unchecked C#), as Rust in
/// release builds.
/// The methods of `Iterator` with witnesses: the transpiler gives the type arguments of the
/// method, which a method of an `extension` block cannot take with those of the block.
public static class IteratorWitnessExt
{
    // The methods with witnesses take the item type first (see `erased_receiver_type_arg`).

    // `T` of `Iterator<Item = &T>` is the item: C# has no references
    public static IEnumerator<T> m_Cloned<Item, T, W_T_Clone>(this IEnumerator<T> self)
        where W_T_Clone : struct, crt_Core.mod_Clone.t_Clone<T> =>
        self.m_Map(x => default(W_T_Clone).m_Clone(x));

    /// Returns the last element with the maximum key, like Rust. `fn max_by_key<B: Ord, F>`.
    public static crt_Core.mod_Option.s_Option<T> m_MaxByKey<T, B, W_B_Ord>(
        this IEnumerator<T> self, Func<T, B> keySelector)
        where W_B_Ord : struct, crt_Core.mod_Cmp.t_Ord<B>, crt_Core.mod_Cmp.t_Eq<B>, crt_Core.mod_Cmp.t_PartialOrd<B, B>, crt_Core.mod_Cmp.t_PartialEq<B, B>
    {
        if (!self.MoveNext()) return crt_Core.mod_Option.s_Option<T>.v_None.instance;
        var best = self.Current;
        var bestKey = keySelector(best);
        while (self.MoveNext())
        {
            var key = keySelector(self.Current);
            if (!default(W_B_Ord).m_Cmp(key, bestKey).m_IsLt())
            {
                best = self.Current;
                bestKey = key;
            }
        }
        return crt_Core.mod_Option.s_Option<T>.v_Some.ctor(best);
    }
}

public static class IteratorSumExt
{
    extension(IEnumerator<sbyte> self)
    {
        public sbyte m_Sum()
        {
            sbyte result = 0;
            while (self.MoveNext()) result = (sbyte)(result + self.Current);
            return result;
        }

        public sbyte m_Product()
        {
            sbyte result = 1;
            while (self.MoveNext()) result = (sbyte)(result * self.Current);
            return result;
        }
    }

    extension(IEnumerator<short> self)
    {
        public short m_Sum()
        {
            short result = 0;
            while (self.MoveNext()) result = (short)(result + self.Current);
            return result;
        }

        public short m_Product()
        {
            short result = 1;
            while (self.MoveNext()) result = (short)(result * self.Current);
            return result;
        }
    }

    extension(IEnumerator<int> self)
    {
        public int m_Sum()
        {
            int result = 0;
            while (self.MoveNext()) result = result + self.Current;
            return result;
        }

        public int m_Product()
        {
            int result = 1;
            while (self.MoveNext()) result = result * self.Current;
            return result;
        }
    }

    extension(IEnumerator<long> self)
    {
        public long m_Sum()
        {
            long result = 0;
            while (self.MoveNext()) result = result + self.Current;
            return result;
        }

        public long m_Product()
        {
            long result = 1;
            while (self.MoveNext()) result = result * self.Current;
            return result;
        }
    }

    extension(IEnumerator<nint> self)
    {
        public nint m_Sum()
        {
            nint result = 0;
            while (self.MoveNext()) result = result + self.Current;
            return result;
        }

        public nint m_Product()
        {
            nint result = 1;
            while (self.MoveNext()) result = result * self.Current;
            return result;
        }
    }

    extension(IEnumerator<byte> self)
    {
        public byte m_Sum()
        {
            byte result = 0;
            while (self.MoveNext()) result = (byte)(result + self.Current);
            return result;
        }

        public byte m_Product()
        {
            byte result = 1;
            while (self.MoveNext()) result = (byte)(result * self.Current);
            return result;
        }
    }

    extension(IEnumerator<ushort> self)
    {
        public ushort m_Sum()
        {
            ushort result = 0;
            while (self.MoveNext()) result = (ushort)(result + self.Current);
            return result;
        }

        public ushort m_Product()
        {
            ushort result = 1;
            while (self.MoveNext()) result = (ushort)(result * self.Current);
            return result;
        }
    }

    extension(IEnumerator<uint> self)
    {
        public uint m_Sum()
        {
            uint result = 0;
            while (self.MoveNext()) result = result + self.Current;
            return result;
        }

        public uint m_Product()
        {
            uint result = 1;
            while (self.MoveNext()) result = result * self.Current;
            return result;
        }
    }

    extension(IEnumerator<ulong> self)
    {
        public ulong m_Sum()
        {
            ulong result = 0;
            while (self.MoveNext()) result = result + self.Current;
            return result;
        }

        public ulong m_Product()
        {
            ulong result = 1;
            while (self.MoveNext()) result = result * self.Current;
            return result;
        }
    }

    extension(IEnumerator<nuint> self)
    {
        public nuint m_Sum()
        {
            nuint result = 0;
            while (self.MoveNext()) result = result + self.Current;
            return result;
        }

        public nuint m_Product()
        {
            nuint result = 1;
            while (self.MoveNext()) result = result * self.Current;
            return result;
        }
    }

    extension(IEnumerator<float> self)
    {
        public float m_Sum()
        {
            float result = 0;
            while (self.MoveNext()) result = result + self.Current;
            return result;
        }

        public float m_Product()
        {
            float result = 1;
            while (self.MoveNext()) result = result * self.Current;
            return result;
        }
    }

    extension(IEnumerator<double> self)
    {
        public double m_Sum()
        {
            double result = 0;
            while (self.MoveNext()) result = result + self.Current;
            return result;
        }

        public double m_Product()
        {
            double result = 1;
            while (self.MoveNext()) result = result * self.Current;
            return result;
        }
    }

}

/// Shared parts of `FromIterator` impls.
/// The iterator of a slice or a `Vec`: the elements of `array[front..back]`, from both ends.
public sealed class SliceIter<T> : IEnumerator<T>
{
    private readonly T[] _array;
    private int _front;
    private int _back;
    private T _current = default!;

    public SliceIter(T[] array, int offset, int length)
    {
        _array = array;
        _front = offset;
        _back = offset + length;
    }

    public nuint Len => (nuint)(_back - _front);

    public bool MoveNext()
    {
        if (_front >= _back) return false;
        _current = _array[_front++];
        return true;
    }

    public crt_Core.mod_Option.s_Option<T> NextBack() => _front < _back
        ? crt_Core.mod_Option.s_Option<T>.v_Some.ctor(_array[--_back])
        : crt_Core.mod_Option.s_Option<T>.v_None.instance;

    public T Current => _current;
    object? System.Collections.IEnumerator.Current => _current;
    public void Reset() => throw new NotSupportedException();
    public void Dispose() { }
}

public static class IterHelper
{
    /// `&mut I` of an iterator: the iterator, which the consumer (`foreach`, an adapter) does not
    /// dispose, as it is still used after.
    public static IEnumerator<T> Borrowed<T>(IEnumerator<T> iterator) =>
        iterator as BorrowedEnumerator<T> ?? new BorrowedEnumerator<T>(iterator);

    private sealed class BorrowedEnumerator<T>(IEnumerator<T> inner) : IEnumerator<T>
    {
        public T Current => inner.Current;
        object? System.Collections.IEnumerator.Current => inner.Current;
        public bool MoveNext() => inner.MoveNext();
        public void Reset() => inner.Reset();
        public void Dispose() { }
    }

    /// `impl<A, E, V: FromIterator<A>> FromIterator<Result<A, E>> for Result<V, E>`:
    /// collects the `Ok` values with `fromIter` until the first `Err`, which is returned instead.
    public static crt_Core.mod_Result.s_Result<C, E> CollectResult<A, E, C>(
        IEnumerator<crt_Core.mod_Result.s_Result<A, E>> iterator, Func<IEnumerator<A>, C> fromIter)
    {
        var error = new Slot<E>();
        var collected = fromIter(ShuntResult(iterator, error));
        return error.Has
            ? crt_Core.mod_Result.s_Result<C, E>.v_Err.ctor(error.Value)
            : crt_Core.mod_Result.s_Result<C, E>.v_Ok.ctor(collected);
    }

    /// `impl<A, V: FromIterator<A>> FromIterator<Option<A>> for Option<V>`:
    /// collects the `Some` values with `fromIter`; `None` if any item is `None`.
    public static crt_Core.mod_Option.s_Option<C> CollectOption<A, C>(
        IEnumerator<crt_Core.mod_Option.s_Option<A>> iterator, Func<IEnumerator<A>, C> fromIter)
    {
        var none = new Slot<ValueTuple>();
        var collected = fromIter(ShuntOption(iterator, none));
        return none.Has
            ? crt_Core.mod_Option.s_Option<C>.v_None.instance
            : crt_Core.mod_Option.s_Option<C>.v_Some.ctor(collected);
    }

    private sealed class Slot<T>
    {
        public bool Has;
        public T Value = default!;
    }

    private static IEnumerator<A> ShuntResult<A, E>(IEnumerator<crt_Core.mod_Result.s_Result<A, E>> iterator, Slot<E> error)
    {
        using var inner = iterator;
        while (inner.MoveNext())
        {
            switch (inner.Current)
            {
                case crt_Core.mod_Result.s_Result<A, E>.v_Ok { f_0: var value }:
                    yield return value;
                    break;
                case crt_Core.mod_Result.s_Result<A, E>.v_Err { f_0: var err }:
                    error.Has = true;
                    error.Value = err;
                    yield break;
            }
        }
    }

    private static IEnumerator<A> ShuntOption<A>(IEnumerator<crt_Core.mod_Option.s_Option<A>> iterator, Slot<ValueTuple> none)
    {
        using var inner = iterator;
        while (inner.MoveNext())
        {
            if (inner.Current is crt_Core.mod_Option.s_Option<A>.v_Some { f_0: var value })
            {
                yield return value;
            }
            else
            {
                none.Has = true;
                yield break;
            }
        }
    }
}
