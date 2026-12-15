#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

// uuid crate
public static partial class crt_Uuid
{
    public readonly struct s_Uuid : crt_Core.mod_Fmt.t_Display
    {
        private readonly Guid _value;
        private s_Uuid(Guid value) => _value = value;

        public static s_Uuid m_NewV4() => new(Guid.NewGuid());

        public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DisplayFmt(
            crt_Core.mod_Fmt.s_Formatter p_0) =>
            p_0.m_WriteStr(((crt_Alloc.mod_String.s_String)ToString()).m_AsStr());

        // lowercase hyphenated, like `Display for Uuid`
        public override string ToString() => _value.ToString("D");
    }
}
