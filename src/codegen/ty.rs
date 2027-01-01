pub mod generic_params;
pub mod trait_assoc_types;

use super::{CodeGenerator, generic_args, item_exclusion, names};
use crate::codegen::constructable::{Constructable, ConstructableDef};
use crate::codegen::names::const_name;
use crate::codegen::output::Code;
use crate::codegen::simple_extensions::*;
use crate::codegen::ty::generic_params::resolve_cs_type_param_source;
/// Converts Rust HIR types to C# type strings.
use hir::db::HirDatabase;
use hir::{Adt, BuiltinType, GenericDef, ItemContainer, Module, Trait, Type};
use hir::{HasContainer, HasCrate, sym};
use itertools::Either;
use ra_internal::*;
use std::iter;
use tracing::*;

#[derive(Debug)]
pub struct CsTypeOption {
    pub apply_special: bool,
    pub is_static_access: bool,
    pub is_constructing: bool,
}

impl Default for CsTypeOption {
    fn default() -> Self {
        Self {
            apply_special: true,
            is_static_access: false,
            is_constructing: false,
        }
    }
}

impl CsTypeOption {
    pub fn no_special() -> Self {
        CsTypeOption {
            apply_special: false,
            ..Default::default()
        }
    }

    pub fn static_access() -> Self {
        CsTypeOption {
            is_static_access: true,
            ..Default::default()
        }
    }

    pub fn constructing() -> Self {
        CsTypeOption {
            is_constructing: true,
            ..Default::default()
        }
    }
}

impl<'db> CodeGenerator<'db> {
    /// The C# type of `[T]`: `Slice<T>` of the runtime, or with `--cs-lists` the interface that
    /// arrays and `Vec` implement.
    pub fn slice_type_cs(&self, element: &str) -> String {
        if self.cs_lists {
            // not `global::`, whose `::` ends the expression in an interpolated string
            format!("System.Collections.Generic.IReadOnlyList<{element}>")
        } else {
            format!("Slice<{element}>")
        }
    }

    pub fn rust_type_to_cs(&self, ty: &Type<'db>) -> String {
        self.rust_type_to_cs_options(ty, CsTypeOption::default())
    }

