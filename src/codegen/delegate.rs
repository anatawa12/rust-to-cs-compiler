//! `r2cs_delegate` of a witness trait with one function without `self` (serde's `Deserialize` with
//! `--serde-json`): the trait has no interface and its impls no witness structs. The function of an
//! impl is a static method of the class of its module, with the name that the witness struct would
//! have, and a bound `T: Trait` is a delegate parameter (`System.Func<.., T>`) after the others,
//! with the name that the witness type parameter would have. The other impls with such a bound
//! cannot be written (a witness struct has no values) and are not emitted.

use crate::codegen::CodeGenerator;
use crate::codegen::decl::CsFunctionType;
use crate::codegen::output::Code;
use crate::codegen::ty::generic_params::CsTypeParamSource;
use crate::codegen::witness::WitnessGoal;
use hir::HasContainer;

/// The signature of the function of the impl being emitted as a static method.
pub struct DelegateImpl {
    pub name: String,
    pub type_params: Vec<String>,
    pub constraints: Vec<String>,
    pub params: Vec<String>,
}

impl<'db> CodeGenerator<'db> {
    pub fn is_delegate_trait(&self, trait_: hir::Trait) -> bool {
        crate::codegen::item_exclusion::has_attr(trait_, "r2cs_delegate", self.db)
    }

    /// The function of a delegate trait.
    fn delegate_function(&self, trait_: hir::Trait) -> hir::Function {
        (trait_.items(self.db).into_iter())
            .filter_map(|item| item.as_function())
            .find(|&f| crate::codegen::item_exclusion::should_emit(f, self.db))
            .expect("a delegate trait has a function")
    }

    /// The C# delegate type of a bound of a delegate trait.
    pub fn delegate_type_cs(&self, goal: &WitnessGoal<'db>) -> String {
        let db = self.db;
        let f = self.delegate_function(goal.trait_);
        let params = (f.params_without_self(db).iter())
            .map(|p| {
                let fixed = p.ty().as_type_param(db).and_then(|p| self.fixed_type_of_param(p));
                self.rust_type_to_cs(fixed.as_ref().unwrap_or(p.ty()))
            })
            .collect::<Vec<_>>();
        let ret = self.rust_type_to_cs(goal.self_ty());
        crate::codegen::generic_args("System.Func".to_string(), params.into_iter().chain([ret]))
    }

