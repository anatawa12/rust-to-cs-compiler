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

public static class HashSetDebugExt
{
    extension<T>(crt_Std.mod_Collections.mod_Hash.mod_Set.s_HashSet<T> self)
    {
        public string DebugStr() => throw null;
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
