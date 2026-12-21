#nullable enable
using System;
using r2CsRuntime;

namespace VrcGetVpm;

// The witnesses of `Default`, `From` and `FromStr` impls that cannot be written in Rust in exstd:
// impls for the types erased in C# (`Box`, `dyn Error`) or hand-written (`PhantomData`,
// `NonZero`). That of `Url` is in `Url/Url.cs`.

public static partial class crt_Core
{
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

        public static partial class mod_Convert
        {
            // `impl From<&str> for Box<str>`: immutable in C#
            public struct Impl_Core_Convert_From_Ref_str_for_Box_str : crt_Core.mod_Convert.t_From<RustStr, RustStr>
            {
                public RustStr m_From(RustStr value) => value;
            }

            // `impl From<&str> for Box<dyn Error>` (and `+ Send + Sync`)
            public struct Impl_Core_Convert_From_Ref_str_for_Box_Dyn_Error : crt_Core.mod_Convert.t_From<crt_Core.mod_Error.t_Error, RustStr>
            {
                public crt_Core.mod_Error.t_Error m_From(RustStr value) => new StringError(value.ToString());
            }

            // `impl From<String> for Box<dyn Error>` (and `+ Send + Sync`)
            public struct Impl_Core_Convert_From_String_for_Box_Dyn_Error
                : crt_Core.mod_Convert.t_From<crt_Core.mod_Error.t_Error, crt_Alloc.mod_String.s_String>
            {
                public crt_Core.mod_Error.t_Error m_From(crt_Alloc.mod_String.s_String value) => new StringError(value.ToString());
            }

            // `impl<E: Error> From<E> for Box<dyn Error>` (and `+ Send + Sync`)
            public struct Impl_Core_Convert_From_E_for_Box_Dyn_Error<P_E> : crt_Core.mod_Convert.t_From<crt_Core.mod_Error.t_Error, P_E>
                where P_E : crt_Core.mod_Error.t_Error
            {
                public crt_Core.mod_Error.t_Error m_From(P_E value) => value;
            }

            // the private `StringError` of alloc
            private sealed class StringError(string message) : crt_Core.mod_Error.t_Error
            {
                public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DisplayFmt(crt_Core.mod_Fmt.s_Formatter f) =>
                    f.m_WriteStr(Helpers.Str(message));

                // `Debug` of the `String`
                public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DebugFmt(crt_Core.mod_Fmt.s_Formatter f) =>
                    DebugHelper.Write(f, DebugHelper.Quote(message, '"'));

                public override string ToString() => message;
            }
        }
    }
}
