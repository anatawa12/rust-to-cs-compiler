#nullable enable
using System;
using System.Collections;
using System.Collections.Generic;
using System.Net.Mail;
using System.Runtime.CompilerServices;
using System.Text;
using System.Web;
using System.Xml.Schema;
using r2CsRuntime;

namespace VrcGetVpm;

public static partial class crt_Std
{
    public static class mod_Io
    {
        public interface t_Write
        {
        }

        [Union]
        public class s_SeekFrom
        {
            private object _value;
            public object Value => _value;

            public s_SeekFrom(v_Start value) => _value = value;
            public class v_Start
            {
                public required ulong f_0;
                public static s_SeekFrom ctor(ulong f_0) => new v_Start { f_0 = f_0 };
            }
        }
    }

    public static class mod_Fs
    {
        public class s_File {}

        //[Union]
        public class s_FileType
        {
            public bool m_IsDir() => throw null;
            public bool m_IsFile() => throw null;
        }

        public class s_Metadata
        {
            public s_FileType m_FileType() => throw null;
        }

        public class s_ReadDir
        {
        }

        public class s_DirEntry
        {
            public string m_FileName() => throw null;
            public crt_Core.mod_Result.s_Result<s_FileType, crt_Core.mod_Io.mod_Error.s_Error> m_FileType() => throw null;
            public crt_Core.mod_Result.s_Result<s_Metadata, crt_Core.mod_Io.mod_Error.s_Error> m_Metadata() => throw null;
        }
    }

    public static partial class mod_Path
    {
        public partial class s_Path
        {
            public bool m_Exists() => throw null;
        }
    }

    public static partial class mod_Collections
    {
        public static partial class mod_Hash
        {
            public static partial class mod_Set
            {
                public partial class s_HashSet<T>
                {
                    public static HashSet<T> m_New() => new();

                    public static HashSet<T> m_FromIter(T[] strings)
                    {
                        throw new NotImplementedException();
                    }
                }
            }

            public static partial class mod_Map
            {
                public partial class s_HashMap<K, V>
                {
                    public static Dictionary<K, V> m_New() => new();
                }

                [Union]
                public partial class s_Entry<K, V>
                {
                    private object _value;
                    public object Value => this._value;

                    public V m_OrDefault() => throw null;

                    public s_Entry(v_Occupied value) => _value = value;
                    public class v_Occupied
                    {
                        public required s_OccupiedEntry<K, V> f_0;
                    }

                    public s_Entry(v_Vacant value) => _value = value;
                    public class v_Vacant
                    {
                        public required s_VacantEntry<K, V> f_0;
                    }
                }

                public partial class s_OccupiedEntry<K, V>
                {
                    private Dictionary<K, V> _inner;
                    private K key;
                    private V value;

                    public V m_GetMut() => value;
                    public V m_Get() => value;
                    public void m_Insert(V ctor) => this._inner[key] = ctor;
                }

                public partial class s_VacantEntry<K, V>
                {
                    private Dictionary<K, V> _inner;
                    private K key;

                    public void m_Insert(V ctor) => this._inner.Add(key, ctor);
                }
            }
        }
    }

    public static partial class mod_Time
    {
        public class s_Instant
        {
            public static s_Instant m_Now() => throw null;

            public static s_Duration operator-(s_Instant a, s_Instant b) => throw null;

            public s_Duration m_Elapsed() => this - m_Now();
        }

        public class s_Duration : crt_Core.mod_Fmt.t_Debug
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DebugFmt(crt_Core.mod_Fmt.s_Formatter p_0) => throw null;
        }
    }

    public static partial class mod_Sync
    {
        public static partial class mod_OnceLock
        {
            public class s_OnceLock<T>
            {
                private bool _initialized;
                private T? _value;
                private object _lock = new object();
                public static s_OnceLock<T> m_New() => new();

                public crt_Core.mod_Result.s_Result<ValueTuple, T> m_Set(T value)
                {
                    lock (_lock)
                    {
                        if (_initialized)
                        {
                            return crt_Core.mod_Result.s_Result<ValueTuple, T>.v_Err.ctor(value);
                        }
                        else
                        {
                            _value = value;
                            _initialized = true;
                            return crt_Core.mod_Result.s_Result<ValueTuple, T>.v_Ok.ctor(default);
                        }
                    }
                }

                public crt_Core.mod_Option.s_Option<T> m_Take()
                {
                    // ReSharper disable InconsistentlySynchronizedField
                    // in original code m_Take takes &mut self
                    if (_initialized)
                    {
                        var result = crt_Core.mod_Option.s_Option<T>.v_Some.ctor(_value!);
                        _initialized = false;
                        _value = default;
                        return result;
                    }
                    else
                    {
                        return crt_Core.mod_Option.s_Option<T>.v_None.instance;
                    }
                    // ReSharper restore InconsistentlySynchronizedField
                }
            }
        }
    }

    public static partial class mod_Env
    {
        public static crt_Core.mod_Option.s_Option<string> m_VarOs(RustStr key) =>
            System.Environment.GetEnvironmentVariable(key.ToString()) is { } env
                ? crt_Core.mod_Option.s_Option<string>.v_Some.ctor(env)
                : crt_Core.mod_Option.s_Option<string>.v_None.instance;
    }
}

