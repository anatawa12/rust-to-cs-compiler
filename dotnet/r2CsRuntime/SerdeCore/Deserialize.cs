namespace VrcGetVpm;

public static partial class crt_SerdeCore
{
    public static partial class mod_De
    {
        public partial interface t_Deserialize<P_Self>
        {
            public static partial class Defaults<W_Self_Deserialize_Self>
            {
                // TODO: C# cannot replace the value behind `place` (passed by value). Nothing calls it:
                // serde_derive emits the calls only with its `deserialize_in_place` feature
                public static partial crt_Core.mod_Result.s_Result<global::System.ValueTuple, P_D_Error> m_DeserializeInPlace<P_D, P_D_Error, W_D_Deserializer_D, W_D_Error_Error_1, W_D_Error_Error_2, W_D_Error_Debug, W_D_Error_Display>(P_D l_deserializer_0, P_Self l_place_0)
                    where W_D_Deserializer_D : struct, crt_SerdeCore.mod_De.t_Deserializer<P_D, P_D_Error>
                    where W_D_Error_Error_1 : struct, crt_SerdeCore.mod_De.t_Error<P_D_Error>
                    where W_D_Error_Error_2 : struct, crt_Core.mod_Error.t_Error<P_D_Error>
                    where W_D_Error_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_D_Error>
                    where W_D_Error_Display : struct, crt_Core.mod_Fmt.t_Display<P_D_Error> =>
                    throw new System.NotSupportedException("Deserialize::deserialize_in_place");
            }
        }
    }
}
