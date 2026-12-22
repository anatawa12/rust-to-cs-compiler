using System.Collections;
using System.Reflection;
using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Alloc
{
    public static partial class mod_Vec
    {
        public partial class s_Vec<P_T> : IEnumerable<P_T>
        {
            private P_T[] body;
            private int length;

            public s_Vec(P_T[] contents)
            {
                body = contents;
                length = contents.Length;
            }
            // `*r = v` through `&mut Vec<T>`: the C# reference is the object. `o` is moved.
            public void set(s_Vec<P_T> o)
            {
                body = o.body;
                length = o.length;
            }
            // `mem::replace(r, v)` through `&mut Vec<T>`: the old contents in a new object
            public s_Vec<P_T> replace(s_Vec<P_T> o)
            {
                var old = new s_Vec<P_T>(body, length);
                set(o);
                return old;
            }

            private s_Vec(P_T[] contents, int length)
            {
                body = contents;
                this.length = length;
            }

            public static partial s_Vec<P_T> m_New() => new s_Vec<P_T>(Array.Empty<P_T>());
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
            // `Box<[T]>` is the slice in C#
            public Slice<P_T> m_IntoBoxedSlice() => m_AsSlice();

            public IEnumerator<P_T> m_Iter() => new SliceIter<P_T>(body, 0, length);
            public IEnumerator<P_T> m_IntoIter() => m_Iter();
            // `&mut T` is the object itself in C#
            public IEnumerator<P_T> m_IterMut() => m_Iter();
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

            public void m_Insert(nuint index, P_T element)
            {
                if (index > m_Len()) throw new PanicException("insertion index should be <= len");
                m_Reserve(1);
                Array.Copy(body, (int)index, body, (int)index + 1, length - (int)index);
                body[index] = element;
                length += 1;
            }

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

            // `==` of the hand-written C#, by C# `Equals` of the elements. The transpiled code
            // compares and hashes `Vec` with the witnesses of exalloc's impls.
            public static bool operator ==(s_Vec<P_T> self, s_Vec<P_T> right) => self.m_Eq(right);
            public static bool operator !=(s_Vec<P_T> self, s_Vec<P_T> right) => !self.m_Eq(right);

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
            public ref P_T Index(nuint index) => ref m_AsSlice().Index(index);
        }
    }
}

public static partial class SliceExtensions
{
    extension<T>(Slice<T> self)
    {
        public crt_Alloc.mod_Vec.s_Vec<T> m_ToVec() => new(self.ToArray());
    }

    // `<[S]>::join` with a `&str` separator (`impl<S: Borrow<str>> Join<&str> for [S]`), for `String`
    // and `&str`
    extension(Slice<crt_Alloc.mod_String.s_String> self)
    {
        public crt_Alloc.mod_String.s_String m_Join(RustStr separator)
        {
            var result = crt_Alloc.mod_String.s_String.m_New();
            for (var i = 0; i < self.Length; i++)
            {
                if (i != 0) result.m_PushStr(separator);
                result.m_PushStr(self[i].m_AsStr());
            }
            return result;
        }
    }

    extension(Slice<RustStr> self)
    {
        public crt_Alloc.mod_String.s_String m_Join(RustStr separator)
        {
            var result = crt_Alloc.mod_String.s_String.m_New();
            for (var i = 0; i < self.Length; i++)
            {
                if (i != 0) result.m_PushStr(separator);
                result.m_PushStr(self[i]);
            }
            return result;
        }
    }
}

