#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

// log crate: `log::info!(..)` and others are `Logging.info(Format(..))`
public static class Logging
{
    public enum Level
    {
        Error = 1,
        Warn,
        Info,
        Debug,
        Trace,
    }

    /// <summary>Where the logs go. Set by the application; logs are discarded by default.</summary>
    public static Action<Level, string>? Logger { get; set; }

    private static void Log(Level level, string message) => Logger?.Invoke(level, message);

    public static void trace(crt_Alloc.mod_String.s_String msg) => Log(Level.Trace, msg.ToString());
    public static void debug(crt_Alloc.mod_String.s_String msg) => Log(Level.Debug, msg.ToString());
    public static void info(crt_Alloc.mod_String.s_String msg) => Log(Level.Info, msg.ToString());
    public static void warn(crt_Alloc.mod_String.s_String msg) => Log(Level.Warn, msg.ToString());
    public static void error(crt_Alloc.mod_String.s_String msg) => Log(Level.Error, msg.ToString());
}
