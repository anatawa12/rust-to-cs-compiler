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

    public static bool m_IsNan(this float self) => float.IsNaN(self);
    public static bool m_IsInfinite(this float self) => float.IsInfinity(self);
    public static bool m_IsFinite(this float self) => !float.IsNaN(self) && !float.IsInfinity(self);
    public static uint m_ToBits(this float self) => unchecked((uint)System.BitConverter.ToInt32(System.BitConverter.GetBytes(self), 0));
    public static bool m_IsSignPositive(this float self) => (self.m_ToBits() & 0x8000_0000u) == 0;
    public static bool m_IsSignNegative(this float self) => !self.m_IsSignPositive();
    // the magnitude of `self` with the sign of `sign` (netstandard2.0 has no MathF.CopySign)
    public static float m_Copysign(this float self, float sign) =>
        sign.m_IsSignPositive() == self.m_IsSignPositive() ? self : -self;

    public static crt_Core.mod_Num.s_FpCategory m_Classify(this float self)
    {
        if (float.IsNaN(self)) return crt_Core.mod_Num.s_FpCategory.v_Nan.instance;
        if (float.IsInfinity(self)) return crt_Core.mod_Num.s_FpCategory.v_Infinite.instance;
        if (self == 0) return crt_Core.mod_Num.s_FpCategory.v_Zero.instance;
        if (System.Math.Abs(self) < float.c_MIN_POSITIVE) return crt_Core.mod_Num.s_FpCategory.v_Subnormal.instance;
        return crt_Core.mod_Num.s_FpCategory.v_Normal.instance;
    }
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

    public static bool m_IsNan(this double self) => double.IsNaN(self);
    public static bool m_IsInfinite(this double self) => double.IsInfinity(self);
    public static bool m_IsFinite(this double self) => !double.IsNaN(self) && !double.IsInfinity(self);
    public static ulong m_ToBits(this double self) => unchecked((ulong)System.BitConverter.DoubleToInt64Bits(self));
    public static bool m_IsSignPositive(this double self) => (self.m_ToBits() & 0x8000_0000_0000_0000ul) == 0;
    public static bool m_IsSignNegative(this double self) => !self.m_IsSignPositive();
    // the magnitude of `self` with the sign of `sign` (netstandard2.0 has no Math.CopySign)
    public static double m_Copysign(this double self, double sign) =>
        sign.m_IsSignPositive() == self.m_IsSignPositive() ? self : -self;

    public static crt_Core.mod_Num.s_FpCategory m_Classify(this double self)
    {
        if (double.IsNaN(self)) return crt_Core.mod_Num.s_FpCategory.v_Nan.instance;
        if (double.IsInfinity(self)) return crt_Core.mod_Num.s_FpCategory.v_Infinite.instance;
        if (self == 0) return crt_Core.mod_Num.s_FpCategory.v_Zero.instance;
        if (System.Math.Abs(self) < double.c_MIN_POSITIVE) return crt_Core.mod_Num.s_FpCategory.v_Subnormal.instance;
        return crt_Core.mod_Num.s_FpCategory.v_Normal.instance;
    }
}
