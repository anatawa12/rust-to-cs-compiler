#nullable enable
using System;
using System.Collections.Generic;

namespace VrcGetVpm;

// Native parts of exstd/exindexmap/src/map.rs
public static partial class crt_Indexmap
{
    public static partial class mod_Map
    {
        public partial class s_IndexMap<P_K, P_V> : crt_Core.mod_Fmt.t_Debug
        {
            public crt_Core.mod_Result.s_Result<ValueTuple, crt_Core.mod_Fmt.s_Error> DebugFmt(crt_Core.mod_Fmt.s_Formatter f) => DebugHelper.Map(f, this);
        }

        /// hash -> indices of entries
        public partial class s_RawIndex
        {
            private readonly Dictionary<ulong, List<nuint>> _table = new();

            public static partial s_RawIndex m_New() => new();

            public partial crt_Core.mod_Option.s_Option<nuint> m_Find(ulong hash, Func<nuint, bool> eq)
            {
                if (_table.TryGetValue(hash, out var list))
                    foreach (var index in list)
                        if (eq(index))
                            return crt_Core.mod_Option.s_Option<nuint>.v_Some.ctor(index);
                return crt_Core.mod_Option.s_Option<nuint>.v_None.instance;
            }

            public partial void m_Insert(ulong hash, nuint index)
            {
                if (!_table.TryGetValue(hash, out var list)) _table[hash] = list = new List<nuint>(1);
                list.Add(index);
            }

            public partial void m_Erase(ulong hash, nuint index)
            {
                if (_table.TryGetValue(hash, out var list) && list.Remove(index) && list.Count == 0)
                    _table.Remove(hash);
            }

            public partial void m_Replace(ulong hash, nuint old, nuint @new)
            {
                if (!_table.TryGetValue(hash, out var list)) return;
                var i = list.IndexOf(old);
                if (i >= 0) list[i] = @new;
            }

            public partial void m_Clear() => _table.Clear();
        }
    }
}

