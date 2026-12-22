using System.Linq;
using r2CsRuntime;

namespace VrcGetVpm;

// futures-util StreamExt / TryStreamExt. StreamExt::next is t_Stream.m_Next itself.
// The adapters process one item at a time like Rust; the concurrent ones run on TaskSet.
public static partial class StreamExt
{
    extension<T>(crt_FuturesCore.mod_Stream.t_Stream<T> self)
    {
        public crt_FuturesCore.mod_Stream.t_Stream<U> m_FilterMap<U>(Func<T, RustTask<crt_Core.mod_Option.s_Option<U>>> f) =>
            new FilterMapStream<T, U>(self, f);

        public crt_FuturesCore.mod_Stream.t_Stream<T> m_Filter(Func<T, RustTask<bool>> f) =>
            new FilterMapStream<T, T>(self, async item =>
                await f(item) ? crt_Core.mod_Option.s_Option<T>.v_Some.ctor(item) : crt_Core.mod_Option.s_Option<T>.v_None.instance);

        public crt_FuturesCore.mod_Stream.t_Stream<U> m_Map<U>(Func<T, U> f) =>
            new FilterMapStream<T, U>(self, item =>
                crt_Core.mod_Future.mod_Ready.m_Ready(crt_Core.mod_Option.s_Option<U>.v_Some.ctor(f(item))));
    }

    // `fn collect<C: Default + Extend<Self::Item>>(self) -> Collect<Self, C>`
    public static async RustTask<C> m_Collect<T, C, W_C_Default, W_C_Extend>(this crt_FuturesCore.mod_Stream.t_Stream<T> self)
        where W_C_Default : struct, crt_Core.mod_Default.t_Default<C>
        where W_C_Extend : struct, crt_Core.mod_Iter.mod_Traits.mod_Collect.t_Extend<C, T>
    {
        var collection = default(W_C_Default).m_Default();
        while ((await self.m_Next()).Value is crt_Core.mod_Option.s_Option<T>.v_Some { f_0: var item })
            default(W_C_Extend).m_Extend(collection, Enumerable.Repeat(item, 1).GetEnumerator());
        return collection;
    }

    extension<T, E>(crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<T, E>> self)
    {
        public async RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>> m_TryNext() =>
            (await self.m_Next()).Value switch
            {
                crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>.v_Some { f_0: var item } => item.Value switch
                {
                    crt_Core.mod_Result.s_Result<T, E>.v_Ok { f_0: var value } =>
                        crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Ok.ctor(crt_Core.mod_Option.s_Option<T>.v_Some.ctor(value)),
                    crt_Core.mod_Result.s_Result<T, E>.v_Err { f_0: var error } =>
                        crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Err.ctor(error),
                    _ => throw new InvalidOperationException(),
                },
                _ => crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Ok.ctor(crt_Core.mod_Option.s_Option<T>.v_None.instance),
            };

        // errors pass through
        public crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<U, E>> m_TryFilterMap<U>(
            Func<T, RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<U>, E>>> f) =>
            new FilterMapStream<crt_Core.mod_Result.s_Result<T, E>, crt_Core.mod_Result.s_Result<U, E>>(self, async item => item.Value switch
            {
                crt_Core.mod_Result.s_Result<T, E>.v_Ok { f_0: var value } => (await f(value)).Value switch
                {
                    crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<U>, E>.v_Ok { f_0: var mapped } => mapped.Value switch
                    {
                        crt_Core.mod_Option.s_Option<U>.v_Some { f_0: var u } =>
                            crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<U, E>>.v_Some.ctor(crt_Core.mod_Result.s_Result<U, E>.v_Ok.ctor(u)),
                        _ => crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<U, E>>.v_None.instance,
                    },
                    crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<U>, E>.v_Err { f_0: var error } =>
                        crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<U, E>>.v_Some.ctor(crt_Core.mod_Result.s_Result<U, E>.v_Err.ctor(error)),
                    _ => throw new InvalidOperationException(),
                },
                crt_Core.mod_Result.s_Result<T, E>.v_Err { f_0: var error } =>
                    crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<U, E>>.v_Some.ctor(crt_Core.mod_Result.s_Result<U, E>.v_Err.ctor(error)),
                _ => throw new InvalidOperationException(),
            });

        public crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<U, E>> m_MapOk<U>(Func<T, U> f) =>
            new FilterMapStream<crt_Core.mod_Result.s_Result<T, E>, crt_Core.mod_Result.s_Result<U, E>>(self, item =>
                crt_Core.mod_Future.mod_Ready.m_Ready(crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<U, E>>.v_Some.ctor(item.m_Map(f))));
    }

