// The methods of `Vec`, which is `List<T>` with `--cs-lists`. Those of slices are in Lists.cs.
#if R2CS_CS_LISTS
using r2CsRuntime;
using VrcGetVpm;

// in the global namespace, so that the hand-written files of any namespace find them
public static class VecExtensions
{
    extension<T>(List<T> self)
    {
        public static List<T> m_New() => new();
        public static List<T> m_WithCapacity(usize capacity) => new((int)capacity);
        public static List<T> m_Default() => new();

        public static List<T> m_FromIter(IEnumerator<T> iterator)
        {
            var result = new List<T>();
            result.m_Extend(iterator);
            return result;
        }

        // `Deref` of `Vec` is called instead of the witness (see the transpiler)
        public static IReadOnlyList<T> m_Deref(List<T> vec) => vec;
        public IReadOnlyList<T> m_IntoBoxedSlice() => self;

        // `*r = v` through `&mut Vec<T>`: the C# reference is the object. `o` is moved.
        public void set(List<T> o)
        {
            self.Clear();
            self.AddRange(o);
        }

        // `mem::replace(r, v)` through `&mut Vec<T>`: the old contents in a new object
        public List<T> replace(List<T> o)
        {
            var old = new List<T>(self);
            self.set(o);
            return old;
        }

        public void m_Push(T value) => self.Add(value);
        public void m_Reserve(usize count) => self.Capacity = Math.Max(self.Capacity, checked(self.Count + (int)count));

        public void m_Retain(Func<T, bool> cond) => self.RemoveAll(x => !cond(x));
        // elements are passed by value; mutation of value-type elements is not reflected
        public void m_RetainMut(Func<T, bool> cond) => self.m_Retain(cond);

        public T m_SwapRemove(usize index)
        {
            var result = self[(int)index];
            self[(int)index] = self[self.Count - 1];
            self.RemoveAt(self.Count - 1);
            return result;
        }

        public void m_Insert(usize index, T element) => self.Insert((int)index, element);

        public T m_Remove(usize index)
        {
            var result = self[(int)index];
            self.RemoveAt((int)index);
            return result;
        }

        public void m_Extend(IEnumerator<T> iterator)
        {
            using var inner = iterator;
            while (inner.MoveNext()) self.Add(inner.Current);
        }

        public void ExtendFromSlice(IReadOnlyList<T> data) => self.AddRange(data);

        // `extract_if`: the elements the predicate takes, removed as they are yielded
        public IEnumerator<T> m_ExtractIf(Range<usize> range, Func<T, bool> pred)
        {
            var (start, end) = range.GetIndexRage((usize)self.Count);
            return ExtractIf(self, (int)start, (int)(end - start), pred);
        }

        public void m_Clear() => self.Clear();

        public void m_Truncate(usize length)
        {
            if (length > (usize)self.Count) throw new PanicException("Length out of range");
            self.RemoveRange((int)length, self.Count - (int)length);
        }

        public crt_Core.mod_Option.s_Option<T> m_Pop()
        {
            if (self.Count == 0) return crt_Core.mod_Option.s_Option<T>.None;
            var value = self[self.Count - 1];
            self.RemoveAt(self.Count - 1);
            return crt_Core.mod_Option.s_Option<T>.Some(value);
        }
    }

    public static void m_ExtendFromSlice<T, W_T_Clone>(this List<T> self, IReadOnlyList<T> data)
        where W_T_Clone : struct, crt_Core.mod_Clone.t_Clone<T>
    {
        for (var i = 0; i < data.Count; i++) self.Add(default(W_T_Clone).m_Clone(data[i]));
    }

    private static IEnumerator<T> ExtractIf<T>(List<T> list, int index, int count, Func<T, bool> pred)
    {
        while (count-- > 0)
        {
            var value = list[index];
            if (pred(value))
            {
                list.RemoveAt(index);
                yield return value;
            }
            else
            {
                index++;
            }
        }
    }
}
#endif
