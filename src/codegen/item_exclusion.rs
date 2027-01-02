//! This module handles removing specific portion of crate from output.

use cfg::CfgExpr;
use std::sync::atomic::{AtomicBool, Ordering};
use hir::db::HirDatabase;
use hir::{HasAttrs, HasContainer, HasCrate, ModuleSource};
use std::collections::VecDeque;
use crate::codegen::injected_attrs::{ItemKey, injected_attrs, parse_attr};

pub trait RustPath: Copy {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String>;
}

impl RustPath for hir::Adt {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String> {
        Some(self.module(db).rust_path(db)? + "::" + self.name(db).as_str())
    }
}

impl RustPath for hir::Trait {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String> {
        Some(self.module(db).rust_path(db)? + "::" + self.name(db).as_str())
    }
}

impl RustPath for hir::ExternBlock {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String> {
        self.module(db).rust_path(db)
    }
}

impl RustPath for hir::Crate {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String> {
        Some(self.display_name(db)?.as_str().into())
    }
}

impl RustPath for hir::Impl {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String> {
        let self_ty = self.self_ty(db);
        if let Some(adt) = self_ty.as_adt() {
            if let Some(trait_) = self.trait_(db) {
                Some(
                    String::from("<") + &adt.rust_path(db)? + " as " + &trait_.rust_path(db)? + ">",
                )
            } else {
                adt.rust_path(db)
            }
        } else {
            Some(self.module(db).rust_path(db)? + "::<impl>")
        }
    }
}

impl RustPath for hir::ItemContainer {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String> {
        match self {
            hir::ItemContainer::Trait(t) => t.rust_path(db),
            hir::ItemContainer::Impl(a) => a.rust_path(db),
            hir::ItemContainer::Module(m) => m.rust_path(db),
            hir::ItemContainer::ExternBlock(e) => e.rust_path(db),
            hir::ItemContainer::Crate(e) => e.rust_path(db),
        }
    }
}

impl RustPath for hir::Function {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String> {
        Some(self.container(db).rust_path(db)? + "::" + self.name(db).as_str())
    }
}

impl RustPath for hir::Module {
    fn rust_path(self, db: &dyn HirDatabase) -> Option<String> {
        if self.is_crate_root(db) {
            self.krate(db).rust_path(db)
        } else if let Some(parent) = self.parent(db) {
            Some(parent.rust_path(db)? + "::" + self.name(db)?.as_str())
        } else {
            Some(self.name(db)?.as_str().into())
        }
    }
}

pub fn should_emit(
    adt: impl RustPath + HasAttrs + HasCrate + R2csHasAttr + std::fmt::Debug,
    db: &dyn HirDatabase,
) -> bool {
    if has_attr(adt, "r2cs_skip", db) {
        return false;
    }
    if let ItemKey::Function(f) = adt.item_key(db)
        && (is_derived_struct_visit_seq(f, db) || is_impl_of_skipped_trait_method(f, db))
    {
        return false;
    }
    // the identifiers of serde_derive are `uint`s, read by the runtime (see `serde_identifier`)
    match adt.item_key(db) {
        ItemKey::Adt(hir::Adt::Enum(e)) if super::serde_identifier::serde_identifier(e, db).is_some() => return false,
        ItemKey::Adt(hir::Adt::Struct(s)) if super::serde_deserialize_with::is_deserialize_with_wrapper(s, db) => {
            return false;
        }
        ItemKey::Adt(hir::Adt::Struct(s)) if super::serde_identifier::is_identifier_visitor_struct(s, db) => {
            return false;
        }
        ItemKey::Impl(impl_) if super::serde_identifier::is_identifier_visitor_impl(impl_, db) => return false,
        // an impl of a trait that is not emitted
        ItemKey::Impl(impl_) if impl_.trait_(db).is_some_and(|t| has_attr(t, "r2cs_skip", db)) => return false,
        // an ADT that is another type, and its impls (`r2cs_fixed`; see `fixed`)
        ItemKey::Adt(adt) if attr_value(adt, "r2cs_fixed", db).is_some() => return false,
        ItemKey::Impl(impl_)
            if impl_.self_ty(db).as_adt().is_some_and(|adt| attr_value(adt, "r2cs_fixed", db).is_some()) =>
        {
            return false;
        }
        // the witness of another wrapper of the same value is used for it
        ItemKey::Impl(impl_) if super::serde_deserialize_with::canonical_impl(impl_, db) != impl_ => return false,
        _ => {}
    }
    !cfg_disabled(HasAttrs::attrs(adt, db), adt.krate(db), db)
}

