use crate::internal::TyFromType;
use hir_def::FieldId;
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{DbInterner, TyKind};
use rustc_type_ir::inherent::IntoKind;

pub trait FieldExt {
    /// The type of the field in the ADT type `adt_ty` (`Field::ty` uses the generic
    /// parameters of the ADT itself, this substitutes the arguments of `adt_ty`).
    fn ty_in<'db>(&self, db: &'db dyn HirDatabase, adt_ty: &hir::Type<'db>) -> hir::Type<'db>;
}

impl FieldExt for hir::Field {
    fn ty_in<'db>(&self, db: &'db dyn HirDatabase, adt_ty: &hir::Type<'db>) -> hir::Type<'db> {
        let TyKind::Adt(_, args) = adt_ty.ns_ty().skip_binder().kind() else {
            panic!("ty_in: {adt_ty:?} is not an ADT");
        };
        let field_id = FieldId::from(*self);
        let interner = DbInterner::new_no_crate(db);
        let ty = db.field_types(field_id.parent)[field_id.local_id]
            .ty()
            .instantiate(interner, args)
            .skip_norm_wip();
        adt_ty.derived(ty)
    }
}
