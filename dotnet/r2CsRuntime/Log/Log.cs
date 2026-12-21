#nullable enable
using System;
using System.Runtime.CompilerServices;
using System.Text;
using r2CsRuntime;

namespace VrcGetVpm;

// log crate: `log::info!("a {x}")` and others are `Logging.info($"a {x.ToString()}")`.
//
// Like the log crate, the arguments are not evaluated when the level is disabled: the message is
// an interpolated string handler, which tells the compiler to skip the holes.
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

    /// <summary>The most verbose level passed to <see cref="Logger"/>, like `log::set_max_level`.</summary>
    public static Level MaxLevel { get; set; } = Level.Trace;

    public static bool IsEnabled(Level level) => Logger != null && level <= MaxLevel;

    public static void trace(Message<TraceLevel> message) => Log(Level.Trace, message.Text);
    public static void debug(Message<DebugLevel> message) => Log(Level.Debug, message.Text);
    public static void info(Message<InfoLevel> message) => Log(Level.Info, message.Text);
    public static void warn(Message<WarnLevel> message) => Log(Level.Warn, message.Text);
    public static void error(Message<ErrorLevel> message) => Log(Level.Error, message.Text);

    private static void Log(Level level, string? message)
    {
        // null if the level was disabled when the message was built
        if (message != null) Logger?.Invoke(level, message);
    }

    /// The message of a log, built only when the level <typeparamref name="L"/> is enabled.
    [InterpolatedStringHandler]
    public ref struct Message<L> where L : struct, ILevel
    {
        private readonly StringBuilder? _builder;

        public Message(int literalLength, int formattedCount, out bool shouldAppend)
        {
            shouldAppend = IsEnabled(default(L).Level);
            _builder = shouldAppend ? new StringBuilder(literalLength + formattedCount * 16) : null;
        }

        public void AppendLiteral(string value) => _builder!.Append(value);

        // the holes are already strings (`FmtHelper.Display<T, W>(x)` など) in the transpiled code
        public void AppendFormatted<T>(T value) => _builder!.Append(value?.ToString());

        internal string? Text => _builder?.ToString();
    }

    // the level of a Message, as a type so that each log function has its own handler type
    public interface ILevel
    {
        Level Level { get; }
    }

    public struct ErrorLevel : ILevel { public Level Level => Level.Error; }
    public struct WarnLevel : ILevel { public Level Level => Level.Warn; }
    public struct InfoLevel : ILevel { public Level Level => Level.Info; }
    public struct DebugLevel : ILevel { public Level Level => Level.Debug; }
    public struct TraceLevel : ILevel { public Level Level => Level.Trace; }
}
