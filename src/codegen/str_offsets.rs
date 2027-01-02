//! The functions on the offsets and the length of strings, which are not converted.
//!
//! They count in bytes of UTF-8 in Rust, and in UTF-16 in the `string` of C#, so a use of them is
//! reported (`r2cs_unsupported_str_offset`). Most code can do without: `split_once`, `split`,
//! `strip_prefix`, `trim_start_matches`, `chars`. A parser reads `as_bytes()`, whose offsets are the
//! same in C#.

use crate::codegen::CodeGenerator;
use hir::HasContainer;

pub const ERROR_ID: &str = "r2cs_unsupported_str_offset";

/// Those of `str` (and, by deref, `String` and `Box<str>`)
const STR: &[&str] = &[
    "ceil_char_boundary",
    "char_indices",
    "find",
    "floor_char_boundary",
    "get",
    "get_mut",
    "is_char_boundary",
    "len",
    "match_indices",
    "rfind",
    "rmatch_indices",
    "split_at",
    "split_at_checked",
    "split_at_mut",
    "split_at_mut_checked",
    "substr_range",
];

const STRING: &[&str] = &[
    "capacity",
    "drain",
    "extend_from_within",
    "insert",
    "insert_str",
    "len",
    "remove",
    "replace_range",
    "split_off",
    "truncate",
];

/// `OsStr` and `OsString`
const OS_STR: &[&str] = &["capacity", "len", "truncate"];

impl<'db> CodeGenerator<'db> {
    /// The type and the name (`str::len`) of the function if it is one on the offsets in a string,
    /// for the error at its use.
    pub fn str_offset_function(&self, f: hir::Function) -> Option<String> {
        let db = self.db;
        let hir::ItemContainer::Impl(impl_) = f.container(db) else {
            return None;
        };
        let name = f.name(db);
        let ty = self.string_type_name(&impl_.self_ty(db))?;
        let functions = match ty {
            "str" => STR,
            "String" => STRING,
            _ => OS_STR,
        };
        (impl_.trait_(db).is_none() && functions.contains(&name.as_str()))
            .then(|| format!("`{ty}::{}`", name.as_str()))
    }

    /// A method of `str` that has C# overloads for a `char` and a `&str` pattern.
    pub fn is_str_pattern_method(&self, f: hir::Function) -> bool {
        let db = self.db;
        let hir::ItemContainer::Impl(impl_) = f.container(db) else {
            return false;
        };
        impl_.trait_(db).is_none()
            && impl_.self_ty(db).is_str()
            && matches!(
                f.name(db).as_str(),
                "starts_with" | "ends_with" | "split_once" | "split" | "contains"
            )
    }

    /// The same for `base[index]`. `s[..]` is the whole string.
    pub fn str_offset_index(&self, base: &hir::Type<'db>, index: &hir::Type<'db>) -> Option<String> {
        let mut base = base.clone();
        while let Some((inner, _)) = base.as_reference() {
            base = inner;
        }
        let ty = self.string_type_name(&base)?;
        let whole = index.as_adt().is_some_and(|adt| adt.name(self.db).as_str() == "RangeFull");
        (!whole).then(|| format!("the index of `{ty}`"))
    }

    fn string_type_name(&self, ty: &hir::Type<'db>) -> Option<&'static str> {
        if ty.is_str() {
            return Some("str");
        }
        match self.adt_name_cs(ty.as_adt()?).as_str() {
            "crt_Alloc.mod_String.s_String" => Some("String"),
            "crt_Std.mod_Ffi.mod_OsStr.s_OsStr" => Some("OsStr"),
            "crt_Std.mod_Ffi.mod_OsStr.s_OsString" => Some("OsString"),
            _ => None,
        }
    }
}

pub fn message(what: &str) -> String {
    format!(
        "{what}: the offsets and lengths of strings are not those of UTF-8 in C# \
         (use `split_once`, `strip_prefix`, `chars` etc., or `as_bytes()`)"
    )
}
