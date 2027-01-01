#nullable enable
using System;

namespace r2CsRuntime;

/// `float as integer` of Rust: truncates toward zero, saturates to the bounds of the integer type
/// and maps NaN to 0. A C# cast is undefined out of range (and gives MinValue for NaN on x86).
/// `f32` values are passed widened to `double`, which is exact.
public static class FloatCast
{
    // `hi` is the smallest double above the range (MaxValue + 1), `lo` the lowest value in it.
    public static sbyte ToI8(double v) => double.IsNaN(v) ? (sbyte)0 : v >= 128.0 ? sbyte.MaxValue : v <= -128.0 ? sbyte.MinValue : (sbyte)v;
    public static byte ToU8(double v) => double.IsNaN(v) ? (byte)0 : v >= 256.0 ? byte.MaxValue : v <= 0.0 ? (byte)0 : (byte)v;
    public static short ToI16(double v) => double.IsNaN(v) ? (short)0 : v >= 32768.0 ? short.MaxValue : v <= -32768.0 ? short.MinValue : (short)v;
    public static ushort ToU16(double v) => double.IsNaN(v) ? (ushort)0 : v >= 65536.0 ? ushort.MaxValue : v <= 0.0 ? (ushort)0 : (ushort)v;
    public static int ToI32(double v) => double.IsNaN(v) ? 0 : v >= 2147483648.0 ? int.MaxValue : v <= -2147483648.0 ? int.MinValue : (int)v;
    public static uint ToU32(double v) => double.IsNaN(v) ? 0u : v >= 4294967296.0 ? uint.MaxValue : v <= 0.0 ? 0u : (uint)v;
    public static long ToI64(double v) => double.IsNaN(v) ? 0L : v >= 9223372036854775808.0 ? long.MaxValue : v <= -9223372036854775808.0 ? long.MinValue : (long)v;
    public static ulong ToU64(double v) => double.IsNaN(v) ? 0UL : v >= 18446744073709551616.0 ? ulong.MaxValue : v <= 0.0 ? 0UL : (ulong)v;
#if R2CS_INT_SIZES
    public static isize ToIsize(double v) => ToI32(v);
    public static usize ToUsize(double v) => v <= 0.0 ? 0 : ToI32(v);
#else
    public static isize ToIsize(double v) => IntPtr.Size == 8 ? (isize)ToI64(v) : ToI32(v);
    public static usize ToUsize(double v) => IntPtr.Size == 8 ? (usize)ToU64(v) : ToU32(v);
#endif
}
