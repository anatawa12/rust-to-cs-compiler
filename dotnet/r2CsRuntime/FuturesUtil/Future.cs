using r2CsRuntime;

namespace VrcGetVpm;

// futures-util future: the futures run concurrently on TaskSet.
// When one fails (or the whole is cancelled), the others are cancelled as Rust drops them.
public static partial class crt_FuturesUtil
{
    public static partial class mod_Future
    {
        public static partial class mod_JoinAll
        {
#if R2CS_CS_LISTS
            public static async RustTask<List<T>> m_JoinAll<T>(IEnumerator<RustTask<T>> futures)
#else
            public static async RustTask<crt_Alloc.mod_Vec.s_Vec<T>> m_JoinAll<T>(IEnumerator<RustTask<T>> futures)
#endif
            {
                var tasks = new List<RustTask<T>>();
                while (futures.MoveNext()) tasks.Add(futures.Current);

                var set = new TaskSet();
                try
                {
                    foreach (var task in tasks) set.Add(task);
                    while (await set.NextCompleted() is { } completed) completed.ThrowIfFailed();
                }
                finally
                {
                    set.CancelAll();
                }

                var results = new T[tasks.Count];
                for (var i = 0; i < results.Length; i++) results[i] = await tasks[i];
#if R2CS_CS_LISTS
                return new List<T>(results);
#else
                return new crt_Alloc.mod_Vec.s_Vec<T>(results);
#endif
            }
        }

        public static partial class mod_Join
        {
            public static async RustTask<(T1, T2)> m_Join<T1, T2>(RustTask<T1> future1, RustTask<T2> future2)
            {
                var set = new TaskSet();
                try
                {
                    set.Add(future1);
                    set.Add(future2);
                    while (await set.NextCompleted() is { } completed) completed.ThrowIfFailed();
                }
                finally
                {
                    set.CancelAll();
                }

                return (await future1, await future2);
            }
        }

        public static partial class mod_TryJoin
        {
            // throws the first Err without waiting for the other
            public static async RustTask<(T1, T2)> m_TryJoin<T1, E, T2>(
                RustTask<crt_Core.mod_Result.s_Result<T1, E>> future1, RustTask<crt_Core.mod_Result.s_Result<T2, E>> future2)
            {
                var set = new TaskSet();
                try
                {
                    set.Add(future1);
                    set.Add(future2);
                    while (await set.NextCompleted() is { } completed)
                    {
                        completed.ThrowIfFailed();
                        if (completed == future1 ? IsErr(await future1, out var error) : IsErr(await future2, out error))
                            throw RustError.Of(error);
                    }
                }
                finally
                {
                    set.CancelAll();
                }

                return (Ok(await future1), Ok(await future2));

                static T Ok<T>(crt_Core.mod_Result.s_Result<T, E> result) =>
                    ((crt_Core.mod_Result.s_Result<T, E>.v_Ok)result.Value).f_0;
            }

            private static bool IsErr<T, E>(crt_Core.mod_Result.s_Result<T, E> result, out E error)
            {
                var err = result.Value as crt_Core.mod_Result.s_Result<T, E>.v_Err;
                error = err != null ? err.f_0 : default!;
                return err != null;
            }
        }
    }
}

// futures-util FutureExt
public static partial class FutureExt
{
    extension<T>(RustTask<T> self)
    {
        public async RustTask<U> m_Map<U>(Func<T, U> f) => f(await self);
        public async RustTask<U> m_Then<U>(Func<T, RustTask<U>> f) => await f(await self);
    }
}

// futures-util TryFutureExt
public static partial class TryFutureExt
{
    extension<T, E>(RustTask<crt_Core.mod_Result.s_Result<T, E>> self)
    {
        public async RustTask<U> m_MapOk<U>(Func<T, U> f) => f(TryHelper.OrThrow(await self));
    }
}