    // Runs f for the items concurrently, at most limit at once (None or 0: no limit), while reading
    // the stream. Returns the first Err of the stream or of f, cancelling the running ones.
    // `fn try_for_each_concurrent<Fut, F>(self, limit: impl Into<Option<usize>>, f: F)`
    public static async RustTask<crt_Core.mod_Result.s_Result<ValueTuple, E>> m_TryForEachConcurrent<T, E, P_Limit, W_Limit_Into>(
        this crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<T, E>> self,
        P_Limit l_limit_0, Func<T, RustTask<crt_Core.mod_Result.s_Result<ValueTuple, E>>> f)
        where W_Limit_Into : struct, crt_Core.mod_Convert.t_Into<P_Limit, crt_Core.mod_Option.s_Option<nuint>>
    {
        var limit = default(W_Limit_Into).m_Into(l_limit_0);
        var max = limit.Value is crt_Core.mod_Option.s_Option<nuint>.v_Some { f_0: var l and not 0 } ? (ulong)l : ulong.MaxValue;
        var set = new TaskSet();
        RustTask<crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>>? next = null;
        var exhausted = false;
        ulong running = 0;
        try
        {
            while (true)
            {
                if (!exhausted && next == null && running < max) set.Add(next = self.m_Next());

                var completed = await set.NextCompleted();
                if (completed == null) return crt_Core.mod_Result.s_Result<ValueTuple, E>.v_Ok.ctor(default);
                completed.ThrowIfFailed();

                if (completed == next)
                {
                    var item = await next;
                    next = null;
                    switch (item.Value)
                    {
                        case crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>.v_Some { f_0: var result }:
                            switch (result.Value)
                            {
                                case crt_Core.mod_Result.s_Result<T, E>.v_Ok { f_0: var value }:
                                    set.Add(f(value));
                                    running++;
                                    break;
                                case crt_Core.mod_Result.s_Result<T, E>.v_Err { f_0: var error }:
                                    return crt_Core.mod_Result.s_Result<ValueTuple, E>.v_Err.ctor(error);
                            }
                            break;
                        default:
                            exhausted = true;
                            break;
                    }
                }
                else
                {
                    running--;
                    var result = await (RustTask<crt_Core.mod_Result.s_Result<ValueTuple, E>>)completed;
                    if (result.Value is crt_Core.mod_Result.s_Result<ValueTuple, E>.v_Err) return result;
                }
            }
        }
        finally
        {
            set.CancelAll();
        }
    }

    private sealed class FilterMapStream<T, U>(crt_FuturesCore.mod_Stream.t_Stream<T> inner, Func<T, RustTask<crt_Core.mod_Option.s_Option<U>>> f)
        : crt_FuturesCore.mod_Stream.t_Stream<U>
    {
        public async RustTask<crt_Core.mod_Option.s_Option<U>> m_Next()
        {
            while ((await inner.m_Next()).Value is crt_Core.mod_Option.s_Option<T>.v_Some { f_0: var item })
            {
                var mapped = await f(item);
                if (mapped.Value is crt_Core.mod_Option.s_Option<U>.v_Some) return mapped;
            }
            return crt_Core.mod_Option.s_Option<U>.v_None.instance;
        }
    }
}

public static partial class crt_FuturesUtil
{
    public static partial class mod_Stream
    {
        public static partial class mod_FuturesUnordered
        {
            // `impl<Fut> FromIterator<Fut> for FuturesUnordered<Fut>`. The C# type also has the
            // output type, which the struct cannot name: the method infers it, and the struct
            // does not implement the interface (it is only called directly).
            public partial struct Impl_Core_Iter_Traits_Collect_FromIterator_Fut_for_FuturesUnordered_Fut<P_Fut>
            {
                public s_FuturesUnordered<RustTask<T>, T> m_FromIter<T>(IEnumerator<RustTask<T>> iter) =>
                    s_FuturesUnordered<RustTask<T>, T>.m_FromIter(iter);
            }

            // The futures start on the first m_Next after they are pushed, as Rust polls them then.
            // The C# type has the output type as the second type parameter.
            public sealed class s_FuturesUnordered<P_Fut, P_T> : crt_FuturesCore.mod_Stream.t_Stream<P_T>
                where P_Fut : RustTask<P_T>
            {
                private readonly TaskSet _set = new();
                private readonly List<P_Fut> _pushed = new();

                public static s_FuturesUnordered<P_Fut, P_T> m_New() => new();

                public static s_FuturesUnordered<P_Fut, P_T> m_FromIter(IEnumerator<P_Fut> futures)
                {
                    var result = m_New();
                    while (futures.MoveNext()) result.m_Push(futures.Current);
                    return result;
                }

                public void m_Push(P_Fut future) => _pushed.Add(future);

                public nuint m_Len() => (nuint)(_set.Count + _pushed.Count);
                public bool m_IsEmpty() => m_Len() == 0;

                public async RustTask<crt_Core.mod_Option.s_Option<P_T>> m_Next()
                {
                    foreach (var future in _pushed) _set.Add(future);
                    _pushed.Clear();
                    if (await _set.NextCompleted() is not { } completed) return crt_Core.mod_Option.s_Option<P_T>.v_None.instance;
                    return crt_Core.mod_Option.s_Option<P_T>.v_Some.ctor(await (P_Fut)completed);
                }
            }
        }
    }
}
