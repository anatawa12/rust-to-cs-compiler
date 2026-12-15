using r2CsRuntime;

namespace VrcGetVpm;

// futures-core.
// The transpiled code never calls poll_next nor implements Stream; the implementations are
// hand-written and give the next item directly as StreamExt::next does.
public static partial class crt_FuturesCore
{
    public static partial class mod_Stream
    {
        public interface t_Stream<P_Item>
        {
            RustTask<crt_Core.mod_Option.s_Option<P_Item>> m_Next();
        }
    }
}