public static class crt_FuturesCore
{
    public static class mod_Stream
    {
        public interface t_Stream<P_Item>
        {
        }

        public interface t_TryStream<A_OK, A_Error>
        {
        }
    }
}

public static class crt_FuturesIo
{
    public static class mod_IfStd
    {
        public interface t_AsyncWrite
        {
        }
        public interface t_AsyncRead
        {
        }

        public interface t_AsyncBufRead : t_AsyncRead
        {
        }

        public interface t_AsyncSeek
        {
        }
    }
}

public static class crt_SerdeJson
{
    public static class mod_Map
    {
        public class s_Map<K, V>
        {
#if SERDE
            public static crt_Core.mod_Result.s_Result<s_Map<K, V>, P_D_Error> m_Deserialize<P_D_Error, P_D_Error_statics>(global::VrcGetVpm.crt_SerdeCore.mod_De.t_Deserializer<P_D_Error, P_D_Error_statics> deserializer)
                where P_D_Error : global::VrcGetVpm.crt_SerdeCore.mod_De.t_Error<P_D_Error, P_D_Error_statics>
                where P_D_Error_statics : struct, global::VrcGetVpm.crt_SerdeCore.mod_De.t_Error<P_D_Error, P_D_Error_statics>.Statics
            {
                throw null;
            }
#endif

            public s_Map<K, V> m_Clone() => throw null;
            public static s_Map<K, V> m_Default() => throw null;
        }

        public class s_IntoIter : System.Collections.Generic.IEnumerator<(string, mod_Value.s_Value)>
        {
            public crt_Core.mod_Option.s_Option<(string, mod_Value.s_Value)> m_Next() => throw null;

            public bool MoveNext()
            {
                throw new NotImplementedException();
            }

            public void Reset()
            {
                throw new NotImplementedException();
            }

            public (string, mod_Value.s_Value) Current { get; }

            object? IEnumerator.Current => Current;

            public void Dispose()
            {
                throw new NotImplementedException();
            }
        }
    }

    public static class mod_Value
    {
        [Union]
        public class s_Value
        {
            private object _value;
            public object Value => _value;

            public s_Value(v_Object v) => _value = v;
            public class v_Object
            {
                public required mod_Map.s_Map<string, s_Value> f_0;

                public static v_Object ctor(mod_Map.s_Map<string, s_Value> f_0) => new v_Object() { f_0 = f_0 };
            }

            public s_Value(v_String v) => _value = v;
            public class v_String
            {
                public required string f_0;

                public static v_String ctor(string f_0) => new v_String() { f_0 = f_0 };
                public static v_String ctor(crt_Alloc.mod_String.s_String f_0) => new v_String() { f_0 = f_0.ToString() };
            }
        }
    }

    public static class mod_Error
    {
        public class s_Error: crt_Core.mod_Fmt.t_Display
        {
            public s_Category m_Classify() => throw null;

            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DisplayFmt(crt_Core.mod_Fmt.s_Formatter p_0)
            {
                throw new NotImplementedException();
            }
        }

        [Union]
        public class s_Category
        {
            private object _inner;
            public object Value => _inner;

            public s_Category(v_Io inner) => _inner = inner;
            public class v_Io { }

            public s_Category(v_Syntax inner) => _inner = inner;
            public class v_Syntax { }

            public s_Category(v_Data inner) => _inner = inner;
            public class v_Data { }

            public s_Category(v_Eof inner) => _inner = inner;
            public class v_Eof { }
        }
    }

    public static class mod_Ser
    {
        public interface t_Formatter
        {
        }
    }
}

public static class crt_FuturesUtil
{
    public static class mod_Io
    {
        public static class mod_AllowStd
        {
            public class s_AllowStdIo<T>
            {
                
            }
        }

        public static class mod_Copy
        {
            public static RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_Copy<Src, Dst>(Src src, Dst dst) => throw null;
        }

        public static partial class mod_BufReader
        {
            public partial class s_BufReader<T> : crt_FuturesIo.mod_IfStd.t_AsyncBufRead, crt_FuturesIo.mod_IfStd.t_AsyncSeek, crt_Core.mod_Marker.t_Unpin
            {
                public static s_BufReader<T> m_New(T value) => throw null;

