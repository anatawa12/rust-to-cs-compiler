using System.Runtime.InteropServices;

namespace VrcGetVpm;

// The predicates of `cfg!(..)` on the OS, checked at run time (see the transpiler's os_cfg.rs)
public class Cfg
{
    public static bool IsWindows() => System.Environment.OSVersion.Platform == PlatformID.Win32NT;
    public static bool IsMacOS() => RuntimeInformation.IsOSPlatform(OSPlatform.OSX);
    public static bool IsLinux() => RuntimeInformation.IsOSPlatform(OSPlatform.Linux);
    // `unix` (`target_family = "unix"`): the C# output runs on Windows, macOS and Linux
    public static bool IsUnix() => !IsWindows();
    // `cfg!(..)`: the predicate (`Of(IsWindows() || IsMacOS())`)
    public static bool Of(bool predicate) => predicate;
}