/// `visit_seq` of the visitor that `#[derive(Deserialize)]` writes for a struct (one with `visit_map`):
/// it reads the struct from a sequence of its fields (`[..]` in JSON), which vrc-get does not need,
/// and serde has no attribute to turn it off. Without it, the default method of `Visitor` rejects a
/// sequence (`invalid type: sequence, expected struct ..`). Tuple structs, read only from a
/// sequence, have no `visit_map`, and keep it.
pub fn is_derived_struct_visit_seq(f: hir::Function, db: &dyn HirDatabase) -> bool {
    is_derived_struct_visitor_method(f, "visit_seq", db)
}

/// Whether the function is the method of the name of the visitor that `#[derive(Deserialize)]`
/// writes for a struct (one with `visit_map`).
pub fn is_derived_struct_visitor_method(f: hir::Function, name: &str, db: &dyn HirDatabase) -> bool {
    if f.name(db).as_str() != name {
        return false;
    }
    let hir::ItemContainer::Impl(impl_) = f.container(db) else {
        return false;
    };
    let Some(trait_) = impl_.trait_(db) else { return false };
    if trait_.name(db).as_str() != "Visitor"
        || trait_.krate(db).display_name(db).is_none_or(|n| n.as_str() != "serde_core")
        || impl_.self_ty(db).as_adt().is_none_or(|adt| adt.name(db).as_str() != "__Visitor")
    {
        return false;
    }
    let Some(source) = hir::HasSource::source(impl_, db) else { return false };
    ra_internal::is_derive_macro_file(db, source.file_id)
        && impl_.items(db).iter().any(|item| matches!(item, hir::AssocItem::Function(g) if g.name(db).as_str() == "visit_map"))
}

/// A method of a trait impl whose method in the trait has `r2cs_skip`: the interface does not have
/// it.
fn is_impl_of_skipped_trait_method(f: hir::Function, db: &dyn HirDatabase) -> bool {
    let hir::ItemContainer::Impl(impl_) = f.container(db) else {
        return false;
    };
    let Some(trait_) = impl_.trait_(db) else { return false };
    (trait_.items(db).into_iter())
        .filter_map(|item| item.as_function())
        .find(|g| g.name(db) == f.name(db))
        .is_some_and(|g| has_attr(g, "r2cs_skip", db))
}

fn cfg_disabled(attrs: hir::AttrsWithOwner, krate: hir::Crate, db: &dyn HirDatabase) -> bool {
    match attrs.cfgs(db) {
        Some(cfg_expr) => krate.cfg(db).check(cfg_expr) == Some(false),
        None => false,
    }
}

pub trait R2csHasAttr: Copy {
    fn krate0(self, db: &dyn HirDatabase) -> hir::Crate;
    fn attrs(self, db: &dyn HirDatabase) -> Option<impl Iterator<Item = syntax::ast::Attr>>;
    /// The item that `r2cs-attrs.toml` can add attributes to.
    fn item_key(self, db: &dyn HirDatabase) -> ItemKey;
}
trait R2csHasAttrBlanket {
    fn key(self) -> ItemKey;
}

impl R2csHasAttrBlanket for hir::Function {
    fn key(self) -> ItemKey {
        ItemKey::Function(self)
    }
}
impl R2csHasAttrBlanket for hir::Adt {
    fn key(self) -> ItemKey {
        ItemKey::Adt(self)
    }
}
impl R2csHasAttrBlanket for hir::Trait {
    fn key(self) -> ItemKey {
        ItemKey::Trait(self)
    }
}
impl R2csHasAttrBlanket for hir::Macro {
    fn key(self) -> ItemKey {
        ItemKey::Macro(self)
    }
}
impl R2csHasAttrBlanket for hir::EnumVariant {
    fn key(self) -> ItemKey {
        ItemKey::Variant(self)
    }
}
impl R2csHasAttrBlanket for hir::Impl {
    fn key(self) -> ItemKey {
        ItemKey::Impl(self)
    }
}

impl<T> R2csHasAttr for T
where
    T: hir::HasSource + hir::HasCrate + R2csHasAttrBlanket + Copy,
    <T as hir::HasSource>::Ast: syntax::ast::HasAttrs,
{
    fn krate0(self, db: &dyn HirDatabase) -> hir::Crate {
        self.krate(db)
    }

    fn item_key(self, _: &dyn HirDatabase) -> ItemKey {
        self.key()
    }

    fn attrs(self, db: &dyn HirDatabase) -> Option<impl Iterator<Item = syntax::ast::Attr>> {
        use syntax::ast::HasAttrs;
        Some(self.source(db)?.value.attrs())
    }
}

