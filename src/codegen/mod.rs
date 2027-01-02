use crate::codegen::simple_extensions::*;
#[macro_use]
pub mod output;
#[macro_use]
mod impl_from;
mod body;
mod constructable;
pub mod decl;
mod delegate;
mod errors;
mod exceptions;
pub mod diagnostics;
mod drop;
mod fixed;
mod dyn_compatibility;
mod function_resolution;
mod id_map;
pub mod injected_attrs;
pub mod item_exclusion;
pub mod names;
pub mod serde_deserialize_with;
mod serde_derive_json;
mod key_equality;
mod str_offsets;
mod subslices;
pub mod serde_identifier;
pub mod serde_visit;
pub(crate) mod os_cfg;
pub mod ty;
mod witness;

#[path = "."]
mod simple_extensions {
    #![allow(unused_imports)]

    #[path = "simple_extensions.rs"]
    mod impl_;

    pub use impl_::FunctionExt as _;
    pub use impl_::GenericDefExt as _;
    pub use impl_::HasTraitBase as _;
    pub use impl_::TraitExt as _;
    pub use impl_::TypeExt as _;
    pub use impl_::TypeParamExt as _;
}

use self::output::Code;
use crate::codegen::body::EirSemantics;
use crate::codegen::constructable::ConstructableDef;
use crate::codegen::decl::CsFunctionType;
use crate::codegen::id_map::IdMap;
use crate::codegen::body::ItemInBody;
use crate::codegen::item_exclusion::{is_r2cs_native, should_emit};
use crate::codegen::ty::generic_types;
use hir::{
    Adt, AssocItem, Crate, Impl, Module, ModuleDef, StructKind, TypeParam, db::HirDatabase, sym,
};
use ra_internal::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use vfs::Vfs;

