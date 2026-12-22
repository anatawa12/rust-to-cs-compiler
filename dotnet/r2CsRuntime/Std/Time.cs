using System.Diagnostics;

namespace VrcGetVpm;

public partial class crt_Std
{
    public static partial class mod_Time
    {
        // std::time::Instant: a monotonic timestamp (Stopwatch ticks). `Duration` is in excore.
        public class s_Instant(long ticks)
        {
            private readonly long _ticks = ticks;

            public static s_Instant m_Now() => new(Stopwatch.GetTimestamp());

            public static crt_Core.mod_Time.s_Duration operator -(s_Instant a, s_Instant b)
            {
                // saturates at zero, as the real one does
                var ticks = System.Math.Max(a._ticks - b._ticks, 0);
                var secs = (ulong)(ticks / Stopwatch.Frequency);
                var nanos = (uint)((ticks % Stopwatch.Frequency) * 1_000_000_000L / Stopwatch.Frequency);
                return crt_Core.mod_Time.s_Duration.m_New(secs, nanos);
            }

            public crt_Core.mod_Time.s_Duration m_Elapsed() => m_Now() - this;
        }
    }
}
