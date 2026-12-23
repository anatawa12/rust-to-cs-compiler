#nullable enable
using System.Globalization;
using System.Text;
using r2CsRuntime;

namespace VrcGetVpm;

// The zmij crate (formats floats; serde_json uses it), hand-written: it has unsafe code and
// `MaybeUninit`. The shortest representation that round-trips, as the Debug of the float (`1.0`,
// `1e20`). zmij writes some exponents differently (`1e+16`): the value is the same.

public static partial class crt_Zmij
{
    public partial class s_Buffer
    {
        public static s_Buffer m_New() => new s_Buffer();

        // `NaN`, `inf` and `-inf` for the values that are not finite
        public RustStr m_Format<P_F, W_F_Float>(P_F f) => Format(f);

        public RustStr m_FormatFinite<P_F, W_F_Float>(P_F f) => Format(f);

        private static RustStr Format<P_F>(P_F f)
        {
            var text = f switch
            {
                double d => DebugHelper.Float(d, d.ToString("R", CultureInfo.InvariantCulture)),
                float s => DebugHelper.Float(s, s.ToString("R", CultureInfo.InvariantCulture)),
                _ => throw new System.NotSupportedException(typeof(P_F).ToString()),
            };
            return new RustStr(Encoding.UTF8.GetBytes(text));
        }
    }

    public partial interface t_Float<P_Self> { }

    // the bundle of `Float: Sealed + traits::Float` (see witness.rs)
    public struct w_Float<P_Self, W_Self_Float, W_Self_Sealed, W_Self_Traits_Float> : t_Float<P_Self>, mod_Private.t_Sealed<P_Self>, mod_Traits.t_Float<P_Self> { }

    public static partial class mod_Private
    {
        public partial interface t_Sealed<P_Self> { }
    }

    public static partial class mod_Traits
    {
        public partial interface t_Float<P_Self> { }
    }

    public struct Impl_Zmij_Float_for_f32 : t_Float<float> { }
    public struct Impl_Zmij_Float_for_f64 : t_Float<double> { }

    public static partial class mod_Private
    {
        public struct Impl_Zmij_Private_Sealed_for_f32 : t_Sealed<float> { }
        public struct Impl_Zmij_Private_Sealed_for_f64 : t_Sealed<double> { }
    }

    public static partial class mod_Traits
    {
        public struct Impl_Zmij_Traits_Float_for_f32 : t_Float<float> { }
        public struct Impl_Zmij_Traits_Float_for_f64 : t_Float<double> { }
    }
}