    #[tracing::instrument(skip(self, ty), fields(ty = %ty.debug_display(self.db), option))]
    pub fn rust_type_to_cs_options(&self, ty: &Type<'db>, option: CsTypeOption) -> String {
        let db = self.db;
        if ty.is_unit() {
            return "global::System.ValueTuple".to_string();
        }
        if ty.is_never() {
            // a function returning `!` is `void` (see `cs_ret_type`)
            return "r2CsRuntime.Never".to_string();
        }

        let mapped = self.type_map.map_type_recursively(ty, db);
        let ty = mapped.as_ref().unwrap_or(ty);
        // the type parameters with a bound of an `r2cs_fixed` trait (see `fixed`)
        let fixed = self.map_fixed(ty);
        let ty = fixed.as_ref().unwrap_or(ty);
        let ty = &{
            fn resolve_associated_type<'db>(
                ty: Type<'db>,
                db: &'db dyn HirDatabase,
            ) -> hir::Type<'db> {
                let Some((self_ty, args, alias)) = ty.as_associated_type() else {
                    return ty;
                };
                let args = args.into_iter().flatten().collect::<Vec<_>>();
                resolve_associated_type(self_ty, db)
                    .normalize_assoc(db, &args[1..], alias)
                    .unwrap_or(ty)
            }
            resolve_associated_type(ty.clone(), db)
        };
        // our resolve_associated_type is better than normalize_trait_assoc_type handling
        // associated types of return place impl traits so we still use resolve_associated_type
        // after resolve_associated_type
        let ty = &ty.resolve_associated_type(db);
        // an associated type that is `!` (`type Error = Infallible` of `impl<T, U: Into<T>>
        // TryFrom<U> for T`, where `Infallible` is `!`)
        if ty.is_never() {
            return "r2CsRuntime.Never".to_string();
        }

        // Reference → just the inner type (C# is reference semantics; we use Slot<T> for
        // mutability). Before the trait-first check: the inner type gives the same, and a
        // reference with a bound lifetime (`&'f [u8]` of `for<'f> FnOnce(&'f [u8])`) cannot be
        // asked for its impls
        if let Some((inner, _mutability)) = ty.as_reference() {
            return self.rust_type_to_cs(&inner);
        }

        // `hybrid_array::Array<T, N>` (the output of sha2's `Digest`), with a typenum length: a
        // C# array, as `[T; N]`
        if let Some((adt, args)) = ty.as_adt_with_args()
            && self.is_hybrid_array(adt)
            && let Some(Some(element)) = args.first()
        {
            return format!("{}[]", self.rust_type_to_cs(element));
        }

        // an identifier of serde_derive (see `serde_identifier`)
        if let Some(adt) = ty.as_adt()
            && let Some(identifier) = super::serde_identifier::serde_identifier_of_adt(adt, db)
        {
            if identifier.flat
                && let hir::Adt::Enum(e) = adt
                && let Some(flat) = self.flat_identifier_type(e)
            {
                return self.rust_type_to_cs_options(&flat, option);
            }
            return "uint".to_string();
        }
        // the wrapper of a field with `deserialize_with` of serde_derive (see `serde_deserialize_with`)
        if let Some(value) = super::serde_deserialize_with::wrapped_type(ty, db) {
            return self.rust_type_to_cs_options(&value, option);
        }

        if !option.is_static_access
            && !option.is_constructing
            && !ty.as_adt().is_some_and(|adt| self.is_no_trait_first_adt(adt))
        {
            for &trait_ in &self.trait_first_traits {
                if ty.impls_trait(db, trait_, &[]) {
                    return self.cs_path_with_args(trait_, [ty.clone()]);
                }
            }
        }

        // Primitives
        if let Some(builtin) = ty.as_builtin() {
            return self.builtin_to_cs(builtin);
        }

        // Raw pointer → Ref<T>
        if let Some((inner, _)) = ty.as_raw_ptr() {
            return format!("Ref<{}>", self.rust_type_to_cs(&inner));
        }

        // Slice
        if let Some(inner) = ty.as_slice() {
            return self.slice_type_cs(&self.rust_type_to_cs(&inner));
        }

        // Array
        if let Some(inner) = ty.as_array_unsized(db) {
            return format!("{}[]", self.rust_type_to_cs(&inner));
        }

        // Tuple
        if ty.is_tuple() {
            let fields = ty.tuple_fields(db);
            if fields.is_empty() {
                return "global::System.ValueTuple".to_string();
            }
            if fields.len() == 1 {
                return format!(
                    "global::System.ValueTuple<{}>",
                    self.rust_type_to_cs(&fields[0])
                );
            }
            let parts: Vec<String> = fields.iter().map(|t| self.rust_type_to_cs(t)).collect();
            return format!("({})", parts.join(", "));
        }

        // ADT (struct/enum/union)
        if let Some((adt, args)) = ty.as_adt_with_args() {
            // Check std library mappings first
            if let Some(mapped) = self.map_std_type(adt, &args, db) {
                return mapped;
            }

            self.cs_path_with_args(adt, args)
        } else if let Some(trait_) = ty.as_dyn_trait() {
            // `dyn Fn*(A) -> R`: a delegate, as closures are
            let lang_items = &self.lang_items;
            if [lang_items.Fn(), lang_items.FnMut(), lang_items.FnOnce()].contains(&Some(trait_))
                && let Some((_, args)) = ty.as_dyn_trait_with_args()
                && let [parameters] = &args[..]
            {
                let mut types = (parameters.tuple_fields(db).iter())
                    .map(|param| self.rust_type_to_cs(param))
                    .collect::<Vec<_>>();
                return match ty.dyn_projection_types().first() {
                    Some(output) if !output.is_unit() => {
                        types.push(self.rust_type_to_cs(output));
                        generic_args("global::System.Func".to_string(), types)
                    }
                    _ => generic_args("global::System.Action".to_string(), types),
                };
            }
            if self.is_witness_trait(trait_) {
                if let Some(reason) = self.dyn_witness_unsupported(trait_) {
                    return unsupported_type(
                        "r2cs_unsupported_witness_trait_value",
                        format!("`{}`: {reason}", ty.debug_display(db)),
                    );
                }
                let (_, args) = ty.as_dyn_trait_with_args().unwrap();
                return self.dyn_witness_iface_cs(trait_, args);
            }
            // dyn Trait → T_TraitName (dyn interface)
            self.trait_itf_cs(trait_)
        } else if let Some(param) = ty.as_type_param(db) {
            if option.apply_special
                && let Some(cs) = self.special_types.borrow().get(&param)
            {
                return cs(self);
            }

            // Generic parameter
            if option.is_static_access {
                // a function without `self` of a trait is called on its witness
                return unsupported_type(
                    "r2cs_unsupported_static_call_on_type_param",
                    format!("a static call on a type parameter `{}` without a witness", ty.debug_display(db)),
                );
            }
            self.type_param_cs_name(param)
        } else if let Some((param, aliases)) = ty.as_assoc_of_type_param(db) {
            if is_omit_trait_assoc_type(db, aliases.last().unwrap().0) {
                let mut traits = param
                    .trait_bounds_of_nested_type_with_args(ty, db)
                    .expect_left("Bounds of ArgOnlyTrait is projection");
                traits.retain(|&(trait_, _)| !ignored_trait(trait_, db));
                let (trait_, args) = { traits }.swap_remove(0);
                return self.cs_path_with_args(trait_, args);
            }

            let mut type_name = if param.is_implicit(db) && param.name(db) == sym::Self_ {
                "A".to_string()
            } else {
                // the name of the parameter: not its trait-first interface (`I::Item` of
                // `I: Iterator` is not `IEnumerator<..>_Item`)
                self.type_param_cs_name(param)
            };

            for (alias, _) in aliases {
                type_name.push('_');
                type_name.push_str(alias.name(db).as_str());
            }

            if option.is_static_access {
                return unsupported_type(
                    "r2cs_unsupported_static_call_on_type_param",
                    format!("a static call on a type parameter `{}` without a witness", ty.debug_display(db)),
                );
            }
            //type_name.push_str(&format!(" /* {} */", ty.display(db, self.display_target())));

            type_name
        } else if let Some(mut traits) = ty.as_impl_traits_with_params(db) {
            // Unfortunately hir crate does not provide us generic parameters of trait so we access
            // new solver's ty

            traits.retain_mut(|&mut (t, _)| !ignored_trait(t, db));

            // `r2cs_impl_cs_type` of the function that declares it: the C# type of its values.
            // The `Future` an async fn of a trait is written with stays a task.
            if !(traits.iter()).any(|&(t, _)| Some(t) == self.lang_items.Future())
                && let Some(function) = ty.impl_trait_function(db)
                && let Some(cs_type) = crate::codegen::item_exclusion::r2cs_impl_cs_type(function, db)
            {
                return cs_type;
            }

            if traits.len() != 1 {
                unsupported_type(
                    "r2cs_unsupported_impl_trait",
                    format!(
                        "`{}`: C# can represent an impl trait of exactly one trait",
                        ty.debug_display(self.db)
                    ),
                )
            } else {
                let (trait_, args) = { traits }.swap_remove(0);
                if self.is_witness_trait(trait_) {
                    return unsupported_witness_trait_value(ty, db);
                }

                self.cs_path_with_args(trait_, args)
            }
        } else if ty.is_error() {
            unsupported_type("r2cs_unsupported_type", "a type that rust-analyzer could not infer")
        } else if (ty.is_fn() || ty.is_closure())
            && let Some(callable) = ty.as_callable(db)
        {
            // fn pointers, fn items and closures — use Action/Func
            let mut types = (callable.params(db).iter())
                .map(|param| self.rust_type_to_cs(param.ty()))
                .collect::<Vec<_>>();
            let output = callable.return_type(db);
            if output.is_unit() {
                generic_args("global::System.Action".to_string(), types)
            } else {
                types.push(self.rust_type_to_cs(&output));
                generic_args("global::System.Func".to_string(), types)
            }
        } else if ty.is_fn() || ty.is_closure() {
            unsupported_type(
                "r2cs_unsupported_type",
                format!("`{}`: a callable without a signature", ty.debug_display(self.db)),
            )
        } else {
            unsupported_type(
                "r2cs_unsupported_type",
                format!("`{}` ({:?})", ty.debug_display(self.db), ty.ty_string(self.db)),
            )
        }
    }

    pub fn builtin_to_cs(&self, builtin: BuiltinType) -> String {
        let name = builtin.name();
        match name.as_str() {
            "bool" => "bool",
            "char" => "Rune",
            "str" => "string",
            "i8" => "sbyte",
            "i16" => "short",
            "i32" => "int",
            "i64" => "long",
            // no Int128 in netstandard2.0. i128 is only in signatures (serde), not computed.
            "i128" => "r2CsRuntime.I128",
            "isize" if self.int_sizes => "int",
            "isize" => "nint",
            "u8" => "byte",
            "u16" => "ushort",
            "u32" => "uint",
            "u64" => "ulong",
            "u128" => "r2CsRuntime.U128",
            "usize" if self.int_sizes => "int",
            "usize" => "nuint",
            "f16" => "global::System.Half",
            "f32" => "float",
            "f64" => "double",
            _ => {
                return unsupported_type(
                    "r2cs_unsupported_type",
                    format!("the builtin type `{}`", name.as_str()),
                );
            }
        }
        .to_string()
    }

    /// An ADT that is the C# `string` (`r2cs_cs_type`): `String`, `OsStr`, `OsString`, `Path`,
    /// `PathBuf` etc. They have methods of the same names and parameters, so these are not extension
    /// methods of `string`, but static methods called with their class (`cs_type_adt_class`). Those
    /// with `&mut self` take it by `ref`.
    pub(crate) fn is_string_adt(&self, adt: Adt) -> bool {
        crate::codegen::exceptions::cs_type_of_adt(adt, self.db).as_deref() == Some("string")
    }

    /// The class of the methods of the inherent impls of an ADT of `r2cs_cs_type`.
    pub(crate) fn cs_type_adt_class(&self, adt: Adt) -> String {
        format!("{}_Ext", self.adt_name_cs(adt).replace('.', "_"))
    }

    /// The ADT of the inherent impl of a method that is a static method of `cs_type_adt_class`.
    pub(crate) fn string_adt_of_method(&self, f: hir::Function) -> Option<Adt> {
        let hir::ItemContainer::Impl(impl_) = hir::HasContainer::container(&f, self.db) else {
            return None;
        };
        let adt = impl_.self_ty(self.db).as_adt()?;
        (impl_.trait_(self.db).is_none() && self.is_string_adt(adt)).then_some(adt)
    }

    /// Whether the method takes a string by `ref`: `&mut self` of `string_adt_of_method`.
    pub(crate) fn takes_ref_string(&self, f: hir::Function) -> bool {
        self.string_adt_of_method(f).is_some()
            && f.self_param(self.db)
                .is_some_and(|param| param.access(self.db) == hir::Access::Exclusive)
    }

    /// `Vec` of alloc, or that of the ex crate.
    pub(crate) fn is_vec(&self, adt: Adt) -> bool {
        Some(adt) == self.lang_items.Vec().map(Into::into) || self.adt_name_cs(adt) == "crt_Alloc.mod_Vec.s_Vec"
    }

    /// `String` of alloc, or that of the ex crate.
    pub(crate) fn is_alloc_string(&self, adt: Adt) -> bool {
        Some(adt) == self.lang_items.String().map(Into::into)
            || self.adt_name_cs(adt) == "crt_Alloc.mod_String.s_String"
    }

    /// Whether the ADT is `hybrid_array::Array` (see `rust_type_to_cs_options`).
    pub(crate) fn is_hybrid_array(&self, adt: Adt) -> bool {
        self.crate_cs_name(adt.krate(self.db)) == "crt_HybridArray" && adt.name(self.db).as_str() == "Array"
    }

    /// Maps well-known std types to C# equivalents.
    fn map_std_type(
        &self,
        adt: Adt,
        args: &[Option<Type<'db>>],
        _db: &'db dyn HirDatabase,
    ) -> Option<String> {
        if Some(adt) == self.lang_items.Cow().map(Into::into) {
            Some(self.rust_type_to_cs(args.iter().flatten().nth(0).unwrap()))
        } else if self.cs_lists && self.is_vec(adt) {
            // not `global::` (see `slice_type_cs`)
            let element = self.rust_type_to_cs(args.first()?.as_ref()?);
            Some(format!("System.Collections.Generic.List<{element}>"))
        } else if Some(adt) == self.lang_items.OwnedBox().map(Into::into)
            || Some(adt) == self.lang_items.Arc().map(Into::into)
            || Some(adt) == self.lang_items.Rc().map(Into::into)
            || Some(adt) == self.lang_items.Mutex().map(Into::into)
            || Some(adt) == self.lang_items.RwLock().map(Into::into)
            // `Pin<&mut T>` (of `pin!`) is the T itself
            || Some(adt) == self.lang_items.Pin().map(Into::into)
        {
            let inner = args.first()?.as_ref()?;
            Some(self.rust_type_to_cs(inner))
        } else if self.adt_name_cs(adt) == "crt_Core.mod_Iter.mod_Adapters.mod_Fuse.s_Fuse" {
            // the iterator: `m_Fuse` returns an enumerator that stops at its end
            let inner = args.first()?.as_ref()?;
            Some(self.rust_type_to_cs(inner))
        } else if let Some(cs_type) = crate::codegen::exceptions::cs_type_of_adt(adt, self.db) {
            Some(cs_type)
        } else if Some(adt) == self.lang_items.FmtArguments().map(Into::into) {
            // `format_args!` is emitted as a formatted string
            Some("string".to_string())
        } else {
            None
        }
    }

    /// Format a C# generic argument list for a function/type.
    pub fn generic_def_params_cs(&self, def: hir::GenericDef) -> (Vec<String>, Vec<String>) {
        let db = self.db;
        let params = &def.params0(db);
        self.register_special_impls(params);
        let instances = generic_types(params)
            .map(|param| param.ty(db))
            .collect::<Vec<_>>();
        let sources = self.generic_params_cs_sources(def, &[], &instances);
        // the declaration names the witness type parameters
        let mut witness_names = self.witness_source_names(&sources).into_iter();
        let type_params = (sources.iter())
            .filter_map(|source| match source {
                generic_params::CsTypeParamSource::Witness(goal) => {
                    let name = witness_names.next().unwrap();
                    // a delegate parameter (see `delegate`)
                    (!self.is_delegate_trait(goal.trait_)).then_some(name)
                }
                _ => self.map_cs_type_param_source(std::slice::from_ref(source), &instances).next(),
            })
            .collect();
        let constraints = self.generic_params_cs_constraints(&sources, params);

        (type_params, constraints)
    }
}