impl R2csHasAttr for hir::Module {
    fn krate0(self, db: &dyn HirDatabase) -> hir::Crate {
        self.krate(db)
    }

    fn item_key(self, _: &dyn HirDatabase) -> ItemKey {
        ItemKey::Module(self)
    }

    fn attrs(self, db: &dyn HirDatabase) -> Option<impl Iterator<Item = syntax::ast::Attr>> {
        use syntax::ast::HasAttrs;

        let definition = match self.definition_source(db).value {
            ModuleSource::SourceFile(s) => s.attrs(),
            ModuleSource::Module(m) => m.attrs(),
            ModuleSource::BlockExpr(b) => b.attrs(),
        };
        let declaration = self.declaration_source(db).map(|x| x.value.attrs());

        Some(definition.chain(declaration.into_iter().flatten()))
    }
}

impl R2csHasAttr for hir::Field {
    fn krate0(self, db: &dyn HirDatabase) -> hir::Crate {
        self.parent_def(db).module(db).krate(db)
    }

    fn item_key(self, _: &dyn HirDatabase) -> ItemKey {
        ItemKey::Field(self)
    }

    fn attrs(self, db: &dyn HirDatabase) -> Option<impl Iterator<Item = syntax::ast::Attr>> {
        use syntax::ast::HasAttrs;
        match hir::HasSource::source(self, db)?.value {
            hir::FieldSource::Named(field) => Some(field.attrs()),
            hir::FieldSource::Pos(_) => None,
        }
    }
}

impl R2csHasAttr for hir::Crate {
    fn krate0(self, _: &dyn HirDatabase) -> hir::Crate {
        self
    }

    fn item_key(self, db: &dyn HirDatabase) -> ItemKey {
        ItemKey::Module(self.root_module(db))
    }

    fn attrs(self, db: &dyn HirDatabase) -> Option<impl Iterator<Item = syntax::ast::Attr>> {
        R2csHasAttr::attrs(self.root_module(db), db)
    }
}

fn collect_attrs<T>(f: T, db: &dyn HirDatabase) -> Vec<syntax::ast::Meta>
where
    T: R2csHasAttr,
{
    use syntax::ast::Meta;
    let krate = f.krate0(db);
    // an item without a source (a builtin, an impl of a builtin derive) has none in it
    let attrs = f.attrs(db).into_iter().flatten();

    let mut result = vec![];

    let mut queue = attrs.map(|x| x.meta().unwrap()).collect::<VecDeque<_>>();
    // the attributes from r2cs-attrs.toml (checked when it is loaded)
    for attr in injected_attrs(f.item_key(db)) {
        queue.push_back(parse_attr(attr).unwrap());
    }

    while let Some(meta) = queue.pop_front() {
        match meta {
            Meta::CfgAttrMeta(cfg_attr) => {
                if krate
                    .cfg(db)
                    .check(&CfgExpr::parse_from_ast(cfg_attr.cfg_predicate().unwrap()))
                    != Some(false)
                {
                    for meta in cfg_attr.metas() {
                        queue.push_back(meta);
                    }
                }
            }
            Meta::CfgMeta(_) => {} // remove
            _ => result.push(meta),
        }
    }

    result
}

pub fn has_attr<T>(f: T, path: &str, db: &dyn HirDatabase) -> bool
where
    T: R2csHasAttr,
{
    collect_attrs(f, db).into_iter().any(|attr| match attr {
        syntax::ast::Meta::PathMeta(path_meta) => {
            let segments: Vec<_> = path_meta.path().unwrap().segments().collect();
            if let [segment] = segments.as_slice() {
                segment.name_ref().unwrap().text() == path
            } else {
                false
            }
        }
        _ => false,
    })
}

pub fn attr_value<T>(f: T, path: &str, db: &dyn HirDatabase) -> Option<String>
where
    T: R2csHasAttr,
{
    collect_attrs(f, db)
        .into_iter()
        .flat_map(|attr| match attr {
            syntax::ast::Meta::KeyValueMeta(key_value) => {
                let segments: Vec<_> = key_value.path().unwrap().segments().collect();
                if let [segment] = segments.as_slice()
                    && segment.name_ref().unwrap().text() == path
                {
                    let Some(syntax::ast::Expr::Literal(literal)) = key_value.expr() else {
                        panic!("Invalid attr {path}")
                    };
                    let syntax::ast::LiteralKind::String(string) = literal.kind() else {
                        panic!("Invalid attr {path}")
                    };
                    Some(string.value().unwrap().into_owned())
                } else {
                    None
                }
            }
            _ => None,
        })
        .next()
}

