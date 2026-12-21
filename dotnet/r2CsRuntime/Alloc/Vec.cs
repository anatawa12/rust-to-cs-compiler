using System.Collections;
using System.Reflection;
using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Alloc
{
    public static partial class mod_Vec
    {
        public partial class s_Vec<P_T> : IEnumerable<P_T>, crt_Core.mod_Cmp.t_PartialEq<s_Vec<P_T>>,
            crt_Core.mod_Iter.mod_Traits.mod_Collect.t_FromIterator<s_Vec<P_T>, s_Vec<P_T>.Statics, P_T>,
            crt_Core.mod_Default.t_Default<s_Vec<P_T>, s_Vec<P_T>.Statics>, crt_Core.mod_Fmt.t_Debug
        {
            public struct Statics : crt_Core.mod_Iter.mod_Traits.mod_Collect.t_FromIterator<s_Vec<P_T>, Statics, P_T>.Statics,
                crt_Core.mod_Default.t_Default<s_Vec<P_T>, Statics>.Statics
            {
                public s_Vec<P_T> m_FromIter(IEnumerator<P_T> iterator) => s_Vec<P_T>.m_FromIter(iterator);
                public s_Vec<P_T> m_Default() => s_Vec<P_T>.m_Default();
            }

            private P_T[] body;
            private int length;

            public s_Vec(P_T[] contents)
            {
                body = contents;
                length = contents.Length;
            }
            private s_Vec(P_T[] contents, int length)
            {
                body = contents;
                this.length = length;
            }

            public static partial s_Vec<P_T> m_New() => new s_Vec<P_T>(Array.Empty<P_T>());
            public static s_Vec<P_T> m_Default() => m_New();
            public static s_Vec<P_T> m_WithCapacity(nuint len) => new(new P_T[len], 0);
            
            public static s_Vec<P_T> m_FromIter(IEnumerator<P_T> iterator)
            {
                var result = m_New();
                result.m_Extend(iterator);
                return result;
            }

            public partial nuint m_Len() => (nuint)length;
            public partial Slice<P_T> m_AsSlice() => Slice<P_T>.Of(body, 0, length);
            public bool m_IsEmpty() => length == 0;
            //public static implicit operator Slice<T>(s_Vec<T> self) => self.m_AsSlice();
            public Slice<P_T> m_Deref() => m_AsSlice();

            public IEnumerator<P_T> m_Iter() => body.Take(length).GetEnumerator();
            public IEnumerator<P_T> m_IntoIter() => m_Iter();
            IEnumerator<P_T> IEnumerable<P_T>.GetEnumerator() => m_Iter();
            IEnumerator IEnumerable.GetEnumerator() => m_Iter();
            
            public partial void m_Push(P_T value)
            {
                m_Reserve(1);
                body[length++] = value;
            }

            public void m_Reserve(nuint count)
            {
                if ((nuint)length + count > int.MaxValue) throw new PanicException("Size Exceeds");
                if (length + (int)count > body.Length)
                {
                    var newLen = Math.Max(length + (int)count, body.Length == 0 ? 16 : body.Length * 2);
                    var newBuf = new P_T[newLen];
                    body.CopyTo(newBuf, 0);
                    body = newBuf;
                }
            }
            
            public void m_Retain(Func<P_T, bool> cond)
            {
                int srcI = 0, dstI = 0, length = this.length;
                this.length = 0;
                try
                {
                    while (srcI < length)
                    {
                        if (cond(body[srcI]))
                        {
                            body[dstI] = body[srcI];
                            dstI++;
                        }

                        srcI++;
                    }
                }
                finally
                {
                    // cond panics (throws). copy body[srcI..length] => body[dstI..]
                    // This part will be no-op when no panic happened (srcI == length)
                    Array.Copy(body, srcI, body, dstI, length - srcI);
                    dstI += length - srcI;

                    this.length = dstI;
                }
            }
            
            public P_T m_SwapRemove(nuint index)
            {
                if (index >= m_Len()) throw new PanicException("Index out of range");
                var result = body[index];
                body[index] = body[length - 1];
                body[length - 1] = default!;
                length -= 1;
                return result;
            }

            // elements are passed by value; mutation of value-type elements is not reflected
            public void m_RetainMut(Func<P_T, bool> cond) => m_Retain(cond);

            public P_T m_Remove(nuint index)
            {
                if (index >= m_Len()) throw new PanicException("Index out of range");
                var result = body[index];
                Array.Copy(body, (int)index + 1, body, (int)index, length - ((int)index + 1));
                length -= 1;
                return result;
            }

            public void m_Extend(IEnumerator<P_T> iterator)
            {
                using var iteratorInner = iterator;
                while (iteratorInner.MoveNext())
                    m_Push(iteratorInner.Current);
            }

            public void m_ExtendFromSlice<W_T_Clone>(Slice<P_T> body) where W_T_Clone : struct, crt_Core.mod_Clone.t_Clone<P_T>
            {
                m_Reserve((nuint)body.Length);
                foreach (var item in body) m_Push(default(W_T_Clone).m_Clone(item));
            }

            public void ExtendFromSlice(Slice<P_T> data)
            {
                var (array, offset, len) = data.AsArrayWithOffsets();
                m_Reserve((nuint)len);
                Array.Copy(array, offset, body, length, len);
                length += len;
            }

            public IEnumerator<P_T> m_ExtractIf(Range<nuint> range, Func<P_T, bool> pred) => new ExtractIf(this, range, pred);

            class ExtractIf : IEnumerator<P_T>
            {
                private s_Vec<P_T> _vec;
                private int _idx;
                private int _end;
                private int _del;
                private int _old_len;
                private Func<P_T, bool> _pred;

                public ExtractIf(s_Vec<P_T> vec, Range<nuint> range, Func<P_T, bool> pred)
                {
                    _vec = vec;
                    _del = 0;
                    var (idx, end) = range.GetIndexRage(vec.m_Len());
                    _idx = (int)idx;
                    _end = (int)end;
                    _old_len = vec.length;
                    _pred = pred;
                    Current = default!;
                }
                
                public P_T Current { get; private set; }
                object? IEnumerator.Current => Current;

                public bool MoveNext()
                {
                    while (_idx < _end) {
                        var i = _idx;
                        var cur = _vec.body[i];
                        var drained = _pred(cur);
                        _idx += 1;
                        if (drained) {
                            _del += 1;
                            Current = cur;
                            return true;
                        } else if (_del > 0) {
                            _vec.body[i - _del] = cur;
                        }
                    }

                    return false;
                }

                public void Reset() => throw new InvalidOperationException();

                public void Dispose()
                {
                    if (_del > 0) {
                        Array.Copy(_vec.body, _idx, _vec.body, _idx - _del, _old_len - _idx);
                    }
                    _vec.length = _old_len - _del;
                }
            }

            public void m_Clear()
            {
                length = 0;
            }

            public bool m_Eq(s_Vec<P_T> other)
            {
                if (length != other.length) return false;
                for (var i = 0; i < length; i++)
                    if (!TraitHelper.Eq(body[i], other.body[i])) return false;
                return true;
            }

            // as the transpiler emits for PartialEq impls; Rust `==` is emitted as C# `==`.
            // Equals / GetHashCode are kept: Vec does not implement Hash here.
            public static bool operator ==(s_Vec<P_T> self, s_Vec<P_T> right) => self.m_Eq(right);
            public static bool operator !=(s_Vec<P_T> self, s_Vec<P_T> right) => !self.m_Eq(right);

            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DebugFmt(crt_Core.mod_Fmt.s_Formatter f) => DebugHelper.List(f, this);

            public void m_Truncate(nuint len)
            {
                if (len > m_Len()) throw new PanicException("Length out of range");
                length = (int)len;
            }
            
            public crt_Core.mod_Option.s_Option<P_T> m_Pop()
            {
                if (m_IsEmpty()) return crt_Core.mod_Option.s_Option<P_T>.v_None.instance;
                var value = body[length - 1];
                length -= 1;
                return crt_Core.mod_Option.s_Option<P_T>.v_Some.ctor(value);
            }

            // slice functions
            public Slice<P_T> Index(Range<nuint> range) => m_AsSlice().Index(range);
            public P_T Index(nuint index) => m_AsSlice().Index(index);
        }
    }
}

public static partial class SliceExtensions
{
    extension<T>(Slice<T> self)
    {
        public crt_Alloc.mod_Vec.s_Vec<T> m_ToVec() => new(self.ToArray());
    }
}

public static class VecCollectExt
{
    extension<T, E>(crt_Core.mod_Result.s_Result<crt_Alloc.mod_Vec.s_Vec<T>, E>)
    {
        public static crt_Core.mod_Result.s_Result<crt_Alloc.mod_Vec.s_Vec<T>, E> m_FromIter(IEnumerator<crt_Core.mod_Result.s_Result<T, E>> iterator) =>
            IterHelper.CollectResult(iterator, crt_Alloc.mod_Vec.s_Vec<T>.m_FromIter);
    }

    extension<T>(crt_Core.mod_Option.s_Option<crt_Alloc.mod_Vec.s_Vec<T>>)
    {
        public static crt_Core.mod_Option.s_Option<crt_Alloc.mod_Vec.s_Vec<T>> m_FromIter(IEnumerator<crt_Core.mod_Option.s_Option<T>> iterator) =>
            IterHelper.CollectOption(iterator, crt_Alloc.mod_Vec.s_Vec<T>.m_FromIter);
    }
}
