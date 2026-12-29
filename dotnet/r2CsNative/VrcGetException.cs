using r2CsRuntime;

namespace VrcGetVpm;

// The errors of vrc-get-vpm other than those of IO (its error enums; `r2cs_exception` in
// r2cs-attrs.toml): the message is that of their `Display`.
public class VrcGetException : RustException
{
    public VrcGetException(string message) : base(message)
    {
    }
}
