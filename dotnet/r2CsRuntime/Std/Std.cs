using r2CsRuntime;

namespace VrcGetVpm;

// HashMap with Path keys (`HashMap<PathBuf, V>`, `HashMap<Box<Path>, V>`), for the hand-written code:
// the witnesses of Path, to which those of PathBuf and Box<Path> forward. Paths are strings, but
// they are equal by their components.
public static class PathHashMap
{
    public static crt_Core.mod_Option.s_Option<V> InsertPath<V>(
        this crt_Std.mod_Collections.mod_Hash.mod_Map.s_HashMap<string, V> map, string key, V value) =>
#if R2CS_DEFAULT_KEYS
        map.m_Insert(key, value);
#else
        map.m_Insert<crt_Core.mod_Cmp.w_Eq<string, crt_Std.mod_Path.Impl_Core_Cmp_Eq_for_Path, crt_Std.mod_Path.Impl_Core_Cmp_PartialEq_for_Path>, crt_Std.mod_Path.Impl_Core_Hash_Hash_for_Path>(key, value);
#endif
}
