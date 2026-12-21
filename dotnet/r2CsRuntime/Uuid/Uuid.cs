#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

// uuid crate
public static partial class crt_Uuid
{
    public static class mod_Fmt
    {
        public struct Impl_Core_Fmt_Display_for_Uuid : crt_Core.mod_Fmt.t_Display<s_Uuid>
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_Uuid self, crt_Core.mod_Fmt.s_Formatter f) =>
                DebugHelper.Write(f, self.ToString());
        }
    }

    public readonly struct s_Uuid
    {
        private readonly Guid _value;
        private s_Uuid(Guid value) => _value = value;

        public static s_Uuid m_NewV4() => new(Guid.NewGuid());

        // lowercase hyphenated, like `Display for Uuid`
        public override string ToString() => _value.ToString("D");
    }
}