    /// The delegate parameters (type and name) of the goals.
    pub fn delegate_params(&self, goals: &[WitnessGoal<'db>]) -> Vec<String> {
        let names = self.witness_param_names(goals);
        (goals.iter().zip(names))
            .filter(|(goal, _)| self.is_delegate_trait(goal.trait_))
            .map(|(goal, name)| format!("{} {name}", self.delegate_type_cs(goal)))
            .collect()
    }

    /// The names of the delegate parameters of the goals.
    pub fn delegate_param_names(&self, goals: &[WitnessGoal<'db>]) -> Vec<String> {
        let names = self.witness_param_names(goals);
        (goals.iter().zip(names))
            .filter(|(goal, _)| self.is_delegate_trait(goal.trait_))
            .map(|(_, name)| name)
            .collect()
    }

    /// The delegate arguments of a use with the given sources.
    pub fn delegate_args(&self, sources: &[CsTypeParamSource<'db>]) -> Vec<String> {
        (sources.iter())
            .filter_map(|source| match source {
                CsTypeParamSource::Witness(goal) if self.is_delegate_trait(goal.trait_) => {
                    Some(self.witness_cs(goal))
                }
                _ => None,
            })
            .collect()
    }

    /// Whether the trait method is a default method with a bound of a delegate trait (serde's
    /// `next_value`, which gives `PhantomData` as the seed): it cannot be written, and is not in
    /// the interface. The impls that have the method write it (r2cs_json).
    pub fn is_dropped_default(&self, f: hir::Function) -> bool {
        matches!(f.container(self.db), hir::ItemContainer::Trait(t) if self.is_witness_trait(t))
            && f.has_body(self.db)
            && (self.witness_goals(f.into(), &[], &[]).iter()).any(|g| self.is_delegate_trait(g.trait_))
    }

    /// The type whose class has the function of the impl (`Foo.m_Deserialize`): a type of the
    /// crate without type parameters that has a class of its own. The functions of the other impls
    /// are in the classes of their modules.
    fn delegate_class(&self, impl_: hir::Impl) -> Option<hir::Adt> {
        let db = self.db;
        let adt = impl_.self_ty(db).as_adt()?;
        let has = |name| crate::codegen::item_exclusion::has_attr(adt, name, db);
        let has_value = |name| crate::codegen::item_exclusion::attr_value(adt, name, db).is_some();
        let has_class = adt.module(db).krate(db) == impl_.module(db).krate(db)
            && hir::GenericDef::from(adt).type_or_const_params(db).is_empty()
            && !has("r2cs_skip")
            && !has("r2cs_flat_option")
            && !has_value("r2cs_cs_type")
            && !crate::codegen::item_exclusion::is_cs_enum(adt, db)
            && !crate::codegen::exceptions::is_exception_enum(adt, db)
            && self.fixed_type_of_adt(adt).is_none()
            && crate::codegen::serde_identifier::serde_identifier_of_adt(adt, db).is_none()
            && !matches!(adt, hir::Adt::Struct(s) if crate::codegen::serde_deserialize_with::is_deserialize_with_wrapper(s, db));
        has_class.then_some(adt)
    }

    /// Emits the functions of the impls into the classes of their types (see `delegate_class`).
    pub fn emit_delegate_class_methods(&self, out: &mut Code) {
        for impl_ in std::mem::take(&mut *self.delegate_class_methods.borrow_mut()) {
            let adt = self.delegate_class(impl_).expect("a class");
            let mut chain = vec![adt.module(self.db)];
            while let Some(parent) = chain.last().unwrap().parent(self.db) {
                chain.push(parent);
            }
            for &module in chain.iter().rev() {
                out.w(format!("public static partial class {} ", self.mod_simple_name(module)));
                out.open_brace();
            }
            let class = self.adt_name_cs(adt);
            // the items in the body go after the class, in the module
            self.hoist_locals(out, adt.module(self.db), |out| {
                out.w(format!("partial class {} ", class.rsplit('.').next().unwrap()));
                out.open_brace();
                self.emit_delegate_function(out, impl_);
                out.close_brace();
            });
            for _ in &chain {
                out.close_brace();
            }
        }
    }

    /// The method of the deserializer that the hand-written body of the impl only calls
    /// (`{deserializer}.m_ReadVec<P_T>(readT)` of `Vec`), with the type arguments of the use:
    /// `.m_ReadVec<string>`. The calls are written as that call (see `delegate_call`).
    fn delegate_impl_method(&self, impl_: hir::Impl, type_args: &[String]) -> Option<String> {
        let db = self.db;
        let f = self.delegate_function(impl_.trait_(db)?);
        let f = (impl_.items(db).into_iter())
            .filter_map(|item| item.as_function())
            .find(|g| g.name(db) == f.name(db))?;
        let body = crate::codegen::item_exclusion::r2cs_cs(f, db)?;
        let [receiver] = f.params_without_self(db).try_into().ok()?;
        let call = body.strip_prefix(&format!("{{{}}}.", receiver.name(db)?.as_str()))?;
        let (method, args) = call.strip_suffix(')')?.split_once('(')?;
        let _defaults = self.ignored_impl_params_as_defaults(impl_);
        let goals = self.witness_goals(impl_.into(), &[], &[]);
        // the arguments must be the delegates, which the caller gives after the receiver
        if args != self.delegate_param_names(&goals).join(", ") {
            return None;
        }
        let Some((name, params)) = method.strip_suffix('>').and_then(|m| m.split_once('<')) else {
            return Some(format!(".{method}"));
        };
        let (type_params, _) = self.generic_def_params_cs(impl_.into());
        let params = (params.split(", "))
            .map(|p| Some(type_args[type_params.iter().position(|q| q == p)?].clone()))
            .collect::<Option<Vec<_>>>()?;
        Some(format!(".{}", crate::codegen::generic_args(name.to_string(), params.into_iter())))
    }

    /// The call of `callee` (a method, a delegate, or `.method` of the first argument) with the
    /// arguments, including the delegates.
    pub fn delegate_call(callee: &str, args: &[String]) -> String {
        match args {
            [receiver, rest @ ..] if callee.starts_with('.') => format!("{receiver}{callee}({})", rest.join(", ")),
            _ => format!("{callee}({})", args.join(", ")),
        }
    }

    /// The static method of an impl of a delegate trait, with its type arguments.
    pub fn delegate_impl_path(&self, impl_: hir::Impl, args: &[hir::Type<'db>]) -> (String, Vec<CsTypeParamSource<'db>>) {
        let impl_ = super::serde_deserialize_with::canonical_impl(impl_, self.db);
        let path = match self.delegate_class(impl_) {
            Some(adt) => {
                let f = self.delegate_function(impl_.trait_(self.db).expect("trait impl"));
                format!("{}.{}", self.adt_name_cs(adt), self.function_name(f))
            }
            None => format!("{}.{}", self.module_class_cs(impl_.module(self.db)), self.impl_witness_name(impl_)),
        };
        let sources = self.generic_params_cs_sources(impl_.into(), &[], args);
        let type_args = self.map_cs_type_param_source(&sources, args).collect::<Vec<_>>();
        let path = match self.delegate_impl_method(impl_, &type_args) {
            Some(method) => method,
            None => crate::codegen::generic_args(path, type_args.into_iter()),
        };
        (path, sources)
    }

    /// The delegate of an impl of a delegate trait: its method, or a lambda that gives it the
    /// delegates of its bounds.
    pub fn delegate_impl_cs(&self, impl_: hir::Impl, args: &[hir::Type<'db>]) -> String {
        let (path, sources) = self.delegate_impl_path(impl_, args);
        let values = self.delegate_args(&sources);
        if values.is_empty() && !path.starts_with('.') {
            return path;
        }
        let trait_ref = impl_.trait_ref(self.db).expect("trait impl");
        let self_ty = impl_.self_ty(self.db).instantiate(self.db, args);
        let ty = self.delegate_type_cs(&WitnessGoal::new(trait_ref.trait_(), vec![self_ty]));
        let args = std::iter::once("r2cs_d".to_string()).chain(values.iter().cloned()).collect::<Vec<_>>();
        let lambda = format!("new {ty}(r2cs_d => {})", Self::delegate_call(&path, &args));
        self.delegate_lambdas.borrow_mut().insert(lambda.clone(), (path, values));
        lambda
    }

    /// The method to call and the delegates to give it after the arguments, for a call of the
    /// delegate `callee`: the method of the impl itself when the delegate is a lambda of it.
    pub fn delegate_callee(&self, callee: String) -> (String, Vec<String>) {
        (self.delegate_lambdas.borrow().get(&callee).cloned()).unwrap_or((callee, Vec::new()))
    }

    /// Whether the impl is not emitted as it has a bound of a delegate trait, which a witness
    /// struct cannot take.
    pub fn is_impl_with_delegate_bound(&self, impl_: hir::Impl) -> bool {
        impl_.trait_(self.db).is_some_and(|t| !self.is_delegate_trait(t))
            && (self.witness_goals(impl_.into(), &[], &[]).iter()).any(|g| self.is_delegate_trait(g.trait_))
    }

    /// Emits the function of an impl of a delegate trait as a static method.
    pub fn emit_delegate_impl(&self, out: &mut Code, impl_: hir::Impl) {
        let db = self.db;
        if self.delegate_class(impl_).is_some() {
            out.wln(format!("// {}: in the class of the type", self.impl_witness_name(impl_)));
            self.delegate_class_methods.borrow_mut().push(impl_);
        } else {
            self.emit_delegate_function(out, impl_);
        }
    }

    fn emit_delegate_function(&self, out: &mut Code, impl_: hir::Impl) {
        let db = self.db;
        let _defaults = self.ignored_impl_params_as_defaults(impl_);
        let goals = self.witness_goals(impl_.into(), &[], &[]);
        // the generic impls of serde read with visitors that are generic over `Deserialize`, which
        // cannot be written: they are written only with a hand-written body (`r2cs_cs`)
        let generic = goals.iter().any(|g| self.is_delegate_trait(g.trait_));
        let hand_written = (impl_.items(db).into_iter())
            .filter_map(|item| item.as_function())
            .any(|f| crate::codegen::item_exclusion::r2cs_cs(f, db).is_some());
        // (the unsupported `#[derive(Deserialize)]` of a generic type is reported below)
        if generic && !hand_written && !self.is_derived_deserialize(impl_) {
            out.wln(format!("// {}: a generic impl of a delegate trait", self.impl_witness_name(impl_)));
            return;
        }
        let (type_params, constraints) = self.generic_def_params_cs(impl_.into());
        let _env = self.witness_env_scope(&goals);
        let f = self.delegate_function(impl_.trait_(db).expect("trait impl"));
        let Some(f) = (impl_.items(db).into_iter())
            .filter_map(|item| item.as_function())
            .find(|g| g.name(db) == f.name(db))
        else {
            return;
        };
        debug_assert!(matches!(f.container(db), hir::ItemContainer::Impl(_)));
        *self.delegate_impl.borrow_mut() = Some(DelegateImpl {
            name: match self.delegate_class(impl_) {
                Some(_) => self.function_name(f),
                None => self.impl_witness_name(impl_),
            },
            type_params,
            constraints,
            params: self.delegate_params(&goals),
        });
        self.emit_function_inner(out, f, Some(impl_), CsFunctionType::TraitDefaultImpl);
        self.delegate_impl.borrow_mut().take();
    }
}