                public async RustTask<crt_Core.mod_Result.s_Result<nuint, crt_Core.mod_Io.mod_Error.s_Error>> m_ReadLine(crt_Alloc.mod_String.s_String lBuffer0)
                {
                    throw new NotImplementedException();
                }
            }
        }
    }

    public static class mod_Stream
    {
        public static class mod_FuturesUnordered
        {
            public class s_FuturesUnordered<Unused, T>
            {
                public static s_FuturesUnordered<Unused, T> m_New() => new s_FuturesUnordered<Unused, T>();

                public void m_Push(T value)
                {
                }

                public static s_FuturesUnordered<Unused, T> m_FromIter(IEnumerator<RustTask<T>> mMap)
                {
                    throw new NotImplementedException();
                }
            }
        }
    }

    public static class mod_Future
    {
        public static class mod_JoinAll
        {
            public static RustTask<crt_Alloc.mod_Vec.s_Vec<T>> m_JoinAll<T>(IEnumerator<RustTask<T>> _) => throw null;
        }

        public static class mod_Join
        {
            public static RustTask<(T, U)> m_Join<T, U>(RustTask<T> t, RustTask<U> u) => throw null;
        }

        public static class mod_TryJoin
        {
            public static RustTask<crt_Core.mod_Result.s_Result<(T, U), E>> m_TryJoin<T, E, U>(RustTask<crt_Core.mod_Result.s_Result<T, E>> t, RustTask<crt_Core.mod_Result.s_Result<U, E>> u) => throw null;
        }

        public static class mod_Future_
        {
            public class s_Map<T, A>
            {
                
            }

            public class s_Then<T, T1, T2>
            {
            }
        }
    }
}

public static class crt_Sha2
{
    public class s_Sha256
    {
        public static s_Sha256 m_Default() => throw null;

        //public m_Finalize()
    }
}

public static class crt_SerdePathToError
{
    public class s_Error<T>
    {
        public T m_Inner() => throw null;
        public T m_IntoInner() => throw null;
    }
}

public static partial class crt_Indexmap
{
    public static partial class mod_Map
    {
        public class s_IndexMap<K, V> : System.Collections.Generic.IEnumerable<KeyValuePair<K, V>>
        {
            public static s_IndexMap<K, V> m_New() => new();
            public s_IndexMap<K, V> m_Clone() => new();

            public void m_Insert(K k, V value) => throw null!;

            public System.Collections.Generic.IEnumerator<KeyValuePair<K, V>> m_IntoIter() => throw null;
            public System.Collections.Generic.IEnumerator<KeyValuePair<K, V>> m_Iter() => throw null;
            public System.Collections.Generic.IEnumerator<V> m_Values() => throw null;
            public crt_Core.mod_Option.s_Option<KeyValuePair<K, V>> m_GetKeyValue(K key) => throw null;
            public crt_Core.mod_Option.s_Option<V> m_Get(K key) => throw null;

            public bool m_ContainsKey(K toRemove0) => throw null;

            public IEnumerator<KeyValuePair<K, V>> GetEnumerator() => throw new NotImplementedException();
            IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

            public bool m_IsEmpty() => throw null;
            public static s_IndexMap<K, V> m_Default() => new s_IndexMap<K, V>();
            public IEnumerator<K> m_Keys() => throw null;

            public void m_ShiftRemove(K key) => throw null;

            public static s_IndexMap<K, V> m_FromIter(IEnumerator<(K, V)> mChain) => throw null;
        }
    }
}

public static partial class crt_Url
{
    public partial class s_Url
    {
        public string m_ToString() => throw null;
    }
}

public static partial class crt_Either
{
    [Union]
    public class s_Either<L, R>
    {
        private object _value;
        public object Value => _value;

        public s_Either(v_Left vakue) => _value = vakue;
        public class v_Left
        {
            public required L f_0;
            public static s_Either<L, R> ctor(L value) => new v_Left { f_0 = value };
        }
        
        public s_Either(v_Right vakue) => _value = vakue;
        public class v_Right
        {
            public required R f_0;
            public static s_Either<L, R> ctor(R value) => new v_Right { f_0 = value };
        }
    }
}

public static partial class crt_Tokio
{
    public static partial class mod_Fs
    {
        public static class mod_ReadDir
        {
            public class s_DirEntry
            {
                
            }
            public class s_ReadDir
            {
                
            }
        }
    }
}

public static partial class crt_AsyncZip
{
    public static partial class mod_Base
    {
        public static partial class mod_Read
        {
            public static partial class mod_Seek
            {
                public class s_ZipFileReader<T>
                    where T: crt_FuturesIo.mod_IfStd.t_AsyncRead
                {
                    public static RustTask<crt_Core.mod_Result.s_Result<s_ZipFileReader<T>, s_ZipError>> m_New(T vale) => throw null;
                }