pub fn generic_types(params: &[hir::GenericParam]) -> impl Iterator<Item = hir::TypeParam> + Clone {
    (params.iter()).filter_map(|&x| variant_or_none!(x, hir::GenericParam::TypeParam))
}

impl<'db> CodeGenerator<'db> {
    /// The C# name of a type parameter, e.g. `P_T`.
    fn type_param_cs_name(&self, param: hir::TypeParam) -> String {
        let db = self.db;
        if let Some(name) = self.param_cs_names.borrow().get(&param) {
            return names::generic_param(name);
        }
        let name = param.name(db).as_str().to_string();
        if name == "Self" {
            "P_Self".to_string()
        } else if !param.is_implicit(db) {
            names::generic_param(&name)
        } else {
            format!("/* implicit */ {}", self.impl_ty_param_id.id_name(&param))
        }
    }

    /// The name a type parameter is given in place of its own (see `param_cs_names`), without the
    /// prefix: `T_1` for `P_T_1` and `W_T_1_Clone`.
    pub fn type_param_name_override(&self, param: hir::TypeParam) -> Option<String> {
        self.param_cs_names.borrow().get(&param).cloned()
    }

    /// The name of a type parameter in the C# names (`P_T`, `W_T_Clone`), without the prefix.
    pub fn type_param_base_name(&self, param: hir::TypeParam) -> String {
        let db = self.db;
        self.type_param_name_override(param).unwrap_or_else(|| {
            if param.is_implicit(db) && param.name(db) != sym::Self_ {
                self.impl_ty_param_id.id_name(&param)
            } else {
                param.name(db).as_str().to_string()
            }
        })
    }

