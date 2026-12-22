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

            public static crt_Core.mod_Time.s_Duration operator -(s_Instant a, s_Instant b) =>
                new(TimeSpan.FromSeconds((double)(a._ticks - b._ticks) / Stopwatch.Frequency));

            public crt_Core.mod_Time.s_Duration m_Elapsed() => m_Now() - this;
        }

        // std::time::Duration
    }
}

public static partial class crt_Core
{
    public static partial class mod_Time
    {
        // core::time::Duration (re-exported as std::time::Duration)
        public class s_Duration(TimeSpan span)
        {
            public TimeSpan Span { get; } = span;

            // the precision is of TimeSpan (100 ns)
            public static s_Duration m_New(ulong secs, uint nanos) =>
                new(TimeSpan.FromTicks(checked((long)secs * TimeSpan.TicksPerSecond + nanos / 100)));

            public ulong m_AsSecs() => (ulong)(Span.Ticks / TimeSpan.TicksPerSecond);

            public uint m_SubsecNanos() => (uint)(Span.Ticks % TimeSpan.TicksPerSecond * 100);
        }

        // like Rust's Debug: `1.5s`, `12.345ms`, `250µs`, `100ns`
        public struct Impl_Core_Fmt_Debug_for_Duration : crt_Core.mod_Fmt.t_Debug<s_Duration>
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> m_Fmt(s_Duration self, crt_Core.mod_Fmt.s_Formatter p_0)
            {
                var nanos = self.Span.Ticks * 100;
                var (value, unit) = nanos switch
                {
                    >= 1_000_000_000 => (nanos / 1e9, "s"),
                    >= 1_000_000 => (nanos / 1e6, "ms"),
                    >= 1_000 => (nanos / 1e3, "µs"),
                    _ => ((double)nanos, "ns"),
                };
                var text = value.ToString("0.#########", CultureInfo.InvariantCulture) + unit;
                return p_0.m_WriteStr(r2CsRuntime.Helpers.Str(text));
            }
        }
    }
}