                public class s_ZipError
                {
                    
                }
            }

            public static partial class mod_Io
            {
                public static partial class mod_Entry
                {
                    public class s_ZipEntryReader<T, E>
                    {
                        
                    }

                    public class s_WithoutEntry
                    {
                    }
                }
            }
        }
    }
}

public static partial class crt_Uuid
{
    public class s_Uuid
    {
        public static s_Uuid m_NewV4() => new s_Uuid();
    }
}

public struct Int128 {}
public struct UInt128 {}

public static partial class RustExt
{
    public static void m_Hash(this bool self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this byte self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this ushort self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this uint self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this ulong self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this sbyte self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this short self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this int self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this long self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this char self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this string self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;
    public static void m_Hash(this System.ValueTuple self, global::VrcGetVpm.crt_Core.mod_Hash.t_Hasher hasher) => throw null;


    public static void Deconstruct<K, V>(this KeyValuePair<K, V> self, out K k, out V v) => (k, v) = (self.Key, self.Value);
    //public static string m_AsRef(this string self) => self;
    public static bool m_IsEmpty<T>(this T[] self) => self.Length == 0;
    public static bool m_IsEmpty(this string self) => self.Length == 0;

    public static System.Collections.Generic.IEnumerator<T> m_Iter<T>(this IEnumerable<T> self) => new EnumerableIterator<T>(self);
    public static System.Collections.Generic.IEnumerator<T> m_IntoIter<T>(this IEnumerable<T> self) => new EnumerableIterator<T>(self);
    private class EnumerableIterator<T>(IEnumerable<T> self) : System.Collections.Generic.IEnumerator<T>
    {
        public crt_Core.mod_Option.s_Option<T> m_Next() => throw null;
        public bool MoveNext()
        {
            throw new NotImplementedException();
        }

        public void Reset()
        {
            throw new NotImplementedException();
        }

        public T Current { get; }

        object? IEnumerator.Current => Current;

        public void Dispose()
        {
            throw new NotImplementedException();
        }
    }

    public static T m_ToOwned<T>(this T self) => self; // TODO? do actually this good


    public static crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E> m_Transpose<T, E>(
        this crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>> self) => self switch
    {
        crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>.v_None => crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Ok.ctor(crt_Core.mod_Option.s_Option<T>.v_None.instance),
        crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>.v_Some { f_0: crt_Core.mod_Result.s_Result<T, E>.v_Ok { f_0: var value } } => crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Ok.ctor(crt_Core.mod_Option.s_Option<T>.v_Some.ctor(value)),
        crt_Core.mod_Option.s_Option<crt_Core.mod_Result.s_Result<T, E>>.v_Some { f_0: crt_Core.mod_Result.s_Result<T, E>.v_Err { f_0: var error } } => crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>.v_Err.ctor(error),
    };

    public static System.Collections.Generic.IEnumerator<T> m_IntoIter<T>(this crt_Core.mod_Option.s_Option<T> self) => throw null;

    public static crt_Core.mod_Result.s_Result<global::System.ValueTuple, crt_Core.mod_Fmt.s_Error> DisplayFmt(this ulong v, crt_Core.mod_Fmt.s_Formatter formatter) => throw null;

    public static crt_Core.mod_Option.s_Option<Slice<T>> m_StripPrefix<T>(this Slice<T> self, Slice<T> match) => throw null;

    public static crt_Core.mod_Cmp.s_Ordering m_Cmp<C>(this C self, C other) where C : IComparable<C> =>
        self.CompareTo(other) switch
        {
            < 0 => crt_Core.mod_Cmp.s_Ordering.v_Less.instance,
            0 => crt_Core.mod_Cmp.s_Ordering.v_Equal.instance,
            > 0 => crt_Core.mod_Cmp.s_Ordering.v_Greater.instance,
        };

    public static crt_Core.mod_Cmp.s_Ordering m_Cmp(this nuint self, nuint other) =>
        0 switch
        {
            _ when self < other => crt_Core.mod_Cmp.s_Ordering.v_Less.instance,
            _ when self > other => crt_Core.mod_Cmp.s_Ordering.v_Greater.instance,
            _ => crt_Core.mod_Cmp.s_Ordering.v_Equal.instance,
        };

    public static nuint m_SaturatingSub(this nuint self, nuint other) => self < other ? 0 : self - other;

    public static IEnumerable<(string name, string value)> m_QueryPairs(this Uri self)
    { 
        var query = HttpUtility.ParseQueryString(self.Query);
        return query.Keys
            .OfType<string>()
            .Select(k => (k, query[k]));
    }

    public static IEnumerator<T> GetEnumerator<T>(this System.Collections.Generic.IEnumerator<T> iterator) => iterator;
    public static IEnumerator<KeyValuePair<K, V>> GetEnumerator<K, V>(this crt_Indexmap.mod_Map.s_IndexMap<K, V> self) => self.m_IntoIter();

    public static bool m_Insert<T>(this HashSet<T> self, T value) => self.Add(value);
    public static bool m_Contains<T>(this HashSet<T> self, T value) => self.Contains(value);

#if SERDE_MANUAL
    public static string m_ToString(this crt_SerdeCore.mod_De.t_Expected expected) => throw null;
#endif
}

public static class DictionaryExt
{
    extension<K, V>(Dictionary<K, V> self)
    {
        public static Dictionary<K, V> m_New() => new();
        public static Dictionary<K, V> m_Default() => new();
        public static Dictionary<K, V> m_FromIter(System.Collections.Generic.IEnumerator<(K, V)> iterator) => throw null;
        public bool m_ContainsKey(K key) => self.ContainsKey(key);
        public System.Collections.Generic.IEnumerator<(K, V)> m_IntoIter() => throw null;
        public System.Collections.Generic.IEnumerator<(K, V)> m_IterMut() => throw null;
        public bool m_IsEmpty() => self.Count == 0;
        public void m_Remove(K key) => self.Remove(key);
        public crt_Std.mod_Collections.mod_Hash.mod_Map.s_Entry<K, V> m_Entry(K key) => throw null;
        public void m_Insert(K key, V value) => throw null;
        public System.Collections.Generic.IEnumerator<V> m_IntoValues() => throw null;
        public crt_Core.mod_Option.s_Option<KeyValuePair<K, V>> m_GetKeyValue(K key) => throw null;
        public Dictionary<K, V> m_Clone() => throw null;
        public crt_Core.mod_Option.s_Option<V> m_Get(K key) =>
            self.TryGetValue(key, out var value)
                ? crt_Core.mod_Option.s_Option<V>.v_Some.ctor(value)
                : crt_Core.mod_Option.s_Option<V>.v_None.instance;