    /// Runs `f` with the type parameters named as given (see `param_cs_names`), as they were
    /// named before afterwards.
    pub fn with_type_param_names<R>(&self, names: Vec<(hir::TypeParam, String)>, f: impl FnOnce() -> R) -> R {
        let previous = (names.iter())
            .map(|(param, name)| (*param, self.param_cs_names.borrow_mut().insert(*param, name.clone())))
            .collect::<Vec<_>>();
        let result = f();
        for (param, name) in previous {
            match name {
                Some(name) => self.param_cs_names.borrow_mut().insert(param, name),
                None => self.param_cs_names.borrow_mut().remove(&param),
            };
        }
        result
    }

    /// Names the type parameters of an inherent impl as the C# class names those of the type,
    /// for its methods in the class: `U` of `impl<U> Foo<U>` is `P_T` of `class s_Foo<P_T>`, and
    /// `T` of `impl<I, T> Values<I> where I: Iterator<Item = T>` is `P_I_Item` of the class
    /// (`struct Values<I: Iterator>`).
    pub fn register_inherent_impl_param_names(&self, impl_: hir::Impl) {
        let db = self.db;
        if impl_.trait_(db).is_some() {
            return;
        }
        let Some((adt, adt_args)) = impl_.self_ty(db).as_adt_with_args() else {
            return;
        };
        let adt_params = generic_types(&hir::GenericDef::from(adt).params0(db)).collect::<Vec<_>>();
        let impl_params = generic_types(&hir::GenericDef::from(impl_).params0(db)).collect::<Vec<_>>();
        let mut names = crate::codegen::HashMap::<hir::TypeParam, String>::default();
        for (arg, &adt_param) in adt_args.iter().flatten().zip(&adt_params) {
            if let Some(param) = arg.as_type_param(db)
                && impl_params.contains(&param)
            {
                names.entry(param).or_insert_with(|| self.type_param_base_name(adt_param));
            }
        }
        // the parameters that are associated types of the others (`I::Item == T`)
        for &param in &impl_params {
            if names.contains_key(&param) {
                continue;
            }
            let projections = ra_internal::generic_def::GenericDefExt::back_resolve_projection(
                hir::GenericDef::from(impl_),
                param.ty(db),
                db,
            );
            let name = projections.iter().find_map(|projection| {
                let (base, aliases) = projection.as_assoc_of_type_param(db)?;
                let mut name = names.get(&base)?.clone();
                for (alias, _) in aliases {
                    name.push('_');
                    name.push_str(alias.name(db).as_str());
                }
                Some(name)
            });
            if let Some(name) = name {
                names.insert(param, name);
            }
        }
        // the type parameters of the methods with the name of one of the class (`fn f<T>` in
        // `impl<U> Foo<U>`, where `U` is `P_T`) are renamed (`P_T_1`)
        let class_names = (impl_params.iter())
            .map(|param| names.get(param).cloned().unwrap_or_else(|| self.type_param_base_name(*param)))
            .collect::<std::collections::HashSet<_>>();
        for item in impl_.items(db) {
            let Some(f) = item.as_function() else { continue };
            let fn_params = generic_types(&hir::GenericDef::from(f).params0(db)).collect::<Vec<_>>();
            let mut taken = (class_names.iter().cloned())
                .chain(fn_params.iter().map(|&param| self.type_param_base_name(param)))
                .collect::<std::collections::HashSet<_>>();
            for param in fn_params {
                let name = self.type_param_base_name(param);
                if class_names.contains(&name) {
                    let renamed = (1..).map(|i| format!("{name}_{i}")).find(|n| !taken.contains(n)).unwrap();
                    taken.insert(renamed.clone());
                    names.insert(param, renamed);
                }
            }
        }
        self.param_cs_names.borrow_mut().extend(names);
    }

    pub fn register_special_impls(&self, params: &[hir::GenericParam]) {
        let db = self.db;

        for (param, target_ty) in generic_types(params)
            .filter(|param| !param.is_implicit(db) || param.name(db) != sym::Self_)
            .flat_map(|param| {
                iter::chain(
                    [param.ty(db)],
                    self.assoc_type_params_of(param, param.ty(db)),
                )
                .map(move |assoc_type| (param, assoc_type))
            })
        {
            match self.special_type_param(&target_ty) {
                bounds @ (SpecialImplBounds::Func(..)
                | SpecialImplBounds::Iterator(_)
                | SpecialImplBounds::ArgOnlyIntoIterator(_)
                | SpecialImplBounds::Future(_)) => {
                    self.special_types.borrow_mut().insert(
                        param,
                        Box::new(move |this| {
                            (this.special_bounds_cs(&bounds, |ty| this.rust_type_to_cs(ty)))
                                .expect("delegate-like bounds")
                        }),
                    );
                }
                SpecialImplBounds::ArgOnlyTrait(param_type) => {
                    let traits = param
                        .trait_bounds_of_nested_type_with_args(&param_type, db)
                        .expect_left("Bounds of ArgOnlyTrait is projection");
                    let (trait_, args) = { traits }.swap_remove(0);

                    assert!(!self.with_self_in_cs(trait_));

                    self.special_types.borrow_mut().insert(
                        param,
                        Box::new(move |this| this.cs_path_with_args(trait_, args.clone())),
                    );
                }
                SpecialImplBounds::None => {}
            }
        }
    }

