//! The identifiers that serde_derive generates for the fields of a struct and the variants of an
//! enum: `enum __Field { __field0, .., __ignore }`, with `__FieldVisitor` and
//! `impl Deserialize for __Field` (`deserialize_generated` of serde_derive's `de/identifier.rs`).
//!
//! In C#, `__Field` is a `uint`, the index of the variant in the enum (`__Field::__field3` is `3u`),
//! instead of a class for the enum and one for each variant. `__FieldVisitor` is not emitted, and
//! the `deserialize` of the `Deserialize` impl calls `deserialize_identifier` of the runtime crate
//! `r2cs_serde` (`exstd/r2cs_serde`) with the names read from `visit_str` of the visitor.
//!
//! The identifier of a struct with `#[serde(flatten)]` fields has the variant `__other(Content)`
//! for the other keys, last. It is `r2cs_serde::FlatIdentifier<Content>` (`Field(index)` for
//! `__field3`, `Other(content)` for `__other(content)`), read by `deserialize_flat_identifier`.
//! Without `FlatIdentifier` in `r2cs_serde`, it is emitted as it is.

use hir::db::HirDatabase;
use std::cell::RefCell;
use std::collections::HashMap;
use syntax::ast::{self, AstNode, AstToken};

/// What `deserialize_identifier` takes for an identifier enum.
#[derive(Clone, Debug)]
pub struct SerdeIdentifier {
    /// The names (with the aliases) and the index of the variant of each.
    pub names: Vec<(String, u32)>,
    /// The number of identifiers that `visit_u64` knows (`__ignore` is not one).
    pub count: u32,
    /// The variant of the unknown names and indexes: `__ignore`, or the one with `#[serde(other)]`.
    pub fallthrough: Option<u32>,
    /// A variant identifier (unknown names are `unknown_variant`, not `unknown_field`).
    pub is_variant: bool,
    /// The identifier of a struct with `#[serde(flatten)]` fields: the last variant is
    /// `__other(Content)`, and `count` and `fallthrough` are not used.
    pub flat: bool,
}

thread_local! {
    static CACHE: RefCell<HashMap<hir::Enum, Option<SerdeIdentifier>>> = RefCell::new(HashMap::new());
}

/// The identifier enum of serde_derive, if `e` is one (see the module documentation).
pub fn serde_identifier(e: hir::Enum, db: &dyn HirDatabase) -> Option<SerdeIdentifier> {
    if let Some(cached) = CACHE.with(|cache| cache.borrow().get(&e).cloned()) {
        return cached;
    }
    let result = compute(e, db);
    CACHE.with(|cache| cache.borrow_mut().insert(e, result.clone()));
    result
}

/// The index of a variant of an identifier enum, but `__other` of a flat one.
pub fn identifier_variant_index(variant: hir::EnumVariant, db: &dyn HirDatabase) -> Option<u32> {
    let e = variant.parent_enum(db);
    serde_identifier(e, db)?;
    if variant.kind(db) != hir::StructKind::Unit {
        return None;
    }
    e.variants(db).iter().position(|&v| v == variant).map(|i| i as u32)
}

/// Whether the variant is `__other` of a flat identifier enum.
pub fn is_flat_other_variant(variant: hir::EnumVariant, db: &dyn HirDatabase) -> bool {
    variant.kind(db) == hir::StructKind::Tuple
        && serde_identifier(variant.parent_enum(db), db).is_some_and(|identifier| identifier.flat)
}

/// The type of the value of `__other` (serde's `Content`) of a flat identifier enum.
pub fn flat_other_type<'db>(e: hir::Enum, db: &'db dyn HirDatabase) -> Option<hir::Type<'db>> {
    let other = *e.variants(db).last()?;
    is_flat_other_variant(other, db).then(|| other.fields(db)[0].ty(db))
}

/// The enum of the name in the root module of the crate `r2cs_serde`, if the crate is in the crate
/// graph.
pub fn r2cs_serde_enum(name: &str, db: &dyn HirDatabase) -> Option<hir::Enum> {
    let krate = (hir::Crate::all(db).into_iter())
        .find(|krate| krate.display_name(db).is_some_and(|n| n.as_str() == "r2cs_serde"))?;
    (krate.root_module(db).declarations(db).into_iter()).find_map(|def| match def {
        hir::ModuleDef::Adt(hir::Adt::Enum(e)) if e.name(db).as_str() == name => Some(e),
        _ => None,
    })
}

