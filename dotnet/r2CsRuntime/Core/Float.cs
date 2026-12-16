#nullable enable

namespace VrcGetVpm;

public static class FloatExt
{
    extension(float)
    {
        public static float c_NAN => float.NaN;
        public static float c_INFINITY => float.PositiveInfinity;
        public static float c_NEG_INFINITY => float.NegativeInfinity;
    }
}

public static class DoubleExt
{
    extension(double)
    {
        public static double c_NAN => double.NaN;
        public static double c_INFINITY => double.PositiveInfinity;
        public static double c_NEG_INFINITY => double.NegativeInfinity;
    }
}
