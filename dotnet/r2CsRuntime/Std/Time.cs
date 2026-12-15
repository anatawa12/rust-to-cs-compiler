using System.Diagnostics;
using System.Globalization;

namespace VrcGetVpm;

public partial class crt_Std
{
    public static partial class mod_Time
    {
        // std::time::Instant: a monotonic timestamp (Stopwatch ticks)
        public class s_Instant(long ticks)
        {
            private readonly long _ticks = ticks;

            public static s_Instant m_Now() => new(Stopwatch.GetTimestamp());

            public static s_Duration operator -(s_Instant a, s_Instant b) =>
                new(TimeSpan.FromSeconds((double)(a._ticks - b._ticks) / Stopwatch.Frequency));

            public s_Duration m_Elapsed() => m_Now() - this;
        }

        // std::time::Duration
        public class s_Duration(TimeSpan span) : crt_Core.mod_Fmt.t_Debug
        {
            public TimeSpan Span { get; } = span;

            // like Rust's Debug: `1.5s`, `12.345ms`, `250µs`, `100ns`
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DebugFmt(crt_Core.mod_Fmt.s_Formatter p_0)
            {
                var nanos = Span.Ticks * 100;
                var (value, unit) = nanos switch
                {
                    >= 1_000_000_000 => (nanos / 1e9, "s"),
                    >= 1_000_000 => (nanos / 1e6, "ms"),
                    >= 1_000 => (nanos / 1e3, "µs"),
                    _ => ((double)nanos, "ns"),
                };
                var text = value.ToString("0.#########", CultureInfo.InvariantCulture) + unit;
                return p_0.m_WriteStr(r2CsRuntime.Helpers.Str(System.Text.Encoding.UTF8.GetBytes(text)));
            }
        }
    }
}