/// The identifier enum that the ADT is, if any.
pub fn serde_identifier_of_adt(adt: hir::Adt, db: &dyn HirDatabase) -> Option<SerdeIdentifier> {
    match adt {
        hir::Adt::Enum(e) => serde_identifier(e, db),
        _ => None,
    }
}

/// Whether the impl is `Visitor for __FieldVisitor` of an identifier enum, or the struct is
/// `__FieldVisitor`: neither is emitted.
pub fn is_identifier_visitor_impl(impl_: hir::Impl, db: &dyn HirDatabase) -> bool {
    visitor_value(impl_, db).is_some_and(|e| serde_identifier(e, db).is_some())
}

pub fn is_identifier_visitor_struct(s: hir::Struct, db: &dyn HirDatabase) -> bool {
    if s.name(db).as_str() != "__FieldVisitor" {
        return false;
    }
    let Some(source) = hir::HasSource::source(s, db) else { return false };
    if !ra_internal::is_derive_macro_file(db, source.file_id) {
        return false;
    }
    (s.module(db).impl_defs(db).into_iter())
        .filter(|impl_| impl_.self_ty(db).as_adt() == Some(hir::Adt::Struct(s)))
        .any(|impl_| is_identifier_visitor_impl(impl_, db))
}

/// The enum of `type Value` of a `Visitor` impl of serde_core for a `__FieldVisitor` in a derive
/// expansion.
fn visitor_value(impl_: hir::Impl, db: &dyn HirDatabase) -> Option<hir::Enum> {
    let trait_ = impl_.trait_(db)?;
    if trait_.name(db).as_str() != "Visitor"
        || hir::HasCrate::krate(&trait_, db).display_name(db).is_none_or(|n| n.as_str() != "serde_core")
        || impl_.self_ty(db).as_adt().is_none_or(|adt| adt.name(db).as_str() != "__FieldVisitor")
    {
        return None;
    }
    let value = (impl_.items(db).into_iter())
        .filter_map(|item| item.as_type_alias())
        .find(|alias| alias.name(db).as_str() == "Value")?;
    match value.ty(db).as_adt()? {
        hir::Adt::Enum(e) => Some(e),
        _ => None,
    }
}

