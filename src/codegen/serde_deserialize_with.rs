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

thread_local! {
    static CANONICAL: std::cell::RefCell<Canonical> = Default::default();
}

#[derive(Default)]
struct Canonical {
    of_impl: std::collections::HashMap<hir::Impl, hir::Impl>,
    of_key: std::collections::HashMap<(hir::Module, String, String), hir::Impl>,
}

/// The impl of `Deserialize` for a wrapper whose witness the C# output uses for the impl: the first
/// one asked for of those that read the same type with the same expression (`f(__deserializer)?`)
/// in the same module (outside the blocks of the expansion). Their witnesses would be the same in
/// C#, as the wrappers are the value type, and the visitor of each struct has one for each field
/// with `deserialize_with` (`PackageManifest` and its loose copy have the same fields). The
/// others are not emitted. Other impls are their own.
pub fn canonical_impl(impl_: hir::Impl, db: &dyn HirDatabase) -> hir::Impl {
    if let Some(canonical) = CANONICAL.with(|c| c.borrow().of_impl.get(&impl_).copied()) {
        return canonical;
    }
    let canonical = match wrapper_impl_key(impl_, db) {
        Some(key) => CANONICAL.with(|c| *c.borrow_mut().of_key.entry(key).or_insert(impl_)),
        None => impl_,
    };
    CANONICAL.with(|c| c.borrow_mut().of_impl.insert(impl_, canonical));
    canonical
}

/// What makes the witnesses of the impls of `Deserialize` for wrappers the same.
fn wrapper_impl_key(impl_: hir::Impl, db: &dyn HirDatabase) -> Option<(hir::Module, String, String)> {
    use ra_internal::DebugDisplay;
    use syntax::AstNode;
    let self_ty = impl_.self_ty(db);
    match self_ty.as_adt()? {
        hir::Adt::Struct(s) if is_deserialize_with_wrapper(s, db) => {}
        _ => return None,
    }
    if impl_.trait_(db)?.name(db).as_str() != "Deserialize" {
        return None;
    }
    let value_ty = wrapped_type(&self_ty, db)?;
    let source = hir::HasSource::source(impl_, db)?;
    let value = (source.value.syntax().descendants())
        .filter_map(syntax::ast::RecordExprField::cast)
        .find(|field| field.field_name().is_some_and(|name| name.text() == "value"))?
        .expr()?;
    let module = impl_.module(db).nearest_non_block_module(db);
    Some((module, value.syntax().text().to_string(), value_ty.debug_display(db).to_string()))
}