    /// The names of the witness type parameters among the sources, in order.
    fn witness_source_names(&self, sources: &[generic_params::CsTypeParamSource<'db>]) -> Vec<String> {
        self.witness_param_names(sources.iter().filter_map(|source| match source {
            generic_params::CsTypeParamSource::Witness(goal) => Some(goal),
            _ => None,
        }))
    }

    pub fn generic_params_cs_constraints(
        &self,
        cs_sources: &[generic_params::CsTypeParamSource<'db>],
        params: &[hir::GenericParam],
    ) -> Vec<String> {
        let db = self.db;

        let mut constraints = Vec::new();

        let type_prams = generic_types(params).collect::<Vec<_>>();
        let types = type_prams.iter().map(|x| x.ty(db)).collect::<Vec<_>>();

        let mut witness_constraints = vec![];
        let mut witness_names = self.witness_source_names(cs_sources).into_iter();
        for source in cs_sources {
            let Some(index) = source.index() else {
                let generic_params::CsTypeParamSource::Witness(goal) = source else {
                    // a type of the use site, or an associated type of the bounds of an inherent
                    // impl, whose bounds are witnesses
                    continue;
                };
                let name = witness_names.next().unwrap();
                if self.is_delegate_trait(goal.trait_) {
                    continue;
                }
                witness_constraints.push(self.witness_constraint_cs(&name, goal));
                continue;
            };
            let param_type = resolve_cs_type_param_source(source, &types, db);
            let param = type_prams[index];

            let name = self.rust_type_to_cs(&param_type);

            let traits = self.legacy_bounds(
                param
                    .trait_bounds_of_nested_type_with_args(&param_type, db)
                    .expect_left("generic params assoc types must not be a projection"),
            );

            let mut cs_constraints = (traits.into_iter())
                .map(|(trait_, args)| self.cs_path_with_args(trait_, args))
                .collect::<Vec<_>>();
            // the bounds come in an order that changes between runs (supertraits of `impl Trait`)
            cs_constraints.sort();
            // a trait can come twice: as a bound and as a supertrait of another bound
            cs_constraints.dedup();
            if !cs_constraints.is_empty() {
                constraints.push(format!("{name} : {}", cs_constraints.join(", ")));
            }
        }
        constraints.extend(witness_constraints);

        constraints
    }
}

impl<'db> CodeGenerator<'db> {
    /// The C# type of a type parameter with delegate-like bounds (Fn*, Iterator, Future, ...),
    /// with `map` rendering the types in the bounds. None for the other bounds.
    fn special_bounds_cs(
        &self,
        bounds: &SpecialImplBounds<'db>,
        map: impl Fn(&Type<'db>) -> String,
    ) -> Option<String> {
        Some(match bounds {
            SpecialImplBounds::Func(output, parameters) if output.is_unit() => generic_args(
                "global::System.Action".to_string(),
                parameters.iter().map(&map),
            ),
            SpecialImplBounds::Func(output, parameters) => generic_args(
                "global::System.Func".to_string(),
                parameters.iter().chain([output]).map(&map),
            ),
            SpecialImplBounds::Iterator(item) | SpecialImplBounds::ArgOnlyIntoIterator(item) => {
                generic_args(
                    "System.Collections.Generic.IEnumerator".to_string(),
                    [map(item)],
                )
            }
            SpecialImplBounds::Future(output) => {
                generic_args("r2CsRuntime.RustTask".to_string(), [map(output)])
            }
            SpecialImplBounds::ArgOnlyTrait(_) | SpecialImplBounds::None => return None,
        })
    }

    /// The C# type of a parameter declared as `ty` in a signature instantiated with `generics`
    /// (a trait method emitted for an impl), when it is a type parameter with delegate-like bounds.
    /// The registered replacement would render the bounds uninstantiated (e.g. the trait's `T`).
    pub fn instantiated_special_param_cs(
        &self,
        ty: &Type<'db>,
        generics: &[Type<'db>],
        owner: hir::GenericDef,
    ) -> Option<String> {
        let ty = ty.as_reference().map(|x| x.0).unwrap_or_else(|| ty.clone());
        ty.as_type_param(self.db)?;
        self.special_bounds_cs(&self.special_type_param(&ty), |bound_ty| {
            self.rust_type_to_cs(&bound_ty.instantiate(self.db, generics).with_owner(owner))
        })
    }
}

enum SpecialImplBounds<'db> {
    None,
    Func(Type<'db>, Vec<Type<'db>>),
    Future(Type<'db>),
    Iterator(Type<'db>),
    /// IntoIterator bound used only in parameters: held as its iterator, the caller calls `into_iter`
    ArgOnlyIntoIterator(Type<'db>),
    ArgOnlyTrait(Type<'db>),
}

impl<'db> SpecialImplBounds<'db> {
    fn is_special_impl(&self) -> bool {
        !matches!(self, SpecialImplBounds::None)
    }
}

impl<'db> CodeGenerator<'db> {
    #[tracing::instrument(skip_all, fields(param = %instance.debug_display(self.db)))]
    fn special_type_param(&self, instance: &hir::Type<'db>) -> SpecialImplBounds<'db> {
        let db = self.db;
        let _scope = tracing::info_span!(
            "special_type_param",
            param = %instance.debug_display(db),
        )
        .entered();

        let (param, aliases) = instance
            .as_assoc_of_type_param(db)
            .or_else(|| instance.as_type_param(db).map(|param| (param, vec![])))
            .unwrap();

        let lang_items = LangItems::new(db, param.module(db).krate(db));

        let Either::Left(bounds) = param.trait_bounds_of_nested_type_with_args_self(&instance, db)
        else {
            return SpecialImplBounds::None;
        };

        let mut bounds = bounds
            .into_iter()
            .filter(|&(t, _)| !ignored_trait(t, db))
            .collect::<Vec<_>>();
        // an iterator with bounds of witness traits too (`I: Iterator + Clone`) is erased as well:
        // the witnesses are of its C# type (`t_Clone<IEnumerator<P_I_Item>>`)
        // TODO: the same for `Fn*` and `Future`
        if bounds.len() > 1
            && bounds.iter().any(|&(t, _)| Some(t) == lang_items.Iterator())
            && bounds.iter().all(|&(t, _)| Some(t) == lang_items.Iterator() || self.is_witness_trait(t))
        {
            bounds.retain(|&(t, _)| Some(t) == lang_items.Iterator());
        }
        if let &[(trait_, ref args)] = bounds.as_slice()
        {
            if Some(trait_) == lang_items.Fn()
                || Some(trait_) == lang_items.FnMut()
                || Some(trait_) == lang_items.FnOnce()
            {
                assert_eq!(args.len(), 2); // one for self, one for parameters
                let self_ty = &args[0];
                let parameters = args[1].tuple_fields(db);
                let output = self_ty
                    .normalize_assoc(db, &args[1..], lang_items.FnOnceOutput().unwrap())
                    .expect("No output for fn");

                return SpecialImplBounds::Func(output, parameters);
            } else if Some(trait_) == lang_items.Future()
                || Some(trait_) == lang_items.TryFuture()
                || Some(trait_) == lang_items.FusedFuture()
            {
                assert_eq!(args.len(), 1); // one for self
                let self_ty = &args[0];
                let output = self_ty
                    .normalize_assoc(db, &args[1..], lang_items.FutureOutput().unwrap())
                    .expect("No output for fn");

                return SpecialImplBounds::Future(output);
            } else if Some(trait_) == lang_items.Iterator() {
                assert_eq!(args.len(), 1); // one for self
                let self_ty = &args[0];
                let output = self_ty
                    .normalize_assoc(db, &args[1..], lang_items.IteratorItem().unwrap())
                    .expect("No output for fn");

                return SpecialImplBounds::Iterator(output);
            }

            if aliases.is_empty()
                && !self.with_self_in_cs(trait_)
                && !self.is_witness_trait(trait_)
                && let GenericDef::Function(f) = param.parent(db)
                && !includes_type_in_type(&f.ret_ty(db), db, &|ty| ty == instance)
                && f.params_without_self(db).iter().any(|p| {
                    p.ty() == instance
                        || p.ty().as_reference().map(|x| x.0).as_ref() == Some(instance)
                })
            // TODO: consider generic params
            {
                if Some(trait_) == lang_items.IntoIterator()
                    && let Some(item_alias) = (trait_.items(db).into_iter())
                        .filter_map(|x| x.as_type_alias())
                        .find(|x| x.name(db).as_str() == "Item")
                {
                    let item = args[0]
                        .normalize_assoc(db, &args[1..], item_alias)
                        .expect("No Item for IntoIterator");
                    return SpecialImplBounds::ArgOnlyIntoIterator(item);
                }
                return SpecialImplBounds::ArgOnlyTrait(instance.clone());
            }
        }

        SpecialImplBounds::None
    }

    /// Whether the type parameter is a C# type in place of its own (`IEnumerator<P_I_Item>` of
    /// `I: Iterator`).
    pub fn is_erased_type_param(&self, ty: &hir::Type<'db>) -> bool {
        ty.as_type_param(self.db).is_some() && self.special_type_param(ty).is_special_impl()
    }

    /// Whether a parameter declared as `ty` is an IntoIterator held as its iterator in C#,
    /// so the caller has to call `into_iter` on the argument.
    pub fn is_arg_only_into_iterator(&self, ty: &hir::Type<'db>) -> bool {
        let ty = ty.as_reference().map(|x| x.0).unwrap_or_else(|| ty.clone());
        ty.as_type_param(self.db).is_some()
            && matches!(
                self.special_type_param(&ty),
                SpecialImplBounds::ArgOnlyIntoIterator(_)
            )
    }

    pub fn trait_itf_cs(&self, t: Trait) -> String {
        if Some(t) == self.lang_items.Future() {
            return "r2CsRuntime.RustTask".into();
        }
        if Some(t) == self.lang_items.IntoIterator() {
            return "System.Collections.Generic.IEnumerable".into();
        }
        if Some(t) == self.lang_items.Iterator() {
            return "System.Collections.Generic.IEnumerator".into();
        }
        let mut path = self.module_class_cs(t.module(self.db));
        path.push('.');
        path.push_str(&names::trait_name(t.name(self.db).as_str()));
        path
    }

    pub fn module_class_cs(&self, module: Module) -> String {
        if let Some(parent) = module.parent(self.db) {
            // a block module (`block_N`) is in the class of its module: the impls of the derives
            // in it (`const _: () = { impl Serialize for T { .. } };`) are named from others
            let mut path = self.module_class_cs(parent);
            path.push('.');
            path.push_str(&self.mod_simple_name(module));
            path
        } else {
            let mut path = String::new();
            /*
            path.push_str("global::");
            path.push_str(&self.root_namespace);
            path.push_str(".");
            // */
            path.push_str(self.mod_simple_name(module).as_str());
            path
        }
    }

    pub fn extract_generic_args(
        &self,
        generic_def: impl Copy + HasContainer + DebugDisplay<'db> + Into<GenericDef>,
        args: Vec<Type<'db>>,
    ) -> (Option<Vec<Type<'db>>>, Vec<Type<'db>>) {
        let container = generic_def.container(self.db);
        let resolved_as_generic_def = generic_def.into();

        let resolved_as_generic_def_len =
            generic_types(&resolved_as_generic_def.params0(self.db)).count();

        let parent_def = match container {
            ItemContainer::Trait(trait_) => Some(GenericDef::Trait(trait_)),
            ItemContainer::Impl(impl_) => Some(GenericDef::Impl(impl_)),
            ItemContainer::Module(_) => None,
            ItemContainer::ExternBlock(_) => None,
            ItemContainer::Crate(_) => None,
        };

        let parent_params_len = parent_def
            .map(|def| def.params0(self.db))
            .as_deref()
            .map(generic_types)
            .into_iter()
            .flatten()
            .count();
        // implicit are replacement parameter for impl trait
        let self_params = generic_types(&resolved_as_generic_def.params0(self.db))
            .filter(|x| !x.is_implicit(self.db))
            .collect::<Vec<_>>();
        let self_params_len = self_params.len();
        let implicit_args_len = generic_types(&resolved_as_generic_def.params0(self.db))
            .filter(|x| x.is_implicit(self.db))
            .count();

        assert_eq!(
            args.len(),
            parent_params_len + self_params_len + implicit_args_len,
            "container: {container:?}, params: {self_params_len}, parent_params: {parent_params_len}, f: {f}",
            f = generic_def.debug_display(self.db),
        );

        assert_eq!(
            self_params_len + implicit_args_len,
            resolved_as_generic_def_len,
            "container: {container:?}, params: {self_params_len}, parent_params: {parent_params}, sum: {sum}, f: {f}, filtered_args: {implicit_args_len}",
            parent_params = parent_params_len,
            sum = self_params_len + parent_params_len,
            f = generic_def.debug_display(self.db),
        );

        let (parent_params, self_args) = {
            let mut parent_params = { args };
            let self_args = parent_params.drain(parent_params_len..).collect::<Vec<_>>();
            (parent_params, self_args)
        };

        (parent_def.map(|_| parent_params), self_args)
    }

    pub fn const_path_cs(&self, const_: hir::Const) -> String {
        match const_.container(self.db) {
            // `int.c_MIN` is the one of `i32`
            ItemContainer::Impl(i)
                if self.int_sizes
                    && i.self_ty(self.db).as_builtin().is_some_and(|b| b.name().as_str() == "usize")
                    && const_.name(self.db).is_some_and(|n| n.as_str() == "MIN") =>
            {
                "0".into()
            }
            ItemContainer::Impl(i) => {
                let mut path = self.rust_type_to_cs(&i.self_ty(self.db));
                path.push('.');
                path.push_str(&const_name(const_.name(self.db).unwrap().as_str()));
                path
            }
            ItemContainer::Module(module) => {
                let mut path = self.module_class_cs(module);
                path.push('.');
                path.push_str(&const_name(const_.name(self.db).unwrap().as_str()));
                path
            }
            container => unreachable!("{container:?}"),
        }
    }

    /// Whether the type is a class even if it implements a trait-first trait: it has
    /// `r2cs_no_trait_first` (in the source, or from r2cs-attrs.toml).
    pub fn is_no_trait_first_adt(&self, adt: hir::Adt) -> bool {
        item_exclusion::has_attr(adt, "r2cs_no_trait_first", self.db)
    }

    pub fn adt_name_cs(&self, adt: hir::Adt) -> String {
        let mut path = self.module_class_cs(adt.module(self.db));
        path.push('.');
        path.push_str(&names::struct_name(adt.name(self.db).as_str()));
        path
    }

    pub fn enum_variant_cs2(&self, v: hir::EnumVariant, generic: Vec<Type<'db>>) -> String {
        let mut path = self.rust_type_to_cs_options(
            &Adt::Enum(v.parent_enum(self.db))
                .ty(self.db)
                .instantiate(self.db, generic),
            CsTypeOption::constructing(),
        );
        path.push('.');
        path.push_str(&names::variant_name(v.name(self.db).as_str()));
        path
    }

    /// For a variant of `Option`, whether it is `Some`. `Option` is one class with `has` and `f_0`
    /// in C# (`r2cs_flat_option`), not a class per variant: it is one of the most used types.
    fn flat_option_some(&self, def: ConstructableDef) -> Option<bool> {
        let ConstructableDef::EnumVariant(v) = def else { return None };
        let e = v.parent_enum(self.db);
        let is_option = self.lang_items.Option() == Some(e)
            || item_exclusion::has_attr(Adt::Enum(e), "r2cs_flat_option", self.db);
        is_option.then(|| v.name(self.db).as_str() == "Some")
    }

    fn flat_option_cs(&self, c: &Constructable<'db>) -> String {
        let ConstructableDef::EnumVariant(v) = c.def else { unreachable!() };
        self.rust_type_to_cs_options(
            &Adt::Enum(v.parent_enum(self.db)).ty(self.db).instantiate(self.db, c.args.clone()),
            CsTypeOption::constructing(),
        )
    }

    /// The C# function that makes a tuple struct or tuple variant.
    pub fn constructor_cs(&self, c: &Constructable<'db>) -> String {
        match self.flat_option_some(c.def) {
            Some(_) => format!("{}.Some", self.flat_option_cs(c)),
            None => {
                let name = self.constructable_name_cs(c);
                // `Cow::Owned` of `Cow<[T]>`, which is `[T]` in C#: the value itself. (An interface
                // has no class for the variant, unlike `Slice<T>`.)
                match (name.strip_suffix(".v_Owned"))
                    .and_then(|ty| ty.strip_prefix("System.Collections.Generic.IReadOnlyList<"))
                {
                    Some(element) => format!("r2CsRuntime.Helpers.AsList<{element}"),
                    None => format!("{name}.ctor"),
                }
            }
        }
    }

    /// The C# value of a unit struct or unit variant.
    pub fn unit_value_cs(&self, c: &Constructable<'db>) -> String {
        if let Some(value) = self.cs_type_unit_variant(c.def, "r2cs_cs") {
            return value;
        }
        match self.flat_option_some(c.def) {
            Some(_) => format!("{}.None", self.flat_option_cs(c)),
            None => format!("{}.instance", self.constructable_name_cs(c)),
        }
    }

    /// The attribute of a unit variant of an enum of `r2cs_cs_type` (`r2cs_cs`, its value, or
    /// `r2cs_cs_type`, its pattern), also for the code of the derives.
    fn cs_type_unit_variant(&self, def: ConstructableDef, attr: &str) -> Option<String> {
        let ConstructableDef::EnumVariant(v) = def else { return None };
        if item_exclusion::is_cs_enum(Adt::Enum(v.parent_enum(self.db)), self.db) {
            // the member is both the value and the pattern
            return Some(self.enum_variant_cs2(v, vec![]));
        }
        item_exclusion::r2cs_cs_type(Adt::Enum(v.parent_enum(self.db)), self.db)?;
        if !v.fields(self.db).is_empty() {
            return None;
        }
        item_exclusion::attr_value(v, attr, self.db)
    }

    /// The C# pattern of a struct or variant with the given field patterns (`f_0: ..`). `braces`
    /// writes `{}` when there are no fields.
    pub fn constructable_pattern_cs(
        &self,
        c: &Constructable<'db>,
        mut fields: Vec<Code>,
        braces: bool,
    ) -> Code {
        if let Some(constant) = self.cs_type_unit_variant(c.def, "r2cs_cs_type") {
            return constant.into();
        }
        let head = match self.flat_option_some(c.def) {
            Some(some) => {
                fields.insert(0, if some { "has: true" } else { "has: false" }.into());
                String::new()
            }
            None => self.constructable_name_cs(c),
        };
        if fields.is_empty() && !braces {
            code!(head)
        } else {
            code!(head, "{", join(fields, ", "), "}")
        }
    }

    pub fn constructable_name_cs(&self, c: &Constructable<'db>) -> String {
        match c.def {
            ConstructableDef::Struct(s) => self.rust_type_to_cs_options(
                &Adt::Struct(s).ty(self.db).instantiate(self.db, c.args.clone()),
                CsTypeOption::constructing(),
            ),
            ConstructableDef::EnumVariant(v) => self.enum_variant_cs2(v, c.args.clone()),
            //hir::Variant::Union(u) => {
            //    self.rust_type_to_cs(&Adt::Union(u).ty_with_args(self.db, c.args.clone()))
            //}
        }
    }
}


pub trait CsPathWithArgsMember {
    fn cs_path(self, code_gen: &CodeGenerator<'_>) -> String;
}

macro_rules! cs_path {
    ($ty: ty => $f: ident) => {
        impl CsPathWithArgsMember for $ty {
            fn cs_path(self, code_gen: &CodeGenerator<'_>) -> String {
                code_gen.$f(self)
            }
        }
    };
}

cs_path!(hir::Adt => adt_name_cs);
cs_path!(hir::Trait => trait_itf_cs);

impl<'db> CodeGenerator<'db> {
    pub fn cs_path_with_args(
        &self,
        value: impl CsPathWithArgsMember + Into<hir::GenericDef> + Copy,
        args: impl IntoIterator<Item = impl Into<Option<hir::Type<'db>>>>,
    ) -> String {
        let as_def = value.into();
        let generics = args
            .into_iter()
            .filter_map(|x| x.into())
            .collect::<Vec<_>>();

        generic_args(
            value.cs_path(self),
            self.map_cs_type_param_source(
                &self.generic_params_cs_sources(as_def, &[], &generics),
                &generics,
            ),
        )
    }
}

pub fn includes_type_in_type<'db>(
    ty: &hir::Type<'db>,
    db: &'db dyn HirDatabase,
    cond: &impl Fn(&hir::Type<'db>) -> bool,
) -> bool {
    if cond(ty) {
        return true;
    }

    if let Some((inner, _mutability)) = ty.as_reference() {
        includes_type_in_type(&inner, db, cond)
    } else if let Some((inner, _)) = ty.as_raw_ptr() {
        includes_type_in_type(&inner, db, cond)
    } else if let Some(inner) = ty.as_slice() {
        includes_type_in_type(&inner, db, cond)
    } else if let Some(inner) = ty.as_array_unsized(db) {
        includes_type_in_type(&inner, db, cond)
    } else if ty.is_tuple() {
        let fields = ty.tuple_fields(db);
        (fields.iter()).any(|t| includes_type_in_type(t, db, cond))
    } else if let Some((_, args)) = ty.as_adt_with_args() {
        args.iter()
            .flatten()
            .any(|t| includes_type_in_type(t, db, cond))
    } else if let Some(mut traits) = ty.as_impl_traits_with_params(db) {
        // items_with_supertraits filter removes marker traits including lang items like Send, Sized
        traits.retain_mut(|(t, _)| t.items_with_supertraits(db).is_empty());
        traits.retain_mut(|&mut (t, _)| !ignored_trait(t, db));

        if traits.len() > 1 {
            eprintln!(
                "Multiple traits are used(includes_type_in_type): {} ({traits:?})",
                ty.debug_display(db),
                traits = traits
                    .iter()
                    .map(|(t, _)| t.debug_display(db).to_string())
                    .collect::<Vec<_>>(),
            );
        }

        if traits.is_empty() {
            false
        } else {
            let (_, args) = { traits }.swap_remove(0);

            args.iter()
                .skip(1)
                .flatten()
                .any(|x| includes_type_in_type(x, db, cond))
        }
    } else {
        false
    }
}

pub fn ignored_trait(trait_: hir::Trait, db: &dyn HirDatabase) -> bool {
    let lang_item = LangItems::new(db, trait_.krate(db));
    Some(trait_) == lang_item.Sized()
        || Some(trait_) == lang_item.MetaSized()
        || Some(trait_) == lang_item.Send()
        || Some(trait_) == lang_item.Sync()
        || Some(trait_) == lang_item.Unpin()
        || Some(trait_) == lang_item.Copy()
        || is_excore_copy(trait_, db)
}

/// `Copy` of excore, which defines its own: ignored as the one of core. It has nothing to call,
/// and a copy of a value is the C# value itself.
fn is_excore_copy(trait_: hir::Trait, db: &dyn HirDatabase) -> bool {
    trait_.name(db).as_str() == "Copy"
        && trait_.module(db).name(db).is_some_and(|n| n.as_str() == "marker")
        && (trait_.krate(db).display_name(db)).is_some_and(|n| n.to_string() == "excore")
}

pub fn is_omit_trait_assoc_type(db: &dyn HirDatabase, alias: hir::TypeAlias) -> bool {
    let trait_ = match alias.container(db) {
        ItemContainer::Trait(t) => t,
        _ => panic!(),
    };
    if trait_.name(db).symbol() == &sym::IntoIterator && alias.name(db).symbol() == &sym::IntoIter {
        return true;
    }
    false
}

/// `impl Trait` (not as a type parameter) of a witness trait: the C# types do not implement its
/// interface.
// TODO: a wrapper of the value and its witness, as `dyn Trait`
fn unsupported_witness_trait_value<'db>(ty: &Type<'db>, db: &'db dyn HirDatabase) -> String {
    unsupported_type(
        "r2cs_unsupported_witness_trait_value",
        format!(
            "`{}`: a trait object or a returned impl trait of a trait of this crate",
            ty.debug_display(db)
        ),
    )
}

/// Reports a type that cannot be converted, and returns the id to write as the C# type so that the
/// C# build fails where it is used. The place in Rust is not known here.
fn unsupported_type(id: &'static str, message: impl std::fmt::Display) -> String {
    super::diagnostics::error(id, message, "<unknown>");
    id.to_string()
}