fn compute(e: hir::Enum, db: &dyn HirDatabase) -> Option<SerdeIdentifier> {
    if e.name(db).as_str() != "__Field" {
        return None;
    }
    let source = hir::HasSource::source(e, db)?;
    if !ra_internal::is_derive_macro_file(db, source.file_id) {
        return None;
    }
    let variants = e.variants(db);
    // `__other(Content)` last, of a struct with flattened fields
    let flat = variants.last().is_some_and(|v| {
        v.name(db).as_str() == "__other" && v.kind(db) == hir::StructKind::Tuple && v.fields(db).len() == 1
    });
    if flat && r2cs_serde_enum("FlatIdentifier", db).is_none() {
        return None;
    }
    let unit_variants = if flat { &variants[..variants.len() - 1] } else { &variants[..] };
    if unit_variants.iter().any(|v| v.kind(db) != hir::StructKind::Unit) {
        return None;
    }
    let variant_index = |name: &str| variants.iter().position(|v| v.name(db).as_str() == name).map(|i| i as u32);
    let visitor = (e.module(db).impl_defs(db).into_iter()).find(|&impl_| visitor_value(impl_, db) == Some(e))?;
    let function = |name: &str| {
        let f = (visitor.items(db).into_iter())
            .filter_map(|item| item.as_function())
            .find(|f| f.name(db).as_str() == name)?;
        hir::HasSource::source(f, db)?.value.body()
    };

    // `"name" => Ok(__Field::__field3)` for each name, then `_ => Ok(__Field::__ignore)` or
    // `_ => Err(unknown_field(..))`
    let mut names = vec![];
    let mut fallthrough = None;
    let visit_str = function("visit_str")?;
    for arm in visit_str.syntax().descendants().find_map(ast::MatchExpr::cast)?.match_arm_list()?.arms() {
        let target = arm.expr().and_then(|expr| identifier_variant_in(expr.syntax(), &variant_index));
        match arm.pat()? {
            ast::Pat::LiteralPat(pat) => match pat.literal()?.kind() {
                ast::LiteralKind::String(s) => names.push((s.value().ok()?.to_string(), target?)),
                _ => return None,
            },
            // `_ => { let __value = Content::String(..); Ok(__Field::__other(__value)) }`
            ast::Pat::WildcardPat(_) if flat => {}
            ast::Pat::WildcardPat(_) => fallthrough = target,
            _ => return None,
        }
    }
    if flat {
        let expected = expecting_text(function("expecting")?)?;
        // the other keys (`visit_u64` and the like too) are `__other`
        return (expected == "field identifier").then_some(SerdeIdentifier {
            names,
            count: unit_variants.len() as u32,
            fallthrough: None,
            is_variant: false,
            flat: true,
        });
    }

    // `0u64 => Ok(__Field::__field0)` for the index of each variant but `__ignore`
    let mut count = 0;
    let visit_u64 = function("visit_u64")?;
    for arm in visit_u64.syntax().descendants().find_map(ast::MatchExpr::cast)?.match_arm_list()?.arms() {
        match arm.pat()? {
            ast::Pat::LiteralPat(pat) => match pat.literal()?.kind() {
                ast::LiteralKind::IntNumber(n) => {
                    let target = arm.expr().and_then(|expr| identifier_variant_in(expr.syntax(), &variant_index))?;
                    if n.value().ok()? != count as u128 || target != count {
                        return None;
                    }
                    count += 1;
                }
                _ => return None,
            },
            ast::Pat::WildcardPat(_) => {}
            _ => return None,
        }
    }

    let is_variant = match expecting_text(function("expecting")?)?.as_str() {
        "variant identifier" => true,
        "field identifier" => false,
        _ => return None,
    };

    Some(SerdeIdentifier { names, count, fallthrough, is_variant, flat: false })
}

/// The string that `expecting` writes.
pub fn expecting_text(expecting: ast::BlockExpr) -> Option<String> {
    (expecting.syntax().descendants_with_tokens())
        .filter_map(|element| element.into_token())
        .filter_map(ast::String::cast)
        .find_map(|s| s.value().ok().map(|v| v.to_string()))
}

/// The variant of the identifier enum in a path `__Field::name` in the node.
fn identifier_variant_in(node: &syntax::SyntaxNode, variant_index: &impl Fn(&str) -> Option<u32>) -> Option<u32> {
    node.descendants().filter_map(ast::Path::cast).find_map(|path| {
        let qualifier = path.qualifier()?;
        if qualifier.segment()?.name_ref()?.text() != "__Field" {
            return None;
        }
        variant_index(path.segment()?.name_ref()?.text())
    })
}

/// serde's `ContentVisitor` (`serde::__private::de::content`), the seed that reads the other keys
/// of a flat identifier, and the `DeserializeSeed` trait that it implements.
pub fn content_visitor(db: &dyn HirDatabase) -> Option<(hir::Struct, hir::Trait)> {
    let krate = (hir::Crate::all(db).into_iter())
        .find(|krate| krate.display_name(db).is_some_and(|n| n.as_str() == "serde"))?;
    krate.modules(db).into_iter().find_map(|module| {
        let s = (module.declarations(db).into_iter()).find_map(|def| match def {
            hir::ModuleDef::Adt(hir::Adt::Struct(s)) if s.name(db).as_str() == "ContentVisitor" => Some(s),
            _ => None,
        })?;
        let trait_ = (module.impl_defs(db).into_iter())
            .filter(|impl_| impl_.self_ty(db).as_adt() == Some(hir::Adt::Struct(s)))
            .filter_map(|impl_| impl_.trait_(db))
            .find(|t| t.name(db).as_str() == "DeserializeSeed")?;
        Some((s, trait_))
    })
}