pub fn is_r2cs_native<T>(f: T, db: &dyn HirDatabase) -> bool
where
    T: R2csHasAttr,
{
    has_attr(f, "r2cs_native", db)
}

/// `r2cs_cs_type = "System.Uri"` of an ADT: its values are of that C# type (see `ty.rs`)
pub fn r2cs_cs_type<T>(f: T, db: &dyn HirDatabase) -> Option<String>
where
    T: R2csHasAttr,
{
    attr_value(f, "r2cs_cs_type", db)
}

/// A struct or enum with `r2cs_immutable`: nothing changes the contents of its values (the
/// writes are reported by `value_semantics`, and the types of the fields are checked), so its
/// derived `Clone` is the value itself.
pub fn is_immutable(adt: hir::Adt, db: &dyn HirDatabase) -> bool {
    has_attr(adt, "r2cs_immutable", db)
}

/// A named field of a struct with `r2cs_skip`: the class does not have it, the derived impls
/// (the builtin ones, and those of serde) do not read or write it, and so a `flatten` field keeps
/// its value of the input. Other code that uses it fails in C#.
pub fn is_skipped_field(field: hir::Field, db: &dyn HirDatabase) -> bool {
    has_attr(field, "r2cs_skip", db)
}

/// A variant with `r2cs_skip`: it has no class (no member of a C# `enum`), and the `match` arms
/// that only match it are removed (`transformer::skipped_variants`).
pub fn is_skipped_variant(v: hir::EnumVariant, db: &dyn HirDatabase) -> bool {
    has_attr(v, "r2cs_skip", db)
}

/// Unset by `--no-cs-enums`. Not a cfg: the real crates of the sysroot, whose enums the transpiled
/// code names, do not have the cfgs.
pub static CS_ENUMS: AtomicBool = AtomicBool::new(true);

/// An enum whose variants have no fields, which is a C# `enum` unless `--no-cs-enums`. It is handled as an ADT of `r2cs_cs_type` of itself: it has no
/// class, so the methods of its inherent impls are extension members.
pub fn is_cs_enum(adt: hir::Adt, db: &dyn HirDatabase) -> bool {
    let hir::Adt::Enum(e) = adt else { return false };
    let variants: Vec<_> = e.variants(db).into_iter().filter(|&v| !is_skipped_variant(v, db)).collect();
    CS_ENUMS.load(Ordering::Relaxed)
        && !variants.is_empty()
        && variants.iter().all(|v| v.kind(db) == hir::StructKind::Unit)
        && !is_r2cs_native(adt, db)
        && !has_attr(adt, "r2cs_flat_option", db)
        && !has_attr(adt, "r2cs_exception", db)
        && r2cs_cs_type(adt, db).is_none()
}

/// `r2cs_try_pattern` of a function that returns `Option<T>`: in C# it is `bool F(.., out T)`, and
/// an overload returning the `Option` is made for the uses of the value.
pub fn is_try_pattern(f: hir::Function, db: &dyn HirDatabase) -> bool {
    has_attr(f, "r2cs_try_pattern", db)
}

/// `r2cs_ok_variant` of a function that returns `Result<T, E>`: `m_OkF`, which returns `Option<T>`,
/// is also made, and `.ok()` of a call of the function calls it instead of catching.
pub fn is_ok_variant(f: hir::Function, db: &dyn HirDatabase) -> bool {
    has_attr(f, "r2cs_ok_variant", db)
}

/// `r2cs_impl_cs_type = "Type"` of a function: the `impl Trait` of its return type (other than a
/// `Future`) is that C# type (see `ty.rs`)
pub fn r2cs_impl_cs_type(f: hir::Function, db: &dyn HirDatabase) -> Option<String> {
    attr_value(f, "r2cs_impl_cs_type", db)
}

/// `r2cs_cs = "expr"` of a function: its body is that C# expression (see `emit_cs_body`)
pub fn r2cs_cs<T>(f: T, db: &dyn HirDatabase) -> Option<String>
where
    T: R2csHasAttr,
{
    attr_value(f, "r2cs_cs", db)
}

pub fn r2cs_name_override<T>(f: T, db: &dyn HirDatabase) -> Option<String>
where
    T: R2csHasAttr,
{
    attr_value(f, "r2cs_name_override", db)
}
