using r2CsRuntime;

namespace VrcGetVpm;

// `str` and `String` are the C# `string`. Most methods are in excore (`str::methods`) and exalloc
// (`String`); these cannot be written there.
public static class StrExt
{
    extension(string self)
    {
        // the inherent functions `str::from_utf8` and `Box<str>` / `Cow<str>` of a string
#if R2CS_CS_LISTS
        public static string m_FromUtf8(IReadOnlyList<byte> v) => crt_Core.mod_Str.mod_Converts.m_FromUtf8(v);
#else
        public static string m_FromUtf8(Slice<byte> v) => crt_Core.mod_Str.mod_Converts.m_FromUtf8(v);
#endif
        public static string m_From(string s) => s;

        public IEnumerator<byte> m_Bytes() => self.m_AsBytes().m_Iter();

        public IEnumerator<Rune> m_Chars()
        {
            for (var i = 0; i < self.Length; i++)
            {
                if (char.IsHighSurrogate(self[i]) && i + 1 < self.Length && char.IsLowSurrogate(self[i + 1]))
                    yield return Rune.Of(char.ConvertToUtf32(self[i], self[++i]));
                else
                    yield return self[i];
            }
        }

        public string m_Replace(string from, string to) =>
            self.Replace(from, to);

        public string m_Replace(Rune from, string to) => self.Replace(from.ToString(), to);
    }

    // `Cow::<str>::into_owned`. The witnesses are those of the impl `impl<B: ?Sized + ToOwned> Cow<'_, B>`.
    public static string m_IntoOwned<W_B_ToOwned, W_B_Owned_Borrow>(this string self) => self;
}

public static partial class crt_Alloc
{
    public static partial class mod_String
    {
        // `impl PartialEq<&str> for Cow<'_, str>`: `Cow<str>` is `str` in C#
        public struct Impl_Core_Cmp_PartialEq_Ref_str_for_Cow_str : crt_Core.mod_Cmp.t_PartialEq<string, string>
        {
            public bool m_Eq(string self, string other) => self == other;
            public bool m_Ne(string self, string other) => self != other;
        }
    }
}