        public crt_Core.mod_Option.s_Option<V> m_GetMut(K key) => self.m_Get(key);
        public System.Collections.Generic.IEnumerator<V> m_Values() => throw null;
        public V Index(K key) => self[key];
    }
}

public static class HashSetExt
{
    extension(HashSet<string> self)
    {
        public string DebugStr() => throw null;
    }
    extension(HashSet<RustStr> self)
    {
        public string DebugStr() => throw null;
    }
    extension<T>(HashSet<T> self)
    {
        public static HashSet<T> m_New() => new HashSet<T>();
        public static HashSet<T> m_FromIter(IEnumerable<T> iterator) => throw null;
        public static HashSet<T> m_FromIter(IEnumerator<T> iterator) => throw null;

        public IEnumerator<T> m_Drain() => throw null;

        public bool m_Remove(T item) => self.Remove(item);

        public bool m_IsEmpty() => self.Count == 0;
        public HashSet<T> m_Clone() => new HashSet<T>(self);
    }
}

public static class ListExt
{
    extension(crt_Alloc.mod_Vec.s_Vec<string> self) {
        public string DebugStr() => throw null;
    }

    extension<T>(crt_Alloc.mod_Vec.s_Vec<T> self)
    where T : crt_Core.mod_Fmt.t_Debug
    {
        public string DebugStr() => throw null;
    }
}

public static class ResultExt
{
    extension<T, E>(crt_Core.mod_Result.s_Result<crt_Alloc.mod_Vec.s_Vec<T>, E> self)
    {
        public static crt_Core.mod_Result.s_Result<crt_Alloc.mod_Vec.s_Vec<T>, E> m_FromIter(
            System.Collections.Generic.IEnumerator<crt_Core.mod_Result.s_Result<T, E>> iterator) =>
            throw null;
    }

    extension<K, V, E>(crt_Core.mod_Result.s_Result<crt_Indexmap.mod_Map.s_IndexMap<K, V>, E> self)
    {
        public static crt_Core.mod_Result.s_Result<crt_Indexmap.mod_Map.s_IndexMap<K, V>, E> m_FromIter(
            System.Collections.Generic.IEnumerator<crt_Core.mod_Result.s_Result<(K, V), E>> iterator) =>
            throw null;
    }

    extension<T, E>(crt_Core.mod_Result.s_Result<crt_Core.mod_Result.s_Result<T, E>, E> self)
    {
        public crt_Core.mod_Result.s_Result<T, E> m_Flatten() => self switch
        {
            crt_Core.mod_Result.s_Result<crt_Core.mod_Result.s_Result<T, E>, E>.v_Ok { f_0: var value } => value,
            crt_Core.mod_Result.s_Result<crt_Core.mod_Result.s_Result<T, E>, E>.v_Err { f_0: var err } => crt_Core.mod_Result.s_Result<T, E>.v_Err.ctor(err),
        };
    }
    

