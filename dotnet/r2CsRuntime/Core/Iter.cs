#nullable enable
using System;
using System.Collections.Generic;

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

        public (nuint, crt_Core.mod_Option.s_Option<nuint>) m_SizeHint() =>
            (0, crt_Core.mod_Option.s_Option<nuint>.v_None.instance);

        public crt_Core.mod_Option.s_Option<T> m_Next() => self.MoveNext()
            ? crt_Core.mod_Option.s_Option<T>.v_Some.ctor(self.Current)
            : crt_Core.mod_Option.s_Option<T>.v_None.instance;

        // adapters

        public IEnumerator<R> m_Map<R>(Func<T, R> map)
        {
            using var inner = self;
            while (inner.MoveNext()) yield return map(inner.Current);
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

        public IEnumerator<T> m_Cloned() => self.m_Map(TraitHelper.Clone);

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

        /// Returns the last element with the maximum key, like Rust.
        public crt_Core.mod_Option.s_Option<T> m_MaxByKey<K>(Func<T, K> keySelector)
        {
            if (!self.MoveNext()) return crt_Core.mod_Option.s_Option<T>.v_None.instance;
            var best = self.Current;
            var bestKey = keySelector(best);
            while (self.MoveNext())
            {
                var key = keySelector(self.Current);
                if (!TraitHelper.Cmp(key, bestKey).m_IsLt())
                {
                    best = self.Current;
                    bestKey = key;
                }
            }
            return crt_Core.mod_Option.s_Option<T>.v_Some.ctor(best);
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

/// Shared parts of `FromIterator` impls.
public static class IterHelper
{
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
