//! `r2cs_fixed = "crate::path::Type"` of a trait: the type parameters with a bound of the trait
//! are that type (`D: Deserializer<'de>` is `r2cs_json::Deserializer` with `--serde-json`). They
//! and their witnesses are not type parameters in C#, and the calls on them go to the impls of the
//! type. The arguments of other types given to them are converted with `r2cs_to_fixed` of the type
//! (see `fixed_conversion`).
//!
//! `r2cs_fixed = "crate::path::Type"` of an ADT: the ADT (with any type arguments) is that type in
//! the types and the witnesses, and it and its impls are not emitted (serde-value's
//! `DeserializerError`, the error of its deserializer, is serde_json's `Error` of the fixed one).

use crate::codegen::CodeGenerator;
use crate::codegen::injected_attrs::ItemKey;
use crate::codegen::item_exclusion::attr_value;
use hir::Type;
use ra_internal::TypeParamExt;

impl<'db> CodeGenerator<'db> {
    /// The type that the type parameters with a bound of the trait are (`r2cs_fixed`).
    pub fn fixed_type_of_trait(&self, trait_: hir::Trait) -> Option<Type<'db>> {
        let db = self.db;
        if let Some(fixed) = self.fixed_traits.borrow().get(&trait_) {
            return fixed.clone();
        }
        let fixed = attr_value(trait_, "r2cs_fixed", db).map(|path| self.resolve_fixed_type(&path));
        self.fixed_traits.borrow_mut().insert(trait_, fixed.clone());
        fixed
    }

    /// The type that the ADT is (`r2cs_fixed`).
    pub fn fixed_type_of_adt(&self, adt: hir::Adt) -> Option<Type<'db>> {
        if let Some(fixed) = self.fixed_adts.borrow().get(&adt) {
            return fixed.clone();
        }
        let fixed = attr_value(adt, "r2cs_fixed", self.db).map(|path| self.resolve_fixed_type(&path));
        self.fixed_adts.borrow_mut().insert(adt, fixed.clone());
        fixed
    }

    fn resolve_fixed_type(&self, path: &str) -> Type<'db> {
        let db = self.db;
        match crate::codegen::injected_attrs::resolve_path(db, path) {
            Ok(ItemKey::Adt(adt)) => adt.ty(db).instantiate_with_errors(db),
            Ok(_) => panic!("r2cs_fixed = \"{path}\": not a type"),
            Err(e) => panic!("r2cs_fixed = \"{path}\": {e}"),
        }
    }

    /// The type that the type parameter is, if it has a bound of a trait with `r2cs_fixed`.
    pub fn fixed_type_of_param(&self, param: hir::TypeParam) -> Option<Type<'db>> {
        let db = self.db;
        if let Some(fixed) = self.fixed_params.borrow().get(&param) {
            return fixed.clone();
        }
        let fixed = if param.name(db) == hir::sym::Self_ {
            None
        } else {
            (param.trait_bounds_with_args_self(db).into_iter())
                .find_map(|(trait_, _)| self.fixed_type_of_trait(trait_))
                .or_else(|| self.trait_method_param(param).and_then(|p| self.fixed_type_of_param(p)))
        };
        self.fixed_params.borrow_mut().insert(param, fixed.clone());
        fixed
    }

    /// The type parameter of the trait method at the place of the type parameter of the method of
    /// a trait impl: an impl may leave out the bounds (`fn visit_bool<E>` of an impl of `Visitor`,
    /// whose `E: Error` is the trait's).
    fn trait_method_param(&self, param: hir::TypeParam) -> Option<hir::TypeParam> {
        let db = self.db;
        let hir::GenericDef::Function(f) = param.parent(db) else { return None };
        let hir::AssocItemContainer::Impl(impl_) = hir::AsAssocItem::as_assoc_item(f, db)?.container(db) else {
            return None;
        };
        let trait_ = impl_.trait_(db)?;
        let name = f.name(db);
        let trait_fn = trait_.items(db).into_iter().find_map(|item| match item {
            hir::AssocItem::Function(g) if g.name(db) == name => Some(g),
            _ => None,
        })?;
        let type_params = |def: hir::GenericDef| -> Vec<hir::TypeParam> {
            (def.type_or_const_params(db).into_iter())
                .filter_map(|p| p.as_type_param(db))
                .filter(|p| p.parent(db) == def)
                .collect()
        };
        let index = type_params(hir::GenericDef::Function(f)).iter().position(|p| *p == param)?;
        type_params(hir::GenericDef::Function(trait_fn)).get(index).copied()
    }

    /// Whether the impl is of a fixed trait for a type other than its fixed type: it is not
    /// emitted, as only the fixed type is given where the trait is a bound (`impl Deserializer for
    /// &Value` of serde_json, with `--serde-json`).
    pub fn is_unused_impl_of_fixed_trait(&self, impl_: hir::Impl) -> bool {
        let db = self.db;
        let Some(fixed) = impl_.trait_(db).and_then(|t| self.fixed_type_of_trait(t)) else {
            return false;
        };
        let mut self_ty = impl_.self_ty(db);
        while let Some((inner, _)) = self_ty.as_reference() {
            self_ty = inner;
        }
        self_ty.as_adt().is_none_or(|adt| fixed.as_adt() != Some(adt))
    }

    pub fn is_fixed_param(&self, param: hir::TypeParam) -> bool {
        self.fixed_type_of_param(param).is_some()
    }

    /// The type with its fixed type parameters replaced, or None if it has none.
    pub fn map_fixed(&self, ty: &Type<'db>) -> Option<Type<'db>> {
        if self.fixed_traits_unused() {
            return None;
        }
        let db = self.db;
        // the crate of the fixed types, which sees their impls (`r2cs_json`, which depends on
        // serde_json): the projections on them are normalized there
        let krate = std::cell::Cell::new(None);
        let note_crate = |fixed: &Type<'db>| {
            if let Some(adt) = fixed.as_adt() {
                let adt_crate = adt.module(db).krate(db);
                if krate.get().is_none() || adt_crate.dependencies(db).iter().any(|d| Some(d.krate) == krate.get()) {
                    krate.set(Some(adt_crate));
                }
            }
        };
        let mapped = ra_internal::map_type_params_and_adts(
            ty,
            db,
            |param| {
                let fixed = self.fixed_type_of_param(param)?;
                note_crate(&fixed);
                Some(fixed)
            },
            |adt| self.fixed_type_of_adt(adt),
        )?;
        Some(match krate.get() {
            Some(krate) => ra_internal::normalize_projections_in_crate(&mapped, db, krate),
            None => mapped,
        })
    }

    /// No trait has `r2cs_fixed` (without `--serde-json`): nothing to map.
    fn fixed_traits_unused(&self) -> bool {
        !crate::codegen::injected_attrs::has_injected_attr_named("r2cs_fixed")
    }

    /// The C# conversion of an argument of the type to the fixed type `fixed`, from
    /// `r2cs_to_fixed = "..{}.."` of its ADT (the argument in place of `{}`), or None if it is the
    /// fixed type itself.
    pub fn fixed_conversion(&self, arg: &Type<'db>, fixed: &Type<'db>) -> Option<Result<String, String>> {
        let db = self.db;
        let mut ty = arg.clone();
        while let Some((inner, _)) = ty.as_reference() {
            ty = inner;
        }
        let adt = ty.as_adt()?;
        // the fixed type, or an ADT that is it (`r2cs_fixed` of an ADT)
        if fixed.as_adt() == Some(adt) || self.fixed_type_of_adt(adt).is_some_and(|t| t.as_adt() == fixed.as_adt()) {
            return None;
        }
        Some(attr_value(adt, "r2cs_to_fixed", db).ok_or_else(|| {
            format!(
                "`{}` is given where `{}` is fixed (`r2cs_fixed`), and has no `r2cs_to_fixed`",
                ra_internal::DebugDisplay::debug_display(&ty, db),
                ra_internal::DebugDisplay::debug_display(fixed, db),
            )
        }))
    }
}