    extension<T>(crt_Core.mod_Result.s_Result<T, crt_AsyncZip.mod_Base.mod_Read.mod_Seek.s_ZipError> self)
    {
        public crt_Core.mod_Result.s_Result<T, crt_Core.mod_Io.mod_Error.s_Error> m_ErrMapped() => throw null;
    }
}
public static class ResultExt1 {
    extension<K, V, E>(crt_Core.mod_Result.s_Result<Dictionary<K, V>, E> self)
    {
        public static crt_Core.mod_Result.s_Result<Dictionary<K, V>, E> m_FromIter(
            System.Collections.Generic.IEnumerator<crt_Core.mod_Result.s_Result<(K, V), E>> iterator) =>
            throw null;
    }
}

public static class OptionExt
{
    extension<T>(crt_Core.mod_Option.s_Option<T> self)
    where T : struct
    {
        public crt_Core.mod_Option.s_Option<T> m_Copied() => self;
    }
    

    extension<T>(crt_Core.mod_Option.s_Option<crt_Core.mod_Option.s_Option<T>> self)
    {
        public crt_Core.mod_Option.s_Option<T> m_Flatten() => self switch
        {
            crt_Core.mod_Option.s_Option<crt_Core.mod_Option.s_Option<T>>.v_Some { f_0: var value } => value,
            crt_Core.mod_Option.s_Option<crt_Core.mod_Option.s_Option<T>>.v_None => crt_Core.mod_Option.s_Option<T>.v_None.instance,
        };
    }
}

public static class StructExt
{
    extension<T>(T self) where T : struct
    {
        public static T m_Default() => default(T);
    }
}

public static class IteratorExt {
    extension<T>(System.Collections.Generic.IEnumerator<T> self)
    {
        public (nuint, crt_Core.mod_Option.s_Option<nuint>) m_SizeHint() =>
            (0, crt_Core.mod_Option.s_Option<nuint>.v_None.instance);
        
        public System.Collections.Generic.IEnumerator<T> m_Filter(Func<T, bool> filter) => throw null;
        public crt_Core.mod_Option.s_Option<T> m_Find(Func<T, bool> filter) => throw null;
        public crt_Core.mod_Option.s_Option<nuint> m_Position(Func<T, bool> filter) => throw null;
        public System.Collections.Generic.IEnumerator<T> m_IntoIter() => self;
        public System.Collections.Generic.IEnumerator<T> m_Copied() => throw null;
        public System.Collections.Generic.IEnumerator<T> m_Cloned() => throw null;
        public System.Collections.Generic.IEnumerator<T> m_Chain(System.Collections.Generic.IEnumerator<T> other) => self;
        public System.Collections.Generic.IEnumerator<T> m_Chain(System.Collections.Generic.IEnumerable<T> other) => self;
        public System.Collections.Generic.IEnumerator<R> m_FlatMap<R>(Func<T, System.Collections.Generic.IEnumerator<R>> map) => throw null;
        public System.Collections.Generic.IEnumerator<R> m_FlatMap<R>(Func<T, System.Collections.Generic.IEnumerable<R>> map) => throw null;
        public System.Collections.Generic.IEnumerator<R> m_FilterMap<R>(Func<T, crt_Core.mod_Option.s_Option<R>> map) => throw null;
        public System.Collections.Generic.IEnumerator<R> m_Map<R>(Func<T, R> map) => throw null;
        public Dictionary<K, crt_Alloc.mod_Vec.s_Vec<T>> m_IntoGroupMapBy<K>(Func<T, K> map) => throw null;

        
        public bool m_Any(Func<T, bool> map) => throw null;
        public bool m_All(Func<T, bool> map) => throw null;
        public crt_Core.mod_Option.s_Option<T> m_MaxByKey<K>(Func<T, K> keySelector) where K : IComparable<K> => throw null;

        public crt_Core.mod_Option.s_Option<T> m_Reduce(Func<T, T, T> reducer)
        {
            if (!self.MoveNext()) return crt_Core.mod_Option.s_Option<T>.v_None.instance;
            var cursor = self.Current;
            while (self.MoveNext())
                cursor = reducer(cursor, self.Current);
            return crt_Core.mod_Option.s_Option<T>.v_Some.ctor(cursor);
        }

        public crt_Core.mod_Option.s_Option<T> m_Next() => self.MoveNext()
            ? crt_Core.mod_Option.s_Option<T>.v_Some.ctor(self.Current)
            : crt_Core.mod_Option.s_Option<T>.v_None.instance;

        public crt_Core.mod_Option.s_Option<T> m_Last()
        {
            if (!self.MoveNext()) return crt_Core.mod_Option.s_Option<T>.v_None.instance;
            var value = self.Current;
            while (self.MoveNext()) value = self.Current;
            return crt_Core.mod_Option.s_Option<T>.v_Some.ctor(value);
        }
    }

