#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

// The witnesses of `Default`, `From` and `FromStr` impls that cannot be written in Rust in exstd:
// impls for the types erased in C# (`Box`, `dyn Error`) or hand-written (`PhantomData`,
// `NonZero`). That of `Url` is in `Url/Url.cs`.

public static partial class crt_Core
{
    public static partial class mod_Array
    {
        // `impl<T, const N: usize> AsRef<[T]> for [T; N]`
        public struct Impl_Core_Convert_AsRef_Slice_T_for_Array_T<P_T> : crt_Core.mod_Convert.t_AsRef<P_T[], Slice<P_T>>
        {
            public Slice<P_T> m_AsRef(P_T[] self) => self;
        }
    }

    public static partial class mod_Marker
    {
        // `impl<T: ?Sized> Default for PhantomData<T>`
        public struct Impl_Core_Default_Default_for_PhantomData_T<P_T> : crt_Core.mod_Default.t_Default<s_PhantomData<P_T>>
        {
            public s_PhantomData<P_T> m_Default() => s_PhantomData<P_T>.instance;
        }
    }

    public static partial class mod_Num
    {
        public static partial class mod_Nonzero
        {
            // `impl FromStr for NonZero<u8>`
            public struct Impl_Core_Str_Traits_FromStr_for_NonZero_u8
                : crt_Core.mod_Str.mod_Traits.t_FromStr<s_NonZero<byte, mod_NicheTypes.s_NonZeroU8Inner>, mod_Error.s_ParseIntError>
            {
                public crt_Core.mod_Result.s_Result<s_NonZero<byte, mod_NicheTypes.s_NonZeroU8Inner>, mod_Error.s_ParseIntError> m_FromStr(RustStr l_s_0)
                {
                    var value = default(mod_Num.Impl_Core_Str_Traits_FromStr_for_u8).m_FromStr(l_s_0);
                    if (value is crt_Core.mod_Result.s_Result<byte, mod_Error.s_ParseIntError>.v_Ok { f_0: var v and not 0 })
                        return crt_Core.mod_Result.s_Result<s_NonZero<byte, mod_NicheTypes.s_NonZeroU8Inner>, mod_Error.s_ParseIntError>.v_Ok.ctor(
                            new s_NonZero<byte, mod_NicheTypes.s_NonZeroU8Inner> { inner = new mod_NicheTypes.s_NonZeroU8Inner { inner = v } });
                    return crt_Core.mod_Result.s_Result<s_NonZero<byte, mod_NicheTypes.s_NonZeroU8Inner>, mod_Error.s_ParseIntError>.v_Err.ctor(
                        mod_Error.s_ParseIntError.instance);
                }
            }
        }
    }
}

public static partial class crt_Alloc
{
    public static partial class mod_Boxed
    {
        // `impl Default for Box<str>`
        public struct Impl_Core_Default_Default_for_Box_str : crt_Core.mod_Default.t_Default<RustStr>
        {
            public RustStr m_Default() => Helpers.Str("");
        }

        // `impl<T: ?Sized> AsRef<T> for Box<T>`: `Box<T>` is `T` in C#
        public struct Impl_Core_Convert_AsRef_T_for_Box_T<P_T> : crt_Core.mod_Convert.t_AsRef<P_T, P_T>
        {
            public P_T m_AsRef(P_T self) => self;
        }

        public static partial class mod_Convert
        {
            // `impl From<&str> for Box<str>`: immutable in C#
            public struct Impl_Core_Convert_From_Ref_str_for_Box_str : crt_Core.mod_Convert.t_From<RustStr, RustStr>
            {
                public RustStr m_From(RustStr value) => value;
            }

            // `impl From<&str> for Box<dyn Error>` (and `+ Send + Sync`)
            public struct Impl_Core_Convert_From_Ref_str_for_Box_Dyn_Error : crt_Core.mod_Convert.t_From<crt_Core.mod_Error.d_Error, RustStr>
            {
                public crt_Core.mod_Error.d_Error m_From(RustStr value) => StringError.Of(value.ToString());
            }

            // `impl From<String> for Box<dyn Error>` (and `+ Send + Sync`)
            public struct Impl_Core_Convert_From_String_for_Box_Dyn_Error
                : crt_Core.mod_Convert.t_From<crt_Core.mod_Error.d_Error, crt_Alloc.mod_String.s_String>
            {
                public crt_Core.mod_Error.d_Error m_From(crt_Alloc.mod_String.s_String value) => StringError.Of(value.ToString());
            }

            // `impl<E: Error> From<E> for Box<dyn Error>` (and `+ Send + Sync`)
            public struct Impl_Core_Convert_From_E_for_Box_Dyn_Error<P_E, W_E_Error, W_E_Debug, W_E_Display>
                : crt_Core.mod_Convert.t_From<crt_Core.mod_Error.d_Error, P_E>
                where W_E_Error : struct, crt_Core.mod_Error.t_Error<P_E>
                where W_E_Debug : struct, crt_Core.mod_Fmt.t_Debug<P_E>
                where W_E_Display : struct, crt_Core.mod_Fmt.t_Display<P_E>
            {
                public crt_Core.mod_Error.d_Error m_From(P_E value) =>
                    new crt_Core.mod_Error.d_Error.Of<P_E, W_E_Error, W_E_Debug, W_E_Display>(value);
            }

            // the private `StringError` of alloc: `Display` and `Debug` of the `String`
            private sealed class StringError
            {
                public static crt_Core.mod_Error.d_Error Of(string message) =>
                    new crt_Core.mod_Error.d_Error.Of<crt_Alloc.mod_String.s_String, ErrorWitness,
                        crt_Alloc.mod_String.Impl_Core_Fmt_Debug_for_String, crt_Alloc.mod_String.Impl_Core_Fmt_Display_for_String>((crt_Alloc.mod_String.s_String)message);

                public struct ErrorWitness : crt_Core.mod_Error.t_Error<crt_Alloc.mod_String.s_String>
                {
                    public crt_Core.mod_Option.s_Option<crt_Core.mod_Error.d_Error> m_Source(crt_Alloc.mod_String.s_String self) =>
                        crt_Core.mod_Option.s_Option<crt_Core.mod_Error.d_Error>.v_None.instance;
                    public RustStr m_Description(crt_Alloc.mod_String.s_String self) => r2CsRuntime.Helpers.Str("description() is deprecated; use Display");
                    public crt_Core.mod_Option.s_Option<crt_Core.mod_Error.d_Error> m_Cause(crt_Alloc.mod_String.s_String self) => m_Source(self);
                }
            }
        }
    }
}
