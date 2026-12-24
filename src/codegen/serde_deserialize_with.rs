//! The wrapper that serde_derive generates for a field with `#[serde(deserialize_with = "f")]` (or
//! `with`), in the `visit_map` of the visitor (`wrap_deserialize_with` of serde_derive's
//! `de.rs`):
//!
//! ```ignore
//! struct __DeserializeWith<'de> { value: T, phantom: PhantomData<Struct>, lifetime: PhantomData<&'de ()> }
//! impl<'de> Deserialize<'de> for __DeserializeWith<'de> { fn deserialize(..) { Ok(__DeserializeWith { value: f(d)?, .. }) } }
//! ```
//!
//! read with `next_value::<__DeserializeWith>()` and then `.value`. In C#, the wrapper is the type
//! of `value` (the struct is not emitted, its construction is the value of `value`, and `.value`
//! is the receiver), and the witness of its `Deserialize` impl is a witness of the value type.

use hir::db::HirDatabase;

/// Whether the struct is a `__DeserializeWith` of serde_derive.
pub fn is_deserialize_with_wrapper(s: hir::Struct, db: &dyn HirDatabase) -> bool {
    if s.name(db).as_str() != "__DeserializeWith" {
        return false;
    }
    let Some(source) = hir::HasSource::source(s, db) else { return false };
    if !ra_internal::is_derive_macro_file(db, source.file_id) {
        return false;
    }
    let names = s.fields(db).iter().map(|f| f.name(db).as_str().to_string()).collect::<Vec<_>>();
    names == ["value", "phantom", "lifetime"]
}

/// The type of `value` of the wrapper, if the type is one.
pub fn wrapped_type<'db>(ty: &hir::Type<'db>, db: &'db dyn HirDatabase) -> Option<hir::Type<'db>> {
    match ty.as_adt()? {
        hir::Adt::Struct(s) if is_deserialize_with_wrapper(s, db) => {
            (ty.fields(db).into_iter()).find(|(field, _)| field.name(db).as_str() == "value").map(|(_, ty)| ty)
        }
        _ => None,
    }
}

/// Whether the field is `value` of a wrapper.
pub fn is_wrapped_value(field: hir::Field, db: &dyn HirDatabase) -> bool {
    matches!(field.parent_def(db), hir::Variant::Struct(s) if is_deserialize_with_wrapper(s, db))
        && field.name(db).as_str() == "value"
}
