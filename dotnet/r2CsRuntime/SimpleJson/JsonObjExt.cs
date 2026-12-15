#nullable disable
using System;

namespace Anatawa12.SimpleJson
{
    // Operations r2cs needs in addition to upstream SimpleJson.
    // Kept out of SimpleJson.cs so that the file stays close to upstream.
    static class JsonObjExt
    {
        // serde_json::Map::remove with preserve_order: the last entry is moved to the removed position (swap_remove)
        public static bool SwapRemove(this JsonObj self, string key, out object value)
        {
            var index = self.Obj.FindIndex(p => p.Item1 == key);
            if (index == -1)
            {
                value = default;
                return false;
            }

            value = self.Obj[index].Item2;
            var last = self.Obj.Count - 1;
            self.Obj[index] = self.Obj[last];
            self.Obj.RemoveAt(last);
            return true;
        }

        public static bool TryGet<T>(this JsonObj self, string key, TypeDesc<T> typeDesc, out T value)
        {
            var index = self.Obj.FindIndex(p => p.Item1 == key);
            if (index == -1)
            {
                value = default;
                return false;
            }

            value = typeDesc.Cast(self.Obj[index].Item2);
            return true;
        }
    }
}