pub struct CodeGenerator<'db> {
    db: &'db dyn HirDatabase,
    krate: Crate,
    eir_sem: EirSemantics<'db>,
    lang_items: &'db LangItems,
    /// `--cs-lists` (see `subslices`)
    pub cs_lists: bool,
    /// `usize` and `isize` are `int` (`--no-int-sizes` for `nuint` and `nint`)
    pub int_sizes: bool,
    /// See `--no-default-keys`.
    pub default_keys: bool,
    /// The key types reported by `unsupported_key_equality`.
    reported_keys: std::cell::RefCell<std::collections::HashSet<String>>,
    trait_first_traits: Vec<hir::Trait>,
    /// Traits with `r2cs_disposable`: their interfaces extend `IDisposable`.
    disposable_traits: Vec<hir::Trait>,
    // some internal information that hard is to determine
    impl_ty_param_id: IdMap<TypeParam>,
    // This map holds specially handled types like type arguments mirroring impl Fn()
    #[allow(clippy::type_complexity)]
    special_types: RefCell<HashMap<TypeParam, Box<dyn (Fn(&CodeGenerator<'db>) -> String) + 'db>>>,
    /// The C# names of the type parameters of inherent impls, which are those of the class (see
    /// `register_inherent_impl_param_names`)
    param_cs_names: RefCell<HashMap<TypeParam, String>>,
    // This map holds 'replaced' types to map `Self` type in trait default impls.
    type_map: TyMap<'db>,
    /// The types of `r2cs_fixed` of the traits (see `fixed`).
    fixed_traits: RefCell<HashMap<hir::Trait, Option<hir::Type<'db>>>>,
    /// The fixed types of the type parameters (see `fixed`).
    fixed_params: RefCell<HashMap<TypeParam, Option<hir::Type<'db>>>>,
    fixed_adts: RefCell<HashMap<hir::Adt, Option<hir::Type<'db>>>>,
    /// See `throws`
    throwing_functions: RefCell<HashMap<hir::Function, bool>>,
    /// The names of the witness type parameters in scope (see `witness`).
    /// The witness type parameters in scope: the keys of their goals (`witness_key`) and their names.
    witness_env: RefCell<Vec<Vec<(String, String)>>>,
    /// The goals that the witness type parameters of `witness_env` prove, by their names.
    witness_env_goals: RefCell<Vec<HashMap<String, Vec<witness::WitnessGoal<'db>>>>>,
    /// A type parameter (its name and constraint) that the next `emit_function_signature` puts
    /// first: `W_Self` of a default method of a trait with `r2cs_split_defaults` (see
    /// `split_default_methods`).
    next_signature_generic: RefCell<Option<(String, String)>>,
    /// The next signature is the `bool F(.., out T)` of `r2cs_try_pattern`.
    next_signature_try_pattern: std::cell::Cell<bool>,
    /// The next signature is the `m_Ok..` of `r2cs_ok_variant`.
    next_signature_ok_variant: std::cell::Cell<bool>,
    /// The signature of the next function, of an impl of a delegate trait (see `delegate`).
    delegate_impl: RefCell<Option<delegate::DelegateImpl>>,
    /// The impls of delegate traits whose functions go to the classes of their types.
    delegate_class_methods: RefCell<Vec<hir::Impl>>,
    /// The lambdas written for delegates, with the method and delegates that they call.
    delegate_lambdas: RefCell<std::collections::HashMap<String, (String, Vec<String>)>>,
    /// The functions of the root module of the crate `r2cs_serde` (`exstd/r2cs_serde`), which
    /// stand in for parts of the expansions of serde_derive; empty without the crate in the
    /// crate graph. Filled at the first use.
    r2cs_serde_functions: std::cell::OnceCell<HashMap<String, hir::Function>>,
    /// The extension methods of inherent impls on concrete arguments of the ADT, by the name of
    /// their class (see `is_concrete_self_impl`).
    extension_methods: RefCell<BTreeMap<String, Code>>,
    /// The static members of the inherent impls of the ADTs of `r2cs_cs_type`, by the name of
    /// their class and the C# type of their extension block (see `emit_cs_type_adt`).
    extension_blocks: RefCell<BTreeMap<String, BTreeMap<String, Code>>>,
    /// The items in the bodies of the methods of the type being emitted (a witness struct or an
    /// ADT class), emitted after the type in its module (see `hoist_locals`), with the modules they
    /// are under. `None` outside a type.
    hoisted_locals: RefCell<Option<Vec<(Vec<ItemInBody>, hir::Module)>>>,
    /// The hoisted items of the methods in another module than the type (`impl UnityProject` in
    /// a submodule), emitted at the end in the class of their module, reopened.
    foreign_locals: RefCell<Vec<(Vec<ItemInBody>, hir::Module)>>,
}

impl<'db> CodeGenerator<'db> {
    /// The function of the name in the root module of `r2cs_serde`, if the crate is in the crate
    /// graph (see `r2cs_serde_functions`).
    pub fn r2cs_serde_function(&self, name: &str) -> Option<hir::Function> {
        let db = self.db;
        let functions = self.r2cs_serde_functions.get_or_init(|| {
            (hir::Crate::all(db).into_iter())
                .find(|krate| krate.display_name(db).is_some_and(|n| n.as_str() == "r2cs_serde"))
                .map(|krate| {
                    (krate.root_module(db).declarations(db).into_iter())
                        .filter_map(|def| match def {
                            hir::ModuleDef::Function(f) => Some((f.name(db).as_str().to_string(), f)),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default()
        });
        functions.get(name).copied()
    }
}

impl<'db> CodeGenerator<'db> {
    /// `r2cs_serde::FlatIdentifier<Content>`, the C# type of a flat identifier enum of serde_derive
    /// (see `serde_identifier`).
    pub fn flat_identifier_type(&self, e: hir::Enum) -> Option<hir::Type<'db>> {
        let db = self.db;
        let flat = serde_identifier::r2cs_serde_enum("FlatIdentifier", db)?;
        let other = serde_identifier::flat_other_type(e, db)?;
        Some(hir::Adt::Enum(flat).ty(db).instantiate(db, [other]))
    }

    /// The variant of `r2cs_serde::FlatIdentifier` of the name (`Field` or `Other`).
    pub fn flat_identifier_variant(&self, name: &str) -> Option<hir::EnumVariant> {
        let db = self.db;
        let flat = serde_identifier::r2cs_serde_enum("FlatIdentifier", db)?;
        flat.variants(db).into_iter().find(|v| v.name(db).as_str() == name)
    }
}

impl<'db> CodeGenerator<'db> {
    pub fn new(db: &'db dyn HirDatabase, vfs: &'db Vfs, krate: Crate) -> Self {
        let lang_items = LangItems::new(db, krate);
        let mut trait_first_traits = (krate.modules(db).into_iter())
            .flat_map(|m| m.declarations(db))
            .filter_map(|def| variant_or_none!(def, hir::ModuleDef::Trait))
            .filter(|&t| item_exclusion::has_attr(t, "r2cs_trait_first", db))
            .collect::<Vec<_>>();
        if let Some(future) = lang_items.Future() {
            trait_first_traits.push(future);
        }
        if let Some(iterator) = lang_items.Iterator() {
            trait_first_traits.push(iterator);
        }
        let mut disposable_traits = (krate.modules(db).into_iter())
            .flat_map(|m| m.declarations(db))
            .filter_map(|def| variant_or_none!(def, hir::ModuleDef::Trait))
            .filter(|&t| item_exclusion::has_attr(t, "r2cs_disposable", db))
            .collect::<Vec<_>>();
        // AsyncRead holds a resource (e.g. the connection of an HTTP response) that Rust releases
        // on drop. Its interface is hand-written (FuturesIo.cs) and extends IDisposable.
        if let Some(async_read) = lang_items.AsyncRead() {
            disposable_traits.push(async_read);
        }
        eprintln!("trait_first_traits: ");
        for &trait_ in &trait_first_traits {
            eprintln!("  {}", trait_.debug_display(db));
        }

        Self {
            db,
            krate,
            eir_sem: EirSemantics::new(db, vfs, LangItems::new(db, krate), krate),
            lang_items,
            cs_lists: false,
            int_sizes: false,
            default_keys: false,
            reported_keys: Default::default(),
            trait_first_traits,
            disposable_traits,

            impl_ty_param_id: IdMap::new("impl_"),
            special_types: RefCell::new(HashMap::new()),
            param_cs_names: RefCell::new(HashMap::new()),
            type_map: TyMap::new(),
            fixed_traits: RefCell::new(HashMap::new()),
            fixed_params: RefCell::new(HashMap::new()),
            fixed_adts: RefCell::new(HashMap::new()),
            throwing_functions: RefCell::new(HashMap::new()),
            witness_env: RefCell::new(Vec::new()),
            witness_env_goals: RefCell::new(Vec::new()),
            next_signature_generic: RefCell::new(None),
            next_signature_try_pattern: Default::default(),
            next_signature_ok_variant: Default::default(),
            delegate_impl: RefCell::new(None),
            delegate_class_methods: Default::default(),
            delegate_lambdas: Default::default(),
            r2cs_serde_functions: std::cell::OnceCell::new(),
            extension_methods: RefCell::new(BTreeMap::new()),
            extension_blocks: RefCell::new(BTreeMap::new()),
            hoisted_locals: RefCell::new(None),
            foreign_locals: RefCell::new(vec![]),
        }
    }
}

impl<'db> CodeGenerator<'db> {
    /// Generate C# code for all declarations in a crate.
    pub fn emit_crate(&self, krate: Crate, out: &mut Code) {
        let db = self.db;

        // the cfgs on the OS in the source (see `os_cfg`)
        for module in krate.modules(db) {
            if should_emit(module, db) && !is_r2cs_native(module, db) {
                self.check_os_cfg_attrs(module);
            }
        }

        // Collect all impls keyed by ADT (by display name as a quick proxy)
        let mut adt_impls: HashMap<String, Vec<Impl>> = HashMap::new();
        let mut ref_into_iterators = vec![];

        for module in krate.modules(db) {
            if !should_emit(module, db) {
                continue;
            }
            for impl_ in module.impl_defs(db) {
                if !should_emit(impl_, db) {
                    continue;
                }
                let self_ty = impl_.self_ty(db);
                if let Some(adt) = self_ty.as_adt() {
                    let key = self.adt_key(adt);
                    adt_impls.entry(key).or_default().push(impl_);
                } else if let Some((inner, _)) = self_ty.as_reference()
                    && let Some(adt) = inner.as_adt()
                    && impl_.trait_(db).is_some_and(|t| Some(t) == self.lang_items.IntoIterator())
                {
                    ref_into_iterators.push((adt, impl_));
                }
            }
        }

        // `impl IntoIterator for &Path` of an ADT without `impl IntoIterator for Path`: the
        // references are erased, so the class of the ADT gets the `GetEnumerator` of it, for
        // `for x in &path`. The impl for `&T` goes before that for `&mut T`.
        ref_into_iterators.sort_by_key(|(_, impl_)| {
            impl_.self_ty(db).as_reference().map(|(_, m)| m == hir::Mutability::Mut)
        });
        for (adt, impl_) in ref_into_iterators {
            let impls = adt_impls.entry(self.adt_key(adt)).or_default();
            let into_iterator = self.lang_items.IntoIterator();
            if !impls.iter().any(|i| i.trait_(db) == into_iterator) {
                impls.push(impl_);
            }
        }

        self.emit_module(out, krate.root_module(db), &adt_impls);
        self.emit_delegate_class_methods(out);
        self.emit_foreign_locals(out);
        self.emit_extension_classes(out);
        // the C# output names the error, for the build to fail
        if os_cfg::take_reported() {
            out.wln(format!("{};", os_cfg::ERROR_ID));
        }
    }

    fn emit_module(&self, out: &mut Code, module: Module, adt_impls: &HashMap<String, Vec<Impl>>) {
        let db = self.db;
        if !should_emit(module, db) {
            return;
        }

        let module_name = self.mod_simple_name(module);

        if is_r2cs_native(module, db) {
            out.wln("// r2cs native, manual implementation expected");
            out.wln(format!("public static partial class {} {{}}", module_name));
            return;
        }

        out.w(format!("public static partial class {} ", module_name));
        out.open_brace();

        // Emit traits first (no impl needed)
        for def in module.declarations(db) {
            if let ModuleDef::Trait(t) = def {
                self.emit_trait(out, t);
            }
        }

        // Emit the witness structs of the impls of witness traits
        for impl_ in module.impl_defs(db) {
            if self.is_witness_impl(impl_) && !impl_.trait_(db).is_some_and(|t| self.is_inherent_trait(t)) {
                self.emit_witness_impl(out, impl_);
            }
        }

        // Emit the methods of the impls of `r2cs_inherent` traits as extension methods
        for impl_ in module.impl_defs(db) {
            if impl_.trait_(db).is_some_and(|t| self.is_inherent_trait(t)) && should_emit(impl_, db) {
                for item in impl_.items(db) {
                    if let AssocItem::Function(f) = item {
                        self.emit_extension_method(f, impl_);
                    }
                }
            }
        }

        // Emit consts first (no impl needed)
        for def in module.declarations(db) {
            if let ModuleDef::Const(c) = def {
                self.emit_const(out, c);
            } else if let ModuleDef::Static(s) = def {
                self.emit_static(out, s);
            }
        }

        // Emit type aliases and free functions
        for def in module.declarations(db) {
            if let ModuleDef::Function(f) = def {
                let mod_name = self.mod_simple_name(module);
                out.wln(format!(
                    "// function {} in module {}",
                    f.name(db).as_str(),
                    mod_name
                ));
                self.emit_function(out, f, None);
            }
        }

        // Emit each ADT with its impl blocks
        for def in module.declarations(db) {
            if let ModuleDef::Adt(adt) = def {
                let key = self.adt_key(adt);
                let impls = adt_impls.get(&key).cloned().unwrap_or_default();
                self.emit_adt_with_impls(out, adt, &impls);
            }
        }

        // Emit submodules
        for def in module.declarations(db) {
            if let ModuleDef::Module(module) = def {
                self.emit_module(out, module, adt_impls);
            }
        }

        out.close_brace();
    }

    /// Whether the impl is of a witness trait, emitted as a witness struct.
    fn is_witness_impl(&self, impl_: Impl) -> bool {
        impl_.trait_(self.db).is_some_and(|t| self.is_witness_trait(t))
    }

    /// Whether the impl is of `PartialEq` / `PartialOrd` / `Ord` / `Display` / `Deref` and has no
    /// type parameters, so that the C# operators (and `ToString` / `m_Deref`) of the class can
    /// call its witness (`emit_cmp_operators`). Not `Equals` / `GetHashCode`: the BCL would call
    /// them, but the values of the transpiled types are not given to its equality. The impls
    /// with type parameters have none: the operators cannot choose the witnesses of them.
    fn is_cmp_operator_impl(&self, impl_: Impl) -> bool {
        let db = self.db;
        impl_.trait_(db).is_some_and(|trait_| {
            self.core_cmp_trait_name(trait_).is_some_and(|name| name != "Eq")
                || self.is_core_display_trait(trait_)
                || self.is_core_deref_trait(trait_)
                || self.default_keys && self.is_core_hash_trait(trait_)
        }) && generic_types(&hir::GenericDef::from(impl_).params0(db))
                .all(|param| param.is_ignored(db))
            // nor does the class (`impl PartialEq for Map<String, Value>` of `Map<K, V>`)
            && impl_.self_ty(db).as_adt().is_some_and(|adt| {
                generic_types(&hir::GenericDef::from(adt).params0(db)).all(|param| param.is_ignored(db))
            })
    }

    /// `Equals` and `GetHashCode` of a class with a `Hash` impl, for the maps and sets that
    /// compare their keys by the equality of C# (`--no-default-keys`). PostProcess stubs them
    /// unless the type is given to such a collection.
    fn emit_key_equality(&self, out: &mut Code, impls: &[Impl], hash: Impl) {
        let db = self.db;
        let self_ty = hash.self_ty(db);
        let Some(eq) = impls.iter().find_map(|&impl_| {
            let trait_ref = impl_.trait_ref(db)?;
            let args = trait_ref.generic_types(db).map(Option::unwrap).collect::<Vec<_>>();
            (self.core_cmp_trait_name(trait_ref.trait_()) == Some("PartialEq") && args[1] == args[0])
                .then(|| self.witness_call_type_cs(&witness::WitnessGoal::new(trait_ref.trait_(), args)))
        }) else {
            return;
        };
        let self_cs = self.rust_type_to_cs(&self_ty);
        let hash_witness = self.witness_call_type_cs(&witness::WitnessGoal::new(
            hash.trait_(db).unwrap(),
            vec![self_ty],
        ));
        out.wln(fcode!("public override bool Equals(object? obj) => obj is {self_cs} other && default({eq}).m_Eq(this, other);"));
        out.wln(fcode!("public override int GetHashCode() => (int)crt_Indexmap.mod_Map.m_HashKey<{self_cs}, {hash_witness}>(this);"));
    }

    /// The C# operators and `CompareTo` of a class, which call the witnesses of the
    /// impls (`is_cmp_operator_impl`), for the hand-written C# code.
    fn emit_cmp_operators(&self, out: &mut Code, impls: &[Impl]) {
        let db = self.db;
        let mut eq_rhs = HashSet::new();
        for &impl_ in impls {
            let trait_ref = impl_.trait_ref(db).unwrap();
            let trait_ = trait_ref.trait_();
            let args = trait_ref.generic_types(db).map(Option::unwrap).collect::<Vec<_>>();
            let witness = self.witness_call_type_cs(&witness::WitnessGoal::new(trait_, args.clone()));
            let self_cs = self.rust_type_to_cs(&args[0]);
            let trait_name = self.core_cmp_trait_name(trait_);
            if trait_name == Some("PartialEq") {
                let rhs_cs = self.rust_type_to_cs(&args[1]);
                // `PartialEq<str>` and `PartialEq<&str>` are the same C# type
                if !eq_rhs.insert(rhs_cs.clone()) {
                    continue;
                }
                out.wln(fcode!("public static bool operator==({self_cs} self, {rhs_cs} right) => default({witness}).m_Eq(self, right);"));
                out.wln(fcode!("public static bool operator!=({self_cs} self, {rhs_cs} right) => default({witness}).m_Ne(self, right);"));
            } else if trait_name == Some("PartialOrd") {
                if args[1] != args[0] {
                    continue;
                }
                for (op, method) in [("<", "m_Lt"), (">", "m_Gt"), ("<=", "m_Le"), (">=", "m_Ge")] {
                    out.wln(fcode!("public static bool operator{op}({self_cs} self, {self_cs} right) => default({witness}).{method}(self, right);"));
                }
            } else if trait_name == Some("Ord")
                && impl_.self_ty(db).as_adt().is_some_and(|adt| self.is_comparable_adt(adt))
            {
                out.wln(fcode!("public int CompareTo({self_cs} other) => m_Cmp(this, other);"));
                for item in impl_.items(db) {
                    if let AssocItem::Function(f) = item {
                        let _env = self.witness_env_scope(&self.witness_goals(impl_.into(), &[], &[]));
                        self.emit_function_inner(out, f, Some(impl_), CsFunctionType::Witness);
                    }
                }
            } else if trait_name == Some("Ord") {
                out.wln(fcode!("public int CompareTo({self_cs} other) => default({witness}).m_Cmp(this, other);"));
            } else if self.is_core_hash_trait(trait_) {
                self.emit_key_equality(out, impls, impl_);
            } else if self.is_core_display_trait(trait_)
                && impl_.self_ty(db).as_adt().is_some_and(|adt| self.is_to_string_adt(adt))
            {
                out.wln("public override string ToString() { var f = new System.Text.StringBuilder(); m_Fmt(this, f); return f.ToString(); }");
                for item in impl_.items(db) {
                    if let AssocItem::Function(f) = item {
                        let _env = self.witness_env_scope(&self.witness_goals(impl_.into(), &[], &[]));
                        self.emit_function_inner(out, f, Some(impl_), CsFunctionType::Witness);
                    }
                }
            } else if self.is_core_display_trait(trait_) {
                out.wln(fcode!("public override string ToString() => FmtHelper.Display<{self_cs}, {witness}>(this);"));
            } else {
                let target = (impl_.items(db).into_iter())
                    .find_map(|item| match item {
                        hir::AssocItem::TypeAlias(alias) => Some(alias.ty(db)),
                        _ => None,
                    })
                    .expect("Deref::Target");
                let target_cs = self.rust_type_to_cs(&target);
                out.wln(fcode!("public {target_cs} m_Deref() => default({witness}).m_Deref(this);"));
            }
        }
    }

    /// Emits the witness struct of an impl of a witness trait (see `witness`).
    #[tracing::instrument(skip(self, out), fields(
        impl_trait = ?impl_.trait_(self.db).as_ref().map(|x| x.debug_display(self.db)),
        impl_self = %impl_.self_ty(self.db).debug_display(self.db),
    ))]
    fn emit_witness_impl(&self, out: &mut Code, impl_: Impl) {
        self.hoist_locals(out, impl_.module(self.db), |out| self.emit_witness_impl_inner(out, impl_))
    }

    /// Emits the items in the bodies of the methods that `emit` emits after it, not in the type it
    /// emits: their C# names are those of their modules (`block_..` classes in the class of the
    /// module), which do not have the type.
    /// `module` is the module whose class `emit` writes in.
    pub(crate) fn hoist_locals<R>(&self, out: &mut Code, module: Module, emit: impl FnOnce(&mut Code) -> R) -> R {
        let outer = self.hoisted_locals.replace(Some(vec![]));
        let result = emit(out);
        let hoisted = self.hoisted_locals.replace(outer).unwrap();
        for (items, items_module) in hoisted {
            if items_module == module {
                self.deferred(out, &items, items_module);
            } else {
                self.foreign_locals.borrow_mut().push((items, items_module));
            }
        }
        result
    }

    /// The items of `foreign_locals`, each in the classes of its module and its ancestors
    /// (`static partial`, as `emit_module` declares them).
    fn emit_foreign_locals(&self, out: &mut Code) {
        let foreign = std::mem::take(&mut *self.foreign_locals.borrow_mut());
        for (items, module) in foreign {
            let mut chain = vec![module];
            while let Some(parent) = chain.last().unwrap().parent(self.db) {
                chain.push(parent);
            }
            for &module in chain.iter().rev() {
                out.w(format!("public static partial class {} ", self.mod_simple_name(module)));
                out.open_brace();
            }
            self.deferred(out, &items, module);
            for _ in &chain {
                out.close_brace();
            }
        }
    }

    /// While an impl is emitted, its parameters that are given to an ignored parameter of its self
    /// type (the hasher `S` of `impl<K, V, S> Deserialize for HashMap<K, V, S>`), which C# does not
    /// have, are their defaults (`RandomState`), in the types and the witnesses of its bodies.
    pub(crate) fn ignored_impl_params_as_defaults(&self, impl_: Impl) -> NewTypeMapScope<'db, '_> {
        let db = self.db;
        let mut scope = self.type_map.modify();
        for param in generic_types(&hir::GenericDef::from(impl_).params0(db)) {
            if let Some(default) = param.default_of_ignored_arg(db) {
                scope.insert(param.ty(db), default);
            }
        }
        scope
    }

    fn emit_witness_impl_inner(&self, out: &mut Code, impl_: Impl) {
        let db = self.db;
        if !should_emit(impl_, db) {
            return;
        }
        // the impls of a skipped type (the derived ones have no path in r2cs-attrs.toml)
        if (impl_.self_ty(db).as_adt())
            .is_some_and(|adt| crate::codegen::item_exclusion::has_attr(adt, "r2cs_skip", db))
        {
            return;
        }
        // an impl of a fixed trait for another type, which nothing can be given (see `fixed`)
        if self.is_unused_impl_of_fixed_trait(impl_) {
            return;
        }
        let _defaults = self.ignored_impl_params_as_defaults(impl_);
        let trait_ref = impl_.trait_ref(db).unwrap();
        let trait_ = trait_ref.trait_();
        let name = self.impl_witness_name(impl_);
        let self_ty = impl_.self_ty(db);
        if is_r2cs_native(impl_, db) {
            out.wln(format!("// [r2cs_native] {name}: hand-written"));
            return;
        }
        if self.is_delegate_trait(trait_) {
            self.emit_delegate_impl(out, impl_);
            return;
        }
        if self.is_impl_with_delegate_bound(impl_) {
            out.wln(format!("// {name}: a bound of a delegate trait"));
            return;
        }
        // the body of `cmp` is in the class (see `emit_cmp_operators`)
        if matches!(self.core_cmp_trait_name(trait_), Some("Ord" | "PartialOrd"))
            && (self_ty.as_adt()).is_some_and(|adt| self.is_comparable_adt(adt))
            && trait_ref.generic_types(db).flatten().all(|arg| arg == self_ty)
        {
            out.wln(format!("// {name}: the class compares itself"));
            return;
        }
        if self.is_core_display_trait(trait_)
            && (self_ty.as_adt()).is_some_and(|adt| self.is_to_string_adt(adt))
        {
            out.wln(format!("// {name}: the class writes itself"));
            return;
        }
        // the methods of an r2cs_native type are hand-written in its class
        let native_self = self_ty.as_adt().is_some_and(|adt| is_r2cs_native(adt, db));
        let (tp_names, constraints) = self.generic_def_params_cs(impl_.into());
        let iface = self.cs_path_with_args(trait_, trait_ref.generic_types(db));
        let _env = self.witness_env_scope(&self.witness_goals(impl_.into(), &[], &[]));
        // the struct implements the methods of the impl only (see `is_split_defaults_trait`)
        let split = self.is_split_defaults_trait(trait_);
        let split_defaults = if split { self.split_default_methods(trait_) } else { vec![] };
        let ifaces = if split {
            std::iter::once(format!("{iface}.Required"))
                .chain(
                    (split_defaults.iter())
                        .filter(|&&f| self.impl_overrides(impl_, f))
                        .map(|&f| format!("{iface}.{}", self.split_method_iface_name(f))),
                )
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            iface.clone()
        };

        out.wln(format!(
            "public partial struct {name}{} : {ifaces}",
            self.format_generics(&tp_names)
        ));
        out.indent();
        for constraint in constraints {
            out.w("where ").wln(constraint);
        }
        out.dedent();
        out.open_brace();

        for item in impl_.items(db) {
            if let AssocItem::Function(f) = item
                && native_self
            {
                self.emit_native_forwarder(out, f, &self.rust_type_to_cs(&self_ty));
            } else if let AssocItem::Function(f) = item
                && self_ty.is_never()
                && f.has_self_param(db)
            {
                // `self` of `!` has no value: the method is never called
                let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
                self.emit_function_signature(out, f, "", CsFunctionType::Witness, None);
                out.wln("");
                out.indent();
                out.wln("=> throw new System.InvalidOperationException(\"a value of !\");");
                out.dedent();
            } else if let AssocItem::Function(f) = item {
                // `W_Self` of the interface of the default method
                if split_defaults.iter().any(|&d| d.name(db) == f.name(db)) && self.impl_overrides(impl_, f) {
                    *self.next_signature_generic.borrow_mut() =
                        Some(("W_Self".into(), format!("W_Self : struct, {iface}")));
                }
                self.emit_function_inner(out, f, Some(impl_), CsFunctionType::Witness);
                self.next_signature_generic.borrow_mut().take();
            } else if let AssocItem::Const(c) = item {
                self.emit_witness_const(out, c);
            } else if let AssocItem::TypeAlias(alias) = item {
                out.w("// Alias ")
                    .w(alias.name(db).as_str())
                    .w(" = ")
                    .w(self.rust_type_to_cs(&alias.ty(db)))
                    .wln("");
            }
        }

        if split {
            out.close_brace();
            out.blank_line();
            return;
        }

        // the default methods not in the impl, forwarded to `Defaults`
        let implemented_fns = (impl_.items(db).iter())
            .filter_map(|item| item.as_function())
            // dropped, so that the default method rejects a sequence
            .filter(|&f| !item_exclusion::is_derived_struct_visit_seq(f, db))
            .map(|f| f.name(db).symbol().clone())
            .collect::<HashSet<_>>();
        let trait_args = trait_ref.generic_types(db).flatten().collect::<Vec<_>>();
        let defaults = generic_args(
            format!("{iface}.Defaults"),
            (self.trait_env_goals(trait_).iter())
                .map(|goal| self.witness_cs(&goal.instantiate(db, &trait_args))),
        );
        for f in (trait_.items(db).iter())
            .filter_map(|x| x.as_function())
            .filter(|f| !implemented_fns.contains(f.name(db).symbol()))
            .filter(|&f| should_emit(f, db) && !self.is_dropped_default(f))
            // the unstable methods of another crate, which its ex crate does not have (it has the
            // private API, `#[doc(hidden)]`, which the code of the crate may call)
            .filter(|&f| {
                hir::HasCrate::krate(&trait_, db) == hir::HasCrate::krate(&impl_, db)
                    || !f.is_unstable(db)
            })
        {
            // the type parameters of the method with the name of one of the impl (`next<T>` in
            // `impl<T> Source for Counter<T>`) are renamed (`P_T_1`): they are in the same scope
            // in C#
            let impl_names = (generic_types(&hir::GenericDef::from(impl_).params0(db)))
                .map(|param| self.type_param_base_name(param))
                .collect::<HashSet<_>>();
            let fn_params = generic_types(&hir::GenericDef::from(f).params0(db)).collect::<Vec<_>>();
            let mut taken = (impl_names.iter().cloned())
                .chain(fn_params.iter().map(|&param| self.type_param_base_name(param)))
                .collect::<HashSet<_>>();
            let mut renames = vec![];
            for &param in &fn_params {
                let name = self.type_param_base_name(param);
                if impl_names.contains(&name) {
                    let renamed = (1..).map(|i| format!("{name}_{i}")).find(|n| !taken.contains(n)).unwrap();
                    taken.insert(renamed.clone());
                    renames.push((param, renamed));
                }
            }
            self.with_type_param_names(renames, || {
                self.emit_wrapper_fn(out, &trait_ref, f, impl_, &defaults, CsFunctionType::Witness)
            });
        }

        out.close_brace();
        out.blank_line();
    }

    /// A function of a witness struct calling the hand-written method of the same name in the class
    /// of an r2cs_native type.
    fn emit_native_forwarder(&self, out: &mut Code, f: hir::Function, class_cs: &str) {
        let db = self.db;
        if !should_emit(f, db) {
            return;
        }
        let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
        let (tp_names, _) = self.generic_def_params_cs(f.into());
        let params = self.param_names_cs(f).join(", ");
        let target = if f.has_self_param(db) { "self" } else { class_cs };
        self.emit_function_signature(out, f, "", CsFunctionType::Witness, None);
        out.wln("");
        out.indent();
        out.wln(format!(
            "=> {target}.{}{}({params});",
            self.function_name(f),
            self.format_generics(&tp_names)
        ));
        out.dedent();
    }

    #[tracing::instrument(skip(self, out), fields(adt = ?adt.debug_display(self.db)))]
    fn emit_adt_with_impls(&self, out: &mut Code, adt: Adt, impls: &[Impl]) {
        self.hoist_locals(out, adt.module(self.db), |out| self.emit_adt_with_impls_inner(out, adt, impls))
    }

    /// The fields of an `r2cs_immutable` type cannot be changed through a `&`: no type with
    /// interior mutability, and no `&mut`.
    fn check_immutable_fields(&self, out: &mut Code, adt: Adt) {
        let db = self.db;
        if !item_exclusion::is_immutable(adt, db) {
            return;
        }
        for field in self.adt_fields(adt) {
            if self.has_interior_mutability(&field.ty(db), &mut Default::default()) {
                let id = "r2cs_unsupported_immutable_field";
                diagnostics::error(
                    id,
                    format!(
                        "the field `{}` of the `r2cs_immutable` type `{}` can be changed through a `&`",
                        field.name(db).as_str(),
                        adt.name(db).as_str()
                    ),
                    self.eir_sem.location_of_field(field),
                );
                out.wln(format!("{id} {};", names::field_name(field.name(db).as_str())));
            }
        }
    }

    fn adt_fields(&self, adt: Adt) -> Vec<hir::Field> {
        let db = self.db;
        match adt {
            Adt::Struct(s) => ConstructableDef::Struct(s).fields(db),
            Adt::Enum(e) => (e.variants(db).into_iter()).flat_map(|v| v.fields(db)).collect(),
            Adt::Union(_) => vec![],
        }
    }

    /// Whether a value of the type can be changed through a `&`: a cell, a lock, an atomic or a
    /// `&mut` in it. The fields of other ADTs are looked into.
    fn has_interior_mutability(&self, ty: &hir::Type<'db>, visited: &mut ide_db::FxHashSet<Adt>) -> bool {
        let db = self.db;
        if let Some((inner, mutability)) = ty.as_reference() {
            return mutability == hir::Mutability::Mut || self.has_interior_mutability(&inner, visited);
        }
        if ty.is_tuple() {
            return ty.tuple_fields(db).iter().any(|ty| self.has_interior_mutability(ty, visited));
        }
        let Some((adt, args)) = ty.as_adt_with_args() else { return false };
        let name = adt.name(db);
        let name = name.as_str();
        if ["Cell", "RefCell", "UnsafeCell", "OnceCell", "OnceLock", "LazyCell", "LazyLock", "Mutex", "RwLock"].contains(&name)
            || name.starts_with("Atomic")
        {
            return true;
        }
        if args.iter().flatten().any(|ty| self.has_interior_mutability(ty, visited)) {
            return true;
        }
        // std's collections and the types replaced by C# types are made of unsafe code
        let krate = adt.module(db).krate(db);
        if !visited.insert(adt) || krate.origin(db).is_lang() || self.is_string_adt(adt) {
            return false;
        }
        (self.adt_fields(adt).into_iter()).any(|field| self.has_interior_mutability(&field.ty(db), visited))
    }

    fn emit_adt_with_impls_inner(&self, out: &mut Code, adt: Adt, impls: &[Impl]) {
        let db = self.db;
        // the impls of the comparison traits without type parameters: the C# operators and
        // `CompareTo` call their witnesses (see `emit_cmp_operators`)
        let cmp_impls = &(impls.iter().copied())
            .filter(|&impl_| self.is_witness_impl(impl_) && self.is_cmp_operator_impl(impl_))
            .collect::<Vec<_>>();
        let impls = &(impls.iter().copied())
            .filter(|&impl_| !self.is_witness_impl(impl_))
            .collect::<Vec<_>>();

        if !should_emit(adt, db) {
            out.wln(format!("// Omit {}", adt.name(db).as_str()));
            return;
        }

        self.check_immutable_fields(out, adt);

        if is_r2cs_native(adt, db) {
            let cs_name = match adt {
                Adt::Struct(s) => names::struct_name(s.name(db).as_str()),
                Adt::Enum(e) => names::struct_name(e.name(db).as_str()),
                Adt::Union(u) => names::struct_name(u.name(db).as_str()),
            };
            out.wln(format!(
                "// [r2cs_native] {} — add implementation in r2CsNative/",
                cs_name
            ));
            out.wln(format!("public partial class {cs_name} {{}}"));
            out.blank_line();
            return;
        }

        // with `--cs-lists`, `Vec` is `List<T>` (see `map_std_type`): the methods of its inherent
        // impls are hand-written extension methods of it (`Lists.cs`)
        if self.cs_lists && self.is_vec(adt) {
            out.wln("// Vec is the C# type List<T>");
            return;
        }

        if let Some(cs_type) = exceptions::cs_type_of_adt(adt, db) {
            self.emit_exception_enum(out, adt);
            self.emit_cs_type_adt(out, adt, &cs_type, impls);
            return;
        }

        if let Adt::Enum(e) = adt
            && item_exclusion::is_cs_enum(adt, db)
        {
            self.emit_cs_enum(out, e);
            let cs_type = self.adt_name_cs(adt);
            self.emit_cs_type_adt(out, adt, &cs_type, impls);
            return;
        }

        let cs_name = names::struct_name(adt.name(db).as_str());

        let (tp_names, constraints) = self.generic_def_params_cs(adt.into());

        // Compute implemented interfaces
        let mut trait_interfaces: Vec<String> = Vec::new();
        for &impl_ in impls {
            //if let Some((trait_, args)) = impl_.trait_with_args(db) {
            if let Some(trait_ref) = impl_.trait_ref(db) {
                let trait_ = trait_ref.trait_();
                if crate::codegen::ty::ignored_trait(trait_, db) {
                    continue;
                }
                if self.lang_items.Drop() == Some(trait_) {
                    // `IDisposable` below
                    continue;
                }
                // the iterator traits other than `Iterator` (`IEnumerator<T>`) have no C# type:
                // their methods are those of the class
                if [
                    self.lang_items.DoubleEndedIterator(),
                    self.lang_items.ExactSizeIterator(),
                    self.lang_items.FusedIterator(),
                ]
                .contains(&Some(trait_))
                {
                    continue;
                }
                let cs_iface = self.cs_path_with_args(trait_, trait_ref.generic_types(db));

                trait_interfaces.push(cs_iface);
            }
        }
        for &impl_ in cmp_impls {
            if (impl_.trait_(db)).and_then(|trait_| self.core_cmp_trait_name(trait_)) == Some("Ord") {
                trait_interfaces.push(format!("System.IComparable<{cs_name}>"));
            }
        }

        let needs_dispose = self.class_needs_dispose(adt);
        if needs_dispose {
            trait_interfaces.push("System.IDisposable".into());
        }

        let generics = if tp_names.is_empty() {
            String::new()
        } else {
            format!("<{}>", tp_names.join(", "))
        };

        // Build class header

        let interfaces_part = if trait_interfaces.is_empty() {
            String::new()
        } else {
            format!(" : {}", trait_interfaces.join(", "))
        };

        match adt {
            Adt::Struct(s) => {
                out.wln(format!(
                    "public partial class {cs_name}{generics}{interfaces_part}",
                ));
                out.indent();
                for constraint in constraints {
                    out.w("where ").wln(constraint);
                }
                out.dedent();
                out.open_brace();

                self.emit_constructable_def(
                    out,
                    &format!("{cs_name}{generics}"),
                    &cs_name,
                    s.into(),
                );
                out.blank_line();

                // Methods from all impl blocks
                for &impl_ in impls {
                    self.emit_impl_items(out, &cs_name, &generics, impl_);
                }
                self.emit_cmp_operators(out, cmp_impls);
                if needs_dispose {
                    self.emit_dispose(out, adt, impls);
                }

                out.close_brace();
                out.blank_line();
            }
            Adt::Enum(e) if item_exclusion::has_attr(adt, "r2cs_flat_option", db) => {
                let this = format!("{cs_name}{generics}");
                out.wln(format!("public sealed partial class {this}{interfaces_part}"));
                out.indent();
                for constraint in constraints {
                    out.w("where ").wln(constraint);
                }
                out.dedent();
                out.open_brace();
                // `Some` is `has` and `f_0` (see `CodeGenerator::flat_option_some`)
                let some = e.variants(db).into_iter().find(|v| v.name(db).as_str() == "Some");
                let value = self.rust_type_to_cs(&some.expect("Option::Some").fields(db)[0].ty(db));
                out.wln("public bool has;");
                out.wln(format!("public {value} f_0 = default!;"));
                out.wln(format!(
                    "public static {this} Some({value} f_0) => new() {{ has = true, f_0 = f_0 }};"
                ));
                out.wln(format!("public static {this} None => new();"));
                out.wln(format!("public void set({this} o) {{ has = o.has; f_0 = o.f_0; }}"));
                out.wln(format!(
                    "public {this} replace({this} o) {{ var old = ({this})MemberwiseClone(); set(o); return old; }}"
                ));
                out.blank_line();

                for &impl_ in impls {
                    self.emit_impl_items(out, &cs_name, &generics, impl_);
                }
                self.emit_cmp_operators(out, cmp_impls);
                if needs_dispose {
                    self.emit_dispose(out, adt, impls);
                }

                out.close_brace();
                out.blank_line();
            }
            Adt::Enum(e) => {
                // an enum without variants (`enum Void {}`) has no values: a C# union needs a
                // case
                if !e.variants(db).is_empty() {
                    out.wln("[global::System.Runtime.CompilerServices.UnionAttribute]");
                }
                out.wln(format!(
                    "public sealed partial class {}{}{}",
                    cs_name, generics, interfaces_part
                ));
                out.indent();
                for constraint in constraints {
                    out.w("where ").wln(constraint);
                }
                out.dedent();
                out.open_brace();
                out.wln("private object inner;");
                out.wln("public object Value => inner;");
                out.wln(format!(
                    "public void set({cs_name}{generics} o) => inner = o.inner;"
                ));
                // `mem::replace(r, v)` through `&mut` the enum: the old variant in a new object
                out.wln(format!(
                    "public {cs_name}{generics} replace({cs_name}{generics} o) {{ var old = ({cs_name}{generics})MemberwiseClone(); inner = o.inner; return old; }}"
                ));
                out.blank_line();

                // Variants
                for variant in e.variants(db) {
                    if crate::codegen::item_exclusion::is_skipped_variant(variant, db) {
                        continue;
                    }
                    let v_name = names::variant_name(variant.name(db).as_str());
                    out.wln(format!(
                        "public {}({v_name} value) => inner = value;",
                        cs_name
                    ));
                    out.wln(format!("public sealed partial class {v_name}",));
                    out.open_brace();

                    self.emit_constructable_def(
                        out,
                        &format!("{cs_name}{generics}"),
                        &v_name,
                        variant.into(),
                    );
                    out.close_brace();
                    out.blank_line();
                }

                // Methods from all impl blocks
                for &impl_ in impls {
                    self.emit_impl_items(out, &cs_name, &generics, impl_);
                }
                self.emit_cmp_operators(out, cmp_impls);
                if needs_dispose {
                    self.emit_dispose(out, adt, impls);
                }

                out.close_brace();
                out.blank_line();
            }
            Adt::Union(_) => {
                // Skip unions
            }
        }
    }

    /// The C# `enum` of an enum without fields (`is_cs_enum`), with the discriminants of Rust.
    fn emit_cs_enum(&self, out: &mut Code, e: hir::Enum) {
        let db = self.db;
        out.wln(format!("public enum {}", names::struct_name(e.name(db).as_str())));
        out.open_brace();
        for (index, variant) in e.variants(db).into_iter().enumerate() {
            if crate::codegen::item_exclusion::is_skipped_variant(variant, db) {
                continue;
            }
            let value = variant.eval(db).unwrap_or(index as i128);
            out.wln(format!("{} = {value},", names::variant_name(variant.name(db).as_str())));
        }
        out.close_brace();
    }

    /// An ADT of `r2cs_cs_type`: its values are of the C# type, so it has no class. The methods
    /// of its inherent impls are extension members of the C# type: those with `self` are
    /// extension methods, and the others are static members of an extension block
    /// (`System.Uri.m_Parse(..)`). Those of the C# `string` are all static methods of the class
    /// (see `is_string_adt`).
    fn emit_cs_type_adt(&self, out: &mut Code, adt: Adt, cs_type: &str, impls: &[Impl]) {
        let db = self.db;
        out.wln(format!("// {} is the C# type {cs_type}", adt.name(db).as_str()));
        let class = self.cs_type_adt_class(adt);
        for &impl_ in impls {
            // `Copy` and the like have nothing to output
            if impl_.trait_(db).is_some_and(|trait_| crate::codegen::ty::ignored_trait(trait_, db)) {
                continue;
            }
            if impl_.trait_(db).is_some() {
                // the trait first traits and the like: the C# type cannot implement them
                crate::codegen::diagnostics::error(
                    "r2cs_unsupported_cs_type",
                    "an impl of a trait that is not a witness trait for an ADT of `r2cs_cs_type`",
                    adt.name(db).as_str(),
                );
                out.wln("#error r2cs_unsupported_cs_type");
                continue;
            }
            if !should_emit(impl_, db) {
                continue;
            }
            if !hir::GenericDef::Impl(impl_).type_or_const_params(db).is_empty() {
                // the C# type has no type arguments to give to the methods
                crate::codegen::diagnostics::error(
                    "r2cs_unsupported_cs_type",
                    "an impl with type parameters for an ADT of `r2cs_cs_type`",
                    adt.name(db).as_str(),
                );
                out.wln("#error r2cs_unsupported_cs_type");
                continue;
            }
            for f in impl_.items(db).into_iter().filter_map(|item| item.as_function()) {
                if f.has_self_param(db) || self.is_string_adt(adt) {
                    self.emit_extension_method(f, impl_);
                } else {
                    let mut code = Code::new();
                    self.emit_function_inner(&mut code, f, Some(impl_), CsFunctionType::Normal);
                    let mut blocks = self.extension_blocks.borrow_mut();
                    let out = (blocks.entry(class.clone()).or_default())
                        .entry(cs_type.to_string())
                        .or_default();
                    for line in code.finish().lines() {
                        if line.is_empty() {
                            out.blank_line();
                        } else {
                            out.wln(line);
                        }
                    }
                }
            }
        }
        out.blank_line();
    }

    fn emit_constructable_def(
        &self,
        out: &mut Code,
        cs_type: &str,
        cs_name: &str,
        s: ConstructableDef,
    ) {
        let db = self.db;

        // Fields
        for field in s.fields(db) {
            let cs_ty = self.rust_type_to_cs(&field.ty(db));
            let f_name = names::field_name(field.name(db).as_str());
            out.wln(format!("public required {} {};", cs_ty, f_name));
        }

        match s.kind(self.db) {
            StructKind::Record => {}
            StructKind::Tuple => {
                if !s.fields(db).is_empty() {
                    out.blank_line();
                }
                // create tuple constructor
                out.w(code!(
                    "public static ",
                    cs_type,
                    " ctor(",
                    join(
                        s.fields(db).iter().map(|field| {
                            let cs_ty = self.rust_type_to_cs(&field.ty(db));
                            let f_name = names::field_name(field.name(db).as_str());
                            code!(cs_ty, " ", f_name)
                        }),
                        ", "
                    ),
                    ") => new ",
                    // a struct is generic itself, an enum variant is nested in the generic enum
                    if matches!(s, ConstructableDef::Struct(_)) { cs_type } else { cs_name },
                    "() {\n",
                    indent,
                    join(
                        s.fields(db).iter().map(|field| {
                            let f_name = names::field_name(field.name(db).as_str());
                            code!(f_name, " = ", f_name, ",\n")
                        }),
                        ""
                    ),
                    dedent,
                    "};\n"
                ));
            }
            StructKind::Unit => {
                out.w("private ").w(cs_name).wln("(){}");
                if matches!(s, ConstructableDef::Struct(_)) {
                    // made on each access: nothing depends on the identity of the value, and a
                    // shared one costs a static field and a static constructor
                    out.w("public static ")
                        .w(cs_type)
                        .w(" instance => new ")
                        .w(cs_type)
                        .wln("();");
                } else {
                    // the value of the variant is shared (PostProcess's UnitVariants makes it a
                    // number), but a new union wrapper is made on each access: the wrapper is a
                    // place whose contents `set` replaces
                    out.w("private static readonly ")
                        .w(cs_name)
                        .w(" r2cs_value = new ")
                        .w(cs_name)
                        .wln("();");
                    out.w("public static ")
                        .w(cs_type)
                        .wln(" instance => r2cs_value;");
                }
            }
        }
    }

    #[tracing::instrument(skip(self, out), fields(
        impl_trait = ?impl_.trait_(self.db).as_ref().map(|x| x.debug_display(self.db)),
        impl_self = %impl_.self_ty(self.db).debug_display(self.db),
    ))]
    fn emit_impl_items(&self, out: &mut Code, cs_name: &str, generics: &str, impl_: Impl) {
        let db = self.db;
        if !should_emit(impl_, db) {
            return;
        }
        let _defaults = self.ignored_impl_params_as_defaults(impl_);
        let extension = self.is_concrete_self_impl(impl_);
        for item in impl_.items(db) {
            if let AssocItem::Function(f) = item {
                if extension && f.has_self_param(db) {
                    self.emit_extension_method(f, impl_);
                    continue;
                }
                self.emit_function(out, f, Some(impl_));
            } else if let AssocItem::Const(c) = item {
                self.emit_const(out, c);
            } else if let AssocItem::TypeAlias(alias) = item {
                out.w("// Alias ")
                    .w(alias.name(db).as_str())
                    .w(" = ")
                    .w(self.rust_type_to_cs(&alias.ty(db)))
                    .wln("");
            }
        }

        if let Some(trait_ref) = impl_.trait_ref(db)
            && matches!(
                trait_ref.trait_().name(db).as_str(),
                "Visitor"
                    | "Deserializer"
                    | "Serializer"
                    | "SeqAccess"
                    | "MapAccess"
                    | "Deserialize"
                    | "EnumAccess"
                    | "VariantAccess"
                    | "SerializeMap"
                    | "SerializeStruct"
                    | "SerializeStructVariant"
                    | "Hasher"
            )
        {
            // implement inherited default methods
            let _trait_super_impl_scope = tracing::debug_span!("emit_impl_methods of super methods", trait = trait_ref.trait_().name(db).as_str()).entered();

            let implemented_fns = (impl_.items(db).iter())
                .filter_map(|item| item.as_function())
                .map(|f| f.name(db).symbol().clone())
                .collect::<HashSet<_>>();

            out.wln("// default impls");

            let declared_class = format!(
                "{trait_}.Defaults",
                trait_ = self.cs_path_with_args(trait_ref.trait_(), trait_ref.generic_types(db))
            );

            for f in (trait_ref.trait_().items(db).iter())
                .filter_map(|x| x.as_function())
                .filter(|f| !implemented_fns.contains(f.name(db).symbol()))
            {
                self.emit_wrapper_fn(
                    out,
                    &trait_ref,
                    f,
                    impl_,
                    &declared_class,
                    CsFunctionType::Normal,
                );
            }
        }

        if let Some(trait_ref) = impl_.trait_ref(db)
            && Some(trait_ref.trait_()) == self.lang_items.IntoIterator()
            && let Some(item) = (impl_.items(db).iter())
                .filter_map(|x| x.as_type_alias())
                .find(|x| x.name(db).as_str() == "Item")
        {
            // IntoIterator is mapped to IEnumerable
            let item_cs = self.rust_type_to_cs(&item.ty(db));
            let this = self.bridge_receiver(impl_);
            out.wln(fcode!("public System.Collections.Generic.IEnumerator<{item_cs}> GetEnumerator() => {this}.m_IntoIter();"));
            out.wln(fcode!("System.Collections.IEnumerator System.Collections.IEnumerable.GetEnumerator() => {this}.m_IntoIter();"));
        } else if let Some(trait_ref) = impl_.trait_ref(db)
            && Some(trait_ref.trait_()) == self.lang_items.Iterator()
            && let Some(next) = (impl_.items(db).iter())
                .filter_map(|x| x.as_function())
                .find(|x| x.name(db).as_str() == "next")
        {
            self.emit_iterator_bridge(out, impl_, next);
        }

        // a function without `self` of a trait that is not a witness trait is reported at the
        // trait (see `emit_trait`)
    }

    /// Whether the impl (inherent, or of a trait that is not a witness trait) has a self type
    /// that does not take the type parameters of the ADT as they are (`impl Map<String, Value>`).
    /// In the C# class `s_Map<P_K, P_V>`, `this` would be a `s_Map<P_K, P_V>`, so its methods
    /// with `self` are extension methods of `s_Map<string, s_Value>` instead
    /// (`emit_extension_method`), and the bridges of the C# interfaces cast `this`
    /// (`bridge_receiver`).
    ///
    /// So are the methods of an impl that erases a type parameter of the ADT (`impl<I: Iterator, E>
    /// Seq<I, E>` of `struct Seq<I, E>`): the class is `s_Seq<P_I, P_E>`, and the self type
    /// `s_Seq<IEnumerator<P_I_Item>, P_E>`. The extension methods have the type parameters of the
    /// impl (see `generic_params_cs_sources`).
    pub(crate) fn is_concrete_self_impl(&self, impl_: Impl) -> bool {
        let db = self.db;
        let self_ty = impl_.self_ty(db);
        if self_ty.as_adt().is_none() {
            return false;
        }
        let impl_params = (hir::GenericDef::Impl(impl_).type_or_const_params(db).into_iter())
            .map(|param| param.ty(db))
            .collect::<Vec<_>>();
        // references are erased in C#: `impl<T> Option<&T>` has `this` of `s_Option<P_T>`. The
        // arguments of the ignored type parameters (the allocator `A = Global`) are not in C#.
        let adt = self_ty.as_adt().unwrap();
        let adt_params = generic_types(&hir::GenericDef::from(adt).params0(db)).collect::<Vec<_>>();
        let args = (self_ty.type_arguments().enumerate())
            .filter(|(i, _)| !adt_params.get(*i).is_some_and(|param| param.is_ignored(db)))
            .map(|(_, mut arg)| {
                while let Some((inner, _)) = arg.as_reference() {
                    arg = inner;
                }
                arg
            })
            .collect::<Vec<_>>();
        let distinct = (args.iter().enumerate()).all(|(i, arg)| !args[..i].contains(arg));
        !(args.iter().all(|arg| impl_params.contains(arg)) && distinct) || self.erases_adt_type_param(impl_)
    }

    /// Whether the impl erases a type parameter of the ADT that the ADT does not erase
    /// (`impl<I: Iterator, E> Seq<I, E>` of `struct Seq<I, E>`; see `is_concrete_self_impl`).
    pub(crate) fn erases_adt_type_param(&self, impl_: Impl) -> bool {
        let db = self.db;
        let Some((adt, adt_args)) = impl_.self_ty(db).as_adt_with_args() else {
            return false;
        };
        if impl_.trait_(db).is_some_and(|t| self.is_witness_trait(t)) {
            return false;
        }
        let adt_params = generic_types(&hir::GenericDef::from(adt).params0(db)).collect::<Vec<_>>();
        (adt_args.iter().flatten().zip(&adt_params)).any(|(arg, adt_param)| {
            self.is_erased_type_param(arg) && !self.is_erased_type_param(&adt_param.ty(db))
        })
    }

    /// Whether the trait has `r2cs_inherent`: a trait of excore that writes the inherent methods
    /// of a type whose methods Rust only allows in the real core (primitives, `str`, slices). It
    /// is not emitted, and the methods of its impls are extension methods of the self type, which
    /// the calls of the real methods find by name (`x.m_IsNan()`).
    pub(crate) fn is_inherent_trait(&self, trait_: hir::Trait) -> bool {
        crate::codegen::item_exclusion::has_attr(trait_, "r2cs_inherent", self.db)
    }

    /// Whether the methods of the impl are extension methods with the type parameters of the impl
    /// as their own: an impl that erases a type parameter of the ADT, or one with type parameters
    /// on concrete arguments (`impl<T, E> Option<Result<T, E>>`: the class `s_Option<P_T>` has no
    /// `E`).
    pub(crate) fn impl_params_go_to_methods(&self, impl_: Impl) -> bool {
        let db = self.db;
        if impl_.trait_(db).is_some_and(|t| self.is_inherent_trait(t)) {
            return !hir::GenericDef::Impl(impl_).type_or_const_params(db).is_empty();
        }
        if impl_.trait_(db).is_some_and(|t| self.is_witness_trait(t)) {
            return false;
        }
        self.erases_adt_type_param(impl_)
            || (self.is_concrete_self_impl(impl_)
                && !hir::GenericDef::Impl(impl_).type_or_const_params(db).is_empty())
    }

    /// The receiver of the methods of the impl in the bridges of the C# interfaces in the class.
    fn bridge_receiver(&self, impl_: Impl) -> String {
        if self.is_concrete_self_impl(impl_) {
            format!("(({})(object)this)", self.rust_type_to_cs(&impl_.self_ty(self.db)))
        } else {
            "this".to_string()
        }
    }

    /// An extension method for a method of `is_concrete_self_impl`, in a top-level class of
    /// the ADT (C# has no extension methods in nested classes), written by
    /// `emit_extension_classes`.
    fn emit_extension_method(&self, f: hir::Function, impl_: Impl) {
        let db = self.db;
        let class = match impl_.trait_(db) {
            Some(trait_) if self.is_inherent_trait(trait_) => {
                format!("{}_Ext", self.trait_qualified_name(trait_))
            }
            _ => {
                self.cs_type_adt_class(impl_.self_ty(db).as_adt().unwrap())
            }
        };
        let mut code = Code::new();
        self.emit_function_inner(&mut code, f, Some(impl_), CsFunctionType::Extension);
        let mut methods = self.extension_methods.borrow_mut();
        let out = methods.entry(class).or_default();
        for line in code.finish().lines() {
            if line.is_empty() {
                out.blank_line();
            } else {
                out.wln(line);
            }
        }
    }

    fn emit_extension_classes(&self, out: &mut Code) {
        let mut methods = self.extension_methods.borrow_mut();
        let mut blocks = self.extension_blocks.borrow_mut();
        let classes = (methods.keys().chain(blocks.keys()).cloned()).collect::<BTreeSet<_>>();
        let write_lines = |out: &mut Code, code: Code| {
            for line in code.finish().lines() {
                if line.is_empty() {
                    out.blank_line();
                } else {
                    out.wln(line);
                }
            }
        };
        for class in classes {
            out.wln(format!("public static partial class {class}"));
            out.open_brace();
            if let Some(code) = methods.remove(&class) {
                write_lines(out, code);
            }
            for (cs_type, code) in blocks.remove(&class).into_iter().flatten() {
                out.wln(format!("extension({cs_type})"));
                out.open_brace();
                write_lines(out, code);
                out.close_brace();
            }
            out.close_brace();
            out.blank_line();
        }
    }

    /// Iterator is mapped to IEnumerator: bridge `MoveNext`/`Current` to the transpiled `m_Next`.
    fn emit_iterator_bridge(&self, out: &mut Code, impl_: Impl, next: hir::Function) {
        let db = self.db;
        let self_ty = impl_.self_ty(db);
        // `impl<F, T> Iterator for X<F>` with `Item` depending on `T`: the C# class has no `T`
        let self_args = self_ty.type_arguments().collect::<Vec<_>>();
        if let Some(param) = (hir::GenericDef::Impl(impl_)
            .type_or_const_params(db)
            .into_iter())
        .find(|param| !self_args.contains(&param.ty(db)))
        {
            out.wln(fcode!(
                "#error Iterator bridge: impl type parameter {} is not a type parameter of the class",
                param.name(db).as_str()
            ));
            return;
        }

        let this = self.bridge_receiver(impl_);
        let item_cs = (next.ret_ty(db).type_arguments().next())
            .map(|item| self.rust_type_to_cs(&item))
            .expect("Iterator::next must return Option<Item>");
        out.wln(fcode!("private {item_cs} r2cs_current = default!;"));
        out.wln("public bool MoveNext()");
        out.wln("{");
        out.wln(fcode!(
            "    if ({this}.m_Next() is {{ has: true, f_0: var r2cs_value }}) {{ this.r2cs_current = r2cs_value; return true; }}"
        ));
        out.wln("    return false;");
        out.wln("}");
        out.wln(fcode!("public {item_cs} Current => this.r2cs_current;"));
        out.wln("object? System.Collections.IEnumerator.Current => this.Current;");
        out.wln("public void Reset() => throw new System.NotSupportedException();");
        out.wln("public void Dispose() { }");
    }

    #[tracing::instrument(skip_all, fields(f = %f.debug_display(self.db), trait = %trait_ref.trait_().debug_display(self.db)))]
    fn emit_wrapper_fn(
        &self,
        out: &mut Code,
        trait_ref: &hir::TraitRef<'db>,
        f: hir::Function,
        impl_: hir::Impl,
        declared_class: &str,
        function_type: CsFunctionType,
    ) {
        let db = self.db;
        let self_def = hir::GenericDef::from(f);
        let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));

        let type_args = self_def.type_args_maps_trait_to_this_impl(db, trait_ref);
        let generics = generic_args(
            "".into(),
            self.map_cs_type_param_source(
                &self.generic_params_cs_sources(f.into(), &[], &[]),
                &generic_types(&self_def.params0(db))
                    .map(|param| param.ty(db))
                    .collect::<Vec<_>>(),
            ),
        );
        let f_name = self.function_name(f);
        let params = (f.assoc_fn_params(db).iter().enumerate())
            .map(|(i, param)| {
                if param.name(db).is_some_and(|n| n == sym::self_) {
                    match function_type {
                        CsFunctionType::Witness => "self".into(),
                        _ => "this".into(),
                    }
                } else {
                    param
                        .name(db)
                        .map(|n| names::local_name(n.as_str(), 0))
                        .unwrap_or_else(|| format!("p_{}", i - (f.has_self_param(db) as usize)))
                }
            })
            .chain(self.delegate_param_names(&self.witness_goals(f.into(), &[], &[])))
            .collect::<Vec<_>>()
            .join(", ");
        self.emit_function_signature(out, f, "", function_type, Some((&type_args, impl_.into())));
        out.wln("");
        out.indent();
        out.wln(fcode!("=> {declared_class}.{f_name}{generics}({params});"));
        out.dedent();
    }

    fn adt_key(&self, adt: Adt) -> String {
        self.adt_name_cs(adt)
    }
}

fn generic_args(mut base: String, args: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let mut iter = args.into_iter();

    if let Some(arg) = iter.next() {
        base.push('<');
        base.push_str(arg.as_ref());
        for arg in iter {
            base.push(',');
            base.push(' ');
            base.push_str(arg.as_ref());
        }
        base.push('>');
    }

    base
}
