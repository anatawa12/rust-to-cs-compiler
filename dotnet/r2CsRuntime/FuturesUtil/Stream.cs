using r2CsRuntime;

namespace VrcGetVpm;

// futures-util StreamExt / TryStreamExt. StreamExt::next is t_Stream.m_Next itself.
public static partial class StreamExt
{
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
    }
}
