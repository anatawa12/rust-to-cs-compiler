//! The keys of the maps and sets that compare them by the equality of C#
//! (`r2cs_default_key_equality`, unless `--no-default-keys`): a key type without it is reported
//! (`r2cs_unsupported_key_equality`), since the C# code would compare the references.

use crate::codegen::{CodeGenerator, item_exclusion};
use hir::Type;
use crate::codegen::simple_extensions::*;
use ra_internal::*;

pub const ERROR_ID: &str = "r2cs_unsupported_key_equality";

impl<'db> CodeGenerator<'db> {
    /// The message if `ty` (of an expression) is a map or set with a key without equality in C#.
    /// Each key type is reported once.
    pub fn unsupported_key_equality(&self, ty: &Type<'db>) -> Option<String> {
        let db = self.db;
        if !self.default_keys {
            return None;
        }
        let (adt, args) = ty.strip_references().as_adt_with_args()?;
        if !item_exclusion::has_attr(adt, "r2cs_default_key_equality", db) {
            return None;
        }
        let key = args.into_iter().next()??;
        if key.contains_unknown() || self.has_cs_equality(&key) {
            return None;
        }
        let key = format!("{}", key.debug_display(db));
        self.reported_keys.borrow_mut().insert(key.clone()).then(|| {
            format!(
                "the key `{key}` of a map or set has no equality in C# \
                 (`--no-default-keys` compares with the witnesses)"
            )
        })
    }

    /// Whether `Equals` and `GetHashCode` of the C# type compare the values of `ty` (for the keys
    /// of the maps and sets with `--no-default-keys` off). The type parameters are checked where
    /// they are given.
    fn has_cs_equality(&self, ty: &Type<'db>) -> bool {
        let db = self.db;
        let ty = ty.strip_references();
        if ty.as_type_param(db).is_some() || ty.as_builtin().is_some() || ty.as_assoc_of_type_param(db).is_some() {
            return true;
        }
        if ty.is_tuple() {
            return ty.tuple_fields(db).iter().all(|field| self.has_cs_equality(field));
        }
        let Some((adt, args)) = ty.as_adt_with_args() else {
            return false;
        };
        if item_exclusion::r2cs_cs_type(adt, db).is_some() || item_exclusion::is_cs_enum(adt, db) {
            return true;
        }
        let name = adt.name(db);
        let std = matches!(
            adt.module(db).krate(db).display_name(db).map(|x| x.crate_name().as_str().to_owned()).as_deref(),
            Some("core" | "alloc" | "std" | "excore" | "exalloc" | "exstd")
        );
        if std {
            // `Box<T>` and `Cow<B>` are `T` and `B` in C#
            return matches!(name.as_str(), "Box" | "Cow")
                && args.into_iter().flatten().next().is_some_and(|inner| self.has_cs_equality(&inner));
        }
        // the classes with `Equals` (`is_cmp_operator_impl`)
        crate::codegen::generic_types(&hir::GenericDef::from(adt).params0(db)).all(|param| param.is_ignored(db))
    }
}
