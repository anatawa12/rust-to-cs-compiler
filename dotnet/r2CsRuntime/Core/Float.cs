#nullable enable

namespace VrcGetVpm;

public static class FloatExt
{
    extension(float)
    {
        public static float c_NAN => float.NaN;
        public static float c_INFINITY => float.PositiveInfinity;
        public static float c_NEG_INFINITY => float.NegativeInfinity;
        public static float c_MIN_POSITIVE => 1.17549435e-38f;
    }

    public static uint m_ToBits(this float self) => unchecked((uint)System.BitConverter.ToInt32(System.BitConverter.GetBytes(self), 0));

}

public static class DoubleExt
{
    extension(double)
    {
        public static double c_NAN => double.NaN;
        public static double c_INFINITY => double.PositiveInfinity;
        public static double c_NEG_INFINITY => double.NegativeInfinity;
        public static double c_MIN_POSITIVE => 2.2250738585072014e-308;
    }

    public static ulong m_ToBits(this double self) => unchecked((ulong)System.BitConverter.DoubleToInt64Bits(self));

}