    extension<T>(System.Collections.Generic.IEnumerator<System.Collections.Generic.IEnumerator<T>> self)
    {
        public System.Collections.Generic.IEnumerator<T> m_Flatten() => throw null;
    }

    extension<T>(System.Collections.Generic.IEnumerator<System.Collections.Generic.IEnumerable<T>> self)
    {
        public System.Collections.Generic.IEnumerator<T> m_Flatten() => throw null;
    }

    extension<T, E>(System.Collections.Generic.IEnumerator<crt_Core.mod_Result.s_Result<T, E>> self)
    {
        public System.Collections.Generic.IEnumerator<crt_Core.mod_Result.s_Result<U, E>> m_MapOk<U>(Func<T, U> map) => throw null;
    }

    extension<T, E>(System.Collections.Generic.IEnumerator<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>> self)
    {
        public System.Collections.Generic.IEnumerator<crt_Core.mod_Result.s_Result<T, E>> m_FlattenOk() => throw null;
    }

    extension<K, V>(System.Collections.Generic.IEnumerator<(K, V)> self)
    {
        public Dictionary<K, crt_Alloc.mod_Vec.s_Vec<V>> m_IntoGroupMap() => throw null;
    }
}

public static class UrlExt
{
    extension(System.Uri self)
    {
        public string m_Scheme() => self.Scheme;
        public crt_Alloc.mod_String.s_String m_ToString() => ((crt_Alloc.mod_String.s_String)self.ToString());
        public RustStr m_AsStr() => ((crt_Alloc.mod_String.s_String)self.ToString()).m_AsStr();
        public string m_Host() => throw null; // Check return type
        public string m_Path() => self.AbsolutePath;
        public Uri m_ToOwned() => self;
        public Uri m_Clone() => self;

        public static crt_Core.mod_Result.s_Result<Uri, crt_Alloc.mod_String.s_String> m_Parse(RustStr url) => throw null;
        public static crt_Core.mod_Result.s_Result<Uri, FromStrErr> m_FromStr(RustStr url) => throw null;
    }

    public struct FromStrErr : crt_Core.mod_Fmt.t_Display
    {
        public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DisplayFmt(crt_Core.mod_Fmt.s_Formatter p_0)
        {
            throw new NotImplementedException();
        }
    }
}

public static class ByteExt
{
    extension(byte self)
    {
        public bool m_IsAsciiDigit() => self >= '0' && self <= '9';
        public static crt_Core.mod_Result.s_Result<byte, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(string text) =>
            byte.TryParse(text, out var result)
                ? crt_Core.mod_Result.s_Result<byte, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Ok.ctor(result)
                : crt_Core.mod_Result.s_Result<byte, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Err.ctor(crt_Core.mod_Num.mod_Error.s_ParseIntError.instance);
        public static crt_Core.mod_Result.s_Result<byte, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(RustStr text) =>
            byte.TryParse(text.ToString(), out var result)
                ? crt_Core.mod_Result.s_Result<byte, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Ok.ctor(result)
                : crt_Core.mod_Result.s_Result<byte, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Err.ctor(crt_Core.mod_Num.mod_Error.s_ParseIntError.instance);
    }
}

public static class ULongExt
{
    extension(ulong)
    {
        public static ulong c_MAX => ulong.MaxValue;

        public static crt_Core.mod_Result.s_Result<ulong, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(string text) =>
            ushort.TryParse(text, out var result)
                ? crt_Core.mod_Result.s_Result<ulong, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Ok.ctor(result)
                : crt_Core.mod_Result.s_Result<ulong, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Err.ctor(crt_Core.mod_Num.mod_Error.s_ParseIntError.instance);
        public static crt_Core.mod_Result.s_Result<ulong, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(RustStr text) =>
            ushort.TryParse(text.ToString(), out var result)
                ? crt_Core.mod_Result.s_Result<ulong, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Ok.ctor(result)
                : crt_Core.mod_Result.s_Result<ulong, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Err.ctor(crt_Core.mod_Num.mod_Error.s_ParseIntError.instance);
    }
}

public static class UShortExt
{
    extension(ushort)
    {
        public static crt_Core.mod_Result.s_Result<ushort, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(string text) =>
            ushort.TryParse(text, out var result)
                ? crt_Core.mod_Result.s_Result<ushort, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Ok.ctor(result)
                : crt_Core.mod_Result.s_Result<ushort, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Err.ctor(crt_Core.mod_Num.mod_Error.s_ParseIntError.instance);
        public static crt_Core.mod_Result.s_Result<ushort, crt_Core.mod_Num.mod_Error.s_ParseIntError> m_FromStr(RustStr text) =>
            ushort.TryParse(text.ToString(), out var result)
                ? crt_Core.mod_Result.s_Result<ushort, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Ok.ctor(result)
                : crt_Core.mod_Result.s_Result<ushort, crt_Core.mod_Num.mod_Error.s_ParseIntError>.v_Err.ctor(crt_Core.mod_Num.mod_Error.s_ParseIntError.instance);
    }
}

public static class FutureExt
{
    extension<T>(RustTask<T> self)
    {
        public async RustTask<U> m_Map<U>(Func<T, U> map) => map(await self);
        public async RustTask<U> m_Then<U>(Func<T, RustTask<U>> map) => await map(await self);
    }
}

public static class StreamExt
{
    extension<T>(crt_FuturesCore.mod_Stream.t_Stream<T> self)
    {
        public RustTask<crt_Core.mod_Option.s_Option<T>> m_Next() => throw null;
        public crt_FuturesCore.mod_Stream.t_Stream<U> m_FilterMap<U>(Func<T, RustTask<crt_Core.mod_Option.s_Option<U>>> f) => throw null;
    }

