namespace VrcGetVpm;

public class Cfg
{
    public static bool IsWindows() => System.Environment.OSVersion.Platform == PlatformID.Win32NT;
}

