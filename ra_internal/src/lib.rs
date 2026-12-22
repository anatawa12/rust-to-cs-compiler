/// Filters a single expression to a single enum variant or returns None
#[macro_export]
macro_rules! variant_or_none {
    ($expr: expr, $variant: path) => {
        match $expr {
            $variant(v) => Some(v),
            _ => None,
        }
    };
}

mod internal;

pub mod adt;
mod assoc_item;
mod consts;
mod debug;
mod field;
pub mod function;
pub mod generic_def;
mod impl_;
mod select;
mod lang_items;
mod macro_file;
mod trait_;
mod trait_ref;
mod ty;
mod ty_map;
pub mod type_alias;
mod type_param;

pub use assoc_item::*;
pub use consts::*;
pub use debug::*;
pub use field::*;
pub use impl_::*;
pub use select::*;
pub use lang_items::*;
pub use macro_file::*;
pub use trait_::*;
pub use trait_ref::*;
pub use ty::*;
pub use ty_map::*;
pub use type_param::*;

pub use crate::ImplExt as _;
pub use crate::TraitExt as _;
pub use crate::TypeExt as _;
pub use crate::TypeParamExt as _;
pub use internal::TypeOwnerId;
