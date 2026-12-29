#pragma warning disable CS0660, CS0661 // the operators of the transpiled classes call the witnesses; Equals and GetHashCode are not emitted
#nullable enable
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;
using System.Runtime.CompilerServices;
using System.Text;
using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Core
{
    public static partial class mod_Fmt
    {
        public partial class s_Formatter
        {
            public mod_Result.s_Result<ValueTuple, s_Error> m_WriteChar(Rune c) => m_WriteStr(c.EncodeUtf8());
            public mod_Result.s_Result<ValueTuple, s_Error> m_WriteFmt(crt_Alloc.mod_String.s_String value) => m_WriteStr(value.m_AsStr());
        }

        // core writes `PhantomData<type name>`
        public struct Impl_Core_Fmt_Debug_for_PhantomData_T<P_T> : t_Debug<mod_Marker.s_PhantomData<P_T>>
        {
            public mod_Result.s_Result<ValueTuple, s_Error> m_Fmt(mod_Marker.s_PhantomData<P_T> self, s_Formatter f) =>
                DebugHelper.Write(f, $"PhantomData<{typeof(P_T).Name}>");
        }
    }

    public static partial class mod_Option
    {
        public sealed partial class s_Option<P_T> : IEnumerable<P_T>
        {
            public IEnumerator<P_T> GetEnumerator() =>
                ((IEnumerable<P_T>)(this is v_Some some ? new[] { some.f_0 } : Array.Empty<P_T>())).GetEnumerator();

            IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
        }
    }

    public static partial class mod_Marker
    {
        public class s_PhantomData<T>
        {
            public static s_PhantomData<T> instance => new();
        }
    }

    public static partial class mod_Cmp
    {
        public partial class s_Ordering
        {
            public int CsOrder() => this switch
            {
                v_Equal => 0,
                v_Greater => 1,
                v_Less => -1,
                _ => throw new InvalidOperationException($"Bad Value: {this}"),
            };
        }
    }
}

public static partial class crt_Core
{
    public static partial class mod_Num
    {
        public static partial class mod_Nonzero
        {
            public class s_NonZero<T, A_NonZero>
            {
                public required A_NonZero inner;
            }
        }

        public static partial class mod_NicheTypes
        {
            public class s_NonZeroU8Inner
            {
                public required byte inner;
            }
        }
    }
}

public static class NonZeroExt
{
    extension(crt_Core.mod_Num.mod_Nonzero.s_NonZero<byte, crt_Core.mod_Num.mod_NicheTypes.s_NonZeroU8Inner> self)
    {
        public byte m_Get() => self.inner.inner;
        // with the witness of the bound `T: ZeroablePrimitive` of the impl
        public byte m_Get<W>() => self.inner.inner;
    }
}

public static partial class crt_Core
{
    public static class mod_Sync
    {
        public static class mod_Atomic
        {
            public class s_Atomic<T, Error>
            {
                private bool m_value;
                private s_Atomic(bool value) => m_value = value;
                public static s_Atomic<bool, crt_Core.mod_Sync.mod_Atomic.mod_Private.s_Align1<byte>> m_New(bool value) => new(value);
                public bool m_Load(s_Ordering ordering) => Volatile.Read(ref m_value);
                public void m_Store(bool value, s_Ordering ordering) => Volatile.Write(ref m_value, value);
            }

            public static partial class mod_Private
            {
                public class s_Align1<T>
                {
                    
                }
            }

            [Union]
            public class s_Ordering
            {
                private object m_value;
                public object Value => m_value;

                public s_Ordering(v_Relaxed value) => m_value = value;
                public sealed class v_Relaxed
                {
                    public static s_Ordering instance = new v_Relaxed();
                }
            }
        }
    }

    public static partial class mod_Str
    {
        public static partial class mod_Converts
        {
            public static partial RustStr m_FromUtf8Unchecked(Slice<byte> l__v_0) => RustStr.FromUtf8Unsafe(l__v_0);
        }
    }

    public static class mod_Future
    {
        public static partial class mod_Ready
        {
            public static async RustTask<T> m_Ready<T>(T value) => value;
        }
    }

    // `&mut place` arguments are passed by C# `ref` (see the emitter): the place itself is replaced
    public static partial class mod_Mem
    {
        // only named in types (the associated type `Buffer` of itoa's integers; see `Itoa/Itoa.cs`)
        public static partial class mod_MaybeUninit
        {
            public struct s_MaybeUninit<P_T> { }
        }

        // other values have nothing to release, or are released by GC like Rust's drop would
        public static void m_Drop(object value)
        {
            if (value is IDisposable disposable) disposable.Dispose();
        }

        // nothing to do: a value with a drop guard is moved out of the guard (DropGuard.Move) here
        public static void m_Forget<T>(T value) { }

        // TODO: the size of a reference for every type (`Unsafe.SizeOf` is not in the Unity profile):
        // only used as a hint for now (serde's `size_hint::cautious` caps the capacity it
        // preallocates by it), and never 0 as for a Rust zero-sized type
        public static nuint m_SizeOf<T>() => (nuint)System.IntPtr.Size;

        public static T m_Replace<T>(ref T dest, T src)
        {
            var old = dest;
            dest = src;
            return old;
        }

        public static T m_Take<T, W_T_Default>(ref T dest)
            where W_T_Default : struct, mod_Default.t_Default<T>
            => m_Replace(ref dest, default(W_T_Default).m_Default());

        public static void m_Swap<T>(ref T x, ref T y) => (x, y) = (y, x);
    }
}

public static class ArrayExt
{
    extension<T>(T[] self)
    {
        public Slice<T> m_Deref() => self;
        public Slice<T> m_AsSlice() => self;
        // `a[i]` of an array: a place, as of a slice
        public ref T Index(nuint index) => ref ((Slice<T>)self).Index(index);
        public Slice<T> Index(Range<nuint> range) => ((Slice<T>)self).Index(range);
    }
}

