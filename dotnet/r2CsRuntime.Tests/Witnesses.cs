// The witnesses of the traits that the tests pass to the methods with bounds.
global using StrEq = VrcGetVpm.crt_Core.mod_Cmp.w_Eq<string, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_Eq_for_str, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_PartialEq_for_str>;
global using StrPartialEq = VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_PartialEq_for_str;
global using StringEq = VrcGetVpm.crt_Core.mod_Cmp.w_Eq<string, VrcGetVpm.crt_Alloc.mod_String.Impl_Core_Cmp_Eq_for_String, VrcGetVpm.crt_Alloc.mod_String.Impl_Core_Cmp_PartialEq_for_String>;
global using StringPartialEq = VrcGetVpm.crt_Alloc.mod_String.Impl_Core_Cmp_PartialEq_for_String;
global using U32Eq = VrcGetVpm.crt_Core.mod_Cmp.w_Eq<uint, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_Eq_for_u32, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_u32>;
global using U32PartialEq = VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_u32;
global using I32Eq = VrcGetVpm.crt_Core.mod_Cmp.w_Eq<int, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_Eq_for_i32, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_i32>;
global using I32PartialEq = VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_i32;
global using I32Ord = VrcGetVpm.crt_Core.mod_Cmp.w_Ord<int, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_Ord_for_i32, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_Eq_for_i32, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_i32, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialOrd_for_i32>;
global using I32PartialOrd = VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialOrd_for_i32;
// a using alias cannot name `usize`, another alias
#if R2CS_INT_SIZES
global using UsizeEq = VrcGetVpm.crt_Core.mod_Cmp.w_Eq<int, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_Eq_for_usize, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_usize>;
#else
global using UsizeEq = VrcGetVpm.crt_Core.mod_Cmp.w_Eq<nuint, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_Eq_for_usize, VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_usize>;
#endif
global using UsizePartialEq = VrcGetVpm.crt_Core.mod_Cmp.mod_Impls.Impl_Core_Cmp_PartialEq_for_usize;
global using StrHash = VrcGetVpm.crt_Core.mod_Hash.mod_Impls.Impl_Core_Hash_Hash_for_str;
global using StringHash = VrcGetVpm.crt_Alloc.mod_String.Impl_Core_Hash_Hash_for_String;
global using U32Hash = VrcGetVpm.crt_Core.mod_Hash.mod_Impls.Impl_Core_Hash_Hash_for_u32;
global using I32Hash = VrcGetVpm.crt_Core.mod_Hash.mod_Impls.Impl_Core_Hash_Hash_for_i32;
global using UsizeHash = VrcGetVpm.crt_Core.mod_Hash.mod_Impls.Impl_Core_Hash_Hash_for_usize;
global using StrBorrowStr = VrcGetVpm.crt_Core.mod_Borrow.Impl_Core_Borrow_Borrow_T_for_T<string>;
global using DefaultHasher = VrcGetVpm.crt_Std.mod_Hash.mod_Random.s_DefaultHasher;
global using DefaultHasherHasher = VrcGetVpm.crt_Std.mod_Hash.mod_Random.Impl_Core_Hash_Hasher_for_DefaultHasher;
global using StringBorrowStr = VrcGetVpm.crt_Alloc.mod_Str.Impl_Core_Borrow_Borrow_str_for_String;
global using StrEquivStr = VrcGetVpm.crt_Equivalent.Impl_Equivalent_Equivalent_K_for_Q<string, string, VrcGetVpm.crt_Core.mod_Cmp.w_Eq<string, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_Eq_for_str, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_PartialEq_for_str>, VrcGetVpm.crt_Core.mod_Borrow.Impl_Core_Borrow_Borrow_T_for_T<string>>;
global using StrEquivString = VrcGetVpm.crt_Equivalent.Impl_Equivalent_Equivalent_K_for_Q<string, string, VrcGetVpm.crt_Core.mod_Cmp.w_Eq<string, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_Eq_for_str, VrcGetVpm.crt_Core.mod_Str.mod_Traits.Impl_Core_Cmp_PartialEq_for_str>, VrcGetVpm.crt_Alloc.mod_Str.Impl_Core_Borrow_Borrow_str_for_String>;
global using StringEquivString = VrcGetVpm.crt_Equivalent.Impl_Equivalent_Equivalent_K_for_Q<string, string, VrcGetVpm.crt_Core.mod_Cmp.w_Eq<string, VrcGetVpm.crt_Alloc.mod_String.Impl_Core_Cmp_Eq_for_String, VrcGetVpm.crt_Alloc.mod_String.Impl_Core_Cmp_PartialEq_for_String>, VrcGetVpm.crt_Core.mod_Borrow.Impl_Core_Borrow_Borrow_T_for_T<string>>;
global using BoolDebug = VrcGetVpm.crt_Core.mod_Fmt.Impl_Core_Fmt_Debug_for_bool;
global using CharDebug = VrcGetVpm.crt_Core.mod_Fmt.Impl_Core_Fmt_Debug_for_char;
global using StrDebug = VrcGetVpm.crt_Core.mod_Fmt.Impl_Core_Fmt_Debug_for_str;
global using UnitDebug = VrcGetVpm.crt_Core.mod_Fmt.Impl_Core_Fmt_Debug_for_Unit;
global using I32Debug = VrcGetVpm.crt_Core.mod_Fmt.mod_Num.Impl_Core_Fmt_Debug_for_i32;
global using U8Debug = VrcGetVpm.crt_Core.mod_Fmt.mod_Num.Impl_Core_Fmt_Debug_for_u8;
global using U16Debug = VrcGetVpm.crt_Core.mod_Fmt.mod_Num.Impl_Core_Fmt_Debug_for_u16;
global using U32Debug = VrcGetVpm.crt_Core.mod_Fmt.mod_Num.Impl_Core_Fmt_Debug_for_u32;
global using U64Debug = VrcGetVpm.crt_Core.mod_Fmt.mod_Num.Impl_Core_Fmt_Debug_for_u64;
global using F64Debug = VrcGetVpm.crt_Core.mod_Fmt.mod_Float.Impl_Core_Fmt_Debug_for_f64;
global using U64Display = VrcGetVpm.crt_Core.mod_Fmt.mod_Num.mod_Imp.Impl_Core_Fmt_Display_for_u64;
global using F64Display = VrcGetVpm.crt_Core.mod_Fmt.mod_Float.Impl_Core_Fmt_Display_for_f64;