    extension<T, E>(crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<T, E>> self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<T>, E>> m_TryNext() => throw null;
        public crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<U, E>> m_TryFilterMap<U>(Func<T, RustTask<crt_Core.mod_Result.s_Result<crt_Core.mod_Option.s_Option<U>, E>>> f) => throw null;
        public crt_FuturesCore.mod_Stream.t_Stream<crt_Core.mod_Result.s_Result<U, E>> m_MapOk<U>(Func<T, U> f) => throw null;

        public RustTask<crt_Core.mod_Result.s_Result<U, E>> m_TryForEachConcurrent<U>(crt_Core.mod_Option.s_Option<nuint> limit, Func<T, RustTask<crt_Core.mod_Result.s_Result<U, E>>> f) => throw null;
    }
}

public static class FuturesIoExt
{
    extension(crt_FuturesIo.mod_IfStd.t_AsyncSeek self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_Seek(crt_Std.mod_Io.s_SeekFrom path) => throw null;
    }

    extension(crt_FuturesIo.mod_IfStd.t_AsyncRead self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_ReadToEnd(crt_Alloc.mod_Vec.s_Vec<byte> data) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_ReadToString(crt_Alloc.mod_String.s_String data) => throw null; // TODO
    }
    
    extension(crt_FuturesIo.mod_IfStd.t_AsyncWrite self)
    {
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_WriteAll(Slice<byte> data) => throw null;
        public RustTask<crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Io.mod_Error.s_Error>> m_Flush() => throw null;
    }
}

public static class byteArray
{
    public static crt_Core.mod_Result.s_Result<byte[], ValueTuple> m_FromHex(string hex) => throw null;
    public static crt_Core.mod_Result.s_Result<byte[], ValueTuple> m_FromHex(RustStr hex) => throw null;
}

public class Logging
{
    public static void trace(string msg) {}
    public static void trace(RustStr msg) {}
    public static void trace(crt_Alloc.mod_String.s_String msg) {}
    public static void debug(string msg) {}
    public static void debug(crt_Alloc.mod_String.s_String msg) {}
    public static void info(string msg) {}
    public static void info(RustStr msg) {}
    public static void info(crt_Alloc.mod_String.s_String msg) {}
    public static void warn(string msg) {}
    public static void warn(RustStr msg) {}
    public static void warn(crt_Alloc.mod_String.s_String msg) {}
    public static void error(string msg) {}
    public static void error(RustStr msg) {}
    public static void error(crt_Alloc.mod_String.s_String msg) {}
}

public class Asserts
{
    public static void assert(bool cond, Func<string> msg) {}
    public static void assert(bool cond, Func<RustStr> msg) {}
    public static void assert(bool cond, Func<crt_Alloc.mod_String.s_String> msg) {}
}

public class Cfg
{
    public static bool IsWindows() => System.Environment.OSVersion.Platform == PlatformID.Win32NT;
}

public static class SliceExt
{
    extension(Slice<byte>)
    {
        public static bool operator ==(Slice<byte> lhs, Slice<byte> rhs) => throw new NotImplementedException();
        public static bool operator !=(Slice<byte> lhs, Slice<byte> rhs) => !(lhs == rhs);
    }
}

public static class FuturesUnorderedExt
{
    extension<T>(crt_FuturesUtil.mod_Stream.mod_FuturesUnordered.s_FuturesUnordered<RustTask<T>, T> futures)
    {
        public RustTask<crt_Core.mod_Option.s_Option<T>> m_Next() => throw null;
    }
}

public static class HashHelper
{
    public static int HashCode(crt_Core.mod_Hash.t_Hash hash) => throw null;
}
