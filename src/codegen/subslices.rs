//! Making a part of a slice, an array or a `Vec`, which is not converted.
//!
//! Unless `--no-cs-lists`, `&[T]` is going to be `IReadOnlyList<T>` (an array or a `List<T>` in C#),
//! which has no view of a part of itself. A use is reported (`r2cs_unsupported_subslice`): an index by a range other than
//! `..`, and the methods of slices that return parts of them. Most code can do with an index into
//! the whole, or with a copy.

use crate::codegen::CodeGenerator;
use hir::HasContainer;

pub const ERROR_ID: &str = "r2cs_unsupported_subslice";

const METHODS: &[&str] = &[
    "chunk_by",
    "chunks",
    "chunks_exact",
    "rchunks",
    "rsplit",
    "rsplitn",
    "split",
    "split_at",
    "split_at_checked",
    "split_first",
    "split_inclusive",
    "split_last",
    "splitn",
    "strip_prefix",
    "strip_suffix",
    "trim_ascii",
    "trim_ascii_end",
    "trim_ascii_start",
    "windows",
];

impl<'db> CodeGenerator<'db> {
    /// The name (`[T]::split_at`) of the function if it is one that returns parts of a slice, for
    /// the error at its use.
    pub fn subslice_function(&self, f: hir::Function) -> Option<String> {
        if !self.cs_lists {
            return None;
        }
        let db = self.db;
        let hir::ItemContainer::Impl(impl_) = f.container(db) else {
            return None;
        };
        let name = f.name(db);
        (impl_.trait_(db).is_none()
            && impl_.self_ty(db).as_slice().is_some()
            && METHODS.contains(&name.as_str()))
        .then(|| format!("`[T]::{}`", name.as_str()))
    }

    /// The same for `base[index]`. `a[..]` is the whole of it.
    pub fn subslice_index(&self, base: &hir::Type<'db>, index: &hir::Type<'db>) -> Option<String> {
        if !self.cs_lists {
            return None;
        }
        let mut base = base.clone();
        while let Some((inner, _)) = base.as_reference() {
            base = inner;
        }
        let vec = self.lang_items.Vec().map(hir::Adt::from);
        let is_list = base.as_slice().is_some()
            || base.as_array(self.db).is_some()
            || base.as_adt().is_some_and(|adt| Some(adt) == vec);
        let range = index.as_adt()?.name(self.db);
        let part = matches!(
            range.as_str(),
            "Range" | "RangeFrom" | "RangeTo" | "RangeInclusive" | "RangeToInclusive"
        );
        (is_list && part).then(|| "the index by a range".to_string())
    }
}

pub fn message(what: &str) -> String {
    format!("{what}: a part of a slice cannot be taken in C# (use an index into the whole, or copy)")
}
